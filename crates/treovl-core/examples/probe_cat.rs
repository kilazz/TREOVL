use treovl_core::engine::project::{AssetLibrary, normalize_asset_tag};

fn main() {
    let mut args = std::env::args().skip(1);
    let root = std::path::PathBuf::from(args.next().unwrap());
    let key = args.next().unwrap();
    let lib = AssetLibrary::scan(&root).unwrap();
    let catalog = lib.build_object_template_catalog(&[]);
    let norm = normalize_asset_tag(&key);
    println!("key normalized: {norm}");
    println!("in obj_models: {:?}", catalog.obj_models.get(&norm));
    println!(
        "obj_model_parts: {:?}",
        catalog.obj_model_parts.get(&norm).map(|v| v.len())
    );
    if let Some(parts) = catalog.obj_model_parts.get(&norm) {
        for p in parts {
            println!("   {}", p.file_name().unwrap().to_string_lossy());
        }
    }
    println!(
        "resolved_model_parts: {:?}",
        catalog.resolved_model_parts.get(&norm).map(|v| v.len())
    );
    let template_hit = catalog
        .records
        .values()
        .find(|r| r.model_refs.iter().any(|m| normalize_asset_tag(m) == norm));
    println!("used by a template record: {}", template_hit.is_some());
    if let Some(record) = template_hit {
        println!(
            "  record id={} refs={:?}",
            record.global_id, record.model_refs
        );
    }
}
