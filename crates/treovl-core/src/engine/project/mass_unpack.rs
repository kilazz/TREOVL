//! Whole-folder archive unpacking shared by CLI and GUI.
//!
//! Keeps a text log next to the operation so a crash in one archive does not
//! destroy the evidence. Already unpacked projects (with `state.json`) are
//! skipped, and each archive is isolated with `catch_unwind`.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use anyhow::{Result, bail};

use crate::engine::container::project::unpack_archive_with_options;

/// Progress callback shared by the CLI and GUI frontends.
pub type UnpackProgress<'a> = Option<&'a (dyn Fn(f32, &str) + Send + Sync)>;

#[derive(Debug, Clone, Default)]
pub struct MassUnpackSummary {
    pub archives: usize,
    pub unpacked: usize,
    pub skipped: usize,
    pub failed: usize,
    pub chunks: usize,
}

struct Log {
    file: Option<File>,
}

impl Log {
    fn open(path: Option<&Path>) -> Self {
        let file = path.and_then(|path| {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            OpenOptions::new().create(true).append(true).open(path).ok()
        });
        Self { file }
    }

    fn line(&mut self, text: &str) {
        if let Some(file) = self.file.as_mut() {
            let seconds = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = writeln!(file, "{seconds} {text}");
            let _ = file.flush();
        }
    }
}

fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "unknown panic".to_string()
    }
}

/// Unpack every `.prp`, `.psp` and `.omp` found under `src` (recursively, so
/// pointing it at a game root works) into `dst/<archive stem>/`. Files below
/// `dst` itself and the `baseline.prp` copies of already unpacked projects are
/// skipped.
pub fn mass_unpack(
    src: &Path,
    dst: &Path,
    progress: UnpackProgress<'_>,
    log_path: Option<&Path>,
) -> Result<MassUnpackSummary> {
    if !src.is_dir() {
        bail!("Source folder does not exist: {}", src.display());
    }
    std::fs::create_dir_all(dst)?;
    // A writable destination is required before touching any archive.
    let probe = dst.join(".treovl_write_test");
    std::fs::write(&probe, b"")?;
    std::fs::remove_file(&probe)?;

    let mut log = Log::open(log_path);
    log.line(&format!(
        "START src={} dst={}",
        src.display(),
        dst.display()
    ));

    let archives: Vec<_> = walkdir::WalkDir::new(src)
        .follow_links(false)
        .into_iter()
        .flatten()
        .map(|entry| entry.into_path())
        .filter(|path| path.is_file())
        .filter(|path| !path.starts_with(dst))
        .filter(|path| {
            path.file_name()
                .map(|name| !name.eq_ignore_ascii_case("baseline.prp"))
                .unwrap_or(true)
        })
        .filter(|path| {
            matches!(
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("")
                    .to_lowercase()
                    .as_str(),
                "prp" | "psp" | "omp"
            )
        })
        .collect();
    let mut summary = MassUnpackSummary {
        archives: archives.len(),
        ..Default::default()
    };
    for (index, path) in archives.iter().enumerate() {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive".to_string());
        let out = dst.join(
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "archive".to_string()),
        );
        if out.join("state.json").is_file() {
            summary.skipped += 1;
            log.line(&format!("SKIP {name}"));
            if let Some(report) = progress {
                report(
                    index as f32 / archives.len().max(1) as f32,
                    "Skipping unpacked",
                );
            }
            continue;
        }

        log.line(&format!("BEGIN {name} -> {}", out.display()));
        if let Some(report) = progress {
            report(
                index as f32 / archives.len().max(1) as f32,
                &format!("Unpacking {name}"),
            );
        }
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            if let Err(error) = std::fs::create_dir_all(&out) {
                return Err(format!("create_dir {}: {error}", out.display()));
            }
            let report = |value: f32, label: &str| {
                if let Some(progress) = progress {
                    progress((index as f32 + value) / archives.len().max(1) as f32, label);
                }
            };
            match unpack_archive_with_options(path, &out, Some(&report), false) {
                Ok((count, _)) => Ok(count),
                Err(error) => Err(format!("{error:#}")),
            }
        }));
        match outcome {
            Ok(Ok(chunks)) => {
                summary.chunks += chunks;
                summary.unpacked += 1;
                log.line(&format!("OK {name} chunks={chunks}"));
            }
            Ok(Err(error)) => {
                summary.failed += 1;
                log.line(&format!("FAIL {name}: {error}"));
                if let Some(report) = progress {
                    report(
                        (index + 1) as f32 / archives.len().max(1) as f32,
                        "Archive failed",
                    );
                }
            }
            Err(payload) => {
                summary.failed += 1;
                log.line(&format!("FAIL {name} (panic): {}", panic_text(&payload)));
                if let Some(report) = progress {
                    report(
                        (index + 1) as f32 / archives.len().max(1) as f32,
                        "Archive panicked",
                    );
                }
            }
        }
    }
    log.line(&format!(
        "DONE archives={} unpacked={} skipped={} failed={} chunks={}",
        summary.archives, summary.unpacked, summary.skipped, summary.failed, summary.chunks
    ));
    if let Some(report) = progress {
        report(1.0, "Finalizing");
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_projects_that_are_already_unpacked() {
        let root = std::env::temp_dir().join(format!("treovl_mass_test_{}", std::process::id()));
        let src = root.join("src");
        let dst = root.join("dst");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(dst.join("dummy")).unwrap();
        std::fs::write(src.join("dummy.prp"), b"not an archive").unwrap();
        std::fs::write(dst.join("dummy/state.json"), b"{}").unwrap();
        let log = root.join("mass.log");
        let summary = mass_unpack(&src, &dst, None, Some(&log)).unwrap();
        assert_eq!(summary.archives, 1);
        assert_eq!(summary.skipped, 1);
        assert_eq!(summary.unpacked, 0);
        assert!(
            std::fs::read_to_string(&log)
                .unwrap()
                .contains("SKIP dummy.prp")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_missing_source() {
        let missing = std::env::temp_dir().join(format!("treovl_no_src_{}", std::process::id()));
        assert!(mass_unpack(&missing, &missing, None, None).is_err());
    }
}
