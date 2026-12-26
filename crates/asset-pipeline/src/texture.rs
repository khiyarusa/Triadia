use crate::error::AssetError;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::io::Cursor;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TextureInfo {
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub bit_depth: u32,
    pub colour_space: String,
    pub mipmaps: bool,
    pub key: String,
}

#[derive(Debug, Clone)]
pub struct OptimizedTexture {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub resized: bool,
    pub warning_fa: Option<String>,
    pub warning_en: Option<String>,
}

fn err(code: &str, fa: &str, en: &str) -> AssetError {
    AssetError::new(
        code,
        fa,
        en,
        "یه فایل PNG/JPG/WebP سالم وارد کن.",
        "Import a valid PNG, JPG or WebP image.",
    )
}

pub fn colour_space_for_name(filename: &str) -> String {
    let lower = filename.to_ascii_lowercase();
    if lower.contains("normal")
        || lower.contains("rough")
        || lower.contains("metal")
        || lower.contains("_ao")
        || lower.contains("occlusion")
        || lower.contains("height")
        || lower.contains("displace")
        || lower.contains("_arm")
    {
        "linear".into()
    } else {
        "srgb".into()
    }
}

fn parse_png(bytes: &[u8]) -> Option<(u32, u32, u32)> {
    if bytes.len() < 33 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    let bit_depth = bytes[24] as u32;
    Some((width, height, bit_depth))
}

fn parse_jpeg(bytes: &[u8]) -> Option<(u32, u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let mut marker = bytes[i + 1];
        while marker == 0xFF && i + 2 < bytes.len() {
            i += 1;
            marker = bytes[i + 1];
        }
        i += 2;
        if marker == 0xD8 || marker == 0xD9 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if i + 2 > bytes.len() {
            return None;
        }
        let len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if len < 2 || i + len > bytes.len() {
            return None;
        }
        if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
            if len < 7 {
                return None;
            }
            let height = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
            let width = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            let depth = bytes[i + 2] as u32;
            return Some((width, height, depth));
        }
        i += len;
    }
    None
}

fn parse_webp(bytes: &[u8]) -> Option<(u32, u32, u32)> {
    if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let chunk = &bytes[12..16];
    if chunk == b"VP8X" {
        let w = 1 + (bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16));
        let h = 1 + (bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16));
        return Some((w, h, 8));
    }
    if chunk == b"VP8 " && bytes.len() >= 30 {
        let w = u16::from_le_bytes([bytes[26], bytes[27]]) as u32 & 0x3fff;
        let h = u16::from_le_bytes([bytes[28], bytes[29]]) as u32 & 0x3fff;
        return Some((w, h, 8));
    }
    if chunk == b"VP8L" && bytes.len() >= 25 {
        let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
        let w = (bits & 0x3fff) + 1;
        let h = ((bits >> 14) & 0x3fff) + 1;
        return Some((w, h, 8));
    }
    None
}

pub fn inspect_texture(bytes: &[u8], filename: &str) -> Result<TextureInfo, AssetError> {
    if bytes.is_empty() {
        return Err(err(
            "EMPTY_FILE",
            "فایل تصویر خالیه.",
            "The image file is empty.",
        ));
    }
    let (format, parsed) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ("png", parse_png(bytes))
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        ("jpg", parse_jpeg(bytes))
    } else if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WEBP" {
        ("webp", parse_webp(bytes))
    } else {
        return Err(err(
            "UNSUPPORTED_IMAGE",
            "فرمت این تصویر پشتیبانی نمی‌شه؛ PNG، JPG یا WebP لازمه.",
            "Unsupported image format; PNG, JPG or WebP is required.",
        ));
    };
    let (width, height, bit_depth) = parsed.ok_or_else(|| {
        err(
            "CORRUPT_IMAGE",
            "هدر تصویر خرابه یا ناقصه.",
            "The image header is corrupt or truncated.",
        )
    })?;
    if width == 0 || height == 0 || width > 16384 || height > 16384 {
        return Err(err(
            "IMAGE_DIMENSIONS",
            "ابعاد تصویر معتبر نیست (باید بین ۱ تا ۱۶۳۸۴ پیکسل باشه).",
            "Image dimensions are invalid (must be between 1 and 16384 pixels).",
        ));
    }
    let colour_space = colour_space_for_name(filename);
    Ok(TextureInfo {
        format: format.into(),
        width,
        height,
        bit_depth,
        colour_space: colour_space.clone(),
        mipmaps: true,
        key: format!("{format}:{width}x{height}:{colour_space}"),
    })
}

/// Resize a PNG down to `max_size` (largest side) using a triangle filter and
/// re-encode it. For JPG/WebP the header is validated and bytes pass through
/// with an honest warning when a resize was requested.
pub fn optimize_texture(
    bytes: &[u8],
    filename: &str,
    max_size: u32,
) -> Result<OptimizedTexture, AssetError> {
    let info = inspect_texture(bytes, filename)?;
    if max_size == 0 || info.width.max(info.height) <= max_size {
        return Ok(OptimizedTexture {
            bytes: bytes.to_vec(),
            width: info.width,
            height: info.height,
            resized: false,
            warning_fa: None,
            warning_en: None,
        });
    }
    if info.format != "png" {
        return Ok(OptimizedTexture {
            bytes: bytes.to_vec(),
            width: info.width,
            height: info.height,
            resized: false,
            warning_fa: Some(format!(
                "کوچک‌سازی خودکار فعلاً فقط برای PNG هست؛ {} در اندازهٔ اصلی موند.",
                info.format.to_uppercase()
            )),
            warning_en: Some(format!(
                "Automatic resize currently supports PNG only; the {} file kept its original size.",
                info.format.to_uppercase()
            )),
        });
    }
    let img =
        image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|_| {
            err(
                "CORRUPT_IMAGE",
                "تصویر PNG قابل باز شدن نیست.",
                "The PNG image could not be decoded.",
            )
        })?;
    let scale = max_size as f64 / info.width.max(info.height) as f64;
    let nw = ((info.width as f64 * scale).round() as u32).max(1);
    let nh = ((info.height as f64 * scale).round() as u32).max(1);
    let resized = img.resize_exact(nw, nh, image::imageops::FilterType::Triangle);
    let mut out = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|_| {
            err(
                "PNG_ENCODE_FAILED",
                "ذخیرهٔ تصویر کوچک‌شده ممکن نشد.",
                "Could not encode the resized PNG image.",
            )
        })?;
    Ok(OptimizedTexture {
        bytes: out,
        width: nw,
        height: nh,
        resized: true,
        warning_fa: None,
        warning_en: None,
    })
}

pub fn decode_base64_image(base64_body: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD
        .decode(base64_body.trim())
        .ok()
}
