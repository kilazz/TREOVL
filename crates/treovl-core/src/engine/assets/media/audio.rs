/// Container an audio blob is wrapped in. TowerHeart `audio::Container`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AudioContainer {
    #[default]
    Unknown,
    Wave,
    Mp3,
}

pub fn container_name(container: AudioContainer) -> &'static str {
    match container {
        AudioContainer::Wave => "wav",
        AudioContainer::Mp3 => "mp3",
        AudioContainer::Unknown => "unknown",
    }
}

/// Codec of the samples. TowerHeart `audio::Codec`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AudioCodec {
    #[default]
    Unknown,
    Pcm16,
    ImaAdpcm4,
    Mp3,
}

pub fn codec_name(codec: AudioCodec) -> &'static str {
    match codec {
        AudioCodec::Pcm16 => "PCM 16 bit",
        AudioCodec::ImaAdpcm4 => "IMA ADPCM 4 bit",
        AudioCodec::Mp3 => "MP3",
        AudioCodec::Unknown => "unknown",
    }
}

pub fn codec_of_wave(format_tag: u16, bits_per_sample: u16) -> AudioCodec {
    if format_tag == 1 && bits_per_sample == 16 {
        AudioCodec::Pcm16
    } else if format_tag == 17 && bits_per_sample == 4 {
        AudioCodec::ImaAdpcm4
    } else {
        AudioCodec::Unknown
    }
}

/// Container of a blob by its magic. TowerHeart `audio::containerOf`.
pub fn container_of(data: &[u8]) -> AudioContainer {
    let tag_at = |offset: usize, tag: &[u8]| {
        data.len() >= offset + tag.len() && &data[offset..offset + tag.len()] == tag
    };
    if tag_at(0, b"RIFF") && tag_at(8, b"WAVE") {
        return AudioContainer::Wave;
    }
    if data.len() >= 3 && data.starts_with(b"ID3") {
        return AudioContainer::Mp3;
    }
    if data.len() >= 2 && data[0] == 0xFF && (data[1] & 0xE0) == 0xE0 {
        return AudioContainer::Mp3;
    }
    AudioContainer::Unknown
}

/// Description of an audio blob without decoding it. TowerHeart `audio::AudioInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioInfo {
    pub name: String,
    pub container: AudioContainer,
    pub codec: AudioCodec,
    pub format_tag: u16,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub block_align: u16,
    pub byte_size: u64,
    pub has_loop: bool,
}

/// Probe a WAV/MP3 blob without decoding. A truncated header still reports
/// the container and whatever was read. TowerHeart `audio::probe`.
pub fn probe(data: &[u8], name: &str) -> Result<AudioInfo> {
    let mut info = AudioInfo {
        name: name.to_string(),
        byte_size: data.len() as u64,
        container: container_of(data),
        ..Default::default()
    };
    if info.container == AudioContainer::Mp3 {
        info.codec = AudioCodec::Mp3;
        return Ok(info);
    }
    if info.container != AudioContainer::Wave {
        return Ok(info);
    }
    let mut pos = 12usize;
    while pos + 8 <= data.len() {
        let tag = &data[pos..pos + 4];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into()?) as usize;
        let next = pos + 8 + size + (size & 1);
        if tag == b"fmt " {
            let read_u16 = |at: usize| -> u16 {
                data.get(at..at + 2).and_then(|s| s.try_into().ok()).map(u16::from_le_bytes).unwrap_or(0)
            };
            let read_u32 = |at: usize| -> u32 {
                data.get(at..at + 4).and_then(|s| s.try_into().ok()).map(u32::from_le_bytes).unwrap_or(0)
            };
            info.format_tag = read_u16(pos + 8);
            info.channels = read_u16(pos + 10);
            info.sample_rate = read_u32(pos + 12);
            info.block_align = read_u16(pos + 20);
            info.bits_per_sample = read_u16(pos + 22);
            info.codec = codec_of_wave(info.format_tag, info.bits_per_sample);
        } else if tag == b"smpl" {
            info.has_loop = true;
        }
        pos = next;
    }
    Ok(info)
}

use crate::engine::assets::{build_typed_container, parse_typed_container};
use crate::engine::format::magic;
use anyhow::{Result, bail};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;

/// Helper to parse the audio container header and locate the WAV payload marker.
fn locate_wav_marker(chunk_data: &[u8]) -> Result<(usize, usize, usize)> {
    if chunk_data.len() < 9 || &chunk_data[0..4] != magic::AUDIO_WAV {
        bail!("Not a valid audio container (missing audio magic)");
    }

    let num_offsets = chunk_data[4] as usize;
    let mut pos = 5;

    let mut last_val = 0;
    for _ in 0..num_offsets {
        if pos + 2 > chunk_data.len() {
            bail!("Corrupted audio offset table");
        }
        last_val = chunk_data[pos + 1] as usize;
        pos += 2;
    }

    if num_offsets == 0 {
        bail!("Audio container is empty");
    }

    let marker_pos = pos + last_val;
    if marker_pos + 9 > chunk_data.len() {
        bail!("Audio payload is truncated");
    }

    let mut cur = Cursor::new(&chunk_data[marker_pos + 5..marker_pos + 9]);
    let wav_size = cur.read_u32::<LittleEndian>()? as usize;
    let audio_start = marker_pos + 9;

    if audio_start + wav_size > chunk_data.len() {
        bail!("Invalid WAV payload size (exceeds chunk boundaries)");
    }

    Ok((marker_pos, audio_start, wav_size))
}

pub fn export_wav(chunk_data: &[u8]) -> Result<Vec<u8>> {
    // 1. If it's a direct RIFF/WAV file
    if chunk_data.starts_with(b"RIFF") {
        return Ok(chunk_data.to_vec());
    }

    // 2. If it's a direct Audio Container
    if chunk_data.starts_with(magic::AUDIO_WAV) {
        let (_, audio_start, wav_size) = locate_wav_marker(chunk_data)?;
        return Ok(chunk_data[audio_start..audio_start + wav_size].to_vec());
    }

    // 3. If it's wrapped in a Typed Container
    if let Ok((_type_id, elements)) = parse_typed_container(chunk_data) {
        for (id, data) in elements {
            if id == 22 || id == 30 {
                if data.starts_with(magic::AUDIO_WAV) {
                    let (_, audio_start, wav_size) = locate_wav_marker(&data)?;
                    return Ok(data[audio_start..audio_start + wav_size].to_vec());
                } else if data.starts_with(b"RIFF") {
                    return Ok(data);
                }
            }
        }
    }

    bail!("No valid audio payload found in this chunk.");
}

pub fn replace_wav(chunk_data: &[u8], wav_data: &[u8]) -> Result<Vec<u8>> {
    if wav_data.len() < 12 || &wav_data[0..4] != b"RIFF" {
        bail!("Invalid WAV file selected. Must be standard RIFF/WAV.");
    }

    // 1. Direct RIFF/WAV replacement
    if chunk_data.starts_with(b"RIFF") {
        return Ok(wav_data.to_vec());
    }

    // 2. Direct Audio Container replacement
    if chunk_data.starts_with(magic::AUDIO_WAV) {
        let (marker_pos, audio_start, old_wav_size) = locate_wav_marker(chunk_data)?;
        let marker = &chunk_data[marker_pos..marker_pos + 5];

        let trailing_bytes = if audio_start + old_wav_size <= chunk_data.len() {
            &chunk_data[audio_start + old_wav_size..]
        } else {
            &[]
        };

        let mut new_chunk = chunk_data[..marker_pos].to_vec();
        new_chunk.extend_from_slice(marker);
        new_chunk.extend_from_slice(&(wav_data.len() as u32).to_le_bytes());
        new_chunk.extend_from_slice(wav_data);
        new_chunk.extend_from_slice(trailing_bytes);

        return Ok(new_chunk);
    }

    // 3. Wrapped in a Typed Container
    if let Ok((type_id, mut elements)) = parse_typed_container(chunk_data) {
        let mut replaced = false;

        for (id, data) in elements.iter_mut() {
            if (*id == 22 || *id == 30) && data.starts_with(magic::AUDIO_WAV) {
                if let Ok((marker_pos, audio_start, old_wav_size)) = locate_wav_marker(data) {
                    let marker = &data[marker_pos..marker_pos + 5];
                    let trailing_bytes = if audio_start + old_wav_size <= data.len() {
                        &data[audio_start + old_wav_size..]
                    } else {
                        &[]
                    };

                    let mut new_inner = data[..marker_pos].to_vec();
                    new_inner.extend_from_slice(marker);
                    new_inner.extend_from_slice(&(wav_data.len() as u32).to_le_bytes());
                    new_inner.extend_from_slice(wav_data);
                    new_inner.extend_from_slice(trailing_bytes);

                    *data = new_inner;
                    replaced = true;
                }
            } else if (*id == 22 || *id == 30) && data.starts_with(b"RIFF") {
                *data = wav_data.to_vec();
                replaced = true;
            }
        }

        if replaced {
            return Ok(build_typed_container(type_id, &elements));
        }
    }

    bail!("Failed to locate audio payload to replace in this chunk.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_pcm16_wave() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&36u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes()); // block align
        wav.extend_from_slice(&16u16.to_le_bytes()); // bits
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&0u32.to_le_bytes());
        let info = probe(&wav, "test").unwrap();
        assert_eq!(container_name(info.container), "wav");
        assert_eq!(info.codec, AudioCodec::Pcm16);
        assert_eq!(info.format_tag, 1);
        assert_eq!(info.sample_rate, 8000);
        assert_eq!(info.channels, 1);
        assert_eq!(info.bits_per_sample, 16);
        assert_eq!(container_of(b"ID3"), AudioContainer::Mp3);
        assert_eq!(container_name(AudioContainer::Unknown), "unknown");
    }
}
