//! Export a human-readable "named" view of a project without touching storage.
//!
//! Canonical paths are derived from the embedded tag20 address (the same string
//! the engine resolves with stricmp) and tag62 file path. No bytes are changed:
//! `data/`, `project.json` and `baseline.prp` stay byte-exact.
//!
//! Usage: export_named <project_dir>
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use treovl_core::engine::assets::{embedded_name_hint, parse_typed_container};
use treovl_core::engine::assets::sniffer::sniff_asset;
use treovl_core::engine::container::baseline::baseline_chunks;
use treovl_core::engine::format::read_length_prefixed_string;

fn ext_for(kind: treovl_core::engine::assets::sniffer::AssetKind) -> &'static str {
    use treovl_core::engine::assets::sniffer::AssetKind as K;
    match kind {
        K::Vfx => "json",
        K::Event => "json",
        K::Parameter => "json",
        K::Material => "json",
        K::TypedContainer => "json",
        K::Object => "json",
        K::Attachment => "json",
        K::Character => "json",
        K::Projectile => "json",
        K::Mesh => "glb",
        K::Animation => "glb",
        K::Lua => "lua",
        K::Texture => "dds",
        K::Xml => "xml",
        K::Environment => "json",
        K::TerrainPalette => "json",
        K::FaceFx => "json",
        K::Audio => "wav",
        K::UI => "json",
        K::Collision => "clb",
        K::M8ldMap => "map",
        K::UiSprite => "cptx",
        K::Dta => "dta",
        K::VoicePackage => "vpk",
        K::Font => "ttf",
        K::Behavior => "json",
        K::Generic => "bin",
    }
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

struct Addr {
    key: String,       // raw tag20 string, engine's stricmp key
    category: String,  // [15], [SHADERS], ...
    group: String,     // 0, VS, TX, IS, ...
    index: String,     // 1, 64, 17, ...
    file_hint: String, // tag62 path if present
}

fn parse_addr(data: &[u8]) -> Option<Addr> {
    let (_, els) = parse_typed_container(data).ok()?;
    let field = |tag: u32| {
        els.iter()
            .find(|(t, _)| *t == tag)
            .and_then(|(_, p)| read_length_prefixed_string(p))
    };
    let key = field(20)?;
    let (category, tail) = if let Some(rest) = key.strip_prefix('[') {
        let end = rest.find(']')?;
        (format!("[{}]", &rest[..end]), rest[end + 1..].trim_start_matches('\\').to_string())
    } else {
        ("[MISC]".to_string(), key.clone())
    };
    let parts: Vec<&str> = tail.split('\\').collect();
    let group = parts.first().map(|s| s.to_string()).unwrap_or_default();
    let index = parts.get(1).map(|s| s.to_string()).unwrap_or_default();
    Some(Addr {
        key,
        category,
        group,
        index,
        file_hint: field(62).unwrap_or_default(),
    })
}

fn parent_of(lp: &str) -> String {
    let mut p: Vec<&str> = lp.split('/').collect();
    p.pop();
    p.join("/")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: export_named <project_dir>");
        std::process::exit(2);
    }
    let project = Path::new(&args[1]);
    let chunks = baseline_chunks(project);
    let mut name_by_path: HashMap<String, String> = HashMap::new();
    for (_, bytes, lp) in &chunks {
        if let Some(n) = embedded_name_hint(bytes) {
            name_by_path.insert(lp.clone(), n);
        }
    }
    // sibling name per parent path (first named child wins)
    let mut sibling: HashMap<String, String> = HashMap::new();
    for (lp, n) in &name_by_path {
        sibling.entry(parent_of(lp)).or_insert_with(|| n.clone());
    }

    let mut map: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut stats: BTreeMap<&str, usize> = BTreeMap::new();

    for (name, bytes, lp) in &chunks {
        let hint = embedded_name_hint(bytes);
        let addr = parse_addr(bytes);
        let sniffed = sniff_asset(bytes, name.trim_end_matches(".bin"));
        let ext = ext_for(sniffed.kind);

        // canonical path, as close to the original layout as possible
        let (canonical, source): (String, &str) = if let Some(ref a) = addr {
            if !a.file_hint.is_empty() {
                // original file path, e.g. "VS\Overlord_PL4.fva"
                let p = a.file_hint.replace('\\', "/");
                (format!("{}/{}", a.category.trim_matches(&['[', ']'][..]), p), "tag62")
            } else {
                let label = sanitize(hint.as_deref().unwrap_or("resource"));
                let p = if a.index.is_empty() {
                    format!("{}/{}_{}.{}", a.category.trim_matches(&['[', ']'][..]), sanitize(&a.group), label, ext)
                } else {
                    format!("{}/{}/{}_{}.{}", a.category.trim_matches(&['[', ']'][..]), sanitize(&a.group), sanitize(&a.index), label, ext)
                };
                (p, "tag20")
            }
        } else if let Some(sib) = sibling.get(&parent_of(lp)) {
            let leaf_id = lp.rsplit('/').next().unwrap_or("0");
            (format!("_fields/{}/field_{}.{}", sanitize(sib), leaf_id, ext), "sibling")
        } else {
            (format!("_structural/{}.{}", name.trim_end_matches(".bin"), ext), "structural")
        };

        // de-duplicate canonical paths while keeping the first one stable
        let count = used.entry(canonical.clone()).or_insert(0);
        *count += 1;
        let final_path = if *count == 1 {
            canonical.clone()
        } else {
            canonical.replacen(&format!(".{}", ext), &format!("__{}.{}", *count, ext), 1)
        };

        map.insert(final_path.clone(), serde_json::json!({
            "chunk": name,
            "leaf_path": lp,
            "key": addr.as_ref().map(|a| a.key.clone()).unwrap_or_default(),
            "category": addr.as_ref().map(|a| a.category.clone()).unwrap_or_default(),
            "source": source,
            "name": hint.unwrap_or_default(),
            "kind": sniffed.kind_name,
        }));
        *stats.entry(source).or_default() += 1;
    }

    let map_path = project.join("named_map.json");
    std::fs::write(
        &map_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "entries": map,
        }))
        .expect("serialize map"),
    )
    .expect("write named_map.json");

    println!("mapped {} leaves", chunks.len());
    for (k, v) in &stats {
        println!("  {k}: {v}");
    }
    println!("map: {}", map_path.display());
}
