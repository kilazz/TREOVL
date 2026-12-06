//! Decode the game's IMA ADPCM wave files to 16-bit PCM.
//!
//! The resources ship tag-17 4-bit IMA ADPCM WAVs. `export_wav` copies them
//! verbatim; this module produces a plain PCM16 WAV that general tools can
//! play, keeping the `smpl` loop chunk unchanged. Format notes from
//! TowerHeart (MIT); the decoder is the standard IMA algorithm.

use anyhow::{Result, bail};

const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

const INDEX_TABLE: [i8; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];

unsafe extern "C" {
    fn free(ptr: *mut core::ffi::c_void);
    fn mp3dec_load_buf(
        decoder: *mut Mp3Dec,
        buf: *const u8,
        buf_size: usize,
        info: *mut Mp3DecFileInfo,
        progress_cb: *const core::ffi::c_void,
        user_data: *mut core::ffi::c_void,
    ) -> core::ffi::c_int;
}

/// `mp3dec_t` (C struct layout).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mp3Dec {
    pub mdct_overlap: [f32; 2 * 9 * 32],
    pub qmf_state: [f32; 15 * 2 * 32],
    pub reserv: core::ffi::c_int,
    pub free_format_bytes: core::ffi::c_int,
    pub header: [u8; 4],
    pub reserv_buf: [u8; 511],
}

impl Default for Mp3Dec {
    fn default() -> Self {
        Self {
            mdct_overlap: [0.0; 2 * 9 * 32],
            qmf_state: [0.0; 15 * 2 * 32],
            reserv: 0,
            free_format_bytes: 0,
            header: [0; 4],
            reserv_buf: [0; 511],
        }
    }
}

/// `mp3dec_file_info_t`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Mp3DecFileInfo {
    pub buffer: *mut i16,
    pub samples: usize,
    pub channels: core::ffi::c_int,
    pub hz: core::ffi::c_int,
    pub layer: core::ffi::c_int,
    pub avg_bitrate_kbps: core::ffi::c_int,
}

/// Decode a whole MP3 buffer to interleaved s16.
///
/// Ported from `minimp3/shim.c` `th_mp3_decode`; ABI unchanged.
///
/// # Safety
/// `data`/`len` must be a valid buffer; output pointers must be valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn th_mp3_decode(
    data: *const u8,
    len: usize,
    out: *mut *const i16,
    channels: *mut core::ffi::c_int,
    sample_rate: *mut core::ffi::c_int,
    samples: *mut core::ffi::c_int,
) -> core::ffi::c_int {
    let mut decoder = Mp3Dec::default();
    let mut info = Mp3DecFileInfo::default();
    let status = unsafe {
        mp3dec_load_buf(
            &mut decoder,
            data,
            len,
            &mut info,
            core::ptr::null(),
            core::ptr::null_mut(),
        )
    };
    if status != 0 {
        return 1;
    }
    if info.buffer.is_null() || info.samples == 0 || info.channels <= 0 || info.hz <= 0 {
        unsafe { free(info.buffer.cast::<core::ffi::c_void>()) };
        return 2;
    }
    unsafe {
        *out = info.buffer;
        *channels = info.channels;
        *sample_rate = info.hz;
        *samples = info.samples as core::ffi::c_int;
    }
    0
}

/// Free a C-allocated minimp3 output buffer.
///
/// Ported from `minimp3/shim.c` `th_mp3_free`; ABI unchanged.
#[unsafe(no_mangle)]
pub extern "C" fn th_mp3_free(buffer: *mut i16) {
    unsafe { free(buffer.cast::<core::ffi::c_void>()) }
}

#[derive(Debug, Clone, Default)]
struct Fmt {
    tag: u16,
    channels: u16,
    sample_rate: u32,
    bits: u16,
    block_align: u16,
    samples_per_block: u16,
}

fn u16le(data: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(
        data.get(at..at + 2)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| anyhow::anyhow!("truncated wave field at {at}"))?,
    ))
}

fn u32le(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        data.get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| anyhow::anyhow!("truncated wave field at {at}"))?,
    ))
}

fn chunks(data: &[u8]) -> Result<Vec<([u8; 4], Vec<u8>)>> {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        bail!("not a RIFF/WAVE file");
    }
    let mut out = Vec::new();
    let mut at = 12usize;
    while at + 8 <= data.len() {
        let id: [u8; 4] = data[at..at + 4].try_into()?;
        let size = u32le(data, at + 4)? as usize;
        let start = at + 8;
        let end = start.saturating_add(size).min(data.len());
        out.push((id, data[start..end].to_vec()));
        at = start + size + (size & 1);
    }
    Ok(out)
}

fn decode_adpcm(data: &[u8], fmt: &Fmt, frames: usize) -> Result<Vec<i16>> {
    let channels = fmt.channels as usize;
    let block_align = fmt.block_align as usize;
    let samples_per_block = fmt.samples_per_block as usize;
    if channels == 0 || block_align < 4 * channels || samples_per_block == 0 {
        bail!("invalid IMA ADPCM format");
    }
    let mut samples = Vec::with_capacity(frames * channels);
    let mut offset = 0usize;
    while offset < data.len() && samples.len() < frames * channels {
        let end = (offset + block_align).min(data.len());
        let block = &data[offset..end];
        let mut predictors = Vec::with_capacity(channels);
        let mut indices = Vec::with_capacity(channels);
        for channel in 0..channels {
            predictors.push(i16::from_le_bytes(
                block[channel * 2..channel * 2 + 2].try_into()?,
            ));
            let index_at = if channels == 1 { 2 } else { 4 + channel };
            indices.push(block[index_at] as i32);
        }
        let mut channel_samples = vec![Vec::with_capacity(samples_per_block); channels];
        // The predictor stored in the block header is itself the first sample;
        // the nibbles that follow produce samples 1..samples_per_block-1.
        for channel in 0..channels {
            channel_samples[channel].push(predictors[channel]);
        }
        // A mono ADPCM block has a 4-byte header; stereo has 8 bytes.
        let header = if channels == 1 { 4 } else { 8 };
        let codes_per_byte = if channels == 1 { 2 } else { 1 };
        for sample in 1..samples_per_block {
            let nibble = sample - 1;
            let at = header + nibble / codes_per_byte;
            if at >= block.len() {
                break;
            }
            let byte = block[at];
            for channel in 0..channels {
                let code = if channels == 1 {
                    if nibble % 2 == 0 {
                        byte & 0x0F
                    } else {
                        byte >> 4
                    }
                } else if channel == 0 {
                    byte & 0x0F
                } else {
                    byte >> 4
                } as usize;
                let index = indices[channel].clamp(0, 88) as usize;
                let step = STEP_TABLE[index];
                let mut difference = step >> 3;
                if code & 1 != 0 {
                    difference += step >> 2;
                }
                if code & 2 != 0 {
                    difference += step >> 1;
                }
                if code & 4 != 0 {
                    difference += step;
                }
                if code & 8 != 0 {
                    difference = -difference;
                }
                let value = (predictors[channel] as i32 + difference)
                    .clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                predictors[channel] = value;
                indices[channel] = index as i32 + INDEX_TABLE[code] as i32;
                channel_samples[channel].push(value);
            }
        }
        let produced = channel_samples[0].len();
        for sample in 0..produced {
            for values in &channel_samples {
                if let Some(value) = values.get(sample) {
                    samples.push(*value);
                }
            }
        }
        offset += block_align;
    }
    samples.truncate(frames * channels);
    Ok(samples)
}

fn write_pcm_wav(fmt: &Fmt, samples: &[i16], smpl: Option<&[u8]>) -> Result<Vec<u8>> {
    let data_size = samples.len() * 2;
    let smpl_size = smpl.map_or(0, |chunk| 8 + chunk.len() + (chunk.len() & 1));
    let total = 4 + (8 + 16) + smpl_size + (8 + data_size);
    let mut out = Vec::with_capacity(total + 8);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&fmt.channels.to_le_bytes());
    out.extend_from_slice(&fmt.sample_rate.to_le_bytes());
    let byte_rate = fmt.sample_rate * fmt.channels as u32 * 2;
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&(fmt.channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    if let Some(chunk) = smpl {
        out.extend_from_slice(b"smpl");
        out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        out.extend_from_slice(chunk);
        if chunk.len() & 1 != 0 {
            out.push(0);
        }
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    Ok(out)
}

/// Decode a WAV blob. PCM16 is passed through to a normalised WAV; tag-17
/// IMA ADPCM is expanded to PCM16. The `smpl` loop is preserved.
pub fn decode_wav_to_pcm(data: &[u8]) -> Result<Vec<u8>> {
    let parts = chunks(data)?;
    let fmt_bytes = parts
        .iter()
        .find(|(id, _)| id == b"fmt ")
        .map(|(_, body)| body.as_slice())
        .ok_or_else(|| anyhow::anyhow!("wave file has no fmt chunk"))?;
    if fmt_bytes.len() < 16 {
        bail!("truncated fmt chunk");
    }
    let fmt = Fmt {
        tag: u16le(fmt_bytes, 0)?,
        channels: u16le(fmt_bytes, 2)?,
        sample_rate: u32le(fmt_bytes, 4)?,
        bits: u16le(fmt_bytes, 14)?,
        block_align: u16le(fmt_bytes, 12)?,
        // fmt is 20 bytes for IMA ADPCM: 16 standard bytes, then cbSize and
        // wSamplesPerBlock.
        samples_per_block: if fmt_bytes.len() >= 20 {
            u16le(fmt_bytes, 18)?
        } else {
            0
        },
    };
    let adpcm_data = parts
        .iter()
        .find(|(id, _)| id == b"data")
        .map(|(_, body)| body.as_slice())
        .ok_or_else(|| anyhow::anyhow!("wave file has no data chunk"))?;
    let smpl = parts
        .iter()
        .find(|(id, _)| id == b"smpl")
        .map(|(_, body)| body.as_slice());
    let fact_frames = parts
        .iter()
        .find(|(id, _)| id == b"fact")
        .and_then(|(_, body)| u32le(body, 0).ok())
        .map(|frames| frames as usize);
    let samples = match fmt.tag {
        1 if fmt.bits == 16 => adpcm_data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect(),
        17 if fmt.bits == 4 => {
            let frames = fact_frames.unwrap_or_else(|| {
                adpcm_data.len() / fmt.block_align.max(1) as usize
                    * fmt.samples_per_block.max(1) as usize
            });
            decode_adpcm(adpcm_data, &fmt, frames)?
        }
        tag => bail!("unsupported wave format {tag} at {} bits", fmt.bits),
    };
    write_pcm_wav(&fmt, &samples, smpl)
}

/// Decode a plain MP3 stream (ID3 tag or frame sync) to a PCM16 WAV.
pub fn decode_mp3_to_pcm(data: &[u8]) -> Result<Vec<u8>> {
    let mut raw: *const i16 = std::ptr::null();
    let mut channels = 0i32;
    let mut sample_rate = 0i32;
    let mut count = 0i32;
    let status = unsafe {
        th_mp3_decode(
            data.as_ptr(),
            data.len(),
            &mut raw,
            &mut channels,
            &mut sample_rate,
            &mut count,
        )
    };
    if status != 0 || raw.is_null() || count <= 0 {
        bail!("mp3 stream cannot be decoded (status {status})");
    }
    let samples = unsafe { std::slice::from_raw_parts(raw, count as usize) }.to_vec();
    th_mp3_free(raw as *mut i16);
    let fmt = Fmt {
        tag: 1,
        channels: channels as u16,
        sample_rate: sample_rate as u32,
        bits: 16,
        block_align: channels as u16 * 2,
        samples_per_block: 0,
    };
    write_pcm_wav(&fmt, &samples, None)
}

/// Decode either container by its magic bytes.
pub fn decode_audio(data: &[u8]) -> Result<Vec<u8>> {
    if data.starts_with(b"RIFF") {
        decode_wav_to_pcm(data)
    } else if data.starts_with(b"ID3") || data.first().is_some_and(|byte| *byte == 0xFF) {
        decode_mp3_to_pcm(data)
    } else {
        bail!("unknown audio container");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "set TREOVL_TEST_WAV to a WAV file or a folder of them"]
    fn shipped_adpcm_clips_are_decoded() {
        let path = std::env::var_os("TREOVL_TEST_WAV");
        let Some(path) = path else { return };
        let path = std::path::Path::new(&path);
        let files: Vec<_> = if path.is_dir() {
            std::fs::read_dir(path)
                .unwrap()
                .flatten()
                .map(|entry| entry.path())
                .filter(|candidate| candidate.extension().is_some_and(|ext| ext == "wav"))
                .collect()
        } else {
            vec![path.to_path_buf()]
        };
        let mut decoded = 0usize;
        for file in files {
            let data = std::fs::read(&file).unwrap();
            let pcm = decode_wav_to_pcm(&data)
                .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
            let parts = chunks(&pcm).unwrap();
            let fmt = parts.iter().find(|(id, _)| id == b"fmt ").unwrap();
            assert_eq!(u16le(&fmt.1, 0).unwrap(), 1);
            assert_eq!(u16le(&fmt.1, 14).unwrap(), 16);
            decoded += 1;
        }
        println!("PCM_WAV decoded={decoded}");
        assert!(decoded > 0);
    }

    #[test]
    fn rejects_a_non_wave_blob() {
        assert!(decode_wav_to_pcm(b"not a wave").is_err());
    }
}
