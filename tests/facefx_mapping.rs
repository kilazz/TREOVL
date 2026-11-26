use treovl_core::engine::assets::media::facefx_mapping::FACEFX_RIG_MAPPINGS;

#[test]
fn all_generated_facefx_rigs_are_embedded() {
    let rigs: Vec<&str> = FACEFX_RIG_MAPPINGS
        .iter()
        .map(|m| m.rig.as_str())
        .collect();
    assert!(
        rigs.contains(&"minionmaster"),
        "minionmaster mapping is missing"
    );
    assert!(rigs.contains(&"scarecrow"), "scarecrow mapping is missing");
    assert!(rigs.contains(&"expansion"), "expansion mapping is missing");
    for m in FACEFX_RIG_MAPPINGS.iter() {
        assert!(!m.rest_bones.is_empty(), "{} has no rest bones", m.rig);
        assert!(!m.mappings.is_empty(), "{} has no curve mappings", m.rig);
    }
}
