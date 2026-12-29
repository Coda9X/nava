use rubato::{FftFixedIn, Resampler};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
const HEADER_PROBE_BYTES: usize = 512;
const RESAMPLER_CHUNK_SIZE: usize = 1024;

pub fn has_ogg_opus_magic(bytes: &[u8]) -> bool {
    let has_ogg = bytes.windows(4).any(|w| w == b"OggS");
    let has_opus = bytes.windows(8).any(|w| w == b"OpusHead");
    has_ogg && has_opus
}

pub fn is_ogg_opus(path: &Path) -> bool {
    let ext_is_opus = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.eq_ignore_ascii_case("opus"))
        .unwrap_or(false);
    if ext_is_opus {
        return true;
    }

    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = vec![0u8; HEADER_PROBE_BYTES];
    let Ok(read_len) = file.read(&mut header) else {
        return false;
    };
    has_ogg_opus_magic(&header[..read_len])
}

fn downmix_to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    if channels <= 1 {
        return interleaved.to_vec();
    }
    let frame_count = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frame_count);
    let inv = 1.0f32 / channels as f32;
    for frame in interleaved.chunks_exact(channels) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push(sum * inv);
    }
    mono
}

fn decode_ogg_opus(path: &Path) -> Result<(Vec<f32>, u32), String> {
    const OPUS_SAMPLE_RATE: i32 = 48_000;
    const OPUS_MAX_FRAME_SIZE: usize = 5_760;

    let file = File::open(path).map_err(|err| format!("Failed to open Opus file: {err}"))?;
    let mut reader = opus_pure::OggOpusReader::new(BufReader::new(file))
        .map_err(|err| format!("Failed to parse Ogg Opus header: {err}"))?;
    let channels = reader.head().channel_count.max(1) as usize;
    let pre_skip = reader.head().pre_skip as usize;
    let mut decoder = reader
        .head()
        .decoder(OPUS_SAMPLE_RATE)
        .map_err(|err| format!("Failed to initialize Opus decoder: {err}"))?;

    let mut frame_buf = vec![0.0f32; OPUS_MAX_FRAME_SIZE * channels];
    let mut mono_samples = Vec::new();
    let mut skip_remaining = pre_skip;

    while let Some(packet) = reader
        .read_packet()
        .map_err(|err| format!("Failed to read Opus packet: {err}"))?
    {
        let decoded_frames = decoder
            .decode(&packet.data, OPUS_MAX_FRAME_SIZE, &mut frame_buf)
            .map_err(|err| format!("Failed to decode Opus packet: {err}"))?;
        if decoded_frames == 0 {
            continue;
        }
        let sample_count = decoded_frames * channels;
        let frame_mono = downmix_to_mono(&frame_buf[..sample_count], channels);
        if skip_remaining >= frame_mono.len() {
            skip_remaining -= frame_mono.len();
            continue;
        }
        mono_samples.extend_from_slice(&frame_mono[skip_remaining..]);
        skip_remaining = 0;
    }

    if mono_samples.is_empty() {
        return Err("Ogg Opus file contained no audio frames.".to_string());
    }

    Ok((mono_samples, OPUS_SAMPLE_RATE as u32))
}

fn decode_with_symphonia(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let file = File::open(path).map_err(|err| format!("Failed to open audio file: {err}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|err| format!("Unsupported or invalid audio format: {err}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found.".to_string())?;

    let track_id = track.id;
    let sample_rate = track
        .codec_params
        .sample_rate
        .ok_or_else(|| "Audio track is missing sample rate metadata.".to_string())?;
    let default_channels = track
        .codec_params
        .channels
        .map(|c| c.count())
        .unwrap_or(1)
        .max(1);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|err| format!("Failed to initialize audio decoder: {err}"))?;

    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut mono_samples = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(err) => return Err(format!("Failed while reading audio stream: {err}")),
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let channels = spec.channels.count().max(default_channels);
                let frame_capacity = decoded.capacity() as u64;
                if sample_buf.is_none() {
                    sample_buf = Some(SampleBuffer::<f32>::new(frame_capacity, spec));
                }
                if let Some(buf) = sample_buf.as_mut() {
                    if buf.capacity() < decoded.frames() * channels {
                        *buf = SampleBuffer::<f32>::new(frame_capacity, spec);
                    }
                    buf.copy_interleaved_ref(decoded);
                    mono_samples.extend(downmix_to_mono(buf.samples(), channels));
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::IoError(_)) => continue,
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(err) => return Err(format!("Audio decoding failed: {err}")),
        }
    }

    if mono_samples.is_empty() {
        return Err("Audio file contained no decodable samples.".to_string());
    }

    Ok((mono_samples, sample_rate))
}

pub fn resample_to_16k(samples: Vec<f32>, source_rate: u32) -> Result<Vec<f32>, String> {
    if source_rate == 0 {
        return Err("Invalid source sample rate: 0.".to_string());
    }
    if source_rate == TARGET_SAMPLE_RATE || samples.is_empty() {
        return Ok(samples);
    }

    let chunk_size = RESAMPLER_CHUNK_SIZE;
    let mut resampler = FftFixedIn::<f32>::new(
        source_rate as usize,
        TARGET_SAMPLE_RATE as usize,
        chunk_size,
        2,
        1,
    )
    .map_err(|err| format!("Failed to create resampler: {err}"))?;

    let expected_len =
        ((samples.len() as f64) * (TARGET_SAMPLE_RATE as f64 / source_rate as f64)).round()
            as usize;
    let mut output = Vec::with_capacity(expected_len + chunk_size);
    let mut offset = 0usize;

    while offset < samples.len() {
        let end = (offset + chunk_size).min(samples.len());
        let mut chunk = samples[offset..end].to_vec();
        if chunk.len() < chunk_size {
            chunk.resize(chunk_size, 0.0);
        }
        let processed = resampler
            .process(&[chunk], None)
            .map_err(|err| format!("Resampling failed: {err}"))?;
        if let Some(channel) = processed.first() {
            output.extend_from_slice(channel);
        }
        offset += chunk_size;
    }

    if output.len() > expected_len {
        output.truncate(expected_len);
    }
    Ok(output)
}

pub fn decode_audio_to_16k_mono(path: &Path) -> Result<Vec<f32>, String> {
    if !path.exists() {
        return Err(format!("Audio file does not exist: {}", path.display()));
    }

    let (mono, sample_rate) = if is_ogg_opus(path) {
        decode_ogg_opus(path)?
    } else {
        decode_with_symphonia(path)?
    };

    resample_to_16k(mono, sample_rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn write_test_wav(path: &Path, sample_rate: u32, samples: &[i16]) {
        let data_len = (samples.len() * 2) as u32;
        let mut file = File::create(path).unwrap();
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_len).to_le_bytes()).unwrap();
        file.write_all(b"WAVE").unwrap();
        file.write_all(b"fmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&sample_rate.to_le_bytes()).unwrap();
        file.write_all(&(sample_rate * 2).to_le_bytes()).unwrap();
        file.write_all(&2u16.to_le_bytes()).unwrap();
        file.write_all(&16u16.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_len.to_le_bytes()).unwrap();
        for s in samples {
            file.write_all(&s.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn detects_ogg_opus_header() {
        let mut opus_header = Vec::new();
        opus_header.extend_from_slice(b"OggS");
        opus_header.extend_from_slice(&[0u8; 24]);
        opus_header.extend_from_slice(b"OpusHead");
        assert!(has_ogg_opus_magic(&opus_header));

        let mut vorbis_header = Vec::new();
        vorbis_header.extend_from_slice(b"OggS");
        vorbis_header.extend_from_slice(&[0u8; 24]);
        vorbis_header.extend_from_slice(b"\x01vorbis");
        assert!(!has_ogg_opus_magic(&vorbis_header));

        assert!(!has_ogg_opus_magic(b"RIFF0000WAVEfmt "));
    }

    #[test]
    fn resamples_48k_and_44k_to_16k() {
        let len_48k = 48_000usize;
        let sine_48k: Vec<f32> = (0..len_48k)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
            .collect();
        let out_16k = resample_to_16k(sine_48k, 48_000).unwrap();
        assert!((out_16k.len() as i64 - 16_000).abs() <= 512);
        assert!(out_16k.iter().any(|s| s.abs() > 0.1));

        let len_44k = 44_100usize;
        let sine_44k: Vec<f32> = (0..len_44k)
            .map(|i| (2.0 * PI * 440.0 * i as f32 / 44_100.0).sin() * 0.5)
            .collect();
        let out_from_44k = resample_to_16k(sine_44k, 44_100).unwrap();
        assert!((out_from_44k.len() as i64 - 16_000).abs() <= 512);
    }

    #[test]
    fn decodes_synthetic_wav_with_symphonia() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_path = std::env::temp_dir().join(format!("nava_audio_test_{stamp}.wav"));
        let samples: Vec<i16> = (0..16_000)
            .map(|i| ((2.0 * PI * 440.0 * i as f32 / 16_000.0).sin() * 12000.0) as i16)
            .collect();
        write_test_wav(&temp_path, 16_000, &samples);

        assert!(!is_ogg_opus(&temp_path));
        let decoded = decode_audio_to_16k_mono(&temp_path).unwrap();
        assert_eq!(decoded.len(), 16_000);
        assert!(decoded.iter().any(|s| s.abs() > 0.1));

        let _ = std::fs::remove_file(temp_path);
    }

    #[test]
    fn encodes_and_decodes_ogg_opus_voice_file() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_path = std::env::temp_dir().join(format!("nava_opus_test_{stamp}.ogg"));

        let mut encoder =
            opus_pure::OpusEncoder::new(48_000, 1, opus_pure::Application::Voip).unwrap();
        let head = opus_pure::OpusHead::for_encoder(&encoder, 48_000);
        let file = File::create(&temp_path).unwrap();
        let mut writer = opus_pure::OggOpusWriter::new(file, head).unwrap();

        let frame_size = 960usize;
        let mut encoded = vec![0u8; 4000];
        for frame_idx in 0..25usize {
            let pcm: Vec<f32> = (0..frame_size)
                .map(|i| {
                    let t = (frame_idx * frame_size + i) as f32 / 48_000.0;
                    (2.0 * PI * 440.0 * t).sin() * 0.4
                })
                .collect();
            let len = encoder.encode(&pcm, frame_size, &mut encoded).unwrap();
            writer.write_packet(&encoded[..len]).unwrap();
        }
        writer.finish().unwrap();

        assert!(is_ogg_opus(&temp_path));
        let decoded = decode_audio_to_16k_mono(&temp_path).unwrap();
        assert!(decoded.len() > 6_000 && decoded.len() < 9_000);
        assert!(decoded.iter().any(|s| s.abs() > 0.05));

        let _ = std::fs::remove_file(temp_path);
    }
}
