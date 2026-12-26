use std::io::Cursor;

pub const THUMB_SIZE: u32 = 128;

fn hash_colour(hash: &str) -> [u8; 3] {
    let bytes = hash.as_bytes();
    let r = bytes.first().copied().unwrap_or(120);
    let g = bytes.get(1).copied().unwrap_or(160);
    let b = bytes.get(2).copied().unwrap_or(200);
    [r, g, b]
}

fn set_px(img: &mut image::RgbaImage, x: i32, y: i32, c: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as u32) < THUMB_SIZE && (y as u32) < THUMB_SIZE {
        img.put_pixel(x as u32, y as u32, image::Rgba(c));
    }
}

fn line(img: &mut image::RgbaImage, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        set_px(img, x0, y0, c);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn encode_png(img: &image::RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let dynamic = image::DynamicImage::ImageRgba8(img.clone());
    let _ = dynamic.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png);
    out
}

fn texture_thumb(bytes: &[u8], fmt: &str, hash: &str) -> Option<Vec<u8>> {
    if fmt == "png" {
        if let Ok(img) = image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
            let small = img.resize_exact(
                THUMB_SIZE,
                THUMB_SIZE,
                image::imageops::FilterType::Triangle,
            );
            let mut out = Vec::new();
            if small
                .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
                .is_ok()
            {
                return Some(out);
            }
        }
    }
    // JPG/WebP or undecodable PNG: deterministic palette thumbnail from hash.
    let base = hash_colour(hash);
    let mut img = image::RgbaImage::new(THUMB_SIZE, THUMB_SIZE);
    for y in 0..THUMB_SIZE {
        for x in 0..THUMB_SIZE {
            let checker = ((x / 16) + (y / 16)) % 2 == 0;
            let shade = if checker { 0 } else { 28 };
            img.put_pixel(
                x,
                y,
                image::Rgba([
                    base[0].saturating_add(shade),
                    base[1].saturating_add(shade),
                    base[2].saturating_add(shade),
                    255,
                ]),
            );
        }
    }
    Some(encode_png(&img))
}

fn model_thumb(dims: [f64; 3], hash: &str) -> Vec<u8> {
    let mut img =
        image::RgbaImage::from_pixel(THUMB_SIZE, THUMB_SIZE, image::Rgba([24, 30, 42, 255]));
    let accent = [255, 138, 61, 255];
    let soft = [77, 212, 198, 255];
    // Simple isometric cube scaled by the model's proportions.
    let max_dim = dims.iter().cloned().fold(0.0f64, f64::max).max(0.001);
    let scale = |v: f64| -> f64 { (v / max_dim).clamp(0.25, 1.0) };
    let sx = 44.0 * scale(dims[0]);
    let sy = 44.0 * scale(dims[1]);
    let sz = 44.0 * scale(dims[2]);
    let cx = 64.0f64;
    let cy = 68.0f64;
    let iso = |x: f64, y: f64, z: f64| -> (i32, i32) {
        let px = cx + (x - z) * 0.866;
        let py = cy + (x + z) * 0.5 - y;
        (px.round() as i32, py.round() as i32)
    };
    let corners = [
        (-sx, -sy, -sz),
        (sx, -sy, -sz),
        (-sx, sy, -sz),
        (sx, sy, -sz),
        (-sx, -sy, sz),
        (sx, -sy, sz),
        (-sx, sy, sz),
        (sx, sy, sz),
    ];
    let edges = [
        (0, 1),
        (0, 2),
        (1, 3),
        (2, 3),
        (4, 5),
        (4, 6),
        (5, 7),
        (6, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (a, b) in edges {
        let (x0, y0) = iso(corners[a].0, corners[a].1, corners[a].2);
        let (x1, y1) = iso(corners[b].0, corners[b].1, corners[b].2);
        line(&mut img, x0, y0, x1, y1, if a < 4 { soft } else { accent });
    }
    // Deterministic tiny badge from hash so cached thumbnails differ per asset.
    let c = hash_colour(hash);
    for y in 8..14 {
        for x in 8..14 {
            set_px(&mut img, x, y, [c[0], c[1], c[2], 255]);
        }
    }
    encode_png(&img)
}

fn audio_thumb(bytes: &[u8], fmt: &str, hash: &str) -> Vec<u8> {
    let mut img =
        image::RgbaImage::from_pixel(THUMB_SIZE, THUMB_SIZE, image::Rgba([18, 24, 34, 255]));
    let accent = [77, 212, 198, 255];
    let mid = THUMB_SIZE as i32 / 2;
    line(
        &mut img,
        8,
        mid,
        THUMB_SIZE as i32 - 8,
        mid,
        [50, 66, 88, 255],
    );
    let samples: Vec<f64> = if fmt == "wav" {
        parse_wav_mono(bytes)
    } else {
        let c = hash_colour(hash);
        (0..96)
            .map(|i| ((i as f64 * 0.37 + c[0] as f64 * 0.05).sin()).abs())
            .collect()
    };
    if samples.is_empty() {
        return encode_png(&img);
    }
    let step = (samples.len() / 96).max(1);
    for i in 0..96 {
        let start = i * step;
        if start >= samples.len() {
            break;
        }
        let peak = samples[start..(start + step).min(samples.len())]
            .iter()
            .fold(0.0f64, |a, b| a.max(b.abs()));
        let h = ((peak.min(1.0)) * 42.0).round() as i32;
        let x = 16 + i as i32;
        line(&mut img, x, mid - h, x, mid + h, accent);
    }
    encode_png(&img)
}

fn parse_wav_mono(bytes: &[u8]) -> Vec<f64> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Vec::new();
    }
    let mut i = 12usize;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let len = u32::from_le_bytes(bytes[i + 4..i + 8].try_into().unwrap()) as usize;
        let body = i + 8;
        if body + len > bytes.len() {
            break;
        }
        if id == b"data" {
            return bytes[body..body + len]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0)
                .collect();
        }
        i = body + len + (len % 2);
    }
    Vec::new()
}

/// Generate a deterministic 128×128 PNG thumbnail for an asset kind and cache
/// key (content hash). Model bounds, audio waveforms and resized textures are
/// rendered; everything is derived from the bytes + hash, never random.
pub fn generate_thumbnail(
    kind: &str,
    format: &str,
    bytes: &[u8],
    hash: &str,
    model_dims: [f64; 3],
) -> Vec<u8> {
    match kind {
        "texture" | "material" | "image" => {
            texture_thumb(bytes, format, hash).unwrap_or_else(|| model_thumb(model_dims, hash))
        }
        "audio" => audio_thumb(bytes, format, hash),
        "model" | "rig" | "animation" => model_thumb(model_dims, hash),
        _ => model_thumb(model_dims, hash),
    }
}
