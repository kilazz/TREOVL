//! Bink 1 frame decoding through a sidecar `ffmpeg`.
//!
//! No dependency is added to the build: a Bink 1 file is handed to an ffmpeg
//! executable found through `TREOVL_FFMPEG`, next to the app (`ffmpeg.exe` or
//! `bin/ffmpeg.exe`) or on `PATH`. Bink 2 is refused, because FFmpeg cannot
//! decode it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use super::video::{VideoInfo, probe_bink};

/// Version byte of a Bink 1 file: the four-byte signature reads `BIKi`.
pub const BINK1_VERSION: u8 = b'i';

/// True when `head` starts with a Bink 1 signature.
pub fn is_bink1(head: &[u8]) -> bool {
    head.len() >= 4 && &head[..3] == b"BIK" && head[3] == BINK1_VERSION
}

fn ffmpeg_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

/// Looks for the sidecar in `root`, `root/bin` and `root/bin/ffmpeg`.
fn search_roots(root: &Path) -> Option<PathBuf> {
    let name = ffmpeg_name();
    [
        root.join(name),
        root.join("bin").join(name),
        root.join("bin").join("ffmpeg").join(name),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
}

/// A raw RGBA picture decoded from a Bink 1 file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes, top row first.
    pub rgba: Vec<u8>,
}

impl VideoFrame {
    /// Encodes the picture as a binary PPM (`P6`), dropping the alpha channel.
    pub fn to_ppm(&self) -> Vec<u8> {
        let mut out = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        out.reserve(self.rgba.len() / 4 * 3);
        for pixel in self.rgba.as_chunks::<4>().0 {
            out.extend_from_slice(&pixel[..3]);
        }
        out
    }
}

/// An ffmpeg executable used as the Bink decoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfmpegSidecar {
    program: PathBuf,
}

impl FfmpegSidecar {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Finds the sidecar: `TREOVL_FFMPEG`, then next to the running executable
    /// (also `bin/ffmpeg/`), then in the working directory's `bin/ffmpeg/` so
    /// that `cargo run` finds the repo sidecar, then on `PATH`.
    pub fn locate() -> Option<Self> {
        if let Some(path) = std::env::var_os("TREOVL_FFMPEG") {
            let path = PathBuf::from(path);
            if path.is_file() {
                return Some(Self::new(path));
            }
        }
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
            && let Some(found) = search_roots(dir)
        {
            return Some(Self::new(found));
        }
        if let Ok(cwd) = std::env::current_dir()
            && let Some(found) = search_roots(&cwd)
        {
            return Some(Self::new(found));
        }
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|dir| dir.join(ffmpeg_name()))
            .find(|candidate| candidate.is_file())
            .map(Self::new)
    }

    /// Decodes one zero-based frame as RGBA.
    pub fn frame(&self, path: &Path, index: u32) -> Result<VideoFrame> {
        let info = bink1_info(path)?;
        let output = Command::new(&self.program)
            .args(frame_args(path, index))
            .output()
            .with_context(|| format!("run {}", self.program.display()))?;
        if !output.status.success() {
            bail!(
                "ffmpeg failed for frame {index}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        let expected = (info.width as usize)
            .checked_mul(info.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| anyhow::anyhow!("Bink frame size overflows"))?;
        if output.stdout.len() != expected {
            bail!(
                "ffmpeg returned {} bytes for frame {index}, expected {expected}",
                output.stdout.len()
            );
        }
        Ok(VideoFrame {
            width: info.width,
            height: info.height,
            rgba: output.stdout,
        })
    }
}

/// ffmpeg arguments that decode exactly one frame as raw RGBA on stdout.
pub fn frame_args(path: &Path, index: u32) -> Vec<OsString> {
    vec![
        "-v".into(),
        "error".into(),
        "-nostdin".into(),
        "-i".into(),
        path.as_os_str().to_owned(),
        "-vf".into(),
        format!("select=eq(n\\,{index})").into(),
        "-frames:v".into(),
        "1".into(),
        "-an".into(),
        "-f".into(),
        "rawvideo".into(),
        "-pix_fmt".into(),
        "rgba".into(),
        "pipe:1".into(),
    ]
}

fn bink1_info(path: &Path) -> Result<VideoInfo> {
    let mut head = [0u8; 44];
    use std::io::Read;
    std::fs::File::open(path)
        .with_context(|| format!("open {}", path.display()))?
        .read_exact(&mut head)
        .with_context(|| format!("read Bink header of {}", path.display()))?;
    if !is_bink1(&head) {
        bail!(
            "{} is not Bink 1 (signature {:?}); only Bink 1 is decoded",
            path.display(),
            String::from_utf8_lossy(&head[..4])
        );
    }
    probe_bink(&head)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bink1_signatures_pass() {
        assert!(is_bink1(b"BIKi"));
        assert!(is_bink1(b"BIKi\x54\x4e\x57\x02"));
        assert!(!is_bink1(b"BIKk"));
        assert!(!is_bink1(b"BIK"));
        assert!(!is_bink1(b"OMP\0"));
    }

    #[test]
    fn frame_arguments_decode_one_raw_picture() {
        let args = frame_args(Path::new("clip.bik"), 7);
        let text: Vec<String> = args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(text.contains(&"select=eq(n\\,7)".to_string()));
        assert!(text.contains(&"1".to_string()));
        assert!(text.contains(&"rawvideo".to_string()));
        assert!(text.contains(&"rgba".to_string()));
        assert!(text.contains(&"clip.bik".to_string()));
    }

    #[test]
    fn ppm_drops_the_alpha_channel() {
        let frame = VideoFrame {
            width: 1,
            height: 2,
            rgba: vec![1, 2, 3, 255, 4, 5, 6, 128],
        };
        let ppm = frame.to_ppm();
        assert_eq!(&ppm[..11], b"P6\n1 2\n255\n");
        assert_eq!(&ppm[11..], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    #[ignore = "set TREOVL_TEST_BIK to a Bink 1 file and install the ffmpeg sidecar"]
    fn decodes_a_shipped_frame() {
        let Some(path) = std::env::var_os("TREOVL_TEST_BIK").map(PathBuf::from) else {
            return;
        };
        let Some(sidecar) = FfmpegSidecar::locate() else {
            return;
        };
        let frame = sidecar.frame(&path, 0).expect("decode frame 0");
        assert!(frame.width > 0 && frame.height > 0);
        assert_eq!(
            frame.rgba.len(),
            frame.width as usize * frame.height as usize * 4
        );
    }
}
