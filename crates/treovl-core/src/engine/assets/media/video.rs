//! Bink container headers and (Phase 0) container parsing.
//!
//! `probe_bink` keeps the small fixed-header read TowerHeart uses. `parse_bink2`
//! decodes the full `KB2*` container: audio tracks, frame index, SMUS wrapping.
//! No video/audio codec decoding is attempted yet.

use anyhow::{Result, bail};

#[derive(Debug, Clone, PartialEq)]
pub struct VideoInfo {
    pub codec: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frame_count: u32,
    pub audio_tracks: u32,
    pub duration_seconds: f64,
    pub file_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrack {
    pub max_decoded_size: u32,
    pub sample_rate: u16,
    pub flags: u16,
    pub id: u32,
}

impl AudioTrack {
    pub fn stereo(&self) -> bool {
        self.flags & 0x2000 != 0
    }
    pub fn dct(&self) -> bool {
        self.flags & 0x1000 != 0
    }
    pub fn sixteen_bit(&self) -> bool {
        self.flags & 0x4000 != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bink2Container {
    pub revision: char,
    /// Offset within the original input where the Bink data starts (0, or a
    /// 512-byte SMUS boundary).
    pub data_offset: usize,
    pub file_size: u32,
    pub frame_count: u32,
    pub largest_frame: u32,
    pub unknown_0x10: u32,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub flags: u32,
    pub alpha: bool,
    pub audio_tracks: Vec<AudioTrack>,
    /// Raw frame index entries: `frame_count + 1` of them. Bit 0 set marks a
    /// keyframe; clearing bit 0 gives the absolute file offset (relative to
    /// `data_offset`).
    pub frame_index: Vec<u32>,
    /// Extra 4-byte field present for revisions i and later.
    pub extra_0x2c: Option<u32>,
}

impl Bink2Container {
    pub fn frame_offset(&self, i: usize) -> Option<u32> {
        self.frame_index.get(i).map(|v| v & !1)
    }
    pub fn is_keyframe(&self, i: usize) -> bool {
        self.frame_index.get(i).map(|v| v & 1 != 0).unwrap_or(false)
    }
    pub fn frame_count_indexed(&self) -> usize {
        self.frame_index.len().saturating_sub(1)
    }
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        data.get(at..at + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| anyhow::anyhow!("truncated Bink header"))?,
    ))
}

fn u16_at(data: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(
        data.get(at..at + 2)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| anyhow::anyhow!("truncated Bink header"))?,
    ))
}

/// Read the 44-byte Bink header. `head` may be longer than the header.
pub fn probe_bink(head: &[u8]) -> Result<VideoInfo> {
    let is_bink1 = head.len() >= 3 && &head[..3] == b"BIK";
    let is_bink2 = head.len() >= 3 && &head[..3] == b"KB2";
    if head.len() < 44 || !(is_bink1 || is_bink2) {
        bail!("missing Bink signature");
    }
    let file_size = u32_at(head, 4)?;
    let frame_count = u32_at(head, 8)?;
    let width = u32_at(head, 20)?;
    let height = u32_at(head, 24)?;
    let fps_num = u32_at(head, 28)?;
    let fps_den = u32_at(head, 32)?;
    let audio_tracks = u32_at(head, 40)?;
    let fps = if fps_den == 0 {
        0.0
    } else {
        fps_num as f64 / fps_den as f64
    };
    Ok(VideoInfo {
        codec: if is_bink1 {
            format!("bink{}", head[3] as char)
        } else {
            format!("bink2{}", head[3] as char)
        },
        width,
        height,
        fps,
        frame_count,
        audio_tracks,
        duration_seconds: if fps > 0.0 {
            frame_count as f64 / fps
        } else {
            0.0
        },
        file_size,
    })
}

/// Locate the start of Bink data inside `data`, handling SMUS 512-byte
/// wrapping. Returns the offset of the first `KB2` signature.
fn find_bink2_start(data: &[u8]) -> Option<usize> {
    if data.starts_with(b"KB2") {
        return Some(0);
    }
    if data.starts_with(b"SMUS") {
        let mut i = 0;
        while i + 3 <= data.len() {
            if data[i..].starts_with(b"KB2") {
                return Some(i);
            }
            i += 512;
            if i > data.len() {
                break;
            }
        }
    }
    None
}

/// Parse a full Bink 2 (`KB2*`) container.
pub fn parse_bink2(data: &[u8]) -> Result<Bink2Container> {
    let data_offset =
        find_bink2_start(data).ok_or_else(|| anyhow::anyhow!("missing KB2 signature"))?;
    let d = &data[data_offset..];
    if d.len() < 44 || &d[..3] != b"KB2" {
        bail!("missing Bink 2 signature");
    }
    let revision = d[3] as char;
    let file_size = u32_at(d, 4)?;
    let frame_count = u32_at(d, 8)?;
    if frame_count > 1_000_000 {
        bail!("implausible frame count");
    }
    let largest_frame = u32_at(d, 12)?;
    let unknown_0x10 = u32_at(d, 16)?;
    let width = u32_at(d, 20)?;
    let height = u32_at(d, 24)?;
    if width == 0 || width > 7680 || height == 0 || height > 4800 {
        bail!("invalid dimensions");
    }
    let fps_num = u32_at(d, 28)?;
    let fps_den = u32_at(d, 32)?;
    if fps_num == 0 || fps_den == 0 {
        bail!("invalid frame rate");
    }
    let flags = u32_at(d, 36)?;
    let audio_count = u32_at(d, 40)? as usize;
    if audio_count > 256 {
        bail!("too many audio tracks");
    }

    let mut cursor = 44usize;
    // Revisions i and later carry an extra 4-byte field.
    let extra_0x2c = if revision >= 'i' {
        let v = u32_at(d, cursor)?;
        cursor += 4;
        Some(v)
    } else {
        None
    };

    // max decoded audio size per track
    let mut max_sizes = Vec::with_capacity(audio_count);
    for _ in 0..audio_count {
        max_sizes.push(u32_at(d, cursor)?);
        cursor += 4;
    }
    // sample rate + flags per track
    let mut sample_rates = Vec::with_capacity(audio_count);
    let mut track_flags = Vec::with_capacity(audio_count);
    for _ in 0..audio_count {
        sample_rates.push(u16_at(d, cursor)?);
        track_flags.push(u16_at(d, cursor + 2)?);
        cursor += 4;
    }
    // track ids
    let mut track_ids = Vec::with_capacity(audio_count);
    for _ in 0..audio_count {
        track_ids.push(u32_at(d, cursor)?);
        cursor += 4;
    }

    let mut audio_tracks = Vec::with_capacity(audio_count);
    for i in 0..audio_count {
        audio_tracks.push(AudioTrack {
            max_decoded_size: max_sizes[i],
            sample_rate: sample_rates[i],
            flags: track_flags[i],
            id: track_ids[i],
        });
    }

    // Frame index: frame_count + 1 entries.
    let index_count = frame_count as usize + 1;
    if cursor + index_count * 4 > d.len() {
        bail!("truncated frame index");
    }
    let mut frame_index = Vec::with_capacity(index_count);
    for _ in 0..index_count {
        frame_index.push(u32_at(d, cursor)?);
        cursor += 4;
    }

    // Sanity: offsets strictly increasing (after clearing keyframe bit).
    for i in 1..frame_index.len() {
        let prev = frame_index[i - 1] & !1;
        let cur = frame_index[i] & !1;
        if cur < prev {
            bail!("non-increasing frame offsets");
        }
    }

    Ok(Bink2Container {
        revision,
        data_offset,
        file_size,
        frame_count,
        largest_frame,
        unknown_0x10,
        width,
        height,
        fps_num,
        fps_den,
        flags,
        alpha: flags & 0x00100000 != 0,
        audio_tracks,
        frame_index,
        extra_0x2c,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_non_bink_blob() {
        assert!(probe_bink(b"not a bink file, not a bink file at all").is_err());
    }

    #[test]
    fn rejects_non_kb2_for_parse() {
        assert!(parse_bink2(b"not a bink file at all, padding padding").is_err());
    }

    #[test]
    fn parses_a_minimal_synthetic_kb2() {
        // Build a minimal valid KB2 container with 1 frame, no audio.
        let mut buf = vec![0u8; 44 + 8]; // header 44 + 2 index entries
        buf[0..3].copy_from_slice(b"KB2");
        buf[3] = b'g'; // revision g (integer variant, no extra field)
        // file_size - 8 = len - 8
        let fs = (buf.len() as u32) - 8;
        buf[4..8].copy_from_slice(&fs.to_le_bytes());
        buf[8..12].copy_from_slice(&1u32.to_le_bytes()); // frames
        buf[12..16].copy_from_slice(&100u32.to_le_bytes()); // largest
        buf[16..20].copy_from_slice(&0u32.to_le_bytes());
        buf[20..24].copy_from_slice(&32u32.to_le_bytes()); // width
        buf[24..28].copy_from_slice(&32u32.to_le_bytes()); // height
        buf[28..32].copy_from_slice(&30u32.to_le_bytes()); // fps num
        buf[32..36].copy_from_slice(&1u32.to_le_bytes()); // fps den
        buf[36..40].copy_from_slice(&0u32.to_le_bytes()); // flags
        buf[40..44].copy_from_slice(&0u32.to_le_bytes()); // audio
        // frame index: keyframe at 44, end at file_size
        buf[44..48].copy_from_slice(&(((44u32) | 1).to_le_bytes())); // keyframe bit
        let end = buf.len() as u32;
        buf[48..52].copy_from_slice(&end.to_le_bytes());
        let c = parse_bink2(&buf).unwrap();
        assert_eq!(c.revision, 'g');
        assert_eq!(c.frame_count, 1);
        assert_eq!(c.width, 32);
        assert_eq!(c.height, 32);
        assert_eq!(c.audio_tracks.len(), 0);
        assert_eq!(c.frame_index.len(), 2);
        assert!(c.is_keyframe(0));
        assert_eq!(c.frame_offset(0), Some(44));
        assert_eq!(c.frame_offset(1), Some(buf.len() as u32));
    }

    #[test]
    fn parses_revision_i_extra_field() {
        let mut buf = vec![0u8; 48 + 8];
        buf[0..3].copy_from_slice(b"KB2");
        buf[3] = b'i';
        let fs = (buf.len() as u32) - 8;
        buf[4..8].copy_from_slice(&fs.to_le_bytes());
        buf[8..12].copy_from_slice(&1u32.to_le_bytes());
        buf[12..16].copy_from_slice(&100u32.to_le_bytes());
        buf[20..24].copy_from_slice(&32u32.to_le_bytes());
        buf[24..28].copy_from_slice(&32u32.to_le_bytes());
        buf[28..32].copy_from_slice(&30u32.to_le_bytes());
        buf[32..36].copy_from_slice(&1u32.to_le_bytes());
        // extra field at 0x2c = 44
        buf[44..48].copy_from_slice(&0x12345678u32.to_le_bytes());
        // audio count 0 at 40
        buf[40..44].copy_from_slice(&0u32.to_le_bytes());
        // frame index at 48
        buf[48..52].copy_from_slice(&(((48u32) | 1).to_le_bytes()));
        let end = buf.len() as u32;
        buf[52..56].copy_from_slice(&end.to_le_bytes());
        let c = parse_bink2(&buf).unwrap();
        assert_eq!(c.revision, 'i');
        assert_eq!(c.extra_0x2c, Some(0x12345678));
    }

    #[test]
    fn handles_smus_wrapping() {
        // 512-byte SMUS prefix then KB2
        let mut buf = vec![0u8; 512 + 44 + 8];
        buf[0..4].copy_from_slice(b"SMUS");
        let off = 512;
        buf[off..off + 3].copy_from_slice(b"KB2");
        buf[off + 3] = b'g';
        let fs = (buf.len() - off) as u32 - 8;
        buf[off + 4..off + 8].copy_from_slice(&fs.to_le_bytes());
        buf[off + 8..off + 12].copy_from_slice(&1u32.to_le_bytes());
        buf[off + 12..off + 16].copy_from_slice(&100u32.to_le_bytes());
        buf[off + 20..off + 24].copy_from_slice(&32u32.to_le_bytes());
        buf[off + 24..off + 28].copy_from_slice(&32u32.to_le_bytes());
        buf[off + 28..off + 32].copy_from_slice(&30u32.to_le_bytes());
        buf[off + 32..off + 36].copy_from_slice(&1u32.to_le_bytes());
        buf[off + 40..off + 44].copy_from_slice(&0u32.to_le_bytes());
        buf[off + 44..off + 48].copy_from_slice(&(((44u32 + off as u32) | 1).to_le_bytes()));
        let end = buf.len() as u32;
        buf[off + 48..off + 52].copy_from_slice(&end.to_le_bytes());
        let c = parse_bink2(&buf).unwrap();
        assert_eq!(c.data_offset, 512);
        assert_eq!(c.frame_offset(0), Some(512 + 44));
    }

    #[test]
    #[ignore = "set TREOVL_TEST_BK2 to a .bk2 file"]
    fn shipped_bink2_containers_parse() {
        let path = std::env::var_os("TREOVL_TEST_BK2");
        let Some(path) = path else { return };
        let data = std::fs::read(path).unwrap();
        let c = parse_bink2(&data).unwrap();
        println!(
            "BK2 rev={} {}x{} fps={}/{} frames={} audio={} key0={}",
            c.revision,
            c.width,
            c.height,
            c.fps_num,
            c.fps_den,
            c.frame_count,
            c.audio_tracks.len(),
            c.is_keyframe(0)
        );
        assert!(c.width > 0 && c.frame_count > 0);
        assert_eq!(c.frame_index.len() as u32, c.frame_count + 1);
    }
}
