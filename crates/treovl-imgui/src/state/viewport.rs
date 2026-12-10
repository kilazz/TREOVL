//! Viewport settings, grouped so the former 60-field struct stays readable.
//!
//! All boolean toggles live in `ViewportFlags`; `ViewportSettings` derefs to
//! them, so existing `vp.show_grid` / `vp.skinning` call sites keep working.

use std::ops::{Deref, DerefMut};

/// All on/off toggles of the viewport and object editor.
#[derive(Clone)]
#[allow(dead_code)]
pub struct ViewportFlags {
    pub show_floor: bool,
    pub show_axes: bool,
    pub show_grid: bool,
    pub show_stats: bool,
    pub show_bones: bool,
    pub wireframe: bool,
    pub xray: bool,
    pub show_gizmos: bool,
    pub gizmo_move: bool,
    pub gizmo_rotate: bool,
    pub gizmo_scale: bool,
    pub skinning: bool,
    pub root_motion: bool,
    pub show_mesh: bool,
    pub show_skeleton: bool,
    pub names: bool,
    pub vertex_labels: bool,
    pub smooth_weights: bool,
    pub skin_debug: bool,
    pub surface_wire: bool,
    pub shadows: bool,
    pub ao: bool,
    /// Show the full NLA track editor instead of the compact timeline.
    pub nla: bool,
    /// Free-camera editor camera: hold RMB to fly/look with WASD; Shift boosts.
    pub free_camera: bool,
    /// Opt-in Outliner filter by the selected character.
    pub character_filter: bool,
    /// Animation/NLA panel visibility (its splitter can collapse it).
    pub anim_visible: bool,
    /// Terminal log visibility (its splitter can collapse it).
    pub log_visible: bool,
}

impl Default for ViewportFlags {
    fn default() -> Self {
        Self {
            show_floor: true,
            show_axes: true,
            show_grid: true,
            show_stats: true,
            show_bones: true,
            wireframe: false,
            xray: false,
            show_gizmos: true,
            gizmo_move: true,
            gizmo_rotate: true,
            gizmo_scale: true,
            skinning: true,
            root_motion: false,
            show_mesh: true,
            show_skeleton: true,
            names: false,
            vertex_labels: false,
            smooth_weights: true,
            skin_debug: false,
            surface_wire: false,
            shadows: true,
            ao: true,
            nla: true,
            free_camera: true,
            character_filter: false,
            anim_visible: true,
            log_visible: true,
        }
    }
}

/// Numeric / enum / string viewport state. Boolean toggles are reachable
/// through `Deref<Target = ViewportFlags>`.
#[derive(Clone)]
#[allow(dead_code)]
pub struct ViewportSettings {
    pub flags: ViewportFlags,
    pub grid_subdiv: i32,
    pub shading: u8, // 0 Studio, 1 MatCap, 2 Flat, 3 Scene Lights
    /// 0 = normal shading, 1.. = inspect an intermediate shading buffer.
    pub debug_view: u8,
    pub color_mode: u8,  // 0 Theme, 1 Object, 2 Random
    pub orientation: u8, // 0 Global, 1 Local, 2 View, 3 Cursor
    pub select_mode: u8, // 0 Select Box, 1 Circle, 2 Lasso
    pub active_tool: u8, // 0 Select, 1 Cursor, 2 Move, 3 Rotate, 4 Scale
    pub selected_object: bool,
    pub view_size: [f32; 2],
    pub view_screen_pos: [f32; 2],
    pub skeleton_target: usize, // 0 Mesh, 1 Rig, 2 Both
    pub props_tab: u8,
    /// Resource explorer kind filter: 0 All, 1 Mesh, 2 Anim, 3 Audio, ...
    pub auto_filter: usize,
    /// Height of the animation/NLA panel, controlled by its top splitter.
    pub animation_height: f32,
    pub fov: f32,
    pub font_scale: f32,
    pub brightness: f32,
    pub ssr_strength: f32,
    /// Shared camera far plane for meshes and whole levels.
    pub far_plane: f32,
    /// Free Camera movement speed (world units per frame).
    pub camera_speed: f32,
    pub light_set: usize,
    pub body_anim: usize,
    pub facefx_anim: usize,
    pub skin_debug_bone: i32, // -1 = all bones
    pub character_preset_name: String,
    pub character_part: Option<usize>,
    /// OMP marker categories hidden by the editor checkboxes. No category is
    /// hidden unless the user checks it here.
    pub hidden_marker_categories: std::collections::BTreeSet<String>,
    /// Object groups (layers) of the loaded level, in file order.
    pub level_groups: Vec<String>,
    /// Object groups hidden by the user. Empty shows every layer.
    pub hidden_groups: std::collections::BTreeSet<String>,
    /// Terrain lightmap editor controls: scale U/V, offset U/V.
    pub lightmap_scale: [f32; 2],
    pub lightmap_offset: [f32; 2],
    /// rotation (degrees), intensity, ambient, flip V.
    pub lightmap_tuning: [f32; 4],
    /// Invert the sampled lightmap luminance (flags bit 1 in lightmap_extra.w).
    pub lightmap_invert: bool,
    /// Dedicated SoilMask/MaskBlend transform: scaleU, scaleV, offU, offV,
    /// rotation(deg), flags (bit 0 flip V, bit 1 invert).
    pub mask_debug: [f32; 6],
    /// TileIndex channel remap: scaleR, scaleG, scaleB, offR, offG, offB.
    pub tile_debug: [f32; 6],
    /// Smoothed frames per second of the whole application.
    pub fps: f32,
    /// Show the FPS / draw-call statistics overlay in the viewport.
    pub show_stats: bool,
    /// Entity being dragged in the viewport (its parts follow the mouse).
    pub level_drag: Option<u32>,
    /// Axis (0..3) grabbed on the gizmo, constraining the drag.
    pub level_drag_axis: Option<u8>,
    /// Last screen angle of the mouse around the gizmo centre (rotation).
    pub level_drag_angle: Option<f32>,
    /// Frustum-cull level parts (off shows every part, for diagnosing).
    pub cull_level: bool,
    /// Opaque textured geometry through the visibility buffer path.
    pub visibility_buffer: bool,
    /// Read the asset library from the game's pack archives instead of an
    /// unpacked `Extract` folder.
    pub asset_source_packs: bool,
}

impl Default for ViewportSettings {
    fn default() -> Self {
        Self {
            flags: ViewportFlags::default(),
            grid_subdiv: 10,
            shading: 0,
            debug_view: 0,
            color_mode: 0,
            orientation: 0,
            select_mode: 0,
            active_tool: 2,
            selected_object: false,
            view_size: [640.0, 480.0],
            view_screen_pos: [0.0; 2],
            skeleton_target: 2,
            props_tab: 0,
            auto_filter: 0,
            animation_height: 288.0,
            fov: 45.0,
            font_scale: 1.0,
            brightness: 1.0,
            ssr_strength: 0.35,
            far_plane: 20_000.0,
            camera_speed: 2.5,
            light_set: 0,
            body_anim: 0,
            facefx_anim: 0,
            skin_debug_bone: -1,
            character_preset_name: "NewCharacter".into(),
            character_part: None,
            hidden_marker_categories: std::collections::BTreeSet::new(),
            level_groups: Vec::new(),
            hidden_groups: std::collections::BTreeSet::new(),
            lightmap_scale: [0.5, 1.0],
            lightmap_offset: [0.25, 0.0],
            lightmap_tuning: [0.0, 0.0, 0.55, 0.0],
            lightmap_invert: false,
            mask_debug: [0.5, 1.0, 0.25, 0.0, 0.0, 0.0],
            tile_debug: [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            fps: 0.0,
            show_stats: true,
            level_drag: None,
            level_drag_axis: None,
            level_drag_angle: None,
            cull_level: true,
            visibility_buffer: false,
            asset_source_packs: false,
        }
    }
}

impl Deref for ViewportSettings {
    type Target = ViewportFlags;

    fn deref(&self) -> &Self::Target {
        &self.flags
    }
}

impl DerefMut for ViewportSettings {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.flags
    }
}
