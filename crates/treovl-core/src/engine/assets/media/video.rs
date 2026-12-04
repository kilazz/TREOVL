//! Bink container headers. No decoding is attempted: the streams stay .bik.
//!
//! The layout is the small fixed header TowerHeart's `probeBink` reads. It is
//! enough to list shipped videos and to check that an extracted blob is a
//! complete Bink file.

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

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(
        data.get(at..at + 4)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_non_bink_blob() {
        assert!(probe_bink(b"not a bink file, not a bink file at all").is_err());
    }

    #[test]
    #[ignore = "set TREOVL_TEST_BIK to a .bik file"]
    fn shipped_bink_headers_are_read() {
        let path = std::env::var_os("TREOVL_TEST_BIK");
        let Some(path) = path else { return };
        let mut head = [0u8; 44];
        use std::io::Read;
        std::fs::File::open(std::path::Path::new(&path))
            .unwrap()
            .read_exact(&mut head)
            .unwrap();
        let info = probe_bink(&head).unwrap();
        println!(
            "BIK {} {}x{} fps={:.3} frames={} audio={} duration={:.1}s",
            info.codec,
            info.width,
            info.height,
            info.fps,
            info.frame_count,
            info.audio_tracks,
            info.duration_seconds
        );
        assert!(info.width > 0 && info.frame_count > 0);
    }
}
