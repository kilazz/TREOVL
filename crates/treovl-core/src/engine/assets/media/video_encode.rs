//! Bink 1 to MP4 through the sidecar `ffmpeg`.
//!
//! The export writes H.264 video and AAC audio, so an extracted movie plays in
//! any player without the game's Bink decoder. Bink 2 is refused for the same
//! reason it is refused on the decode path: FFmpeg cannot read it.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use super::video_decode::{FfmpegSidecar, is_bink1};

impl FfmpegSidecar {
    /// Re-encodes a Bink 1 file into an MP4. `start` and `duration` cut the
    /// movie, `crf` and `preset` tune x264.
    pub fn encode_mp4(
        &self,
        input: &Path,
        output: &Path,
        start: Option<f64>,
        duration: Option<f64>,
        crf: u8,
        preset: &str,
    ) -> Result<()> {
        ensure_bink1(input)?;
        let result = Command::new(self.program())
            .args(encode_args(input, output, start, duration, crf, preset))
            .output()
            .with_context(|| format!("run {}", self.program().display()))?;
        if !result.status.success() {
            bail!(
                "ffmpeg failed to write {}: {}",
                output.display(),
                String::from_utf8_lossy(&result.stderr).trim()
            );
        }
        Ok(())
    }
}

/// ffmpeg arguments that write `output` as MP4 from `input`.
pub fn encode_args(
    input: &Path,
    output: &Path,
    start: Option<f64>,
    duration: Option<f64>,
    crf: u8,
    preset: &str,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "-v".into(),
        "error".into(),
        "-nostdin".into(),
        "-y".into(),
    ];
    if let Some(seconds) = start {
        args.push("-ss".into());
        args.push(format!("{seconds:.3}").into());
    }
    args.push("-i".into());
    args.push(input.as_os_str().to_owned());
    if let Some(seconds) = duration {
        args.push("-t".into());
        args.push(format!("{seconds:.3}").into());
    }
    let crf = crf.to_string();
    for arg in [
        "-c:v",
        "libx264",
        "-preset",
        preset,
        "-crf",
        crf.as_str(),
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
    ] {
        args.push(arg.into());
    }
    args.push(output.as_os_str().to_owned());
    args
}

fn ensure_bink1(path: &Path) -> Result<()> {
    let mut head = [0u8; 4];
    use std::io::Read;
    std::fs::File::open(path)
        .with_context(|| format!("open {}", path.display()))?
        .read_exact(&mut head)
        .with_context(|| format!("read Bink header of {}", path.display()))?;
    if !is_bink1(&head) {
        bail!(
            "{} is not Bink 1 (signature {:?}); only Bink 1 is exported",
            path.display(),
            String::from_utf8_lossy(&head)
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_write_h264_aac_into_the_output() {
        let args = encode_args(
            Path::new("clip.bik"),
            Path::new("clip.mp4"),
            Some(2.0),
            Some(1.5),
            18,
            "slow",
        );
        let text: Vec<String> = args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(text.contains(&"libx264".to_string()));
        assert!(text.contains(&"aac".to_string()));
        assert!(text.contains(&"+faststart".to_string()));
        assert!(text.contains(&"2.000".to_string()));
        assert!(text.contains(&"1.500".to_string()));
        assert!(text.contains(&"18".to_string()));
        assert!(text.contains(&"slow".to_string()));
        assert!(text.iter().position(|arg| arg == "-ss").unwrap()
            < text.iter().position(|arg| arg == "-i").unwrap());
        assert_eq!(text.last().unwrap(), "clip.mp4");
    }

    #[test]
    #[ignore = "set TREOVL_TEST_BIK to a Bink 1 file and install the ffmpeg sidecar"]
    fn encodes_a_shipped_second() {
        let Some(path) = std::env::var_os("TREOVL_TEST_BIK").map(std::path::PathBuf::from) else {
            return;
        };
        let Some(sidecar) = FfmpegSidecar::locate() else {
            return;
        };
        let out = std::env::temp_dir().join("treovl_encode_test.mp4");
        sidecar
            .encode_mp4(&path, &out, Some(0.5), Some(1.0), 23, "medium")
            .expect("encode one second");
        let size = std::fs::metadata(&out).expect("written mp4").len();
        let _ = std::fs::remove_file(&out);
        assert!(size > 10_000, "only {size} bytes");
    }
}
