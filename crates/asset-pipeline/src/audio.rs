use crate::error::AssetError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub format: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub duration_secs: f64,
    pub peak: f64,
}

#[derive(Debug, Clone)]
pub struct OptimizedAudio {
    pub bytes: Vec<u8>,
    pub normalized: bool,
    pub warning_fa: Option<String>,
    pub warning_en: Option<String>,
}

fn err(code: &str, fa: &str, en: &str) -> AssetError {
    AssetError::new(
        code,
        fa,
        en,
        "یه فایل صوتی WAV/OGG/MP3 سالم وارد کن.",
        "Import a valid WAV, OGG or MP3 audio file.",
    )
}

fn parse_wav(bytes: &[u8]) -> Result<(u32, u16, u16, usize, usize, f64), AssetError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(err(
            "WAV_INVALID",
            "هدر فایل WAV درست نیست.",
            "The WAV header is invalid.",
        ));
    }
    let mut i = 12usize;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut audio_format = 1u16;
    let mut data_start = 0usize;
    let mut data_len = 0usize;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let len = u32::from_le_bytes(bytes[i + 4..i + 8].try_into().unwrap()) as usize;
        let body = i + 8;
        if body + len > bytes.len() {
            return Err(err(
                "WAV_TRUNCATED",
                "دادهٔ فایل WAV ناقصه.",
                "The WAV file is truncated.",
            ));
        }
        if id == b"fmt " && len >= 16 {
            audio_format = u16::from_le_bytes([bytes[body], bytes[body + 1]]);
            channels = u16::from_le_bytes([bytes[body + 2], bytes[body + 3]]);
            sample_rate = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().unwrap());
            bits = u16::from_le_bytes([bytes[body + 14], bytes[body + 15]]);
        } else if id == b"data" {
            data_start = body;
            data_len = len;
            break;
        }
        i = body + len + (len % 2);
    }
    if channels == 0 || sample_rate == 0 || bits == 0 || data_len == 0 {
        return Err(err(
            "WAV_INCOMPLETE",
            "اطلاعات فرمت یا صدا توی WAV کامل نیست.",
            "The WAV file is missing format or audio data.",
        ));
    }
    if audio_format != 1 || (bits != 8 && bits != 16) {
        return Err(err(
            "WAV_UNSUPPORTED",
            "فقط WAV PCM ۸ یا ۱۶ بیتی پشتیبانی می‌شه.",
            "Only 8-bit or 16-bit PCM WAV is supported.",
        ));
    }
    let mut peak = 0.0f64;
    if bits == 16 {
        for ch in bytes[data_start..data_start + data_len].chunks_exact(2) {
            let s = i16::from_le_bytes([ch[0], ch[1]]) as f64 / 32768.0;
            peak = peak.max(s.abs());
        }
    } else {
        for b in &bytes[data_start..data_start + data_len] {
            let s = (*b as f64 - 128.0) / 128.0;
            peak = peak.max(s.abs());
        }
    }
    Ok((sample_rate, channels, bits, data_start, data_len, peak))
}

pub fn inspect_audio(bytes: &[u8], filename: &str) -> Result<AudioInfo, AssetError> {
    if bytes.is_empty() {
        return Err(err(
            "EMPTY_FILE",
            "فایل صوتی خالیه.",
            "The audio file is empty.",
        ));
    }
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if &bytes[0..4.min(bytes.len())] == b"RIFF" || ext == "wav" {
        let (sample_rate, channels, bits, _data_start, data_len, peak) = parse_wav(bytes)?;
        let bytes_per_frame = channels as usize * (bits as usize / 8);
        let frames = data_len / bytes_per_frame.max(1);
        let duration = frames as f64 / sample_rate as f64;
        return Ok(AudioInfo {
            format: "wav".into(),
            sample_rate,
            channels,
            bits_per_sample: bits,
            duration_secs: (duration * 1000.0).round() / 1000.0,
            peak: (peak * 1000.0).round() / 1000.0,
        });
    }
    if bytes.starts_with(b"OggS") {
        if bytes.len() < 28 {
            return Err(err(
                "OGG_TRUNCATED",
                "فایل OGG ناقصه.",
                "The OGG file is truncated.",
            ));
        }
        return Ok(AudioInfo {
            format: "ogg".into(),
            sample_rate: 0,
            channels: 0,
            bits_per_sample: 0,
            duration_secs: 0.0,
            peak: 0.0,
        });
    }
    let mp3_sync = bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0;
    if bytes.starts_with(b"ID3") || mp3_sync {
        if bytes.len() < 16 {
            return Err(err(
                "MP3_TRUNCATED",
                "فایل MP3 ناقصه.",
                "The MP3 file is truncated.",
            ));
        }
        return Ok(AudioInfo {
            format: "mp3".into(),
            sample_rate: 0,
            channels: 0,
            bits_per_sample: 0,
            duration_secs: 0.0,
            peak: 0.0,
        });
    }
    Err(err(
        "UNSUPPORTED_AUDIO",
        "فرمت صدا پشتیبانی نمی‌شه؛ WAV، OGG یا MP3 لازمه.",
        "Unsupported audio format; WAV, OGG or MP3 is required.",
    ))
}

/// Peak-normalise 16-bit PCM WAV to 0.9 full scale. Other formats pass
/// through unchanged with a warning when normalisation was requested.
pub fn optimize_audio(
    bytes: &[u8],
    filename: &str,
    normalize: bool,
) -> Result<OptimizedAudio, AssetError> {
    let info = inspect_audio(bytes, filename)?;
    if !normalize {
        return Ok(OptimizedAudio {
            bytes: bytes.to_vec(),
            normalized: false,
            warning_fa: None,
            warning_en: None,
        });
    }
    if info.format != "wav" {
        return Ok(OptimizedAudio {
            bytes: bytes.to_vec(),
            normalized: false,
            warning_fa: Some("نرمال‌سازی صدا فعلاً فقط برای WAV هست.".into()),
            warning_en: Some("Audio normalisation currently supports WAV only.".into()),
        });
    }
    let (_, _, bits, data_start, data_len, peak) = parse_wav(bytes)?;
    if peak <= 0.0001 {
        return Ok(OptimizedAudio {
            bytes: bytes.to_vec(),
            normalized: false,
            warning_fa: Some("صدای فایل ساکته؛ نرمال‌سازی تغییری نداد.".into()),
            warning_en: Some("The file is silent; normalisation changed nothing.".into()),
        });
    }
    let gain = 0.9 / peak;
    let mut out = bytes.to_vec();
    if bits == 16 {
        for ch in out[data_start..data_start + data_len].chunks_exact_mut(2) {
            let s = i16::from_le_bytes([ch[0], ch[1]]) as f64 * gain;
            let clipped = s.round().clamp(-32767.0, 32767.0) as i16;
            ch.copy_from_slice(&clipped.to_le_bytes());
        }
    } else {
        for b in &mut out[data_start..data_start + data_len] {
            let s = (*b as f64 - 128.0) * gain;
            *b = (s + 128.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    Ok(OptimizedAudio {
        bytes: out,
        normalized: true,
        warning_fa: None,
        warning_en: None,
    })
}
