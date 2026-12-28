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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioProcessResult {
    pub format: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub duration_secs: f64,
    pub peak: f64,
    pub clipping: bool,
    pub normalized: bool,
    pub trimmed_frames: u32,
    pub converted_wav16: bool,
    pub loop_detected: bool,
    pub loop_start_secs: f64,
    pub loop_end_secs: f64,
}

fn wav_bytes(pcm: &[u8], channels: u16, sample_rate: u32, bits: u16) -> Vec<u8> {
    let byte_rate = sample_rate * channels as u32 * (bits as u32 / 8);
    let block_align = channels * (bits / 8);
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + pcm.len()) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// Import/process pipeline for stage 27: normalize, optional silence trim,
/// optional 8-bit -> 16-bit WAV conversion, loop detection and clipping flag.
pub fn process_audio(
    bytes: &[u8],
    filename: &str,
    normalize: bool,
    trim: bool,
    detect_loop: bool,
    convert_wav16: bool,
) -> Result<(Vec<u8>, AudioProcessResult), AssetError> {
    let info = inspect_audio(bytes, filename)?;
    let mut out = if normalize {
        optimize_audio(bytes, filename, true)?.bytes
    } else {
        bytes.to_vec()
    };
    let mut trimmed_frames = 0u32;
    let mut converted = false;
    if info.format == "wav" && (trim || convert_wav16) {
        let (sr, ch, mut bits, ds, dl, _) = parse_wav(&out)?;
        let mut pcm = out[ds..ds + dl].to_vec();
        let frame_bytes = ch as usize * (bits as usize / 8);
        if convert_wav16 && bits == 8 {
            let mut wide = Vec::with_capacity(pcm.len() * 2);
            for b in &pcm {
                let s = ((*b as f64 - 128.0) * 256.0)
                    .round()
                    .clamp(-32768.0, 32767.0) as i16;
                wide.extend_from_slice(&s.to_le_bytes());
            }
            pcm = wide;
            bits = 16;
        }
        if trim && frame_bytes > 0 {
            let bps = bits as usize / 8;
            let frames = pcm.len() / (ch as usize * bps);
            let threshold = 0.004f64;
            let amp = |fi: usize| -> f64 {
                let mut m = 0.0f64;
                for c in 0..ch as usize {
                    let off = (fi * ch as usize + c) * bps;
                    if off + bps > pcm.len() {
                        break;
                    }
                    let v = if bps == 2 {
                        i16::from_le_bytes([pcm[off], pcm[off + 1]]) as f64 / 32768.0
                    } else {
                        (pcm[off] as f64 - 128.0) / 128.0
                    };
                    m = m.max(v.abs());
                }
                m
            };
            let first = (0..frames).find(|i| amp(*i) > threshold).unwrap_or(0);
            let last = (0..frames).rev().find(|i| amp(*i) > threshold).unwrap_or(0);
            if last > first {
                let trim_start = first.min(frames / 4);
                let trim_end = (last + 1).min(frames);
                let fb = ch as usize * bps;
                let new_pcm = pcm[trim_start * fb..trim_end * fb].to_vec();
                trimmed_frames = (trim_start + (frames - trim_end)) as u32;
                pcm = new_pcm;
            }
        }
        if converted || trimmed_frames > 0 || convert_wav16 && bits == 16 {
            converted = convert_wav16;
            out = wav_bytes(&pcm, ch, sr, bits);
        }
    }
    let info2 = inspect_audio(&out, filename)?;
    let clipping = info2.peak >= 0.99;
    let mut loop_detected = false;
    let mut loop_start = 0.0;
    let mut loop_end = 0.0;
    if detect_loop && info2.format == "wav" {
        let (_sr, ch, bits, ds, dl, _) = parse_wav(&out)?;
        let bps = bits as usize / 8;
        let fb = ch as usize * bps;
        let frames = dl / fb.max(1);
        if frames > 8 {
            let window = (frames / 10).max(4);
            let rms = |a: usize, b: usize| -> f64 {
                let mut sum = 0.0f64;
                let mut n = 0usize;
                for fi in a..b.min(frames) {
                    let off = ds + fi * fb;
                    let v = if bps == 2 {
                        i16::from_le_bytes([out[off], out[off + 1]]) as f64 / 32768.0
                    } else {
                        (out[off] as f64 - 128.0) / 128.0
                    };
                    sum += v * v;
                    n += 1;
                }
                if n == 0 {
                    0.0
                } else {
                    (sum / n as f64).sqrt()
                }
            };
            let head = rms(0, window);
            let tail = rms(frames - window, frames);
            let ratio = if head > 0.000001 { tail / head } else { 0.0 };
            loop_detected = head > 0.001 && tail > 0.001 && (0.5..=2.0).contains(&ratio);
            if loop_detected {
                loop_start = 0.0;
                loop_end = info2.duration_secs;
            }
        }
    }
    Ok((
        out,
        AudioProcessResult {
            format: info2.format,
            sample_rate: info2.sample_rate,
            channels: info2.channels,
            bits_per_sample: info2.bits_per_sample,
            duration_secs: info2.duration_secs,
            peak: info2.peak,
            clipping,
            normalized: normalize,
            trimmed_frames,
            converted_wav16: converted,
            loop_detected,
            loop_start_secs: loop_start,
            loop_end_secs: loop_end,
        },
    ))
}

#[cfg(test)]
mod stage27_tests {
    use super::*;

    #[test]
    fn process_audio_normalize_trim_loop_convert_and_clipping() {
        let tone = include_bytes!("../fixtures/audio/tone.wav");
        let (bytes, res) = process_audio(tone, "tone.wav", true, true, true, true).unwrap();
        assert!(res.normalized);
        assert!(res.peak > 0.85);
        assert!(!res.clipping);
        assert!(res.loop_detected);
        assert!(res.loop_end_secs > 0.2);
        assert_eq!(res.bits_per_sample, 16);
        inspect_audio(&bytes, "tone.wav").unwrap();
        let broken = include_bytes!("../fixtures/audio/broken.wav");
        let err = process_audio(broken, "broken.wav", true, true, true, true).unwrap_err();
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    }
}
