use crate::error::AssetError;
use flate2::read::DeflateDecoder;
use std::io::Read;

fn zip_err(code: &str, fa: &str, en: &str) -> AssetError {
    AssetError::new(
        code,
        fa,
        en,
        "یه آرشیو ZIP سالم و بدون رمز وارد کن.",
        "Use a valid unencrypted ZIP archive.",
    )
}

fn read_u16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn read_u32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn safe_entry_name(name: &str) -> Result<String, AssetError> {
    let normalized = name.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains("..") || normalized.contains(':') {
        return Err(zip_err(
            "ZIP_PATH_TRAVERSAL",
            "مسیر داخل ZIP ناامنه و رد شد.",
            "The ZIP contains an unsafe path and was rejected.",
        ));
    }
    Ok(normalized)
}

/// Minimal safe ZIP reader for CC0 material bundles: supports stored and
/// deflated entries, rejects path traversal, enforces the uncompressed cap,
/// and returns entries sorted by name for deterministic installs.
pub fn extract_zip_files(
    bytes: &[u8],
    max_total_bytes: usize,
) -> Result<Vec<(String, Vec<u8>)>, AssetError> {
    if bytes.len() < 22 {
        return Err(zip_err(
            "ZIP_CORRUPT",
            "فایل ZIP خیلی کوتاهه.",
            "The ZIP file is too short.",
        ));
    }
    let scan_start = bytes.len() - 22;
    let scan_min = scan_start.saturating_sub(65557);
    let eocd = (scan_min..=scan_start)
        .rev()
        .find(|&i| bytes.get(i..i + 4) == Some(&[0x50, 0x4b, 0x05, 0x06]))
        .ok_or_else(|| {
            zip_err(
                "ZIP_NO_CENTRAL_DIRECTORY",
                "فهرست مرکزی ZIP پیدا نشد؛ فایل خرابه.",
                "The ZIP central directory was not found.",
            )
        })?;
    let entries = read_u16(bytes, eocd + 10).unwrap_or(0) as usize;
    let cd_offset = read_u32(bytes, eocd + 16).unwrap_or(0) as usize;
    if cd_offset >= bytes.len() {
        return Err(zip_err(
            "ZIP_CORRUPT",
            "فهرست مرکزی ZIP خارج از فایل است.",
            "The ZIP central directory offset is invalid.",
        ));
    }
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0usize;
    let mut at = cd_offset;
    for _ in 0..entries {
        if read_u32(bytes, at) != Some(0x0201_4b50) {
            return Err(zip_err(
                "ZIP_CORRUPT_ENTRY",
                "یکی از رکوردهای فهرست ZIP خرابه.",
                "A ZIP central directory record is corrupt.",
            ));
        }
        let flags = read_u16(bytes, at + 8).unwrap_or(0);
        let method = read_u16(bytes, at + 10).unwrap_or(0);
        let comp_size = read_u32(bytes, at + 20).unwrap_or(0) as usize;
        let uncomp_size = read_u32(bytes, at + 24).unwrap_or(0) as usize;
        let name_len = read_u16(bytes, at + 28).unwrap_or(0) as usize;
        let extra_len = read_u16(bytes, at + 30).unwrap_or(0) as usize;
        let comment_len = read_u16(bytes, at + 32).unwrap_or(0) as usize;
        let local_offset = read_u32(bytes, at + 42).unwrap_or(0) as usize;
        if flags & 1 != 0 {
            return Err(zip_err(
                "ZIP_ENCRYPTED",
                "ZIP رمزدار پشتیبانی نمی‌شه.",
                "Encrypted ZIP archives are not supported.",
            ));
        }
        let name_bytes = bytes.get(at + 46..at + 46 + name_len).ok_or_else(|| {
            zip_err(
                "ZIP_CORRUPT",
                "نام فایل ZIP خرابه.",
                "A ZIP file name is truncated.",
            )
        })?;
        let name = String::from_utf8_lossy(name_bytes).to_string();
        at += 46 + name_len + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        let safe = safe_entry_name(&name)?;
        if read_u32(bytes, local_offset) != Some(0x0403_4b50) {
            return Err(zip_err(
                "ZIP_CORRUPT_LOCAL",
                "هدر محلی فایل ZIP خرابه.",
                "A ZIP local file header is corrupt.",
            ));
        }
        let l_name_len = read_u16(bytes, local_offset + 26).unwrap_or(0) as usize;
        let l_extra_len = read_u16(bytes, local_offset + 28).unwrap_or(0) as usize;
        let data_start = local_offset + 30 + l_name_len + l_extra_len;
        let data_end = data_start
            .checked_add(comp_size)
            .filter(|e| *e <= bytes.len())
            .ok_or_else(|| {
                zip_err(
                    "ZIP_CORRUPT",
                    "دادهٔ فشردهٔ ZIP ناقصه.",
                    "ZIP compressed data is truncated.",
                )
            })?;
        let compressed = &bytes[data_start..data_end];
        let data = match method {
            0 => compressed.to_vec(),
            8 => {
                let decoder = DeflateDecoder::new(compressed);
                let mut buf = Vec::with_capacity(uncomp_size.min(max_total_bytes));
                let mut take = decoder.take((max_total_bytes - total + 1) as u64);
                take.read_to_end(&mut buf).map_err(|_| {
                    zip_err(
                        "ZIP_DEFLATE_FAILED",
                        "باز کردن دادهٔ فشردهٔ ZIP ممکن نشد.",
                        "Could not inflate ZIP entry data.",
                    )
                })?;
                buf
            }
            _ => {
                return Err(zip_err(
                    "ZIP_METHOD_UNSUPPORTED",
                    "روش فشرده‌سازی این ZIP پشتیبانی نمی‌شه.",
                    "This ZIP compression method is not supported.",
                ))
            }
        };
        if data.len() > max_total_bytes || total + data.len() > max_total_bytes {
            return Err(zip_err(
                "ZIP_TOO_LARGE",
                "حجم بازشدهٔ ZIP از سقف مجاز بیشتره.",
                "The uncompressed ZIP contents exceed the size cap.",
            ));
        }
        total += data.len();
        out.push((safe, data));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}
