use super::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;
use anyhow::{Result, anyhow, bail};

/// Record classes of the main asset list that hold shader resources.
/// TowerHeart `shader::recordClass`.
pub const VERTEX_SHADER_CLASS: u32 = 0x0041_0002; // (2,0,65,0)
pub const PIXEL_SHADER_CLASS: u32 = 0x0041_0003; // (3,0,65,0)
pub const SHADER_INCLUDE_CLASS: u32 = 0x0041_00BB; // (187,0,65,0)

pub fn is_program(class: u32) -> bool {
    matches!(class, VERTEX_SHADER_CLASS | PIXEL_SHADER_CLASS)
}

pub fn is_include(class: u32) -> bool {
    class == SHADER_INCLUDE_CLASS
}

/// D3D9 shader stage. TowerHeart `shader::Stage`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShaderStage {
    #[default]
    Vertex,
    Pixel,
}

pub fn stage_name(stage: ShaderStage) -> &'static str {
    match stage {
        ShaderStage::Vertex => "vertex",
        ShaderStage::Pixel => "pixel",
    }
}

/// Register file a constant lives in. TowerHeart `shader::RegisterSet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterSet {
    Bool,
    Int4,
    Float4,
    Sampler,
}

pub fn register_set_name(set: RegisterSet) -> &'static str {
    match set {
        RegisterSet::Bool => "bool",
        RegisterSet::Int4 => "int4",
        RegisterSet::Float4 => "float4",
        RegisterSet::Sampler => "sampler",
    }
}

/// Shape of a constant. TowerHeart `shader::ParameterClass`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterClass {
    Scalar,
    Vector,
    MatrixRows,
    MatrixColumns,
    Object,
    Struct,
}

pub fn parameter_class_name(value: ParameterClass) -> &'static str {
    match value {
        ParameterClass::Scalar => "scalar",
        ParameterClass::Vector => "vector",
        ParameterClass::MatrixRows => "matrixRows",
        ParameterClass::MatrixColumns => "matrixColumns",
        ParameterClass::Object => "object",
        ParameterClass::Struct => "struct",
    }
}

/// Element type of a constant. TowerHeart `shader::ParameterType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    Void,
    Bool,
    Int,
    Float,
    String,
    Texture,
    Texture1D,
    Texture2D,
    Texture3D,
    TextureCube,
    Sampler,
    Sampler1D,
    Sampler2D,
    Sampler3D,
    SamplerCube,
}

pub fn parameter_type_name(value: ParameterType) -> &'static str {
    match value {
        ParameterType::Void => "void",
        ParameterType::Bool => "bool",
        ParameterType::Int => "int",
        ParameterType::Float => "float",
        ParameterType::String => "string",
        ParameterType::Texture => "texture",
        ParameterType::Texture1D => "texture1D",
        ParameterType::Texture2D => "texture2D",
        ParameterType::Texture3D => "texture3D",
        ParameterType::TextureCube => "textureCUBE",
        ParameterType::Sampler => "sampler",
        ParameterType::Sampler1D => "sampler1D",
        ParameterType::Sampler2D => "sampler2D",
        ParameterType::Sampler3D => "sampler3D",
        ParameterType::SamplerCube => "samplerCUBE",
    }
}

/// Vertex input usage. TowerHeart `shader::InputUsage`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InputUsage {
    #[default]
    Position,
    BlendWeight,
    BlendIndices,
    Normal,
    PointSize,
    TexCoord,
    Tangent,
    Binormal,
    TessFactor,
    PositionT,
    Color,
    Fog,
    Depth,
    Sample,
    Unknown,
}

pub fn input_usage_name(usage: InputUsage) -> &'static str {
    match usage {
        InputUsage::Position => "position",
        InputUsage::BlendWeight => "blendweight",
        InputUsage::BlendIndices => "blendindices",
        InputUsage::Normal => "normal",
        InputUsage::PointSize => "psize",
        InputUsage::TexCoord => "texcoord",
        InputUsage::Tangent => "tangent",
        InputUsage::Binormal => "binormal",
        InputUsage::TessFactor => "tessfactor",
        InputUsage::PositionT => "positiont",
        InputUsage::Color => "color",
        InputUsage::Fog => "fog",
        InputUsage::Depth => "depth",
        InputUsage::Sample => "sample",
        InputUsage::Unknown => "?",
    }
}

/// Sampler shape of a `dcl_2d`/`dcl_cube` declaration. TowerHeart
/// `shader::SamplerKind`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SamplerKind {
    #[default]
    Unknown,
    Plane,
    Cube,
    Volume,
}

pub fn sampler_kind_name(kind: SamplerKind) -> &'static str {
    match kind {
        SamplerKind::Unknown => "unknown",
        SamplerKind::Plane => "2D",
        SamplerKind::Cube => "cube",
        SamplerKind::Volume => "volume",
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InputDeclaration {
    pub usage: InputUsage,
    pub usage_index: u8,
    pub register_index: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SamplerDeclaration {
    pub register_index: u16,
    pub kind: SamplerKind,
}

/// Register file a target token names. TowerHeart `registerTypeOf`.
pub fn register_type_of(token: u32) -> u32 {
    ((token >> 28) & 7) | (((token >> 11) & 3) << 3)
}

fn input_usage_from(value: u32) -> InputUsage {
    match value {
        0 => InputUsage::Position,
        1 => InputUsage::BlendWeight,
        2 => InputUsage::BlendIndices,
        3 => InputUsage::Normal,
        4 => InputUsage::PointSize,
        5 => InputUsage::TexCoord,
        6 => InputUsage::Tangent,
        7 => InputUsage::Binormal,
        8 => InputUsage::TessFactor,
        9 => InputUsage::PositionT,
        10 => InputUsage::Color,
        11 => InputUsage::Fog,
        12 => InputUsage::Depth,
        13 => InputUsage::Sample,
        _ => InputUsage::Unknown,
    }
}

fn sampler_kind_from(value: u32) -> SamplerKind {
    match value {
        2 => SamplerKind::Plane,
        3 => SamplerKind::Cube,
        4 => SamplerKind::Volume,
        _ => SamplerKind::Unknown,
    }
}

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
/// The bundled modern compiler is preferred; `TREOVL_FXC` overrides it.
pub fn find_shader_compiler() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Ok(p) = std::env::var("TREOVL_FXC") {
        let path = PathBuf::from(p);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join("Fxc").join("fxc.exe"));
        if let Some(workspace) = dir.parent() {
            candidates.push(
                workspace
                    .parent()
                    .unwrap_or(workspace)
                    .join("bin")
                    .join("Fxc")
                    .join("fxc.exe"),
            );
        }
    }
    candidates.push(PathBuf::from("bin").join("Fxc").join("fxc.exe"));
    if let Some(found) = candidates.into_iter().find(|p| p.is_file()) {
        return Some(found);
    }

    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort_by(|a, b| b.file_name().cmp(&a.file_name())); // newest first
    for kit in versions {
        let fxc = kit.join("x64").join("fxc.exe");
        if fxc.is_file() {
            return Some(fxc);
        }
    }
    None
}

/// Rewrites decompiler struct arrays that would make FXC reject the shader
/// with `X4500: overlapping register semantics`.
///
/// `HlslDecompiler` invents struct members for unused constant registers. When
/// only one member is actually read (very common in the VL shader family —
/// `struct1 { float3 Dir; float4 Color; }; struct1 DL[4]`), the struct stride
/// is too large and the array overlaps the next declaration. Collapsing that
/// array to its single used member restores the original register layout.
/// Arrays using several members are left untouched.
type StructDef = (String, String, Vec<(String, String)>);

pub fn sanitize_hlsl_for_fxc(src: &str) -> String {
    let mut out = src.to_string();
    let mut structs: Vec<StructDef> = Vec::new();
    let mut cursor = 0;
    while let Some(rel) = out[cursor..].find("struct ") {
        let start = cursor + rel;
        let name_start = start + "struct ".len();
        let Some(open_rel) = out[name_start..].find('{') else {
            break;
        };
        let open = name_start + open_rel;
        let name = out[name_start..open].trim();
        if name.is_empty() || name.contains('(') || name.contains(';') {
            cursor = name_start;
            continue;
        }
        let Some(close_rel) = out[open..].find('}') else {
            break;
        };
        let close = open + close_rel;
        let semi = out[close + 1..]
            .find(';')
            .map(|r| close + 1 + r + 1)
            .unwrap_or(close + 1);
        let mut members = Vec::new();
        for line in out[open + 1..close].split(';') {
            let clean = line.split(':').next().unwrap_or(line).trim();
            let words: Vec<&str> = clean.split_whitespace().collect();
            if words.len() >= 2 {
                members.push((
                    words[..words.len() - 1].join(" "),
                    words[words.len() - 1].to_string(),
                ));
            }
        }
        structs.push((name.to_string(), out[start..semi].to_string(), members));
        cursor = semi;
    }

    let mut collapsed: Vec<String> = Vec::new();
    for (struct_name, _, members) in &structs {
        let mut search = 0;
        while let Some(rel) = out[search..].find(&format!("{struct_name} ")) {
            let decl_start = search + rel;
            let after = decl_start + struct_name.len() + 1;
            let Some(open_br) = out[after..].find('[') else {
                search = after;
                continue;
            };
            let arr_start = after;
            let arr_end = after + open_br;
            let var = out[arr_start..arr_end].trim().to_string();
            let Some(close_br) = out[arr_end..].find(']') else {
                search = arr_end;
                continue;
            };
            let Some(close_paren) = out[arr_end + close_br..].find(')') else {
                search = arr_end;
                continue;
            };
            let semi_rel = out[arr_end + close_br + close_paren..]
                .find(';')
                .map(|r| r + 1)
                .unwrap_or(1);
            let decl_end = arr_end + close_br + close_paren + semi_rel;

            let mut used: Vec<String> = Vec::new();
            let mut pos = 0;
            while let Some(u) = out[pos..].find(&format!("{var}["))
                && u + decl_end > decl_start
            {
                let p = pos + u + var.len() + 1;
                let Some(rb) = out[p..].find(']') else { break };
                let after_rb = p + rb + 1;
                if out[after_rb..].starts_with('.') {
                    let mut e = after_rb + 1;
                    while e < out.len() && out.as_bytes()[e].is_ascii_alphanumeric()
                        || (e < out.len() && out.as_bytes()[e] == b'_')
                    {
                        e += 1;
                    }
                    used.push(out[after_rb + 1..e].to_string());
                }
                pos = after_rb;
            }
            used.sort();
            used.dedup();
            if used.len() != 1 {
                search = decl_end;
                continue;
            }
            let Some((ty, _)) = members.iter().find(|(_, m)| m == &used[0]) else {
                search = decl_end;
                continue;
            };
            let decl = out[decl_start..decl_end].to_string();
            let decl_owned = decl.clone();
            let count = &out[arr_end + 1..arr_end + open_br];
            let reg = decl
                .split("register(")
                .nth(1)
                .and_then(|s| s.split(')').next())
                .unwrap_or("c0");
            let replacement = format!("{ty} {var}[{count}] : register({reg});");
            out = out.replacen(&decl_owned, &replacement, 1);
            // Strip `.Member` only after this array's own `var[i]`.
            let suffix = format!("].{}", used[0]);
            let mut scan = 0;
            while let Some(u) = out[scan..].find(&format!("{var}[")) {
                let p = scan + u + var.len() + 1;
                let Some(rb) = out[p..].find(']') else { break };
                let rb_abs = p + rb;
                if out.is_char_boundary(rb_abs)
                    && rb_abs + suffix.len() <= out.len()
                    && out[rb_abs..rb_abs + suffix.len()] == suffix
                {
                    out.replace_range(rb_abs..rb_abs + suffix.len(), "]");
                }
                scan = rb_abs + 1;
            }
            collapsed.push(struct_name.clone());
            search = decl_start + replacement.len();
        }
    }
    for (name, block, _) in &structs {
        if collapsed.contains(name) {
            out = out.replacen(block, "", 1);
        }
    }
    out
}

/// Compiles an HLSL file into D3D9 bytecode with the given profile
/// (`vs_2_0` / `ps_2_0`). Returns the path to the compiled `.fxc` output.
/// Decompiler artifacts are sanitized in a temporary copy; the source file
/// on disk is never modified.
pub fn compile_hlsl(
    hlsl: &std::path::Path,
    out: &std::path::Path,
    profile: &str,
) -> Result<(), String> {
    let fxc =
        find_shader_compiler().ok_or_else(|| "fxc.exe (Windows SDK) not found".to_string())?;
    let source = std::fs::read_to_string(hlsl).map_err(|e| format!("read HLSL: {e}"))?;
    let tmp = std::env::temp_dir().join(format!(
        "treovl_hlsl_{}_{}.hlsl",
        std::process::id(),
        hlsl.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("shader")
    ));

    let compile_once = |text: &str| -> Result<(), String> {
        std::fs::write(&tmp, text).map_err(|e| format!("write temp HLSL: {e}"))?;
        let status = std::process::Command::new(&fxc)
            .arg("/T")
            .arg(profile)
            .arg("/E")
            .arg("main")
            .arg("/Fo")
            .arg(out)
            .arg(&tmp)
            .output()
            .map_err(|e| format!("failed to run fxc: {e}"))?;
        if status.status.success() && out.is_file() {
            Ok(())
        } else {
            let msg = String::from_utf8_lossy(&status.stderr);
            let msg = if msg.trim().is_empty() {
                String::from_utf8_lossy(&status.stdout)
            } else {
                msg
            };
            Err(format!("fxc failed: {}", msg.trim()))
        }
    };

    // Compile the original text first: the D3DX9-era compiler preserves the
    // struct-member CTAB names (Dir/Color) that the game binds by name.
    // Sanitization drops those names, so it is only a fallback for compilers
    // that reject the decompiler's overlapping struct arrays.
    let result = match compile_once(&source) {
        Ok(()) => Ok(()),
        Err(original_error) => {
            let sanitized = sanitize_hlsl_for_fxc(&source);
            if sanitized == source {
                Err(original_error)
            } else {
                compile_once(&sanitized)
            }
        }
    };
    let _ = std::fs::remove_file(&tmp);
    result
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
                workspace
                    .parent()
                    .unwrap_or(workspace)
                    .join("bin")
                    .join("HlslDecompiler")
                    .join("HlslDecompiler.exe"),
            );
        }
    }
    candidates.push(
        PathBuf::from("bin")
            .join("HlslDecompiler")
            .join("HlslDecompiler.exe"),
    );
    candidates.into_iter().find(|p| p.is_file())
}

/// Decompiles extracted shader `.bin` files into readable `.hlsl` using the
/// bundled helper. `InternalHLSL` entries are already source and are copied.
/// Returns `(written, skipped)`; skipped counts shaders whose decompiler
/// invocation failed or whose helper was unavailable.
pub fn decompile_shader_dir(dir: &std::path::Path) -> (usize, usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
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

    for (id, chunk) in &elements {
        if chunk.len() > largest_chunk.len() {
            largest_chunk = chunk.clone();
        }

        // Only tags 20/21 are names. Tag 50 is the HLSL source itself and is
        // also length-prefixed: for short sources it used to overwrite the
        // name with the first lines of HLSL.
        if matches!(*id, 20 | 21)
            && let Some(s) = read_length_prefixed_string(chunk)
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
        // The source lives in element 50 as a u32 length prefix followed by
        // the exact HLSL text. Scanning raw bytes for a "printable block"
        // mistakes the container TOC (0x83 0x02 -> 643) for a length and
        // truncates the source mid-function.
        let mut best: Option<Vec<u8>> = None;
        if let Ok((_, elements)) = parse_typed_container(chunk_data)
            && let Some((_, payload)) = elements.iter().find(|(id, _)| *id == 50)
            && payload.len() >= 4
        {
            let len = u32::from_le_bytes(payload[0..4].try_into().unwrap_or_default()) as usize;
            if len > 0 && 4 + len <= payload.len() {
                let text = &payload[4..4 + len];
                let printable = text
                    .iter()
                    .filter(|b| **b == b'\r' || **b == b'\n' || **b == b'\t' || **b >= 0x20)
                    .count();
                if printable * 10 >= text.len() * 9 {
                    best = Some(text.to_vec());
                }
            }
        }
        // Fallback for archives without element 50: scan, but require the
        // block to look like a complete HLSL translation unit.
        let mut pos = 0usize;
        while pos + 8 <= chunk_data.len() {
            let len = u32::from_le_bytes(chunk_data[pos..pos + 4].try_into().unwrap_or_default())
                as usize;
            // The real source is a small block (a few KB) right after the
            // shader name; cap the size to avoid matching whole-library blobs.
            if (32..=64_000).contains(&len) && pos + 4 + len <= chunk_data.len() {
                let text = &chunk_data[pos + 4..pos + 4 + len];
                let printable = text
                    .iter()
                    .filter(|b| **b == b'\r' || **b == b'\n' || **b == b'\t' || **b >= 0x20)
                    .count();
                if printable * 10 >= text.len() * 9
                    && (text.windows(6).any(|w| w == b"struct")
                        || text.windows(5).any(|w| w == b"float")
                        || text.windows(4).any(|w| w == b"void"))
                    && text
                        .iter()
                        .copied()
                        .rev()
                        .find(|b| !b.is_ascii_whitespace())
                        == Some(b'}')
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
    let chunks = project_dir.join("data");
    let wanted = sanitize_shader_name(name);
    for path in crate::engine::container::baseline::data_chunk_files(project_dir) {
        let data = std::fs::read(&path)?;
        let Ok((ty, elems)) = parse_typed_container(&data) else {
            continue;
        };
        let matched = elems.iter().any(|(_, payload)| {
            read_length_prefixed_string(payload)
                .is_some_and(|s| s == name || sanitize_shader_name(&s) == wanted)
        });
        if matched {
            return Ok(if ty == 0x0041_0002 {
                "vs_2_0"
            } else {
                "ps_2_0"
            });
        }
    }
    bail!(
        "no shader container in {} matched {name:?}",
        chunks.display()
    )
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
    let chunks = project_dir.join("data");
    let wanted = sanitize_shader_name(name);
    let mut out = Vec::new();
    for path in crate::engine::container::baseline::data_chunk_files(project_dir) {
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
        let final_code = bytecode.to_vec();
        let final_len = final_code.len();
        new_subs[sub].1 = final_code;
        // Sub-element 60 also declares the bytecode size; it lives inside the
        // nested container, not at the top level.
        if let Some((_, size)) = new_subs.iter_mut().find(|(id, _)| *id == 60)
            && size.len() == 4
        {
            *size = (final_len as u32).to_le_bytes().to_vec();
        }
        elems[root].1 = build_chunk_from_elements(false, &new_subs);
        // Element 60 duplicates the bytecode size, element 61 declares it too.
        // Leaving 60 stale makes the game read a truncated shader and abort.
        for id in [60u32, 61] {
            if let Some((_, size)) = elems.iter_mut().find(|(eid, _)| *eid == id)
                && size.len() == 4
            {
                *size = (final_len as u32).to_le_bytes().to_vec();
            }
        }
        let rebuilt = build_typed_container(ty, &elems);
        std::fs::write(&path, &rebuilt)?;

        // `pack` re-encodes every cached asset whose JSON differs from the
        // baseline CRC. A shader chunk is exported as a generic TypedContainer
        // JSON projection, so without this the next pack rebuilds the chunk
        // from baseline.prp and silently discards our bytecode. Mark the
        // owning asset as "unchanged" with its current CRC so sync leaves the
        // patched chunk alone.
        use crate::engine::container::sync::{read_state, write_state};
        if let Ok(Some(mut cache)) = read_state(project_dir) {
            let chunk_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            let leaf = crate::engine::container::baseline::leaf_path_of(project_dir, &chunk_name);
            for (rel, record) in cache.entries.iter_mut() {
                // Structural link first (tree path), filename as a fallback.
                let is_target = leaf.as_ref().is_some_and(|p| p == &record.leaf_path)
                    || std::path::Path::new(&record.chunk_rel_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        == Some(chunk_name.as_str());
                if is_target {
                    let asset_bytes = std::fs::read(project_dir.join(rel)).unwrap_or_default();
                    record.source_crc32 = crate::engine::format::calculate_crc32(&asset_bytes);
                    record.is_modified = false;
                }
            }
            let _ = write_state(project_dir, &cache);
        }

        out.push((path, old_len, final_len));
    }
    if out.is_empty() {
        bail!(
            "no shader container in {} matched {name:?}",
            chunks.display()
        );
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

/// Type of a D3DXSHADER constant. TowerHeart `shader::ConstantType`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConstantType {
    pub parameter_class: u16,
    pub parameter_type: u16,
    pub rows: u16,
    pub columns: u16,
    pub elements: u16,
    pub members: Vec<StructMember>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StructMember {
    pub name: String,
    pub type_: ConstantType,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Constant {
    pub name: String,
    pub register_set: u16,
    pub register_index: u16,
    pub register_count: u16,
    pub type_: ConstantType,
    pub default_value: Vec<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConstantTable {
    pub version: u32,
    pub creator: String,
    pub target: String,
    pub flags: u32,
    pub constants: Vec<Constant>,
}

impl ConstantTable {
    pub fn find(&self, name: &str) -> Option<&Constant> {
        self.constants.iter().find(|constant| constant.name == name)
    }
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    data.get(at..at + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| anyhow!("shader constant table runs past the end"))
}

fn u16_at(data: &[u8], at: usize) -> Result<u16> {
    data.get(at..at + 2)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or_else(|| anyhow!("shader constant table runs past the end"))
}

fn cstring_at(data: &[u8], at: u32) -> Result<String> {
    let start = at as usize;
    let bytes = data
        .get(start..)
        .ok_or_else(|| anyhow!("string runs past the table"))?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| anyhow!("unterminated string"))?;
    Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
}

fn read_type(data: &[u8], at: u32, depth: u8) -> Result<ConstantType> {
    if depth > 8 {
        bail!("shader constant type nests too deep");
    }
    let at = at as usize;
    let member_count = u16_at(data, at + 10)? as usize;
    let member_info = u32_at(data, at + 12)? as usize;
    let mut type_ = ConstantType {
        parameter_class: u16_at(data, at)?,
        parameter_type: u16_at(data, at + 2)?,
        rows: u16_at(data, at + 4)?,
        columns: u16_at(data, at + 6)?,
        elements: u16_at(data, at + 8)?,
        members: Vec::new(),
    };
    for index in 0..member_count {
        let member_at = member_info + index * 8;
        type_.members.push(StructMember {
            name: cstring_at(data, u32_at(data, member_at)?)?,
            type_: read_type(data, u32_at(data, member_at + 4)?, depth + 1)?,
        });
    }
    Ok(type_)
}

/// Parse the CTAB comment body (the bytes after the `CTAB` tag). TowerHeart
/// `shader::parseConstantTable`.
pub fn parse_constant_table(data: &[u8]) -> Result<ConstantTable> {
    let size = u32_at(data, 0)?;
    if size < 28 {
        bail!("constant table header of {size} bytes is too small");
    }
    let count = u32_at(data, 12)?;
    if count > 4096 {
        bail!("constant table claims {count} constants");
    }
    let info_at = u32_at(data, 16)? as usize;
    let mut table = ConstantTable {
        version: u32_at(data, 8)?,
        creator: cstring_at(data, u32_at(data, 4)?)?,
        flags: u32_at(data, 20)?,
        target: cstring_at(data, u32_at(data, 24)?)?,
        constants: Vec::new(),
    };
    for index in 0..count as usize {
        let at = info_at + index * 20;
        let type_offset = u32_at(data, at + 12)?;
        let default_at = u32_at(data, at + 16)?;
        let register_count = u16_at(data, at + 8)?;
        let mut constant = Constant {
            name: cstring_at(data, u32_at(data, at)?)?,
            register_set: u16_at(data, at + 4)?,
            register_index: u16_at(data, at + 6)?,
            register_count,
            type_: read_type(data, type_offset, 0)?,
            default_value: Vec::new(),
        };
        if default_at != 0 {
            for float in 0..register_count as usize * 4 {
                let bytes = data
                    .get(default_at as usize + float * 4..default_at as usize + float * 4 + 4)
                    .ok_or_else(|| anyhow!("constant default value runs past the table"))?;
                constant
                    .default_value
                    .push(f32::from_le_bytes(bytes.try_into()?));
            }
        }
        table.constants.push(constant);
    }
    Ok(table)
}

/// Header and counts of a D3D9 token stream. TowerHeart `shader::ByteCode`;
/// input/sampler declarations are not modelled here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShaderByteCode {
    pub stage: ShaderStage,
    pub major: u8,
    pub minor: u8,
    pub constant_table: Option<ConstantTable>,
    pub inputs: Vec<InputDeclaration>,
    pub samplers: Vec<SamplerDeclaration>,
    pub instructions: u32,
    pub texture_loads: u32,
}

impl ShaderByteCode {
    pub fn profile(&self) -> String {
        let prefix = match self.stage {
            ShaderStage::Vertex => "vs",
            ShaderStage::Pixel => "ps",
        };
        format!("{}_{}_{}", prefix, self.major, self.minor)
    }

    pub fn declares_input(&self, usage: InputUsage) -> bool {
        self.inputs.iter().any(|input| input.usage == usage)
    }
}

/// Read a shader token stream: version, CTAB comment, instruction counts.
/// TowerHeart `shader::parseByteCode` (declarations aside).
pub fn parse_shader_bytecode(tokens: &[u8]) -> Result<ShaderByteCode> {
    if tokens.len() < 8 || !tokens.len().is_multiple_of(4) {
        bail!("a token stream holds whole tokens and at least a version and an end");
    }
    let version = u32_at(tokens, 0)?;
    let kind = (version >> 16) as u16;
    if kind != 0xFFFE && kind != 0xFFFF {
        bail!("not a shader token stream: no version token in front");
    }
    let mut out = ShaderByteCode {
        stage: if kind == 0xFFFE {
            ShaderStage::Vertex
        } else {
            ShaderStage::Pixel
        },
        major: ((version >> 8) & 0xFF) as u8,
        minor: (version & 0xFF) as u8,
        ..Default::default()
    };
    let mut at = 4usize;
    let mut ended = false;
    while at + 4 <= tokens.len() {
        let token = u32_at(tokens, at)?;
        at += 4;
        if token == 0x0000_FFFF {
            ended = true;
            break;
        }
        let opcode = (token & 0xFFFF) as u16;
        if opcode == 0xFFFE {
            let length = ((token >> 16) & 0x7FFF) as usize * 4;
            if at + length > tokens.len() {
                bail!("comment block runs past the end of the token stream");
            }
            let body = &tokens[at..at + length];
            if body.len() >= 4 && &body[..4] == b"CTAB" {
                out.constant_table = Some(parse_constant_table(&body[4..])?);
            }
            at += length;
            continue;
        }
        let mut parameters = ((token >> 24) & 0xF) as usize;
        if out.major < 2 {
            parameters = 0;
            while at + parameters * 4 + 4 <= tokens.len()
                && (u32_at(tokens, at + parameters * 4)? & 0x8000_0000) != 0
            {
                parameters += 1;
            }
        }
        if at + parameters * 4 > tokens.len() {
            bail!("instruction runs past the end of the token stream");
        }
        if opcode == 31 && parameters >= 2 {
            let declaration = u32_at(tokens, at)?;
            let target = u32_at(tokens, at + 4)?;
            let register_type = register_type_of(target);
            let register_index = (target & 0x7FF) as u16;
            if register_type == 10 {
                out.samplers.push(SamplerDeclaration {
                    register_index,
                    kind: sampler_kind_from((declaration >> 27) & 0xF),
                });
            } else if register_type == 1 && out.stage == ShaderStage::Vertex {
                out.inputs.push(InputDeclaration {
                    usage: input_usage_from(declaration & 0x1F),
                    usage_index: ((declaration >> 16) & 0xF) as u8,
                    register_index,
                });
            }
        } else if opcode != 81 && opcode != 47 && opcode != 48 {
            out.instructions += 1;
            if matches!(opcode, 66 | 93 | 95) {
                out.texture_loads += 1;
            }
        }
        at += parameters * 4;
    }
    if !ended {
        bail!("token stream has no end token");
    }
    Ok(out)
}

/// What a source operand does to the value it reads. TowerHeart
/// `shader::SourceModifier`.
pub mod source_modifier {
    pub const NONE: u32 = 0;
    pub const NEGATE: u32 = 1;
    pub const BIAS: u32 = 2;
    pub const BIAS_NEGATE: u32 = 3;
    pub const SIGN: u32 = 4;
    pub const SIGN_NEGATE: u32 = 5;
    pub const COMPLEMENT: u32 = 6;
    pub const X2: u32 = 7;
    pub const X2_NEGATE: u32 = 8;
    pub const DIVIDE_BY_Z: u32 = 9;
    pub const DIVIDE_BY_W: u32 = 10;
    pub const ABS: u32 = 11;
    pub const ABS_NEGATE: u32 = 12;
    pub const NOT: u32 = 13;

    pub fn name(value: u32) -> &'static str {
        match value {
            NONE => "none",
            NEGATE => "negate",
            BIAS => "bias",
            BIAS_NEGATE => "biasNegate",
            SIGN => "bx2",
            SIGN_NEGATE => "bx2Negate",
            COMPLEMENT => "complement",
            X2 => "x2",
            X2_NEGATE => "x2Negate",
            DIVIDE_BY_Z => "divideByZ",
            DIVIDE_BY_W => "divideByW",
            ABS => "abs",
            ABS_NEGATE => "absNegate",
            NOT => "not",
            _ => "?",
        }
    }

    pub fn prefix(value: u32) -> &'static str {
        match value {
            NEGATE | BIAS_NEGATE | SIGN_NEGATE | X2_NEGATE | ABS_NEGATE => "-",
            COMPLEMENT => "1-",
            NOT => "!",
            _ => "",
        }
    }

    pub fn suffix(value: u32) -> &'static str {
        match value {
            BIAS | BIAS_NEGATE => "_bias",
            SIGN | SIGN_NEGATE => "_bx2",
            X2 | X2_NEGATE => "_x2",
            DIVIDE_BY_Z => "_dz",
            DIVIDE_BY_W => "_dw",
            ABS | ABS_NEGATE => "_abs",
            _ => "",
        }
    }
}

pub fn comparison_name(value: u32) -> &'static str {
    match value {
        0 => "",
        1 => "_gt",
        2 => "_eq",
        3 => "_ge",
        4 => "_lt",
        5 => "_ne",
        6 => "_le",
        _ => "",
    }
}

/// Nine significant digits with an exponent of at least three, as DirectX
/// assembly spells a constant.
pub fn float_text(value: f32) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let exp10 = value.abs().log10().floor() as i32;
    if (-4..9).contains(&exp10) {
        let decimals = (8 - exp10).max(0) as usize;
        let text = format!("{:.*}", decimals, value as f64);
        return text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    let raw = format!("{:.8e}", value as f64);
    let (mantissa, exponent) = raw.split_once('e').unwrap_or((&raw, "0"));
    let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
    let exp: i32 = exponent.parse().unwrap_or(0);
    format!(
        "{}e{}{:02}",
        mantissa,
        if exp < 0 { '-' } else { '+' },
        exp.abs()
    )
}

/// One operand of a disassembled instruction.
#[derive(Debug, Clone, PartialEq)]
pub struct Operand {
    pub register_type: u32,
    pub index: u16,
    pub stage: ShaderStage,
    pub destination: bool,
    pub write_mask: u8,
    pub swizzle: [u8; 4],
    pub modifier: u32,
    pub relative: bool,
    pub relative_type: u32,
    pub relative_index: u16,
    pub relative_component: u8,
}

impl Default for Operand {
    fn default() -> Self {
        Self {
            register_type: 0,
            index: 0,
            stage: ShaderStage::Vertex,
            destination: false,
            write_mask: 0xF,
            swizzle: [0, 1, 2, 3],
            modifier: 0,
            relative: false,
            relative_type: 3,
            relative_index: 0,
            relative_component: 0,
        }
    }
}

impl Operand {
    pub fn text(&self) -> String {
        let mut out = String::from(if self.destination {
            ""
        } else {
            source_modifier::prefix(self.modifier)
        });
        out.push_str(&register_name(self.register_type, self.index, self.stage));
        if self.relative {
            out.push('[');
            if self.relative_type == 15 {
                out.push_str("aL");
            } else {
                out.push_str(&format!(
                    "a{}.{}",
                    self.relative_index,
                    component_name(self.relative_component)
                ));
            }
            out.push(']');
        }
        if !self.destination {
            out.push_str(source_modifier::suffix(self.modifier));
            if self.swizzle != [0, 1, 2, 3] {
                out.push('.');
                if self.swizzle[0] == self.swizzle[1]
                    && self.swizzle[1] == self.swizzle[2]
                    && self.swizzle[2] == self.swizzle[3]
                {
                    out.push_str(component_name(self.swizzle[0]));
                } else {
                    for component in self.swizzle {
                        out.push_str(component_name(component));
                    }
                }
            }
        } else if self.write_mask != 0xF && self.write_mask != 0 {
            out.push('.');
            for index in 0..4 {
                if self.write_mask & (1 << index) != 0 {
                    out.push_str(component_name(index));
                }
            }
        }
        out
    }
}

/// One disassembled instruction.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Instruction {
    pub opcode: u16,
    pub name: String,
    pub saturate: bool,
    pub partial_precision: bool,
    pub centroid: bool,
    pub comparison: u32,
    pub operands: Vec<Operand>,
    pub constants: Vec<f32>,
    pub integers: Vec<i32>,
    pub input: Option<InputDeclaration>,
    pub sampler: Option<SamplerKind>,
    pub predicate: Option<Operand>,
}

impl Instruction {
    pub fn text(&self) -> String {
        let mut out = String::new();
        if let Some(predicate) = &self.predicate {
            out.push_str(&format!("({}) ", predicate.text()));
        }
        out.push_str(&self.name);
        let mut first = true;
        let mut separate = |out: &mut String| {
            out.push_str(if first { " " } else { ", " });
            first = false;
        };
        for operand in &self.operands {
            separate(&mut out);
            out.push_str(&operand.text());
        }
        for value in &self.constants {
            separate(&mut out);
            out.push_str(&float_text(*value));
        }
        for value in &self.integers {
            separate(&mut out);
            if self.opcode == 47 {
                out.push_str(if *value != 0 { "true" } else { "false" });
            } else {
                out.push_str(&value.to_string());
            }
        }
        out
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Disassembly {
    pub stage: ShaderStage,
    pub major: u8,
    pub minor: u8,
    pub instructions: Vec<Instruction>,
}

impl Disassembly {
    pub fn profile(&self) -> String {
        let prefix = match self.stage {
            ShaderStage::Vertex => "vs",
            ShaderStage::Pixel => "ps",
        };
        format!("{}_{}_{}", prefix, self.major, self.minor)
    }

    pub fn text(&self) -> String {
        let mut out = format!("{}\n", self.profile());
        for instruction in &self.instructions {
            out.push_str(&instruction.text());
            out.push('\n');
        }
        out
    }
}

fn read_operand(
    tokens: &[u8],
    at: &mut usize,
    destination: bool,
    major: u8,
    stage: ShaderStage,
    modifiers: Option<&mut u8>,
) -> Result<Operand> {
    let token = u32_at(tokens, *at)?;
    *at += 4;
    let mut operand = Operand {
        register_type: register_type_of(token),
        index: (token & 0x7FF) as u16,
        stage,
        destination,
        ..Default::default()
    };
    operand.relative = (token >> 13) & 1 != 0;
    if destination {
        operand.write_mask = ((token >> 16) & 0xF) as u8;
        if let Some(modifiers) = modifiers {
            *modifiers = ((token >> 20) & 0xF) as u8;
        }
    } else {
        for (index, component) in operand.swizzle.iter_mut().enumerate() {
            *component = ((token >> (16 + index * 2)) & 3) as u8;
        }
        operand.modifier = (token >> 24) & 0xF;
    }
    if operand.relative && major >= 2 {
        let address = u32_at(tokens, *at)?;
        *at += 4;
        operand.relative_type = register_type_of(address);
        operand.relative_index = (address & 0x7FF) as u16;
        operand.relative_component = ((address >> 16) & 3) as u8;
    }
    Ok(operand)
}

fn f32_at(data: &[u8], at: usize) -> Result<f32> {
    let bytes = data
        .get(at..at + 4)
        .ok_or_else(|| anyhow!("token stream ends inside a token"))?;
    Ok(f32::from_le_bytes(bytes.try_into()?))
}

/// Read every instruction of a token stream. Comments (including CTAB) are
/// skipped. TowerHeart `shader::disassemble`.
pub fn disassemble(tokens: &[u8]) -> Result<Disassembly> {
    if tokens.len() < 8 || !tokens.len().is_multiple_of(4) {
        bail!("a token stream holds whole tokens and at least a version and an end");
    }
    let version = u32_at(tokens, 0)?;
    let kind = (version >> 16) as u16;
    if kind != 0xFFFE && kind != 0xFFFF {
        bail!("not a shader token stream: no version token in front");
    }
    let mut out = Disassembly {
        stage: if kind == 0xFFFE {
            ShaderStage::Vertex
        } else {
            ShaderStage::Pixel
        },
        major: ((version >> 8) & 0xFF) as u8,
        minor: (version & 0xFF) as u8,
        instructions: Vec::new(),
    };
    let mut at = 4usize;
    let mut ended = false;
    while at + 4 <= tokens.len() {
        let token = u32_at(tokens, at)?;
        at += 4;
        if token == 0x0000_FFFF {
            ended = true;
            break;
        }
        let opcode = (token & 0xFFFF) as u16;
        if opcode == 0xFFFE {
            let length = ((token >> 16) & 0x7FFF) as usize * 4;
            if at + length > tokens.len() {
                bail!("comment block runs past the end of the token stream");
            }
            at += length;
            continue;
        }
        let mut parameters = ((token >> 24) & 0xF) as usize;
        if out.major < 2 {
            parameters = 0;
            while at + parameters * 4 + 4 <= tokens.len()
                && (u32_at(tokens, at + parameters * 4)? & 0x8000_0000) != 0
            {
                parameters += 1;
            }
        }
        let end = at + parameters * 4;
        if end > tokens.len() {
            bail!("instruction runs past the end of the token stream");
        }
        let mut instruction = Instruction {
            opcode,
            name: opcode_name(opcode).to_string(),
            comparison: (token >> 16) & 7,
            ..Default::default()
        };
        if matches!(opcode, 41 | 45 | 94) {
            instruction
                .name
                .push_str(comparison_name(instruction.comparison));
        } else if opcode == 66 {
            instruction.name.push_str(texture_load_suffix(token));
        }
        let predicated = (token >> 28) & 1 != 0;
        let mut modifiers = 0u8;
        if opcode == 31 && parameters >= 2 {
            let usage = u32_at(tokens, at)?;
            at += 4;
            let destination = read_operand(
                tokens,
                &mut at,
                true,
                out.major,
                out.stage,
                Some(&mut modifiers),
            )?;
            if destination.register_type == 10 {
                instruction.sampler = Some(sampler_kind_from((usage >> 27) & 0xF));
                instruction.name.push_str(&format!(
                    "_{}",
                    sampler_kind_word(instruction.sampler.unwrap())
                ));
            } else if out.stage == ShaderStage::Vertex || out.major >= 3 {
                let input = InputDeclaration {
                    usage: input_usage_from(usage & 0x1F),
                    usage_index: ((usage >> 16) & 0xF) as u8,
                    register_index: destination.index,
                };
                instruction
                    .name
                    .push_str(&format!("_{}", input_usage_name(input.usage)));
                if input.usage_index != 0 {
                    instruction.name.push_str(&input.usage_index.to_string());
                }
                instruction.input = Some(input);
            }
            instruction.operands.push(destination);
        } else if matches!(opcode, 81 | 48 | 47) {
            let mut destination = read_operand(
                tokens,
                &mut at,
                true,
                out.major,
                out.stage,
                Some(&mut modifiers),
            )?;
            destination.write_mask = 0xF;
            instruction.operands.push(destination);
            while at < end {
                let value = u32_at(tokens, at)?;
                at += 4;
                if opcode == 81 {
                    instruction.constants.push(f32_at(tokens, at - 4)?);
                } else {
                    instruction.integers.push(value as i32);
                }
            }
        } else if parameters > 0 {
            if writes_result(opcode) {
                instruction.operands.push(read_operand(
                    tokens,
                    &mut at,
                    true,
                    out.major,
                    out.stage,
                    Some(&mut modifiers),
                )?);
            }
            if predicated && at < end {
                instruction.predicate = Some(read_operand(
                    tokens, &mut at, false, out.major, out.stage, None,
                )?);
            }
            while at < end {
                instruction.operands.push(read_operand(
                    tokens, &mut at, false, out.major, out.stage, None,
                )?);
            }
        }
        instruction.saturate = modifiers & 1 != 0;
        instruction.partial_precision = modifiers & 2 != 0;
        instruction.centroid = modifiers & 4 != 0;
        if instruction.saturate {
            instruction.name.push_str("_sat");
        }
        if instruction.partial_precision {
            instruction.name.push_str("_pp");
        }
        if instruction.centroid {
            instruction.name.push_str("_centroid");
        }
        at = end;
        out.instructions.push(instruction);
    }
    if !ended {
        bail!("token stream has no end token");
    }
    Ok(out)
}

fn sampler_kind_word(kind: SamplerKind) -> &'static str {
    match kind {
        SamplerKind::Plane => "2d",
        SamplerKind::Cube => "cube",
        SamplerKind::Volume => "volume",
        SamplerKind::Unknown => "unknown",
    }
}

/// Header of the big-endian console build of a shader. TowerHeart
/// `shader::ConsoleHeader`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConsoleHeader {
    pub magic: u32,
    pub first_part: u32,
    pub second_part: u32,
    pub reserved: u32,
}

impl ConsoleHeader {
    pub const SIZE: usize = 16;
    pub const VERTEX_MAGIC: u32 = 0x102A_1101;
    pub const PIXEL_MAGIC: u32 = 0x102A_1100;

    pub fn from_big_endian(data: &[u8]) -> Result<Self> {
        if data.len() < Self::SIZE {
            bail!("console shader header is shorter than 16 bytes");
        }
        let word = |index: usize| {
            u32::from_be_bytes(
                data[index * 4..index * 4 + 4]
                    .try_into()
                    .expect("checked length"),
            )
        };
        Ok(Self {
            magic: word(0),
            first_part: word(1),
            second_part: word(2),
            reserved: word(3),
        })
    }

    pub fn consistent(&self, stage: ShaderStage, blob_size: usize) -> bool {
        let expected = match stage {
            ShaderStage::Vertex => Self::VERTEX_MAGIC,
            ShaderStage::Pixel => Self::PIXEL_MAGIC,
        };
        self.magic == expected
            && self.reserved == 0
            && self.first_part as usize + self.second_part as usize == blob_size
            && blob_size >= Self::SIZE
    }
}

/// D3D9 opcode spelling. TowerHeart `shader` disassembler `opcodeName`.
pub fn opcode_name(opcode: u16) -> &'static str {
    match opcode {
        0 => "nop",
        1 => "mov",
        2 => "add",
        3 => "sub",
        4 => "mad",
        5 => "mul",
        6 => "rcp",
        7 => "rsq",
        8 => "dp3",
        9 => "dp4",
        10 => "min",
        11 => "max",
        12 => "slt",
        13 => "sge",
        14 => "exp",
        15 => "log",
        16 => "lit",
        17 => "dst",
        18 => "lrp",
        19 => "frc",
        20 => "m4x4",
        21 => "m4x3",
        22 => "m3x4",
        23 => "m3x3",
        24 => "m3x2",
        25 => "call",
        26 => "callnz",
        27 => "loop",
        28 => "ret",
        29 => "endloop",
        30 => "label",
        31 => "dcl",
        32 => "pow",
        33 => "crs",
        34 => "sgn",
        35 => "abs",
        36 => "nrm",
        37 => "sincos",
        38 => "rep",
        39 => "endrep",
        40 | 41 => "if",
        42 => "else",
        43 => "endif",
        44 | 45 => "break",
        46 => "mova",
        47 => "defb",
        48 => "defi",
        64 => "texcoord",
        65 => "texkill",
        66 => "texld",
        67 => "texbem",
        68 => "texbeml",
        69 => "texreg2ar",
        70 => "texreg2gb",
        71 => "texm3x2pad",
        72 => "texm3x2tex",
        73 => "texm3x3pad",
        74 => "texm3x3tex",
        75 => "reserved0",
        76 => "texm3x3spec",
        77 => "texm3x3vspec",
        78 => "expp",
        79 => "logp",
        80 => "cnd",
        81 => "def",
        82 => "texreg2rgb",
        83 => "texdp3tex",
        84 => "texm3x2depth",
        85 => "texdp3",
        86 => "texm3x3",
        87 => "texdepth",
        88 => "cmp",
        89 => "bem",
        90 => "dp2add",
        91 => "dsx",
        92 => "dsy",
        93 => "texldd",
        94 => "setp",
        95 => "texldl",
        96 => "breakp",
        _ => "?",
    }
}

/// Register file names of D3D9 operand tokens.
pub fn register_type_name(kind: u32) -> &'static str {
    match kind {
        0 => "temp",
        1 => "input",
        2 => "const",
        3 => "address",
        4 => "rasterOut",
        5 => "attributeOut",
        6 => "textureOut",
        7 => "constInt",
        8 => "colorOut",
        9 => "depthOut",
        10 => "sampler",
        11 => "const2",
        12 => "const3",
        13 => "const4",
        14 => "constBool",
        15 => "loop",
        16 => "tempFloat16",
        17 => "misc",
        18 => "label",
        19 => "predicate",
        _ => "?",
    }
}

/// Text of a register token: `r#`, `v#`, `c#`, `oPos`, `s#`, etc.
pub fn register_name(kind: u32, index: u16, stage: ShaderStage) -> String {
    match kind {
        0 => format!("r{index}"),
        1 => format!("v{index}"),
        2 => format!("c{index}"),
        3 => {
            if stage == ShaderStage::Pixel {
                format!("t{index}")
            } else {
                format!("a{index}")
            }
        }
        4 => match index {
            0 => "oPos".into(),
            1 => "oFog".into(),
            _ => "oPts".into(),
        },
        5 => format!("oD{index}"),
        6 => format!("oT{index}"),
        7 => format!("i{index}"),
        8 => format!("oC{index}"),
        9 => "oDepth".into(),
        10 => format!("s{index}"),
        11 => format!("c{}", index as u32 + 2048),
        12 => format!("c{}", index as u32 + 4096),
        13 => format!("c{}", index as u32 + 6144),
        14 => format!("b{index}"),
        15 => "aL".into(),
        16 => format!("h{index}"),
        17 => {
            if index == 0 {
                "vPos".into()
            } else {
                "vFace".into()
            }
        }
        18 => format!("l{index}"),
        19 => format!("p{index}"),
        _ => "?".into(),
    }
}

/// Whether the first parameter of an opcode writes a result.
pub fn writes_result(opcode: u16) -> bool {
    !matches!(
        opcode,
        0 | 25 | 26 | 28 | 29 | 30 | 38 | 39 | 40 | 41 | 42 | 43 | 44 | 45 | 96
    )
}

/// Suffix of a `texld` token: `p` divides by w, `b` biases the mip level.
pub fn texture_load_suffix(token: u32) -> &'static str {
    match (token >> 16) & 0xFF {
        1 => "p",
        2 => "b",
        _ => "",
    }
}

pub fn component_name(component: u8) -> &'static str {
    match component & 3 {
        0 => "x",
        1 => "y",
        2 => "z",
        _ => "w",
    }
}

#[cfg(test)]
mod towerheart_shader_names_tests {
    use super::*;

    #[test]
    fn disassembler_names_match_towerheart() {
        assert_eq!(opcode_name(1), "mov");
        assert_eq!(opcode_name(31), "dcl");
        assert_eq!(opcode_name(66), "texld");
        assert_eq!(opcode_name(200), "?");
        assert_eq!(register_type_name(10), "sampler");
        assert_eq!(register_name(1, 5, ShaderStage::Vertex), "v5");
        assert_eq!(register_name(3, 2, ShaderStage::Pixel), "t2");
        assert_eq!(register_name(4, 0, ShaderStage::Vertex), "oPos");
        assert!(!writes_result(0)); // nop
        assert!(!writes_result(30)); // label
        assert!(writes_result(31)); // dcl is not in TowerHeart writesResult's list
        assert!(writes_result(1));
        assert_eq!(texture_load_suffix(1 << 16), "p");
        assert_eq!(component_name(3), "w");
    }

    #[test]
    fn console_header_consistency() {
        let mut blob = Vec::new();
        for word in [
            ConsoleHeader::VERTEX_MAGIC,
            16, // first part
            4,  // second part
            0,  // reserved
        ] {
            blob.extend_from_slice(&word.to_be_bytes());
        }
        blob.extend_from_slice(&[0u8; 4]);
        let header = ConsoleHeader::from_big_endian(&blob).unwrap();
        assert!(header.consistent(ShaderStage::Vertex, blob.len()));
        assert!(!header.consistent(ShaderStage::Pixel, blob.len()));
        assert!(!header.consistent(ShaderStage::Vertex, 24));
        assert!(ConsoleHeader::from_big_endian(&[0u8; 8]).is_err());
    }

    #[test]
    fn record_classes_and_names_match_towerheart() {
        assert!(is_program(VERTEX_SHADER_CLASS));
        assert!(is_program(PIXEL_SHADER_CLASS));
        assert!(!is_program(SHADER_INCLUDE_CLASS));
        assert!(is_include(SHADER_INCLUDE_CLASS));
        assert_eq!(stage_name(ShaderStage::Vertex), "vertex");
        assert_eq!(register_set_name(RegisterSet::Sampler), "sampler");
        assert_eq!(
            parameter_class_name(ParameterClass::MatrixRows),
            "matrixRows"
        );
        assert_eq!(
            parameter_type_name(ParameterType::TextureCube),
            "textureCUBE"
        );
        assert_eq!(input_usage_name(InputUsage::PointSize), "psize");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        InputUsage, SamplerKind, ShaderStage, disassemble, parse_constant_table,
        parse_shader_bytecode, sampler_kind_name, sanitize_hlsl_for_fxc,
    };

    #[test]
    fn collapses_a_single_member_struct_array() {
        let src = "struct struct1\n{\n float3 Dir;\n float4 Color;\n};\n\
                   float4 FogValues : register(c8);\n\
                   struct1 DL[4] : register(c2);\n\
                   float3 t = DL[0].Dir + DL[2].Dir + FogValues.xyz;\n";
        let out = sanitize_hlsl_for_fxc(src);
        assert!(out.contains("float3 DL[4] : register(c2);"));
        assert!(out.contains("DL[0] + DL[2]"));
        assert!(!out.contains("struct1"));
        assert!(out.contains("float4 FogValues : register(c8);"));
    }

    #[test]
    fn internal_hlsl_uses_element_50_and_keeps_the_real_name() {
        use crate::engine::assets::build_typed_container;
        use crate::engine::format::write_length_prefixed_string;
        let source = b"struct TLight { float3 Dir; };\r\n";
        let mut source_element = (source.len() as u32).to_le_bytes().to_vec();
        source_element.extend_from_slice(source);
        let chunk = build_typed_container(
            0x0041_00BB,
            &[
                (20, write_length_prefixed_string("[SHADERS]VS\\0")),
                (21, write_length_prefixed_string("VSTypes")),
                (50, source_element),
                (19, vec![0xff; 4]),
                (1, vec![0]),
            ],
        );
        let (bytes, kind, name) = super::export_shader(&chunk).unwrap();
        assert_eq!(kind, super::ShaderType::InternalHLSL);
        assert_eq!(name, "VSTypes");
        assert_eq!(bytes, source);
    }

    #[test]
    fn keeps_structs_with_several_used_members() {
        let src = "struct struct2\n{\n float4 Color;\n float3 Pos;\n};\n\
                   struct2 PL[5] : register(c21);\n\
                   float3 x = PL[0].Pos + PL[1].Color.xyz;\n";
        let out = sanitize_hlsl_for_fxc(src);
        assert!(out.contains("struct2 PL[5] : register(c21);"));
        assert!(out.contains("PL[0].Pos"));
        assert!(out.contains("PL[1].Color"));
    }

    #[test]
    fn parses_constant_table() {
        let mut table = vec![0u8; 96];
        let put32 = |at: usize, value: u32, buf: &mut Vec<u8>| {
            buf[at..at + 4].copy_from_slice(&value.to_le_bytes());
        };
        let put16 = |at: usize, value: u16, buf: &mut Vec<u8>| {
            buf[at..at + 2].copy_from_slice(&value.to_le_bytes());
        };
        put32(0, 28, &mut table);
        put32(4, 28, &mut table); // creator
        put32(8, 0xFFFE0200, &mut table);
        put32(12, 1, &mut table); // one constant
        put32(16, 44, &mut table); // info offset
        put32(20, 8, &mut table); // row-major
        put32(24, 36, &mut table); // target
        table[28..36].copy_from_slice(b"creator\0");
        table[36..43].copy_from_slice(b"vs_2_0\0");
        put32(44, 64, &mut table); // name
        put16(48, 2, &mut table); // Float4
        put16(50, 19, &mut table);
        put16(52, 1, &mut table);
        put32(56, 72, &mut table); // type info
        put32(60, 0, &mut table); // no default
        table[64..70].copy_from_slice(b"Light\0");
        put16(72, 1, &mut table); // Vector
        put16(74, 3, &mut table); // Float
        put16(76, 1, &mut table); // rows
        put16(78, 3, &mut table); // columns
        put16(80, 1, &mut table); // elements
        let parsed = parse_constant_table(&table).unwrap();
        assert_eq!(parsed.target, "vs_2_0");
        assert_eq!(parsed.creator, "creator");
        assert_eq!(parsed.version, 0xFFFE0200);
        let constant = parsed.find("Light").unwrap();
        assert_eq!(constant.register_set, 2);
        assert_eq!(constant.register_index, 19);
        assert_eq!(constant.type_.parameter_type, 3);
        assert_eq!(constant.type_.columns, 3);
    }

    #[test]
    fn parses_shader_token_stream() {
        let mut tokens = Vec::new();
        tokens.extend_from_slice(&0xFFFE0200u32.to_le_bytes()); // vs_2_0
        tokens.extend_from_slice(&0u32.to_le_bytes()); // opcode 0, no parameters
        tokens.extend_from_slice(&66u32.to_le_bytes()); // texld, no parameters
        tokens.extend_from_slice(&0x0000_FFFFu32.to_le_bytes()); // end
        let code = parse_shader_bytecode(&tokens).unwrap();
        assert_eq!(code.stage, ShaderStage::Vertex);
        assert_eq!(code.profile(), "vs_2_0");
        assert_eq!(code.instructions, 2);
        assert_eq!(code.texture_loads, 1);
        assert!(parse_shader_bytecode(&[0u8; 8]).is_err());
    }

    #[test]
    fn parses_dcl_declarations() {
        let mut tokens = Vec::new();
        tokens.extend_from_slice(&0xFFFE0200u32.to_le_bytes());
        tokens.extend_from_slice(&(31u32 | (2 << 24)).to_le_bytes()); // dcl, 2 params
        tokens.extend_from_slice(&0u32.to_le_bytes()); // position, usage index 0
        tokens.extend_from_slice(&(0x1000_0000u32 | 5).to_le_bytes()); // input v5
        tokens.extend_from_slice(&(31u32 | (2 << 24)).to_le_bytes()); // dcl, 2 params
        tokens.extend_from_slice(&(3u32 << 27).to_le_bytes()); // cube
        let target = ((10u32 & 7) << 28) | (((10u32 >> 3) & 3) << 11) | 2;
        tokens.extend_from_slice(&target.to_le_bytes()); // sampler s2
        tokens.extend_from_slice(&0x0000_FFFFu32.to_le_bytes());
        let code = parse_shader_bytecode(&tokens).unwrap();
        assert_eq!(code.instructions, 0);
        assert_eq!(code.inputs.len(), 1);
        assert_eq!(code.inputs[0].usage, InputUsage::Position);
        assert_eq!(code.inputs[0].register_index, 5);
        assert!(code.declares_input(InputUsage::Position));
        assert_eq!(code.samplers.len(), 1);
        assert_eq!(code.samplers[0].kind, SamplerKind::Cube);
        assert_eq!(code.samplers[0].register_index, 2);
        assert_eq!(sampler_kind_name(SamplerKind::Cube), "cube");
    }

    #[test]
    fn disassembles_instructions_to_assembly_text() {
        let mut tokens = Vec::new();
        tokens.extend_from_slice(&0xFFFE0200u32.to_le_bytes()); // vs_2_0
        tokens.extend_from_slice(&(1u32 | (2 << 24)).to_le_bytes()); // mov, dest + source
        tokens.extend_from_slice(&(0xFu32 << 16).to_le_bytes()); // destination r0, full mask
        let source = (1u32 << 28) | 1 | (1 << 18) | (2 << 20) | (3 << 22); // v1, xyz swizzle identity
        tokens.extend_from_slice(&source.to_le_bytes());
        tokens.extend_from_slice(&(81u32 | (5 << 24)).to_le_bytes()); // def, 4 constants
        tokens.extend_from_slice(&((2u32 << 28) | (0xF << 16)).to_le_bytes()); // c0
        for value in [1.0f32, 2.0, 3.0, 4.0] {
            tokens.extend_from_slice(&value.to_le_bytes());
        }
        tokens.extend_from_slice(&0x0000_FFFFu32.to_le_bytes());
        let listing = disassemble(&tokens).unwrap();
        assert_eq!(listing.profile(), "vs_2_0");
        assert_eq!(listing.instructions.len(), 2);
        assert_eq!(listing.instructions[0].text(), "mov r0, v1");
        assert_eq!(listing.instructions[1].text(), "def c0, 1, 2, 3, 4");
        assert!(listing.text().contains("vs_2_0\nmov r0, v1\n"));
    }
}
