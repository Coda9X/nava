use crate::audio_decoder::TARGET_SAMPLE_RATE;
use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const WAV_BUF_BYTES: usize = 64 * 1024;

pub struct WavRecorder {
    writer: BufWriter<File>,
    pcm_scratch: Vec<u8>,
    data_bytes: u32,
    path: PathBuf,
}

fn days_to_ymd(mut days: i64) -> (i64, u32, u32) {
    days += 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn timestamp_compact() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    let (year, month, day) = days_to_ymd(days);
    format!("{year:04}{month:02}{day:02}-{hour:02}{min:02}{sec:02}")
}

fn write_wav_header<W: Write + Seek>(writer: &mut W, data_bytes: u32) -> std::io::Result<()> {
    writer.seek(SeekFrom::Start(0))?;
    writer.write_all(b"RIFF")?;
    writer.write_all(&36u32.saturating_add(data_bytes).to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&TARGET_SAMPLE_RATE.to_le_bytes())?;
    writer.write_all(&(TARGET_SAMPLE_RATE * 2).to_le_bytes())?;
    writer.write_all(&2u16.to_le_bytes())?;
    writer.write_all(&16u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&data_bytes.to_le_bytes())?;
    Ok(())
}

impl WavRecorder {
    pub fn create_at_path(path: &Path) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(path)?;
        let mut writer = BufWriter::with_capacity(WAV_BUF_BYTES, file);
        write_wav_header(&mut writer, 0)?;
        Ok(Self {
            writer,
            pcm_scratch: Vec::with_capacity(4096),
            data_bytes: 0,
            path: path.to_path_buf(),
        })
    }

    pub fn create_session_wav(dir: &Path) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let is_session = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("playground-session-") && n.ends_with(".wav"))
                        .unwrap_or(false);
                    if is_session {
                        let _ = fs::remove_file(&p);
                    }
                }
            }
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = dir.join(format!("playground-session-{nanos}.wav"));
        Self::create_at_path(&path)
    }

    #[allow(dead_code)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn create_in_dir(dir: &Path, language: &str) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let clean_lang: String = language
            .trim()
            .to_lowercase()
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
            .collect();
        let slug = if clean_lang.is_empty() {
            "audio".to_string()
        } else {
            clean_lang
        };
        let filename = format!("{}-{slug}.wav", timestamp_compact());
        let path = dir.join(filename);
        Self::create_at_path(&path)
    }

    /// Streams 16 kHz mono PCM directly into the 64 KB BufWriter with zero heap growth,
    /// safe for multi-hour continuous recordings.
    pub fn push_f32(&mut self, samples: &[f32]) {
        self.pcm_scratch.clear();
        let needed = samples.len() * 2;
        if self.pcm_scratch.capacity() < needed {
            self.pcm_scratch.reserve(needed - self.pcm_scratch.capacity());
        }
        for &s in samples {
            let clamped = s.clamp(-1.0, 1.0);
            let pcm = (clamped * i16::MAX as f32) as i16;
            self.pcm_scratch.extend_from_slice(&pcm.to_le_bytes());
        }
        if self.writer.write_all(&self.pcm_scratch).is_ok() {
            self.data_bytes = self.data_bytes.saturating_add(self.pcm_scratch.len() as u32);
        }
    }

    pub fn finish(mut self) -> PathBuf {
        let _ = write_wav_header(&mut self.writer, self.data_bytes);
        let _ = self.writer.flush();
        self.path.clone()
    }
}

impl Drop for WavRecorder {
    fn drop(&mut self) {
        let _ = write_wav_header(&mut self.writer, self.data_bytes);
        let _ = self.writer.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_valid_16k_mono_wav() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("nava_rec_test_{stamp}"));
        let mut rec = WavRecorder::create_in_dir(&dir, "fa").unwrap();
        rec.push_f32(&[0.0, 0.25, -0.25, 0.5]);
        let path = rec.finish();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(bytes.len(), 44 + 8);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn creates_session_wav_with_rotated_name() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("nava_session_test_{stamp}"));
        let mut rec = WavRecorder::create_session_wav(&dir).unwrap();
        rec.push_f32(&[0.1, -0.1, 0.2]);
        let path = rec.finish();
        assert!(path.exists());
        assert!(path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap()
            .starts_with("playground-session-"));
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes.len(), 44 + 6);
        let _ = fs::remove_dir_all(dir);
    }
}
