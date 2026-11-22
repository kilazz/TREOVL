use super::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;
use anyhow::{Result, bail, anyhow};

#[derive(Debug, PartialEq)]
pub enum ShaderType {
    VertexDXBC,
    PixelDXBC,
    InternalHLSL,
}

/// One shader extracted from an RPK archive such as `Resources\System.psp`.
pub struct ExtractedShader {
    pub bytes: Vec<u8>,
    pub kind: ShaderType,
    pub name: String,
}

/// Locates a D3D9-capable HLSL compiler (`fxc.exe` from the Windows SDK).
/// Prefers the newest installed SDK kit.
pub fn find_shader_compiler() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Ok(p) = std::env::var("TREOVL_FXC") {
        let path = PathBuf::from(p);
        if path.is_file() { return Some(path); }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits).ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort_by(|a, b| b.file_name().cmp(&a.file_name())); // newest first
    for kit in versions {
        let fxc = kit.join("x64").join("fxc.exe");
        if fxc.is_file() { return Some(fxc); }
    }
    None
}

/// Compiles an HLSL file into D3D9 bytecode with the given profile
/// (`vs_2_0` / `ps_2_0`). Returns the path to the compiled `.fxc` output.
pub fn compile_hlsl(hlsl: &std::path::Path, out: &std::path::Path, profile: &str) -> Result<(), String> {
    let fxc = find_shader_compiler().ok_or_else(|| "fxc.exe (Windows SDK) not found".to_string())?;
    let status = std::process::Command::new(fxc)
        .arg("/T").arg(profile)
        .arg("/E").arg("main")
        .arg("/Fo").arg(out)
        .arg(hlsl)
        .output()
        .map_err(|e| format!("failed to run fxc: {e}"))?;
    if status.status.success() && out.is_file() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&status.stderr);
        let msg = if msg.trim().is_empty() { String::from_utf8_lossy(&status.stdout) } else { msg };
        Err(format!("fxc failed: {}", msg.trim()))
    }
}

/// Locates the bundled `HlslDecompiler` helper. Resolution order:
/// 1. `TREOVL_HLSL_DECOMPILER` environment override,
/// 2. `<exe_dir>/HlslDecompiler/HlslDecompiler.exe`,
/// 3. `<cwd>/bin/HlslDecompiler/HlslDecompiler.exe`.
pub fn find_decompiler() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut candidates = Vec::new();
    if let Ok(p) = std::env::var("TREOVL_HLSL_DECOMPILER") {
        candidates.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("HlslDecompiler").join("HlslDecompiler.exe"));
        // Debug builds run from <workspace>/target/debug/ — two levels up.
        if let Some(workspace) = dir.parent() {
            candidates.push(
                workspace.parent().unwrap_or(workspace)
                    .join("bin").join("HlslDecompiler").join("HlslDecompiler.exe"),
            );
        }
    }
    candidates.push(PathBuf::from("bin").join("HlslDecompiler").join("HlslDecompiler.exe"));
    candidates.into_iter().find(|p| p.is_file())
}

/// Decompiles extracted shader `.bin` files into readable `.hlsl` using the
/// bundled helper. `InternalHLSL` entries are already source and are copied.
/// Returns `(written, skipped)`; skipped counts shaders whose decompiler
/// invocation failed or whose helper was unavailable.
pub fn decompile_shader_dir(dir: &std::path::Path) -> (usize, usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return (0, 0) };
    let mut written = 0usize;
    let mut skipped = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("bin") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let hlsl = path.with_extension("hlsl");
        if name.contains("_hlsl_") {
            // Already readable HLSL source.
            if std::fs::copy(&path, &hlsl).is_ok() {
                written += 1;
            } else {
                skipped += 1;
            }
            continue;
        }
        let Some(decompiler) = find_decompiler() else {
            skipped += 1;
            continue;
        };
        let status = std::process::Command::new(decompiler)
            .arg("-o")
            .arg(&hlsl)
            .arg(&path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match status {
            Ok(s) if s.success() && hlsl.is_file() => written += 1,
            _ => skipped += 1,
        }
    }
    (written, skipped)
}

/// Extracts every compiled shader from an RPK image by scanning for the three
/// shader container type IDs. Shader containers are nested inside RPK chunks,
/// so a raw scan is more reliable than walking only the top-level chunk table.
pub fn extract_shaders_from_archive(data: &[u8]) -> Vec<ExtractedShader> {
    let mut offsets = Vec::new();
    for id in [0x00410002u32, 0x00410003, 0x004100BB] {
        let pat = id.to_le_bytes();
        let mut pos = 0usize;
        while let Some(rel) = data[pos..].windows(4).position(|w| w == pat) {
            let off = pos + rel;
            pos = off + 4;
            offsets.push(off);
        }
    }
    offsets.sort_unstable();
    let mut out = Vec::new();
    for off in offsets {
        if let Ok((bytes, kind, name)) = export_shader(&data[off..]) {
            out.push(ExtractedShader { bytes, kind, name });
        }
    }
    out
}

pub fn export_shader(chunk_data: &[u8]) -> Result<(Vec<u8>, ShaderType, String)> {
    let (type_id, elements) = parse_typed_container(chunk_data)?;

    let shader_type = match type_id {
        0x00410002 => ShaderType::VertexDXBC,
        0x00410003 => ShaderType::PixelDXBC,
        0x004100BB => ShaderType::InternalHLSL,
        _ => bail!("Not a valid shader container"),
    };

    let mut largest_chunk = Vec::new();
    let mut shader_name = String::from("unknown_shader");

    for (_, chunk) in &elements {
        if chunk.len() > largest_chunk.len() {
            largest_chunk = chunk.clone();
        }

        if let Some(s) = read_length_prefixed_string(chunk)
            && !s.starts_with("[SHADERS]")
            && s.len() > 2
        {
            shader_name = s;
        }
    }

    // The shader container's element 1 is itself a chunk container. Its
    // sub-element 61 holds the actual compiled shader (version token + CTAB);
    // sub-element 66 is a multi-megabyte shared shader library. Prefer 61.
    if let Some((_, blob)) = elements.iter().find(|(id, _)| *id == 1)
        && let Ok((_, subs)) = parse_chunk_elements(blob)
        && let Some((_, payload)) = subs.iter().find(|(id, data)| {
            *id == 61
                && data.len() >= 8
                && (data.windows(4).any(|w| w == b"CTAB")
                    || u32::from_le_bytes(data[0..4].try_into().unwrap_or_default()) >> 16
                        == 0xffff
                    || u32::from_le_bytes(data[0..4].try_into().unwrap_or_default()) >> 16
                        == 0xfffe)
        })
    {
        largest_chunk = payload.clone();
    }

    if largest_chunk.is_empty() {
        bail!("Shader payload not found in container");
    }

    if shader_type == ShaderType::InternalHLSL {
        // Search the raw container for a length-prefixed block of HLSL source.
        // The chunk table does not expose it reliably, but the source always
        // starts with `struct`/`float`/`void` after a u32 length.
        let mut best: Option<Vec<u8>> = None;
        let mut pos = 0usize;
        while pos + 8 <= chunk_data.len() {
            let len = u32::from_le_bytes(chunk_data[pos..pos + 4].try_into().unwrap_or_default()) as usize;
            // The real source is a small block (a few KB) right after the
            // shader name; cap the size to avoid matching whole-library blobs.
            if (32..=64_000).contains(&len) && pos + 4 + len <= chunk_data.len() {
                let text = &chunk_data[pos + 4..pos + 4 + len];
                let printable = text.iter()
                    .filter(|b| **b == b'\r' || **b == b'\n' || **b == b'\t' || **b >= 0x20)
                    .count();
                if printable * 10 >= text.len() * 9
                    && (text.windows(6).any(|w| w == b"struct")
                        || text.windows(5).any(|w| w == b"float")
                        || text.windows(4).any(|w| w == b"void"))
                    && best.is_none()
                {
                    best = Some(text.to_vec());
                }
            }
            pos += 1;
        }
        if let Some(source) = best {
            largest_chunk = source;
        } else if largest_chunk.len() > 4 {
            largest_chunk = largest_chunk[4..].to_vec();
            while largest_chunk.last() == Some(&0) {
                largest_chunk.pop();
            }
        }
    }

    Ok((largest_chunk, shader_type, shader_name))
}

fn sanitize_shader_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Returns the fxc profile (`vs_2_0` / `ps_2_0`) for the shader container whose
/// name matches `name`.
pub fn find_shader_profile(project_dir: &std::path::Path, name: &str) -> Result<&'static str> {
    let chunks = project_dir.join("chunks");
    let wanted = sanitize_shader_name(name);
    for entry in std::fs::read_dir(&chunks)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("bin") {
            continue;
        }
        let data = std::fs::read(&path)?;
        let Ok((ty, elems)) = parse_typed_container(&data) else {
            continue;
        };
        let matched = elems.iter().any(|(_, payload)| {
            read_length_prefixed_string(payload)
                .is_some_and(|s| s == name || sanitize_shader_name(&s) == wanted)
        });
        if matched {
            return Ok(if ty == 0x0041_0002 { "vs_2_0" } else { "ps_2_0" });
        }
    }
    bail!("no shader container in {} matched {name:?}", chunks.display())
}

/// Replaces the compiled bytecode (sub-element 61) of every shader container
/// whose name matches `name`. The name may be the full shader path
/// (`VS\DefaultVL.fva`) or its sanitized filename form (`VS_DefaultVL.fva`).
/// The top-level element 61 (declared bytecode size) is kept in sync. Returns
/// one `(chunk path, old length, new length)` per patched chunk.
pub fn import_shader_bytecode(
    project_dir: &std::path::Path,
    name: &str,
    bytecode: &[u8],
) -> Result<Vec<(std::path::PathBuf, usize, usize)>> {
    use super::{build_chunk_from_elements, build_typed_container};
    let chunks = project_dir.join("chunks");
    let wanted = sanitize_shader_name(name);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&chunks)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("bin") {
            continue;
        }
        let data = std::fs::read(&path)?;
        let Ok((ty, mut elems)) = parse_typed_container(&data) else {
            continue;
        };
        if ty != 0x0041_0002 && ty != 0x0041_0003 {
            continue;
        }
        let matched = elems.iter().any(|(_, payload)| {
            read_length_prefixed_string(payload)
                .is_some_and(|s| s == name || sanitize_shader_name(&s) == wanted)
        });
        if !matched {
            continue;
        }
        let root = elems
            .iter()
            .position(|(id, _)| *id == 1)
            .ok_or_else(|| anyhow!("shader {name} has no root element"))?;
        let (_, subs) = parse_chunk_elements(&elems[root].1)?;
        let sub = subs
            .iter()
            .position(|(id, _)| *id == 61)
            .ok_or_else(|| anyhow!("shader {name} has no bytecode sub-element"))?;
        let old_len = subs[sub].1.len();
        let mut new_subs = subs;
        new_subs[sub].1 = bytecode.to_vec();
        elems[root].1 = build_chunk_from_elements(false, &new_subs);
        if let Some((_, size)) = elems.iter_mut().find(|(id, _)| *id == 61) {
            *size = (bytecode.len() as u32).to_le_bytes().to_vec();
        }
        let rebuilt = build_typed_container(ty, &elems);
        std::fs::write(&path, &rebuilt)?;

        // `pack` re-encodes every cached asset whose JSON differs from the
        // vanilla CRC. A shader chunk is exported as a generic TypedContainer
        // JSON projection, so without this the next pack rebuilds the chunk
        // from the original baseline and silently discards our bytecode.
        // Mark the owning asset as "unchanged" with its current CRC so sync
        // leaves the patched chunk alone.
        let cache_path = project_dir.join(".asset_cache.json");
        if cache_path.is_file()
            && let Ok(text) = std::fs::read_to_string(&cache_path)
            && let Ok(mut cache) = serde_json::from_str::<serde_json::Value>(&text)
        {
            let chunk_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            if let Some(entries) = cache.get_mut("entries").and_then(|e| e.as_object_mut()) {
                for (rel, record) in entries.iter_mut() {
                    let is_target = record
                        .get("chunk_rel_path")
                        .and_then(|v| v.as_str())
                        .and_then(|p| std::path::Path::new(p).file_name())
                        .and_then(|n| n.to_str())
                        == Some(chunk_name.as_str());
                    if is_target {
                        let asset_bytes =
                            std::fs::read(project_dir.join(rel)).unwrap_or_default();
                        let crc = crate::engine::format::calculate_crc32(&asset_bytes);
                        record["vanilla_crc32"] = serde_json::json!(crc);
                        record["is_modified"] = serde_json::json!(false);
                    }
                }
            }
            if let Ok(text) = serde_json::to_string_pretty(&cache) {
                let _ = std::fs::write(&cache_path, text);
            }
        }

        out.push((path, old_len, bytecode.len()));
    }
    if out.is_empty() {
        bail!("no shader container in {} matched {name:?}", chunks.display());
    }
    Ok(out)
}

/// Infers a shader name from an extracted shader filename such as
/// `0005_vs_VS_DefaultVL.fva.hlsl` -> `VS\\DefaultVL.fva`.
pub fn shader_name_from_filename(file_name: &str) -> Option<String> {
    let stem = file_name
        .strip_suffix(".hlsl")
        .or_else(|| file_name.strip_suffix(".bin"))?;
    // Extracted names look like `<index>_<kind>_<name>`, e.g.
    // `0005_vs_VS_DefaultVL.fva`. Split only the first two underscores so
    // underscores inside the shader name survive.
    let parts: Vec<&str> = stem.splitn(3, '_').collect();
    let inferred = if parts.len() == 3 && parts[0].chars().all(|c| c.is_ascii_digit()) {
        parts[2]
    } else {
        stem
    };
    if inferred.is_empty() {
        None
    } else {
        Some(inferred.to_string())
    }
}
