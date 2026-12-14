use super::{
    FLAT_SHADER_SRC, SHADER_SRC, SKY_SHADER_SRC, SceneUniform, TERRAIN_BAKE_SRC,
    TERRAIN_SHADER_SRC, WATER_SHADER_SRC,
};
fn validate(src: &str, name: &str) {
    let module = wgpu::naga::front::wgsl::parse_str(src)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{name}: {e:?}"));
}

/// WGSL structs must declare `inv_view_proj` between point colors and the
/// lightmap controls, otherwise the sliders write into the wrong bytes.
/// The environment tail (lights, ambient, fog) follows the tile controls.
#[test]
fn scene_uniform_lightmap_layout() {
    assert_eq!(std::mem::offset_of!(SceneUniform, inv_view_proj), 544);
    assert_eq!(std::mem::offset_of!(SceneUniform, lightmap_uv), 608);
    assert_eq!(std::mem::offset_of!(SceneUniform, lightmap_extra), 624);
    assert_eq!(std::mem::offset_of!(SceneUniform, light0_dir), 704);
    assert_eq!(std::mem::offset_of!(SceneUniform, sky), 816);
    assert_eq!(std::mem::offset_of!(SceneUniform, sun), 1456);
    assert_eq!(std::mem::offset_of!(SceneUniform, terrain_grid), 1488);
    assert_eq!(std::mem::size_of::<SceneUniform>(), 1504);
}

#[test]
fn mesh_shaders_are_valid_wgsl() {
    validate(SHADER_SRC, "mesh.wgsl");
    validate(FLAT_SHADER_SRC, "mesh_flat.wgsl");
    validate(TERRAIN_SHADER_SRC, "terrain.wgsl");
    validate(TERRAIN_BAKE_SRC, "terrain_bake.wgsl");
    validate(SKY_SHADER_SRC, "sky.wgsl");
    validate(WATER_SHADER_SRC, "water.wgsl");
}
