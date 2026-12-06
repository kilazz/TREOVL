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

/// Loop of a wave file in frames, as the `smpl` chunk stores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioLoop {
    pub start: u64,
    pub end: u64,
}

/// Decoded PCM audio, interleaved 16-bit samples. TowerHeart `audio::AudioClip`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioClip {
    pub name: String,
    pub codec: AudioCodec,
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
    pub r#loop: Option<AudioLoop>,
}

impl AudioClip {
    pub fn frame_count(&self) -> u64 {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() as u64 / self.channels as u64
        }
    }

    pub fn duration_seconds(&self) -> f64 {
        if self.sample_rate != 0 && self.channels != 0 {
            self.frame_count() as f64 / self.sample_rate as f64
        } else {
            0.0
        }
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
                data.get(at..at + 2)
                    .and_then(|s| s.try_into().ok())
                    .map(u16::from_le_bytes)
                    .unwrap_or(0)
            };
            let read_u32 = |at: usize| -> u32 {
                data.get(at..at + 4)
                    .and_then(|s| s.try_into().ok())
                    .map(u32::from_le_bytes)
                    .unwrap_or(0)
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

/// Encode a clip as RIFF/WAVE 16-bit PCM, `smpl` loop preserved.
/// TowerHeart `audio::encodeWav`.
pub fn encode_wav(clip: &AudioClip) -> Result<Vec<u8>> {
    if clip.channels == 0 || clip.sample_rate == 0 {
        bail!(
            "a wave file needs channels and a sample rate: {}",
            named(&clip.name)
        );
    }
    if !clip.samples.len().is_multiple_of(clip.channels as usize) {
        bail!(
            "the clip holds {} samples, which is not a whole {} channel frame: {}",
            clip.samples.len(),
            clip.channels,
            named(&clip.name)
        );
    }
    let data_size = (clip.samples.len() * 2) as u64;
    let loop_size: u64 = if clip.r#loop.is_some() {
        36 + 24 + 8
    } else {
        0
    };
    if data_size + loop_size + 36 > u32::MAX as u64 {
        bail!(
            "the clip is too long for a wave file: {}",
            named(&clip.name)
        );
    }
    let block_align = clip.channels * 2;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(4 + 8 + 16 + loop_size as u32 + 8 + data_size as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    // fmt
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&clip.channels.to_le_bytes());
    out.extend_from_slice(&clip.sample_rate.to_le_bytes());
    out.extend_from_slice(&(clip.sample_rate * block_align as u32).to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    // smpl loop
    if let Some(loop_) = clip.r#loop {
        let frames = clip.frame_count();
        if loop_.start > loop_.end || loop_.end >= frames {
            bail!(
                "the loop {}..{} does not fit {} frames: {}",
                loop_.start,
                loop_.end,
                frames,
                named(&clip.name)
            );
        }
        out.extend_from_slice(b"smpl");
        out.extend_from_slice(&(36u32 + 24u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // manufacturer
        out.extend_from_slice(&0u32.to_le_bytes()); // product
        out.extend_from_slice(&(1_000_000_000u32 / clip.sample_rate).to_le_bytes()); // sample period
        out.extend_from_slice(&60u32.to_le_bytes()); // MIDI unity note
        out.extend_from_slice(&0u32.to_le_bytes()); // pitch fraction
        out.extend_from_slice(&0u32.to_le_bytes()); // SMPTE format
        out.extend_from_slice(&0u32.to_le_bytes()); // SMPTE offset
        out.extend_from_slice(&1u32.to_le_bytes()); // loops
        out.extend_from_slice(&0u32.to_le_bytes()); // sampler specific
        out.extend_from_slice(&0u32.to_le_bytes()); // cue point id
        out.extend_from_slice(&0u32.to_le_bytes()); // forward loop
        out.extend_from_slice(&(loop_.start as u32).to_le_bytes());
        out.extend_from_slice(&(loop_.end as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // fraction
        out.extend_from_slice(&0u32.to_le_bytes()); // play count, 0 = forever
    }
    // data
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    for sample in &clip.samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(out)
}

/// Record class of sound effects `(0,0,161,0)`. TowerHeart
/// `audio::recordClass::kSoundEffect`.
pub const SOUND_EFFECT_CLASS: u32 = 0x00A1_0000;
/// Audio data starts at byte 9 of the payload. TowerHeart `soundField::kDataOffset`.
pub const SOUND_DATA_OFFSET: usize = 9;

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// A sound effect record taken apart. TowerHeart `audio::SoundEffect`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SoundEffect {
    pub chunk: String,
    pub name: String,
    pub source_name: String,
    pub format: Option<i32>,
    pub extra: Option<i32>,
    pub container: AudioContainer,
    /// The audio file stored in field 1 / field 31.
    pub data: Vec<u8>,
}

fn read_i32(data: &[u8]) -> Option<i32> {
    data.get(..4)
        .and_then(|s| s.try_into().ok())
        .map(i32::from_le_bytes)
}

/// Read a sound effect record `(0,0,161,0)`. `pack_data` is the pack buffer
/// used for reference checks; `chunk`/`name` come from the pack index.
/// TowerHeart `audio::soundEffectData`.
pub fn sound_effect_data(
    _pack_data: &[u8],
    record: &crate::engine::assets::logic::effect::PackRecord,
    chunk: &str,
) -> Result<SoundEffect> {
    use crate::engine::assets::parse_chunk_elements;
    use crate::engine::format::read_length_prefixed_string;
    if record.class != SOUND_EFFECT_CLASS {
        bail!("not a sound effect record: {chunk}");
    }
    let (class, fields) = parse_typed_container(&record.blob)?;
    if class != SOUND_EFFECT_CLASS {
        bail!("not a sound effect record: {chunk}");
    }
    let find = |id: u32| {
        fields
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, value)| value.as_slice())
    };
    let mut sound = SoundEffect {
        chunk: chunk.to_string(),
        name: record.name.clone(),
        ..Default::default()
    };
    if let Some(entry) = find(100) {
        sound.source_name = read_length_prefixed_string(entry).unwrap_or_default();
    }
    sound.format = find(101).and_then(read_i32);
    sound.extra = find(104).and_then(read_i32);
    let payload = find(1)
        .ok_or_else(|| anyhow::anyhow!("sound effect record without the payload field: {chunk}"))?;
    let (_, inner) = parse_chunk_elements(payload)?;
    let inner_find = |id: u32| {
        inner
            .iter()
            .find(|(key, _)| *key == id)
            .map(|(_, value)| value.as_slice())
    };
    let size_entry = inner_find(30)
        .ok_or_else(|| anyhow::anyhow!("payload is not {{30 size, 31 file}}: {chunk}"))?;
    let data_entry = inner_find(31)
        .ok_or_else(|| anyhow::anyhow!("payload is not {{30 size, 31 file}}: {chunk}"))?;
    // One layout holds for every sound record: audio data starts at byte 9
    // of the payload (TowerHeart `soundField::kDataOffset`).
    let data_offset = find_subslice(payload, data_entry)
        .ok_or_else(|| anyhow::anyhow!("audio data of {chunk} is not inside the payload"))?;
    if data_offset != SOUND_DATA_OFFSET {
        bail!(
            "audio data of {chunk} starts at byte {data_offset} of the payload, not {SOUND_DATA_OFFSET}"
        );
    }
    let declared = read_i32(size_entry).unwrap_or(-1);
    if declared < 0 || declared as usize != data_entry.len() {
        bail!(
            "audio data of {chunk} is {} bytes, the record declares {declared}",
            data_entry.len()
        );
    }
    sound.data = data_entry.to_vec();
    sound.container = container_of(&sound.data);
    Ok(sound)
}

/// Voice lines of a minion voice pack: sound effect records, one per line.
/// TowerHeart `audio::listVoicePack`.
pub fn list_voice_pack(pack_data: &[u8]) -> Result<Vec<SoundEffect>> {
    let mut records = crate::engine::assets::logic::effect::records_of_pack(pack_data)?;
    records.retain(|record| record.class == SOUND_EFFECT_CLASS);
    if records.is_empty() {
        records = scan_sound_records(pack_data);
    }
    let mut lines = Vec::new();
    for record in &records {
        let chunk = record.name.clone();
        lines.push(sound_effect_data(pack_data, record, &chunk)?);
    }
    if lines.is_empty() {
        bail!("no sound records in pack");
    }
    Ok(lines)
}

fn scan_sound_records(pack_data: &[u8]) -> Vec<crate::engine::assets::logic::effect::PackRecord> {
    use crate::engine::assets::parse_chunk_elements;
    use crate::engine::format::read_length_prefixed_string;
    fn collect(
        blob: &[u8],
        depth: u8,
        out: &mut Vec<crate::engine::assets::logic::effect::PackRecord>,
    ) {
        if depth > 6 {
            return;
        }
        if let Ok((class, fields)) = parse_typed_container(blob) {
            if class == SOUND_EFFECT_CLASS {
                let name = fields
                    .iter()
                    .find(|(id, _)| *id == 21)
                    .and_then(|(_, value)| read_length_prefixed_string(value))
                    .unwrap_or_default();
                out.push(crate::engine::assets::logic::effect::PackRecord {
                    class,
                    name,
                    blob: blob.to_vec(),
                });
                return;
            }
            for (_, inner) in fields {
                collect(&inner, depth + 1, out);
            }
        }
        if let Ok((_, entries)) = parse_chunk_elements(blob) {
            for (_, inner) in entries {
                collect(&inner, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(items) = crate::engine::assets::logic::text_tables::pack_items(pack_data) {
        for (_, payload) in items {
            collect(&payload, 0, &mut out);
        }
    }
    collect(pack_data, 0, &mut out);
    out
}

fn named(name: &str) -> &str {
    if name.is_empty() { "<unnamed>" } else { name }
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

    #[test]
    fn encodes_pcm16_wave() {
        let clip = AudioClip {
            name: "t".into(),
            codec: AudioCodec::Pcm16,
            sample_rate: 8000,
            channels: 1,
            samples: vec![0, 1, -1, 2],
            r#loop: None,
        };
        let wav = encode_wav(&clip).unwrap();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert!(probe(&wav, "t").unwrap().codec == AudioCodec::Pcm16);
        // samples preserved
        let data_at = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        assert_eq!(
            i16::from_le_bytes(wav[data_at..data_at + 2].try_into().unwrap()),
            0
        );
    }

    #[test]
    #[ignore = "set TREOVL_TEST_PVP to a shipped .pvp file"]
    fn shipped_voice_pack_is_parsed() {
        let path = std::env::var_os("TREOVL_TEST_PVP").expect("TREOVL_TEST_PVP is not set");
        let data = std::fs::read(std::path::Path::new(&path)).unwrap();
        let lines = list_voice_pack(&data).unwrap();
        assert!(!lines.is_empty());
    }
}
