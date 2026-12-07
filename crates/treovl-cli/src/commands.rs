//! Out-of-line CLI command handlers with large stack frames.
use super::*;
use treovl_core::engine::container::validator::cross_validate;

pub(crate) fn unpack(command: Commands) -> Result<()> {
    match command {
        Commands::Unpack {
            archive,
            out_dir,
            diagnostics,
        } => {
            let out_dir = out_dir.unwrap_or_else(|| {
                treovl_core::engine::container::project::default_project_dir(&archive)
            });
            println!("[*] Unpacking into {}", out_dir.display());
            let (count, log) = unpack_archive_with_options(&archive, &out_dir, None, diagnostics)?;
            print!("{}", log);
            println!("[+] Extracted {} chunks (baseline.prp preserved).", count);
            if diagnostics {
                let chunks_dir = out_dir.join("data");
                if chunks_dir.exists() {
                    let mut reports = Vec::new();
                    for entry in walkdir::WalkDir::new(&chunks_dir) {
                        let entry = entry?;
                        if entry.path().extension().is_some_and(|e| e == "bin")
                            && let Ok(data) = fs::read(entry.path())
                            && let Some(report) = validate_container(&data)
                        {
                            reports.push(serde_json::json!({
                                "path": entry.path().to_string_lossy(),
                                "report": report,
                            }));
                        }
                    }
                    let derived = out_dir.join(".treovl").join("derived");
                    fs::create_dir_all(&derived)?;
                    let report_path = derived.join("validation.json");
                    fs::write(
                        &report_path,
                        serde_json::to_string_pretty(&serde_json::json!({
                            "files": reports.len(),
                            "reports": reports,
                        }))?,
                    )?;
                    println!("[+] Validation report written to {:?}", report_path);
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(crate) fn coverage(command: Commands) -> Result<()> {
    match command {
        Commands::Coverage { project_dir, json } => {
            let identity = IdentityMap::load(&project_dir)?;
            let assets = scan_project_assets(&project_dir);
            let mut rows = Vec::new();
            for asset in &assets {
                let chunk = asset
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let hint = identity.hint_for(&chunk);
                let identity_kind = hint.as_ref().map(|h| h.kind.as_str()).unwrap_or_default();
                let identity_key = hint.as_ref().map(|h| h.key.as_str()).unwrap_or_default();
                let identity_collision = identity_kind.to_lowercase().contains("collision")
                    || identity_kind.to_lowercase().contains("proxy");
                let status = if identity_collision && asset.kind != AssetKind::Collision {
                    "MISSED"
                } else if asset.kind == AssetKind::Generic
                    || (asset.kind == AssetKind::Parameter
                        && !identity_kind.is_empty()
                        && !identity_kind.to_lowercase().contains("parameter"))
                {
                    "UNKNOWN"
                } else {
                    "OK"
                };
                rows.push(serde_json::json!({
                    "chunk": chunk,
                    "status": status,
                    "sniffed": asset.kind_name,
                    "identity_kind": identity_kind,
                    "identity_key": identity_key,
                    "display_name": asset.display_name,
                    "bytes": asset.size_bytes,
                }));
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&rows)?);
            } else {
                println!(
                    "{:<6} {:<28} {:<32} {:<28} NAME",
                    "STATUS", "CHUNK", "SNIFFED", "IDENTITY"
                );
                for row in &rows {
                    println!(
                        "{:<6} {:<28} {:<32} {:<28} {}",
                        row["status"].as_str().unwrap_or(""),
                        row["chunk"].as_str().unwrap_or(""),
                        row["sniffed"].as_str().unwrap_or(""),
                        row["identity_kind"].as_str().unwrap_or(""),
                        row["display_name"].as_str().unwrap_or("")
                    );
                }
                let unknown = rows
                    .iter()
                    .filter(|r| r["status"].as_str() != Some("OK"))
                    .count();
                println!("\n{} chunks, {} needing attention", rows.len(), unknown);
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(crate) fn cross_validate_cmd(command: Commands) -> Result<()> {
    match command {
        Commands::CrossValidate { dir } => {
            let mut files = Vec::new();
            for entry in walkdir::WalkDir::new(&dir) {
                let entry = entry?;
                if entry.path().extension().is_some_and(|e| e == "bin")
                    && let Ok(data) = fs::read(entry.path())
                {
                    files.push((entry.path().to_string_lossy().to_string(), data));
                }
            }
            let report = cross_validate(&files);
            println!(
                "Cross-validated {} files, {} signature conflict(s)",
                report.files_checked,
                report.conflicts.len()
            );
            for conflict in report.conflicts {
                println!(
                    "type=0x{} tag=0x{:X}: {}",
                    conflict.type_id_hex,
                    conflict.tag_id,
                    conflict
                        .signatures
                        .iter()
                        .map(|(sig, file)| format!("{} ({})", sig, file))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
