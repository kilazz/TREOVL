//! Application state, shared types and project loading.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use dear_imgui_rs::Context;
use dear_imgui_winit::WinitPlatform;
use treovl_core::engine::assets::animation::AnimationClip;
use winit::window::Window;

use crate::{actions::chunk_rel_path, i18n, scene, theme, ui::fix_mojibake};
mod actions;
mod viewport;

pub(crate) use actions::{ActionOp, CutsceneOp, EffectOp, GuiAction, QuestField};
pub(crate) use viewport::*;
#[derive(Default)]
pub(crate) struct LogBuffer {
    pub(crate) lines: Vec<String>,
}

impl LogBuffer {
    pub(crate) fn push(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
        if self.lines.len() > 500 {
            self.lines.remove(0);
        }
    }
}

/// How an NLA strip combines with the tracks below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NlaBlend {
    /// Replace the accumulated pose with the strip pose (weighted).
    Replace,
    /// Add the strip's delta on top of the accumulated pose.
    Add,
}

/// One key of a track's influence curve. `time` is in the CLIP's time domain.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InfluenceKey {
    pub(crate) time: f32,
    pub(crate) value: f32,
}

/// One NLA track. A track holds at most one clip strip, positioned on the
/// master timeline by `offset` and played back at `time_scale` speed.
#[derive(Clone)]
pub(crate) struct NlaTrack {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) clip: Option<AnimationClip>,
    /// Influence 0..1.
    pub(crate) weight: f32,
    pub(crate) blend: NlaBlend,
    pub(crate) muted: bool,
    pub(crate) solo: bool,
    /// Loop the clip strip instead of stopping after one playback.
    pub(crate) loop_enabled: bool,
    /// Strip start on the master timeline, in seconds.
    pub(crate) offset: f32,
    /// Playback speed multiplier.
    pub(crate) time_scale: f32,
    pub(crate) fade_in: f32,
    pub(crate) fade_out: f32,
    /// Animated influence. Empty means the constant `weight` is used.
    pub(crate) influence_keys: Vec<InfluenceKey>,
    pub(crate) color: [f32; 4],
}

impl NlaTrack {
    pub(crate) fn new(id: u64, name: &str, color: [f32; 4]) -> Self {
        Self {
            id,
            name: name.to_owned(),
            clip: None,
            weight: 1.0,
            blend: NlaBlend::Replace,
            muted: false,
            solo: false,
            loop_enabled: false,
            offset: 0.0,
            time_scale: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            influence_keys: Vec::new(),
            color,
        }
    }

    pub(crate) fn set_influence_key(&mut self, index: usize, time: f32, value: f32) {
        if let Some(key) = self.influence_keys.get_mut(index) {
            key.time = time.max(0.0);
            key.value = value.clamp(0.0, 1.0);
            self.influence_keys
                .sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }

    pub(crate) fn add_influence_key(&mut self, time: f32, value: f32) {
        self.influence_keys.push(InfluenceKey {
            time: time.max(0.0),
            value: value.clamp(0.0, 1.0),
        });
        self.influence_keys
            .sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    /// Length of this strip on the master timeline.
    pub(crate) fn strip_length(&self) -> f32 {
        self.clip
            .as_ref()
            .map(|c| c.duration_seconds / self.time_scale.max(0.01))
            .unwrap_or(0.0)
    }
}

#[derive(Clone)]
pub(crate) struct ResourceEntry {
    pub(crate) display_name: String,
    pub(crate) kind_name: String,
    pub(crate) path: String,
    pub(crate) size: String,
    /// Editable asset file in `edit/` (JSON/HLSL/LUA), if any.
    pub(crate) edit_path: String,
    pub(crate) is_modified: bool,
}

/// One property row from the selected asset JSON.
#[derive(Clone)]
pub(crate) struct PropertyRow {
    pub(crate) key: String,
    pub(crate) value: String,
}

#[derive(Clone)]
pub(crate) struct NativeLeaf {
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) depth: usize,
}

/// Content stamp used to invalidate inspector caches after an external or
/// native-editor write to the same chunk.
pub(crate) fn file_stamp(path: &Path) -> (u128, u64) {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            (mtime, meta.len())
        }
        Err(_) => (0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::file_stamp;
    use std::io::Write;

    #[test]
    fn stamp_tracks_length_and_changes_on_write() {
        let path = std::env::temp_dir().join(format!("treovl_stamp_{}.bin", std::process::id()));
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&[1, 2, 3]).unwrap();
        drop(f);
        let (_, len) = file_stamp(&path);
        assert_eq!(len, 3);
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(&[1, 2, 3, 4, 5]).unwrap();
        drop(f);
        let (_, len2) = file_stamp(&path);
        assert_eq!(len2, 5);
        std::fs::remove_file(&path).ok();
    }
}

/// Cached geometry stats for the selected mesh (parsing 400 KB chunks every
/// frame was the main inspector slowdown).
#[derive(Default)]
pub(crate) struct MeshStatsCache {
    pub(crate) path: String,
    pub(crate) stamp: (u128, u64),
    pub(crate) vertices: usize,
    pub(crate) triangles: usize,
    pub(crate) submeshes: usize,
    pub(crate) skinned: bool,
    pub(crate) bounds: Option<([f32; 3], [f32; 3])>,
    pub(crate) bones: usize,
    pub(crate) palette: Vec<String>,
    pub(crate) bone_weights: Vec<(String, f32)>,
    pub(crate) bone_list: Vec<treovl_core::engine::assets::animation::ObjectBone>,
    pub(crate) positions: Vec<treovl_core::engine::math::Vector3>,
    pub(crate) joints: Vec<[u16; 4]>,
    pub(crate) weights: Vec<treovl_core::engine::math::Vector4>,
}

/// Serialized part of a character preset.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct CharacterPartRef {
    pub name: String,
    /// Path relative to the project directory when possible.
    pub mesh_path: String,
    /// Empty means "use the character's default rig".
    pub rig_name: String,
    #[serde(default)]
    pub enabled: bool,
}

/// A reusable character assembly saved to `edit/characters/<name>.json`.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CharacterPreset {
    pub name: String,
    /// Normalized actor identity from the source PRP.
    #[serde(default)]
    pub character_id: String,
    #[serde(default)]
    pub source_prp: String,
    pub default_rig: String,
    pub parts: Vec<CharacterPartRef>,
}

/// Cached skeleton/rig list for the selected mesh.
#[derive(Default)]
pub(crate) struct RigCache {
    pub(crate) path: String,
    pub(crate) stamp: (u128, u64),
    pub(crate) rigs: Vec<treovl_core::engine::project::AvailableRig>,
    pub(crate) selected: usize,
}

/// Cached FaceFX clip list for the selected mesh.
#[derive(Default)]
pub(crate) struct FaceFxCache {
    pub(crate) path: String,
    pub(crate) stamp: (u128, u64),
    pub(crate) clips: Vec<treovl_core::engine::assets::animation::AnimationClip>,
}

/// A lightweight scene-graph entry (mesh / light / camera).
#[derive(Clone, Debug)]
pub(crate) struct SceneEntity {
    pub(crate) name: String,
    pub(crate) kind: &'static str,
    pub(crate) transform: [[f32; 3]; 3],
}

/// Messages sent by background workers to the UI thread.
#[derive(Clone, Debug)]
pub(crate) enum WorkerMsg {
    Progress(f32, String),
    Done(String),
    Error(String),
}

/// Logic data extracted from the loaded `.omp`: cutscene sequences and quest
/// conditions (Lua) that drive the map at runtime.
#[derive(Default, Clone)]
pub(crate) struct LevelLogic {
    pub(crate) cutscenes: Vec<treovl_core::engine::assets::world::map::CutsceneSequenceJson>,
    pub(crate) quests: Vec<treovl_core::engine::assets::world::map::QuestConditionJson>,
    /// Cameras of main list item 102 the cutscenes cut between.
    pub(crate) cameras: Vec<treovl_core::engine::assets::world::map::MapCamera>,
}

/// Editable fields of the in-level cutscene editor.
/// The effects and sound actions of one pack, edited record by record.
#[derive(Default)]
pub(crate) struct EffectsEditorState {
    /// Folder the packs were listed from (`Resources`).
    pub(crate) resources: Option<PathBuf>,
    pub(crate) packs: Vec<PathBuf>,
    pub(crate) pack_index: usize,
    /// Pack the lists below were read from.
    pub(crate) loaded: Option<PathBuf>,
    pub(crate) effects: Vec<treovl_core::engine::assets::logic::effect::Effect>,
    pub(crate) actions: Vec<treovl_core::engine::assets::logic::effect::Action>,
    pub(crate) unparsed_effects: usize,
    pub(crate) unparsed_actions: usize,
    pub(crate) filter: String,
    pub(crate) selected: Option<usize>,
    pub(crate) name_input: String,
    pub(crate) flag_input: i32,
    pub(crate) status: String,
    /// Selected particle type (field 1) and event (field 1 of the event list).
    pub(crate) emitter_selected: Option<i32>,
    pub(crate) event_selected: Option<i32>,
    /// Field being edited and one draft value per kind.
    pub(crate) field_selected: Option<u32>,
    pub(crate) field_int: i32,
    pub(crate) field_float: f32,
    pub(crate) field_vec3: [f32; 3],
    pub(crate) field_text: String,
    /// Selected sound action (global id) and one of its events.
    pub(crate) action_selected: Option<u32>,
    pub(crate) action_event_selected: Option<i32>,
    /// Draft inputs for the selected sound action.
    pub(crate) action_name_input: String,
    pub(crate) action_flag_input: i32,
    pub(crate) action_max_sim: i32,
    pub(crate) action_has_max: bool,
    pub(crate) action_next_delay: f32,
    pub(crate) action_has_delay: bool,
    pub(crate) action_next_delay_spread: f32,
    pub(crate) action_has_spread: bool,
    /// Copy the untouched pack next to it before the first write.
    pub(crate) backup: bool,
    /// In-memory snapshots of the pack before each write (for Undo).
    pub(crate) undo_stack: Vec<Vec<u8>>,
    /// Snapshots restored by Redo.
    pub(crate) redo_stack: Vec<Vec<u8>>,
}

pub(crate) struct CutsceneEditorState {
    pub body_index: i32,
    pub track_index: i32,
    pub event_index: i32,
    pub name_input: String,
    pub camera_id: i32,
    pub time_input: f32,
    /// Field 22 for a new event; negative keeps the shipped default.
    pub order_input: i32,
    pub script_input: String,
    pub track_title: String,
    /// In-memory snapshots of the OMP before each cutscene write (for Undo).
    pub undo_stack: Vec<Vec<u8>>,
    /// Snapshots restored by Redo.
    pub redo_stack: Vec<Vec<u8>>,
    // rewriteCell editor
    pub rewrite_cell_row: i32,
    pub rewrite_cell_column: i32,
    pub rewrite_cell_text: String,
}

impl Default for CutsceneEditorState {
    fn default() -> Self {
        Self {
            body_index: 0,
            track_index: 0,
            event_index: 0,
            name_input: String::new(),
            camera_id: 0,
            time_input: 0.0,
            order_input: -1,
            script_input: String::new(),
            track_title: String::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            rewrite_cell_row: 0,
            rewrite_cell_column: 0,
            rewrite_cell_text: String::new(),
        }
    }
}

/// State for the texture preview shown in the inspector.
#[derive(Default)]
pub(crate) struct TexturePreview {
    pub(crate) path: String,
    pub(crate) stamp: (u128, u64),
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) format: String,
    pub(crate) mip_count: u32,
    pub(crate) is_cubemap: bool,
    pub(crate) face: usize,
    pub(crate) mip: usize,
    pub(crate) fmt: Option<treovl_core::utils::dds_decoder::TextureFormat>,
    pub(crate) pixels: Vec<u8>,
    pub(crate) dirty: bool,
    /// RGBA8 bytes waiting to be uploaded to a GPU texture.
    pub(crate) pending: Option<(Vec<u8>, u32, u32)>,
    pub(crate) texture: Option<wgpu::Texture>,
    pub(crate) id: Option<dear_imgui_wgpu::ExternalTextureId>,
}

/// Offscreen sphere rendered with the real Overlord mesh pipeline.
pub(crate) struct MaterialSpherePreview {
    pub(crate) renderer: treovl_render::WgpuRenderer,
    /// Kept alive as the GPU backing store for `view`.
    #[allow(dead_code)]
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    pub(crate) id: Option<dear_imgui_wgpu::ExternalTextureId>,
    pub(crate) camera: treovl_render::ViewportCamera,
    pub(crate) mesh: treovl_core::engine::project::types::RenderSubmesh,
    /// Material path + stamp of the last decoded texture set.
    pub(crate) stamp: (String, u128, u64),
    pub(crate) size: (u32, u32),
}

/// Terrain data handed to the renderer for GPU-side tile baking.
pub(crate) struct TerrainSource {
    pub(crate) grid_w: u32,
    pub(crate) grid_h: u32,
    /// main tile | blend<<8 | cliff tile<<16, one u32 per grid vertex.
    pub(crate) tiles: Vec<u32>,
    pub(crate) atlas: std::sync::Arc<(u32, u32, Vec<u8>)>,
    /// Optional on-disk lightmap from OMP terrain field 0x25: one 4-bit value
    /// per grid vertex, unpacked to one byte per vertex in row-major order.
    pub(crate) lightmap: Option<std::sync::Arc<(u32, u32, Vec<u8>)>>,
    /// 2x2 atlas of the four B1..B4 cliff diffuse textures from the palette.
    pub(crate) side_atlas: Option<std::sync::Arc<(u32, u32, Vec<u8>)>>,
}

/// State for the engine class/type browser panel.
#[derive(Default)]
pub(crate) struct ClassBrowserState {
    pub(crate) filter: String,
    pub(crate) selected: Option<usize>,
    pub(crate) doc_selected: Option<usize>,
    pub(crate) show_addresses: bool,
    pub(crate) tree_view: bool,
}

/// In-memory state for the Map editor panel.
#[derive(Default)]
pub(crate) struct MapEditorState {
    /// OMP path the map was parsed from.
    pub(crate) loaded_path: Option<PathBuf>,
    pub(crate) map: Option<treovl_core::engine::assets::map::Map>,
    /// Cutscene bodies parsed from the same OMP, for reference scanning.
    pub(crate) bodies: Vec<treovl_core::engine::assets::map::CutsceneBody>,
    pub(crate) selected: Option<u32>,
    pub(crate) name_buf: String,
    pub(crate) pos_buf: [f32; 3],
    pub(crate) error: Option<String>,
    pub(crate) dirty: bool,
    /// Names changed in this session, keyed by entity id.
    pub(crate) renamed: std::collections::HashMap<u32, String>,
    /// Entity ids added in this session.
    pub(crate) added: Vec<u32>,
    /// Type, group and template global id for each added entity.
    pub(crate) added_specs: std::collections::HashMap<u32, (u32, u32, u32)>,
    /// Field for the template global id of the next added entity.
    pub(crate) new_template_id: String,
    /// Field for the entity group of the next added entity.
    pub(crate) new_group: String,
    /// Index into the entity type list of the next added entity.
    pub(crate) new_type_index: usize,
    /// Full template records by global id, indexed on demand.
    pub(crate) templates:
        Option<std::collections::HashMap<u32, treovl_core::engine::assets::map::TemplateRecord>>,
    /// Filter for the template picker list.
    pub(crate) template_filter: String,
    /// Entity ids removed in this session.
    pub(crate) removed: Vec<u32>,
    /// OMP bytes before each save, newest last.
    pub(crate) undo_stack: Vec<Vec<u8>>,
    /// OMP bytes restored by redo, newest last.
    pub(crate) redo_stack: Vec<Vec<u8>>,
    /// Map states of the loaded OMP (item 35), in file order.
    pub(crate) states: Vec<treovl_core::engine::assets::map::MapState>,
    /// Selected entry of `states`, applied to the viewport layer switches.
    pub(crate) state_index: usize,
    /// Stage scripts of the map's Lua (scripts that set pieces to constants).
    pub(crate) stages: Vec<treovl_core::engine::assets::map::ScriptStates>,
    /// Stage scripts checked in the panel.
    pub(crate) checked_stages: Vec<String>,
    /// Laid stage state per entity id, applied when the level loads.
    pub(crate) stage_pieces: std::collections::HashMap<u32, i32>,
    /// Script-name index of the loaded map, built once per reload.
    pub(crate) script_index: Option<treovl_core::engine::assets::map::MapScriptIndex>,
}

/// Editor state for the CE-style Material Editor panel.
#[derive(Default)]
pub(crate) struct MaterialEditorState {
    pub(crate) filter: String,
    /// Discovered `edit/materials/*.json` files, cached until restart.
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) selected: Option<usize>,
    /// Open document: material path plus its parsed JSON.
    pub(crate) doc: Option<(PathBuf, serde_json::Value)>,
    pub(crate) dirty: bool,
    pub(crate) message: String,
    /// In-memory snapshots of the material JSON before each save (for Undo).
    pub(crate) undo_stack: Vec<Vec<u8>>,
    /// Snapshots restored by Redo.
    pub(crate) redo_stack: Vec<Vec<u8>>,
    /// Diffuse / normal / mask previews, uploaded by the runtime.
    pub(crate) previews: [TexturePreview; 3],
    /// Shaded sphere preview using the shipped mesh shader.
    pub(crate) sphere: Option<MaterialSpherePreview>,
}

#[derive(Default)]
pub(crate) struct CameraInput {
    pub keys: std::collections::HashSet<winit::keyboard::KeyCode>,
    pub right_down: bool,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub last_cursor: Option<(f64, f64)>,
}

pub(crate) struct App {
    pub(crate) catalog: i18n::Catalog,
    pub(crate) fonts: theme::Fonts,
    pub(crate) imgui: Context,
    pub(crate) platform: WinitPlatform,
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) renderer: Option<dear_imgui_wgpu::WgpuRenderer>,
    pub(crate) device: Option<wgpu::Device>,
    pub(crate) queue: Option<wgpu::Queue>,
    pub(crate) surface: Option<wgpu::Surface<'static>>,
    pub(crate) config: Option<wgpu::SurfaceConfiguration>,
    pub(crate) scene: Option<scene::SceneRenderer>,
    /// Raw keyboard/mouse state for the Free Camera (handled by winit, so it
    /// does not depend on ImGui focus or viewport hover).
    pub(crate) camera_input: crate::state::CameraInput,
    /// Last opened OMP path, used by the orientation-slider reload.
    pub(crate) loaded_level: Option<PathBuf>,
    pub(crate) map_editor: MapEditorState,
    pub(crate) viewport: ViewportSettings,
    pub(crate) scene_tex: Option<dear_imgui_wgpu::ExternalTextureId>,

    pub(crate) log: Rc<RefCell<LogBuffer>>,
    pub(crate) resources: Vec<ResourceEntry>,
    pub(crate) native_leaves: Vec<NativeLeaf>,
    pub(crate) project_dir: Option<PathBuf>,
    pub(crate) selected: Option<usize>,
    pub(crate) filter: String,
    pub(crate) native_filter: String,
    pub(crate) status: String,

    pub(crate) new_project_dir: String,
    pub(crate) new_project_name: String,
    pub(crate) show_new_project: bool,
    pub(crate) active_toolbox_tab: usize,
    // Slint async progress state
    pub(crate) is_busy: bool,
    pub(crate) progress_value: f32,
    pub(crate) progress_label: String,
    pub(crate) worker_rx: Option<mpsc::Receiver<WorkerMsg>>,
    pub(crate) pending_open: Option<bool>,
    pub(crate) pending_unpack: Option<bool>,
    pub(crate) pending_mesh: Option<PathBuf>,
    pub(crate) pending_anim: Option<bool>,
    pub(crate) pending_texture: Option<bool>,
    /// Commands collected from the UI, drained at the start of the next frame.
    pub(crate) queued_actions: Vec<GuiAction>,
    /// Authoring popup state (Add Leaf / Add Container).
    pub(crate) author_parent: String,
    pub(crate) author_id: i32,
    pub(crate) show_authoring: bool,
    /// Mod manager popup state.
    pub(crate) mod_id: String,
    pub(crate) show_mods: bool,
    /// Texture inspector state.
    pub(crate) tex_preview: TexturePreview,
    pub(crate) material_editor: MaterialEditorState,
    pub(crate) class_browser: ClassBrowserState,
    pub(crate) mesh_stats: MeshStatsCache,
    pub(crate) rig_cache: RigCache,
    pub(crate) facefx_cache: FaceFxCache,
    /// Actors discovered from object/character JSON in the current PRP.
    pub(crate) character_index: treovl_core::engine::project::CharacterIndex,
    pub(crate) selected_character: Option<usize>,
    pub(crate) light_index: treovl_core::engine::project::LightIndex,
    /// Stable material ids collected from `edit/materials`.
    pub(crate) material_table: Vec<String>,
    /// chunk index / hex id -> chunk path from unpacked level dependencies.
    pub(crate) level_chunk_index: std::collections::HashMap<u32, PathBuf>,
    /// Whole-game typed asset index (PRP projects, fonts, voice packs, quests, maps).
    pub(crate) asset_library: treovl_core::engine::project::AssetLibrary,
    pub(crate) library_root: Option<PathBuf>,
    /// Game installation scanned by the whole-game library. Kept separately
    /// from `library_root` so scanning a single unpacked folder for inspection
    /// does not lose the game's terrain palettes and textures.
    pub(crate) game_root: Option<PathBuf>,
    pub(crate) library_filter: String,
    pub(crate) localization_filter: String,
    pub(crate) library_kind: treovl_core::engine::project::LibraryKind,
    pub(crate) effects_editor: EffectsEditorState,
    pub(crate) selected_quest: Option<usize>,
    pub(crate) selected_library_asset: Option<usize>,
    /// Draft fields for the selected quest in the library browser.
    pub(crate) quest_edit_fields: [String; 4],
    pub(crate) quest_edit_stage: String,
    pub(crate) quest_edit_loaded: Option<usize>,
    /// Apply the chosen rig to the scene once, not every frame.
    pub(crate) rig_dirty: bool,
    /// Scene graph entities created through the viewport Add menu.
    pub(crate) entities: Vec<SceneEntity>,
    pub(crate) active_entity: Option<usize>,
    /// Level Explorer filter and the currently inspected scene object.
    pub(crate) level_explorer_filter: String,
    pub(crate) selected_level_part: Option<usize>,
    pub(crate) level_logic: Option<LevelLogic>,
    pub(crate) cutscene_editor: CutsceneEditorState,
    pub(crate) terrain_source: Option<TerrainSource>,
    /// Editable transform of the active entity (Location / Rotation / Scale).
    pub(crate) transform: [[f32; 3]; 3],
    /// Last selection index for which a mesh was auto-loaded into the viewport.
    pub(crate) last_loaded_selection: Option<usize>,
    /// Native leaf currently open for element-level editing.
    pub(crate) native_leaf: Option<treovl_core::engine::container::native_edit::NativeLeaf>,
    pub(crate) selected_native: Option<usize>,
    pub(crate) element_hex: String,
    pub(crate) element_msg: String,
    /// Wall-clock timestamp of the previous rendered frame (real delta time).
    pub(crate) last_frame_time: Option<std::time::Instant>,
}
impl App {
    pub(crate) fn new() -> Self {
        let mut imgui = Context::create();
        // Persist window positions, sizes and dock node splits between runs.
        let _ = imgui.set_ini_filename(Some("imgui.ini"));
        let _ = imgui.load_ini_settings_from_disk("imgui.ini");
        let flags = imgui.io().config_flags() | dear_imgui_rs::ConfigFlags::DOCKING_ENABLE;
        imgui.io_mut().set_config_flags(flags);
        // Keep glyphs baked at the monitor's real pixel density (ImGui 1.92+).
        imgui.io_mut().set_config_dpi_scale_fonts(true);
        theme::apply(&mut imgui);
        let fonts = theme::load_fonts(&imgui);
        let platform = WinitPlatform::new(&mut imgui).expect("winit platform");
        let mut log = LogBuffer::default();
        log.push("[*] TREOVL ImGui frontend initialized.");
        Self {
            catalog: i18n::Catalog::embedded(),
            fonts,
            imgui,
            platform,
            window: None,
            renderer: None,
            device: None,
            queue: None,
            surface: None,
            config: None,
            scene: None,
            camera_input: CameraInput::default(),
            loaded_level: None,
            map_editor: MapEditorState::default(),
            viewport: ViewportSettings::default(),
            scene_tex: None,
            log: Rc::new(RefCell::new(log)),
            resources: Vec::new(),
            native_leaves: Vec::new(),
            project_dir: None,
            selected: None,
            filter: String::new(),
            native_filter: String::new(),
            status: "No project loaded".into(),
            new_project_dir: String::new(),
            new_project_name: "NewPackage".into(),
            show_new_project: false,
            active_toolbox_tab: 0,
            is_busy: false,
            progress_value: 0.0,
            progress_label: String::new(),
            worker_rx: None,
            pending_open: None,
            pending_unpack: None,
            pending_mesh: None,
            pending_anim: None,
            pending_texture: None,
            queued_actions: Vec::new(),
            author_parent: "0/23".into(),
            author_id: -1,
            show_authoring: false,
            mod_id: String::new(),
            show_mods: false,
            tex_preview: TexturePreview::default(),
            material_editor: MaterialEditorState::default(),
            class_browser: ClassBrowserState::default(),
            mesh_stats: MeshStatsCache::default(),
            rig_cache: RigCache::default(),
            facefx_cache: FaceFxCache::default(),
            character_index: treovl_core::engine::project::CharacterIndex::default(),
            selected_character: None,
            light_index: treovl_core::engine::project::LightIndex::default(),
            material_table: Vec::new(),
            level_chunk_index: std::collections::HashMap::new(),
            asset_library: treovl_core::engine::project::AssetLibrary::default(),
            library_root: None,
            game_root: None,
            library_filter: String::new(),
            localization_filter: String::new(),
            library_kind: treovl_core::engine::project::LibraryKind::Mesh,
            effects_editor: EffectsEditorState {
                backup: true,
                ..EffectsEditorState::default()
            },
            selected_quest: None,
            selected_library_asset: None,
            quest_edit_fields: std::array::from_fn(|_| String::new()),
            quest_edit_stage: String::new(),
            quest_edit_loaded: None,
            rig_dirty: true,
            entities: Vec::new(),
            active_entity: None,
            level_explorer_filter: String::new(),
            selected_level_part: None,
            level_logic: None,
            cutscene_editor: CutsceneEditorState::default(),
            terrain_source: None,
            transform: [[0.0; 3], [0.0; 3], [1.0; 3]],
            last_loaded_selection: None,
            native_leaf: None,
            selected_native: None,
            element_hex: String::new(),
            element_msg: String::new(),
            last_frame_time: None,
        }
    }
    pub(crate) fn log(&self, s: impl Into<String>) {
        let text = s.into();
        // Keep a persistent copy next to the executable.
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(crate::logs::app_log_file())
        {
            use std::io::Write;
            let _ = writeln!(file, "{text}");
            let _ = file.flush();
        }
        self.log.borrow_mut().push(text);
    }

    /// Persist modified chunk bytes through the native-edit write path so that
    /// `pack` keeps the edit instead of restoring the baseline chunk.
    pub(crate) fn write_chunk(&self, path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
        let rel = self
            .project_dir
            .as_deref()
            .and_then(|d| chunk_rel_path(path, d));
        if let (Some(dir), Some(rel)) = (self.project_dir.as_ref(), rel) {
            treovl_core::engine::container::native_edit::write_leaf_bytes(dir, &rel, bytes)
        } else {
            std::fs::write(path, bytes)?;
            Ok(())
        }
    }

    pub(crate) fn selected_chunk(&self) -> Option<PathBuf> {
        self.selected
            .and_then(|i| self.resources.get(i))
            .map(|r| PathBuf::from(&r.path))
    }

    pub(crate) fn refresh_after_edit(&mut self) {
        if let Some(dir) = self.project_dir.clone() {
            self.open_project(dir);
        }
    }

    /// Collect progress/results from background workers without blocking.
    pub(crate) fn poll_worker(&mut self) {
        let messages: Vec<WorkerMsg> = self
            .worker_rx
            .as_ref()
            .map(|rx| std::iter::from_fn(|| rx.try_recv().ok()).collect())
            .unwrap_or_default();
        for msg in messages {
            match msg {
                WorkerMsg::Progress(p, label) => {
                    self.progress_value = p.clamp(0.0, 1.0);
                    self.progress_label = label;
                }
                WorkerMsg::Done(msg) => {
                    self.log(msg);
                    self.is_busy = false;
                    self.progress_label.clear();
                    self.worker_rx = None;
                    self.refresh_after_edit();
                }
                WorkerMsg::Error(msg) => {
                    self.log(format!("[!] {msg}"));
                    self.is_busy = false;
                    self.progress_label.clear();
                    self.worker_rx = None;
                }
            }
        }
    }

    pub(crate) fn open_project(&mut self, dir: PathBuf) {
        // Map chunk file name -> editable asset path from state.json.
        let mut edit_by_chunk: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        if let Ok(text) = std::fs::read_to_string(dir.join("state.json"))
            && let Ok(state) = serde_json::from_str::<serde_json::Value>(&text)
            && let Some(entries) = state["entries"].as_object()
        {
            for (asset, entry) in entries {
                let chunk = entry["chunk_rel_path"].as_str().unwrap_or_default();
                let file = chunk.rsplit('/').next().unwrap_or(chunk).to_string();
                edit_by_chunk.insert(file, asset.clone());
            }
        }
        let items = treovl_core::engine::project::scan::scan_project_assets(&dir);
        self.resources = items
            .iter()
            .map(|i| {
                let chunk = i
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let edit_path = edit_by_chunk.get(&chunk).cloned().unwrap_or_default();
                ResourceEntry {
                    display_name: fix_mojibake(&i.display_name),
                    kind_name: i.kind_name.to_string(),
                    path: i.path.to_string_lossy().to_string(),
                    size: format!("{}B", i.size_bytes),
                    is_modified: i.is_modified,
                    edit_path,
                }
            })
            .collect();
        // Build native tree from project.json
        self.native_leaves.clear();
        if let Ok(text) = std::fs::read_to_string(dir.join("project.json"))
            && let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text)
        {
            fn walk(node: &serde_json::Value, depth: usize, out: &mut Vec<NativeLeaf>) {
                let id = node["id"].as_u64().unwrap_or(0);
                let is_container = node["is_container"].as_bool().unwrap_or(false);
                if is_container {
                    out.push(NativeLeaf {
                        name: format!(
                            "container ({} children)",
                            node["children"].as_array().map(|a| a.len()).unwrap_or(0)
                        ),
                        path: format!("/{:X}", id),
                        depth,
                    });
                    if let Some(children) = node["children"].as_array() {
                        for c in children {
                            walk(c, depth + 1, out);
                        }
                    }
                } else if let Some(fp) = node["file_path"].as_str() {
                    let name = fp.rsplit('/').next().unwrap_or(fp);
                    out.push(NativeLeaf {
                        name: name.to_string(),
                        path: fp.to_string(),
                        depth,
                    });
                }
            }
            if let Some(root) = manifest.get("root") {
                walk(root, 0, &mut self.native_leaves);
            }
        }
        self.project_dir = Some(dir.clone());
        self.rig_dirty = true;
        self.character_index = treovl_core::engine::project::build_character_index(&dir);
        self.light_index = treovl_core::engine::project::build_light_index(&dir);
        self.material_table.clear();
        if let Ok(entries) = std::fs::read_dir(dir.join("edit/materials")) {
            for entry in entries.flatten() {
                let name = Path::new(&entry.file_name())
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !name.is_empty() && !self.material_table.contains(&name) {
                    self.material_table.push(name);
                }
            }
        }
        self.material_table.sort();
        self.selected_character = if self.character_index.characters.is_empty() {
            None
        } else {
            Some(0)
        };
        self.log(format!(
            "[+] Identity: {} characters, {} lights",
            self.character_index.characters.len(),
            self.light_index.lights.len()
        ));
        self.status = format!("{} items", self.resources.len());
        self.log(format!(
            "[+] Opened project {} ({} items, {} native leaves)",
            dir.display(),
            self.resources.len(),
            self.native_leaves.len()
        ));
    }
}
