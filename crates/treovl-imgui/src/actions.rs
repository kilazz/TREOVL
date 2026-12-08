//! GUI action handlers split by domain.
use crate::state::*;
use std::path::{Path, PathBuf};

/// The world matrix of an OMP instance for *local* mesh vertices: the shader
/// converts the Z-up vertex with `(x, -z, y)` first, so the game transform is
/// composed with that conversion's inverse.
pub(crate) fn instance_world(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    scale: f32,
) -> glam::Mat4 {
    instance_column(inst, scale) * glam::Mat4::from_rotation_x((-90.0f32).to_radians())
}

/// Column-vector form of the game's row-vector `T * R * S`.
fn instance_column(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    scale: f32,
) -> glam::Mat4 {
    let m = treovl_core::engine::assets::world::map::placement::instance_matrix(
        inst.position,
        inst.rotation,
        scale,
    );
    glam::Mat4::from_cols_array_2d(&[
        // Columns of the transpose: row j of the row-vector matrix.
        [m[0][0], m[0][1], m[0][2], 0.0],
        [m[1][0], m[1][1], m[1][2], 0.0],
        [m[2][0], m[2][1], m[2][2], 0.0],
        // Translation moves from the last row to the last column.
        [m[3][0], m[3][1], m[3][2], 1.0],
    ])
}

/// The world matrix of an OMP instance in the editor's column-vector
/// convention, including the fixed -90 degree X display correction.
///
/// The game stores row-vector transforms (`p' = p * R * S + t`); glam works
/// with column vectors, so the instance matrix is transposed on the way in.
pub(crate) fn instance_glam(
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    scale: f32,
) -> glam::Mat4 {
    // Shipped OMP levels need a fixed -90 degree X correction. It is baked in
    // here (not exposed as UI) so every opened level starts correctly oriented.
    let correction = glam::Mat4::from_rotation_x((-90.0f32).to_radians());
    correction * instance_column(inst, scale)
}

/// Loads (or reuses) one mesh of a level: the parsed mesh plus its textures,
/// the asset library filling in what an unpacked `edit/` folder would provide.
fn load_level_mesh(
    library: &treovl_core::engine::project::AssetLibrary,
    cache: &mut std::collections::HashMap<
        String,
        std::sync::Arc<treovl_core::engine::project::types::RenderSubmesh>,
    >,
    stem: &str,
    bytes: &[u8],
    project: Option<&Path>,
    material_refs: &[String],
) -> Option<std::sync::Arc<treovl_core::engine::project::types::RenderSubmesh>> {
    use treovl_core::engine::project::{load_mesh_with_smart_texture, resolve_library_textures};
    if let Some(mesh) = cache.get(stem) {
        return Some(mesh.clone());
    }
    let mut mesh = load_mesh_with_smart_texture(bytes, stem, project)?;
    if mesh.texture.is_none() || mesh.normal_texture.is_none() || mesh.mask_texture.is_none() {
        let (diffuse, normal, mask) = resolve_library_textures(library, material_refs);
        let fill =
            |slot: &mut Option<std::sync::Arc<(u32, u32, Vec<u8>)>>,
             resolved: Option<treovl_core::engine::project::types::ResolvedTexture>| {
                if slot.is_none()
                    && let Some(texture) = resolved
                {
                    *slot = Some(std::sync::Arc::new((
                        texture.width,
                        texture.height,
                        texture.rgba,
                    )));
                }
            };
        fill(&mut mesh.texture, diffuse);
        fill(&mut mesh.normal_texture, normal);
        fill(&mut mesh.mask_texture, mask);
    }
    let mesh = std::sync::Arc::new(mesh);
    cache.insert(stem.to_string(), mesh.clone());
    Some(mesh)
}

/// Bake a level transform into a submesh so the renderer can draw it without
/// a per-instance matrix slot.
pub(crate) fn bake_level_transform(
    mesh: &mut treovl_core::engine::project::types::RenderSubmesh,
    matrix: &glam::Mat4,
) {
    for p in &mut mesh.rest_positions {
        let world = matrix.transform_point3(glam::Vec3::new(p.x, p.y, p.z));
        *p = treovl_core::engine::math::Vector3 {
            x: world.x,
            y: world.y,
            z: world.z,
        };
    }
    for n in &mut mesh.rest_normals {
        let v = matrix
            .transform_vector3(glam::Vec3::new(n.x, n.y, n.z))
            .normalize_or_zero();
        *n = treovl_core::engine::math::Vector3 {
            x: v.x,
            y: v.y,
            z: v.z,
        };
    }
    mesh.has_skin_data = false;
}

pub(crate) fn chunk_numbers(path: &str) -> Option<(u32, u32)> {
    let stem = Path::new(path).file_stem()?.to_string_lossy();
    let rest = stem.strip_prefix("chunk_")?;
    let mut parts = rest.split('_');
    let index = parts.next()?.parse::<u32>().ok()?;
    let hex = parts.next()?.strip_prefix("id0x")?;
    let id = u32::from_str_radix(hex, 16).ok()?;
    Some((index, id))
}

pub(crate) fn submesh_bounds(
    mesh: &treovl_core::engine::project::types::RenderSubmesh,
) -> [[f32; 3]; 2] {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &mesh.rest_positions {
        let a = [p.x, p.y, p.z];
        for k in 0..3 {
            min[k] = min[k].min(a[k]);
            max[k] = max[k].max(a[k]);
        }
    }
    [min, max]
}

/// Find the default body clip and one FaceFX clip for a character.
///
/// Body clips are raw animation chunks indexed by name. FaceFX clips are the
/// exported `*.facefx.json` dumps in the character project; both are kept as
/// `AnimationClip`s so the scene can sample them at the master NLA time.
fn actor_clips(
    library: &treovl_core::engine::project::AssetLibrary,
    character: &treovl_core::engine::project::CharacterInfo,
    bindings: Option<&treovl_core::engine::assets::world::map::ActorClipNames>,
) -> (
    Option<treovl_core::engine::assets::animation::AnimationClip>,
    Option<treovl_core::engine::assets::animation::AnimationClip>,
) {
    use treovl_core::engine::assets::animation::parse_animation_clip;
    use treovl_core::engine::project::{LibraryKind, normalize_asset_tag};

    let identity_asset = bindings
        .and_then(|entry| entry.body_identity.as_deref())
        .and_then(|key| library.resolve_identity(key))
        .filter(|asset| asset.kind == LibraryKind::Animation);
    let body_key = bindings
        .and_then(|entry| entry.body.as_deref())
        .map(normalize_asset_tag)
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| normalize_asset_tag(&character.name));
    let body = identity_asset
        .and_then(|asset| library.read_asset(asset))
        .and_then(|bytes| parse_animation_clip(&bytes).ok())
        .or_else(|| {
            library
                .of_kind(LibraryKind::Animation)
                .filter(|asset| {
                    let name = normalize_asset_tag(&asset.display_name);
                    !body_key.is_empty()
                        && (name == body_key
                            || name.contains(&body_key)
                            || body_key.contains(&name))
                })
                .take(12)
                .find_map(|asset| {
                    let bytes = library.read_asset(asset)?;
                    parse_animation_clip(&bytes).ok()
                })
        });

    let project_dir = std::path::Path::new(&character.source_file)
        .parent()
        .and_then(std::path::Path::parent)
        .and_then(std::path::Path::parent);
    use treovl_core::engine::assets::facefx_animation::{
        facefx_animation_set_to_clips, parse_facefx_animation_set,
    };
    let face_key = bindings
        .and_then(|entry| entry.face.as_deref())
        .map(normalize_asset_tag)
        .filter(|key| !key.is_empty());
    let face = project_dir
        .and_then(|dir| std::fs::read_dir(dir.join("edit/facefx")).ok())
        .and_then(|entries| {
            let mut files: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
            files.sort();
            files
                .into_iter()
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.ends_with(".facefx.json"))
                })
                .filter(|path| {
                    face_key.as_ref().is_none_or(|key| {
                        normalize_asset_tag(&path.file_name().unwrap_or_default().to_string_lossy())
                            .contains(key)
                    })
                })
                .find_map(|path| {
                    let bytes = std::fs::read(&path).ok()?;
                    if let Ok(set) = parse_facefx_animation_set(&bytes) {
                        let clips = facefx_animation_set_to_clips(&set);
                        if let Some(key) = face_key.as_ref() {
                            return clips.into_iter().find(|clip| {
                                normalize_asset_tag(&clip.name) == *key
                                    || normalize_asset_tag(&clip.name).contains(key)
                            });
                        }
                        return clips.into_iter().next();
                    }
                    serde_json::from_slice(&bytes).ok()
                })
        });

    (body, face)
}

/// Assemble an OMP actor marker from the mesh bindings of its authored
/// character. Every part is baked into the marker's transform so the renderer
/// can draw it like any other level instance.
pub(crate) fn assemble_actor_parts(
    app: &App,
    inst: &treovl_core::engine::assets::world::map::MapInstance,
    animated: &mut usize,
    bindings: &std::collections::BTreeMap<
        String,
        treovl_core::engine::assets::world::map::ActorClipNames,
    >,
) -> Vec<crate::scene::LevelPart> {
    use treovl_core::engine::project::load_mesh_with_smart_texture;
    use treovl_core::engine::project::normalize_asset_tag;

    // PlayerMap and other levels contain zero-origin zone markers named
    // "Player 1" that carry no template reference. They are editor markers,
    // not placed actors; resolving them through the character fallback
    // spawned a stray character at the map corner.
    if inst.template_ref.is_none() && inst.position.iter().all(|v| v.abs() < 1e-3) {
        return Vec::new();
    }

    let Some(character) =
        app.asset_library
            .resolve_character(&inst.name, &inst.category, inst.group_name.as_deref())
    else {
        return Vec::new();
    };

    let binding = bindings.get(&normalize_asset_tag(&character.name));
    let (body, face) = actor_clips(&app.asset_library, character, binding);
    let instance = instance_glam(inst, 1.0);
    let mut parts = Vec::with_capacity(character.mesh_parts.len());
    for binding in &character.mesh_parts {
        let Some(asset) = app.asset_library.resolve(&binding.part_name, None) else {
            continue;
        };
        let Some(bytes) = app.asset_library.read_asset(asset) else {
            continue;
        };
        let asset_project = asset
            .chunk_path
            .ancestors()
            .find(|dir| dir.join("edit").is_dir() && dir.join("data").is_dir())
            .map(|dir| dir.to_path_buf());
        let Some(mut mesh) = load_mesh_with_smart_texture(
            &bytes,
            if asset.key.is_empty() {
                &binding.mesh_path
            } else {
                &asset.key
            },
            asset_project.as_deref().or(app.project_dir.as_deref()),
        ) else {
            continue;
        };
        bake_level_transform(&mut mesh, &instance);
        if body.is_some() || face.is_some() {
            *animated += 1;
        }
        let key = normalize_asset_tag(&binding.mesh_path);
        let material_id = app
            .material_table
            .iter()
            .position(|m| {
                let n = normalize_asset_tag(m);
                key.contains(&n) || n.contains(&key)
            })
            .unwrap_or(0);
        let bounds = submesh_bounds(&mesh);
        let mut part = crate::scene::LevelPart::new(
            format!("{}/{}", inst.name, binding.part_name),
            mesh,
            bounds,
            material_id,
        );
        part.detail = format!("Actor | {}", binding.part_name);
        part.position = inst.position;
        part.group = inst.group_name.clone().unwrap_or_default();
        part.clip = body.clone();
        part.face_clip = face.clone();
        part.instance = instance;
        if part.clip.is_some() {
            part.world_matrices = vec![glam::Mat4::IDENTITY; part.mesh.bones.len()];
        }
        parts.push(part);
    }
    parts
}

mod character_ops;
mod collision_ops;
mod conversions;
mod facefx_ops;
pub(crate) mod level_ops;
mod library_ops;
mod mods_ops;
mod nla_ops;
mod texture_ops;

/// Convert an absolute chunk path into the `data/...` relative form expected
/// by `native_edit::write_leaf_bytes` (so pack will not revert the edit).
pub(crate) fn chunk_rel_path(path: &Path, project_dir: &Path) -> Option<String> {
    let rel = path.strip_prefix(project_dir).unwrap_or(path);
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts
        .iter()
        .position(|p| p == "data")
        .map(|i| parts[i..].join("/"))
}

/// Pick the source chunk: prefer the selected resource when it looks relevant,
/// otherwise let the user choose a file.
pub(crate) fn pick_source(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    if let Some(idx) = app.selected
        && let Some(r) = app.resources.get(idx)
        && r.kind_name.to_lowercase().contains(kind_hint)
    {
        return Some(PathBuf::from(&r.path));
    }
    crate::dialogs::pick_file_in(app.project_dir.as_deref(), "Source chunk", exts)
}

pub(crate) fn pick_target(app: &App, kind_hint: &str, exts: &[&str]) -> Option<PathBuf> {
    pick_source(app, kind_hint, exts)
}

pub(crate) fn save_dialog(name: &str, ext: &str) -> Option<PathBuf> {
    crate::dialogs::save_file(name, ext)
}

impl App {
    /// Unpack every RPK referenced by an OMP into `out_root` and index its
    /// chunks by both chunk index and hex id for mesh resolution.
    pub(crate) fn unpack_deps_into(
        &mut self,
        omp_path: &std::path::Path,
        out_root: &std::path::Path,
    ) {
        use treovl_core::engine::assets::world::map::parse_omp_dependencies;
        use treovl_core::engine::container::identity::IdentityMap;
        use treovl_core::engine::container::project::unpack_archive_with_options;
        let Ok(bytes) = std::fs::read(omp_path) else {
            self.log("[!] Cannot read level file");
            return;
        };
        let deps = parse_omp_dependencies(&bytes);
        let parent = omp_path.parent().unwrap_or(std::path::Path::new("."));
        let grandparent = parent.parent().unwrap_or(parent);
        // The map sits under <game>/Maps/<domain>/..., so the game root is the
        // first ancestor that holds the packed Resources or the unpacked
        // Extract, not simply the grandparent of the map.
        let game_root = omp_path
            .ancestors()
            .find(|dir| dir.join("Resources").is_dir() || dir.join("Extract").is_dir())
            .map(|dir| dir.to_path_buf())
            .unwrap_or_else(|| grandparent.to_path_buf());
        let whole_game = game_root.join("Extract");
        let _ = std::fs::create_dir_all(out_root);
        crate::actions::level_ops::level_log(&format!("DEPS {}", deps.len()));
        let mut unpacked = 0usize;
        let mut reused = 0usize;
        let mut index_roots: Vec<PathBuf> = Vec::new();
        for dep in &deps {
            // OMP dependency names carry an .rpk suffix, but the shipped
            // archives are .prp (with .psp/.omp used in other packages).
            let stem = std::path::Path::new(&dep.rpk_filename)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| dep.rpk_filename.clone());
            let names = [
                dep.rpk_filename.as_str(),
                &format!("{stem}.prp"),
                &format!("{stem}.psp"),
                &format!("{stem}.omp"),
            ];
            let dirs = [
                parent.to_path_buf(),
                grandparent.to_path_buf(),
                game_root.join("Resources"),
                whole_game.clone(),
                self.project_dir.clone().unwrap_or_default(),
            ];
            let source = names
                .iter()
                .flat_map(|name| dirs.iter().map(move |dir| dir.join(name)))
                .find(|path| path.is_file());

            let cached = out_root.join(&stem);
            let shipped = whole_game.join(&stem);
            if cached.join("named_map.json").is_file() {
                index_roots.push(cached);
                continue;
            }
            if shipped.join("named_map.json").is_file() {
                index_roots.push(shipped);
                reused += 1;
                continue;
            }
            let Some(source) = source else {
                self.log(format!("[!] Missing package: {}", dep.rpk_filename));
                crate::actions::level_ops::level_log(&format!("MISSING {}", dep.rpk_filename));
                continue;
            };
            match unpack_archive_with_options(&source, &cached, None, false) {
                Ok(_) => {
                    unpacked += 1;
                    index_roots.push(cached);
                }
                Err(e) => self.log(format!("[!] Unpack {} failed: {e}", dep.rpk_filename)),
            }
        }
        self.level_chunk_index.clear();
        for dir in index_roots {
            if let Ok(identity) = IdentityMap::load(&dir) {
                for asset in identity.entries.values() {
                    let Some(chunk) = asset.get("chunk").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if let Some((index, id)) = chunk_numbers(chunk) {
                        let leaf = asset
                            .get("leaf_path")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default();
                        let path =
                            treovl_core::engine::container::baseline::chunk_path(&dir, chunk, leaf);
                        self.level_chunk_index.insert(index, path.clone());
                        self.level_chunk_index.insert(id, path);
                    }
                }
            }
        }
        crate::actions::level_ops::level_log(&format!(
            "DEP_INDEX unpacked={unpacked} reused={reused} chunks={}",
            self.level_chunk_index.len()
        ));
        self.log(format!(
            "[+] Level dependencies: {unpacked} unpacked, {reused} reused of {} packages, {} chunks indexed",
            deps.len(),
            self.level_chunk_index.len()
        ));
    }

    fn apply_cutscene_op(&mut self, op: crate::state::CutsceneOp) {
        use treovl_core::engine::assets::world::map as m;
        let Some(path) = self.loaded_level.clone() else {
            self.log("[!] Load an .omp first");
            return;
        };
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(error) => {
                self.log(format!("[!] read OMP failed: {error}"));
                return;
            }
        };
        let item120 = match m::extract_master_item(&data, 120) {
            Ok(item) => item,
            Err(error) => {
                self.log(format!("[!] no cutscene item 120: {error}"));
                return;
            }
        };
        let mut bodies = m::raw_bodies_in_item120(&item120);
        let result = (|| -> anyhow::Result<()> {
            match op {
                crate::state::CutsceneOp::AddBody { name } => {
                    let name = treovl_core::engine::format::write_length_prefixed_string(&name);
                    let body = treovl_core::engine::assets::build_typed_container(
                        0x0046_0653,
                        &[(12, name)],
                    );
                    bodies = m::add_body(&bodies, &body);
                }
                crate::state::CutsceneOp::RemoveBody { body } => {
                    bodies = m::remove_body(&bodies, body)?
                }
                crate::state::CutsceneOp::RenameBody { body, name } => {
                    let target = bodies
                        .get_mut(body)
                        .ok_or_else(|| anyhow::anyhow!("no body"))?;
                    *target = m::rename_body(target, &name)?;
                }
                crate::state::CutsceneOp::SetCamera { body, camera_id } => {
                    let target = bodies
                        .get_mut(body)
                        .ok_or_else(|| anyhow::anyhow!("no body"))?;
                    *target = m::set_body_camera(target, camera_id)?;
                }
                crate::state::CutsceneOp::AddTrack { body, title } => {
                    let title = treovl_core::engine::format::write_length_prefixed_string(&title);
                    let track = treovl_core::engine::assets::build_typed_container(
                        0x0046_0654,
                        &[(20, title)],
                    );
                    let target = bodies
                        .get_mut(body)
                        .ok_or_else(|| anyhow::anyhow!("no body"))?;
                    *target = m::add_track(target, &track)?;
                }
                crate::state::CutsceneOp::RemoveTrack { body, track } => {
                    let target = bodies
                        .get_mut(body)
                        .ok_or_else(|| anyhow::anyhow!("no body"))?;
                    *target = m::remove_track(target, track)?;
                }
                crate::state::CutsceneOp::AddEvent {
                    body,
                    track,
                    time,
                    order,
                } => {
                    edit_omp_track(&mut bodies, body, track, |track_bytes| {
                        let mut event = m::RawEvent::end_point(time);
                        if let Some(order) = order {
                            event = event.with_order(order)?;
                        }
                        m::add_raw_event(track_bytes, &event)
                    })?;
                }
                crate::state::CutsceneOp::RemoveEvent { body, track, event } => {
                    edit_omp_track(&mut bodies, body, track, |track_bytes| {
                        m::remove_raw_event(track_bytes, event)
                    })?;
                }
                crate::state::CutsceneOp::SetEventTime {
                    body,
                    track,
                    event,
                    time,
                } => {
                    edit_omp_track(&mut bodies, body, track, |track_bytes| {
                        let mut events = m::raw_events_in_track(track_bytes);
                        let raw = events
                            .get_mut(event)
                            .ok_or_else(|| anyhow::anyhow!("no event"))?
                            .clone();
                        let (class, mut fields) =
                            treovl_core::engine::assets::parse_typed_container(&raw.bytes)?;
                        fields.retain(|(id, _)| *id != 20);
                        fields.push((20, time.to_le_bytes().to_vec()));
                        events[event] = m::RawEvent {
                            class,
                            bytes: treovl_core::engine::assets::build_typed_container(
                                class, &fields,
                            ),
                        };
                        m::rebuild_track_events(track_bytes, &events)
                    })?;
                }
                crate::state::CutsceneOp::SetEventOrder {
                    body,
                    track,
                    event,
                    order,
                } => {
                    edit_omp_track(&mut bodies, body, track, |track_bytes| {
                        m::set_event_order(track_bytes, event, order)
                    })?;
                }
                crate::state::CutsceneOp::SetScript {
                    body,
                    track,
                    event,
                    source,
                } => {
                    // Recompile Lua 5.0.3 source to bytecode with the built-in compiler.
                    let bytecode = treovl_lua::compile(&source, treovl_lua::Numerals::Game)
                        .map_err(|error| anyhow::anyhow!("Lua compile failed: {error}"))?;
                    edit_omp_track(&mut bodies, body, track, |track_bytes| {
                        m::set_cutscene_script(track_bytes, event, &source, &bytecode)
                    })?;
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.log(format!("[!] cutscene edit failed: {error}"));
            return;
        }
        let item120 = m::rebuild_item120_preserving(&item120, &bodies);
        match m::pack_omp_with_item120(&data, &item120) {
            Ok(patched) => match std::fs::write(&path, &patched) {
                Ok(()) => {
                    // Snapshot the pre-edit OMP bytes for Undo.
                    self.cutscene_editor.undo_stack.push(data.clone());
                    self.cutscene_editor.redo_stack.clear();
                    // Refresh the displayed logic from the bytes just saved.
                    self.level_logic = Some(crate::state::LevelLogic {
                        cutscenes: m::extract_all_cutscenes(&patched),
                        quests: m::extract_quest_logic(&patched),
                        cameras: m::parse_map_cameras(&patched),
                    });
                    self.log(format!("[+] Cutscene saved: {}", path.display()));
                }
                Err(error) => self.log(format!("[!] write OMP failed: {error}")),
            },
            Err(error) => self.log(format!("[!] rebuild OMP failed: {error}")),
        }
    }

    fn undo_cutscene(&mut self) {
        use treovl_core::engine::assets::world::map as m;
        let Some(path) = self.loaded_level.clone() else {
            self.log("[!] Load an .omp first");
            return;
        };
        if let Some(prev) = self.cutscene_editor.undo_stack.pop() {
            if let Ok(current) = std::fs::read(&path) {
                self.cutscene_editor.redo_stack.push(current);
            }
            match std::fs::write(&path, &prev) {
                Ok(()) => {
                    if let Ok(data) = std::fs::read(&path) {
                        if let Ok(item120) = m::extract_master_item(&data, 120) {
                            let _ = item120;
                        }
                        self.level_logic = Some(crate::state::LevelLogic {
                            cutscenes: m::extract_all_cutscenes(&data),
                            quests: m::extract_quest_logic(&data),
                            cameras: m::parse_map_cameras(&data),
                        });
                    }
                    self.log(format!("[+] Undo cutscene edit in {}", path.display()));
                }
                Err(e) => self.log(format!("[!] Undo failed: {e}")),
            }
        } else {
            self.log("[!] Nothing to undo".to_string());
        }
    }

    fn redo_cutscene(&mut self) {
        use treovl_core::engine::assets::world::map as m;
        let Some(path) = self.loaded_level.clone() else {
            self.log("[!] Load an .omp first");
            return;
        };
        if let Some(next) = self.cutscene_editor.redo_stack.pop() {
            if let Ok(current) = std::fs::read(&path) {
                self.cutscene_editor.undo_stack.push(current);
            }
            match std::fs::write(&path, &next) {
                Ok(()) => {
                    if let Ok(data) = std::fs::read(&path) {
                        self.level_logic = Some(crate::state::LevelLogic {
                            cutscenes: m::extract_all_cutscenes(&data),
                            quests: m::extract_quest_logic(&data),
                            cameras: m::parse_map_cameras(&data),
                        });
                    }
                    self.log(format!("[+] Redo cutscene edit in {}", path.display()));
                }
                Err(e) => self.log(format!("[!] Redo failed: {e}")),
            }
        } else {
            self.log("[!] Nothing to redo".to_string());
        }
    }

    pub(crate) fn perform_action(&mut self, action: GuiAction) {
        use treovl_core::engine::container::authoring::{add_container, add_leaf};
        use treovl_core::engine::container::sync::clean_rebuild_project;

        match action {
            GuiAction::OpenAssetsFolder => {
                if let Some(dir) = crate::dialogs::pick_folder() {
                    self.open_project(dir);
                }
            }
            GuiAction::CleanRebuild => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let (tx, rx) = std::sync::mpsc::channel();
                self.worker_rx = Some(rx);
                self.is_busy = true;
                self.progress_value = 0.0;
                self.progress_label = "Clean rebuild".into();
                std::thread::spawn(move || {
                    let _ = tx.send(WorkerMsg::Progress(0.25, "Restoring chunks".into()));
                    match clean_rebuild_project(&dir) {
                        Ok(n) => {
                            let _ = tx.send(WorkerMsg::Done(format!(
                                "[+] Clean rebuild: {n} chunks restored"
                            )));
                        }
                        Err(e) => {
                            let _ = tx.send(WorkerMsg::Error(format!("Clean rebuild failed: {e}")));
                        }
                    }
                });
            }
            GuiAction::MassUnpack => {
                let Some(src) = crate::dialogs::pick_folder() else {
                    return;
                };
                // The destination follows the installation layout: picking the
                // game root or Resources unpacks into <game>/Extract.
                let dst = treovl_core::engine::container::project::default_mass_unpack_dir(&src);
                self.log(format!(
                    "[*] Mass unpack {} -> {}",
                    src.display(),
                    dst.display()
                ));
                let (tx, rx) = std::sync::mpsc::channel();
                self.worker_rx = Some(rx);
                self.is_busy = true;
                self.progress_value = 0.0;
                self.progress_label = "Mass unpack".into();
                let log_path = crate::logs::mass_unpack_log_file();
                if let Err(e) = std::thread::Builder::new()
                    .name("treovl-mass-unpack".into())
                    .stack_size(16 * 1024 * 1024)
                    .spawn(move || {
                        let progress = |value: f32, label: &str| {
                            let _ = tx.send(WorkerMsg::Progress(value, label.to_string()));
                        };
                        match treovl_core::engine::project::mass_unpack(
                            &src, &dst, Some(&progress), Some(&log_path),
                        ) {
                            Ok(summary) => {
                                let _ = tx.send(WorkerMsg::Done(format!(
                                    "[+] Mass unpack: {} unpacked, {} skipped, {} failed, {} chunks; log {}",
                                    summary.unpacked, summary.skipped, summary.failed, summary.chunks,
                                    log_path.display()
                                )));
                            }
                            Err(error) => {
                                let _ = tx.send(WorkerMsg::Error(format!(
                                    "[!] Mass unpack failed: {error:#}; log {}",
                                    log_path.display()
                                )));
                                let _ = tx.send(WorkerMsg::Done("Mass unpack stopped".into()));
                            }
                        }
                    })
                {
                    self.log(format!("[!] Cannot start mass unpack: {e}"));
                    self.is_busy = false;
                    self.worker_rx = None;
                }
            }
            GuiAction::AddLeaf { parent, id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                let Some(src) = rfd::FileDialog::new()
                    .add_filter("Raw chunk", &["bin"])
                    .pick_file()
                else {
                    return;
                };
                match add_leaf(&dir, &src, &parent, id) {
                    Ok(node) => {
                        self.log(format!("[+] Added leaf {node} from {}", src.display()));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Add leaf failed: {e}")),
                }
            }
            GuiAction::AddContainer { parent, id } => {
                let Some(dir) = self.project_dir.clone() else {
                    self.log("[!] No project loaded");
                    return;
                };
                match add_container(&dir, &parent, id) {
                    Ok(node) => {
                        self.log(format!("[+] Added container {node}"));
                        self.refresh_after_edit();
                    }
                    Err(e) => self.log(format!("[!] Add container failed: {e}")),
                }
            }
            GuiAction::GenerateFaceFxDumps => self.generate_facefx_dumps(),
            GuiAction::CreatePatch => self.create_patch(),
            GuiAction::ApplyPatch => self.apply_patch(),
            GuiAction::ApplyMod { id } => self.apply_mod(id),
            GuiAction::ApplyProfile => self.apply_profile(),
            GuiAction::RevertMod { id } => self.revert_mod(id),
            GuiAction::PackageMod => self.package_mod(),
            GuiAction::InstallModPackage => self.install_mod_package(),
            GuiAction::Convert { tab, idx } => self.perform_convert(tab, idx),
            GuiAction::ExportImage => self.export_texture_image(),
            GuiAction::ReplaceImage => self.replace_texture_image(),
            GuiAction::ValidateChunk => self.validate_selected_chunk(),
            GuiAction::DumpTagTree => self.dump_selected_tag_tree(),
            GuiAction::ResetVanilla => self.reset_selected_to_vanilla(),
            GuiAction::LoadFaceFx { index, name, json } => {
                self.viewport.facefx_anim = index;
                match self.scene.as_mut() {
                    Some(s) => match s.load_face_animation(json.as_bytes(), true) {
                        Ok(_) => self.log(format!("[+] Playing FaceFX clip {index}: {name}")),
                        Err(e) => self.log(format!("[!] FaceFX clip load failed: {e}")),
                    },
                    None => self.log(format!("[+] Selected FaceFX clip {index}: {name}")),
                }
            }
            GuiAction::LoadHdri(path) => match std::fs::read(&path) {
                Ok(bytes) => match self.scene.as_mut() {
                    Some(s) => match s.load_hdri(&bytes) {
                        Ok(info) => self.log(format!("[+] {info}: {}", path.display())),
                        Err(e) => self.log(format!("[!] HDRI failed: {e}")),
                    },
                    None => self.log("[!] No scene"),
                },
                Err(e) => self.log(format!("[!] Cannot read HDRI: {e}")),
            },
            GuiAction::SelectEntity(index) => {
                if index < self.entities.len() {
                    self.active_entity = Some(index);
                }
            }
            GuiAction::DisassembleShader { file } => {
                let result = (|| -> anyhow::Result<()> {
                    let tokens = std::fs::read(&file)?;
                    let listing = treovl_core::engine::assets::shader::disassemble(&tokens)?;
                    let out = file.with_extension("asm");
                    std::fs::write(&out, listing.text())?;
                    self.log(format!("[+] disassembled -> {}", out.display()));
                    Ok(())
                })();
                if let Err(error) = result {
                    self.log(format!("[!] disassemble failed: {error}"));
                }
            }
            GuiAction::RewriteCell {
                file,
                row,
                column,
                text,
            } => {
                let saved = (|| -> anyhow::Result<()> {
                    let xml = std::fs::read_to_string(&file)?;
                    let rewritten =
                        treovl_core::engine::assets::logic::spreadsheet_edit::rewrite_cell(
                            &xml,
                            treovl_core::engine::assets::logic::spreadsheet_edit::CellPosition {
                                row,
                                column,
                            },
                            &text,
                        )?;
                    std::fs::write(&file, rewritten.xml)?;
                    Ok(())
                })();
                match saved {
                    Ok(()) => self.log(format!(
                        "[+] rewrote cell ({row},{column}) in {}",
                        file.display()
                    )),
                    Err(error) => self.log(format!("[!] rewriteCell failed: {error}")),
                }
            }
            GuiAction::CutsceneOp(op) => self.apply_cutscene_op(op),
            GuiAction::UndoCutscene => self.undo_cutscene(),
            GuiAction::RedoCutscene => self.redo_cutscene(),

            GuiAction::LoadCubemap(path) => match std::fs::read(&path) {
                Ok(bytes) => match self.scene.as_mut() {
                    Some(s) => match s.load_cubemap(&bytes) {
                        Ok(info) => self.log(format!("[+] {info}: {}", path.display())),
                        Err(e) => self.log(format!("[!] Cubemap failed: {e}")),
                    },
                    None => self.log("[!] No scene"),
                },
                Err(e) => self.log(format!("[!] Cannot read cubemap: {e}")),
            },
            GuiAction::LoadDemoHdri => {
                const DEMO: &[u8] =
                    include_bytes!("../../../crates/treovl-render/shaders/hdri/studio_sky.hdr");
                if let Some(s) = self.scene.as_mut() {
                    match s.load_hdri(DEMO) {
                        Ok(info) => self.log(format!("[+] {info} (demo studio sky)")),
                        Err(e) => self.log(format!("[!] Demo HDRI failed: {e}")),
                    }
                }
            }
            GuiAction::ClearHdri => {
                if let Some(s) = self.scene.as_mut() {
                    s.clear_hdri();
                    self.log("[*] HDRI cleared");
                }
            }
            GuiAction::SetFontScale(scale) => {
                self.imgui.style_mut().set_font_scale_main(scale);
            }
            GuiAction::NlaLoadClip { .. }
            | GuiAction::NlaSetWeight { .. }
            | GuiAction::NlaSetBlend { .. }
            | GuiAction::NlaToggleMute(..)
            | GuiAction::NlaToggleSolo(..)
            | GuiAction::NlaToggleLoop(..)
            | GuiAction::NlaSetOffset { .. }
            | GuiAction::NlaSetScale { .. }
            | GuiAction::NlaSetFade { .. }
            | GuiAction::NlaAddTrack
            | GuiAction::NlaRemoveTrack(..)
            | GuiAction::TogglePlay
            | GuiAction::SetTime(..)
            | GuiAction::NlaSetInfluenceKey { .. }
            | GuiAction::NlaAddInfluenceKey { .. }
            | GuiAction::NlaRemoveInfluenceKey { .. }
            | GuiAction::NlaClearInfluenceKeys(..) => self.handle_nla_action(action),
            GuiAction::CharacterAddPart
            | GuiAction::CharacterRemovePart(..)
            | GuiAction::CharacterMovePart { .. }
            | GuiAction::CharacterSetPartEnabled { .. }
            | GuiAction::CharacterSetPartRig { .. }
            | GuiAction::CharacterAutoAssemble
            | GuiAction::CharacterClear
            | GuiAction::CharacterSavePreset { .. }
            | GuiAction::CharacterLoadPreset { .. } => self.handle_character_action(action),
            GuiAction::UpdateTransform => {
                if let Some(i) = self.active_entity {
                    let name = self
                        .entities
                        .get(i)
                        .map(|e| e.name.clone())
                        .unwrap_or_default();
                    if let Some(e) = self.entities.get_mut(i) {
                        e.transform = self.transform;
                    }
                    self.log(format!("[+] Transform applied to {name}"));
                } else {
                    self.log("[*] Transform stored as default scene transform");
                }
            }
            GuiAction::ScanAssetLibrary { .. }
            | GuiAction::ScanAssetPacks { .. }
            | GuiAction::VerifyExtract { .. }
            | GuiAction::ScanUnpackedFolder { .. }
            | GuiAction::ScanEffects { .. }
            | GuiAction::LoadEffects { .. }
            | GuiAction::SaveEffect { .. }
            | GuiAction::EditEffect { .. }
            | GuiAction::EditAction { .. }
            | GuiAction::EditActionOp { .. }
            | GuiAction::UndoEffects
            | GuiAction::RedoEffects
            | GuiAction::SetQuestField { .. }
            | GuiAction::SaveQuestSpf { .. }
            | GuiAction::ExtractVoiceSamples { .. } => self.handle_library_action(action),
            GuiAction::LoadLevel { .. }
            | GuiAction::UnpackLevelDependencies { .. }
            | GuiAction::ApplyMapState { .. }
            | GuiAction::SetStagePieces { .. }
            | GuiAction::LookThroughCamera { .. }
            | GuiAction::MoveLevelPart { .. }
            | GuiAction::RotateLevelPart { .. }
            | GuiAction::ClearLevel => self.handle_level_action(action),
            GuiAction::LoadCollision { .. }
            | GuiAction::ToggleCollision
            | GuiAction::ClearCollision => self.handle_collision_action(action),
            GuiAction::SelectRig(index) => {
                self.rig_cache.selected = index;
                self.rig_dirty = true;
                if let Some(rig) = self.rig_cache.rigs.get(index) {
                    self.log(format!(
                        "[+] Selected rig '{}' ({} bones)",
                        rig.name,
                        rig.bones.len()
                    ));
                }
            }
            GuiAction::LoadAnim(path) => {
                let json = path.extension().and_then(|e| e.to_str()) == Some("json");
                if let Ok(bytes) = std::fs::read(&path)
                    && let Some(s) = self.scene.as_mut()
                {
                    match s.load_animation(&bytes, json) {
                        Ok(name) => self.log(format!("[+] Loaded animation: {name}")),
                        Err(e) => self.log(format!("[!] Animation load failed: {e}")),
                    }
                }
            }
        }
    }
}

#[allow(clippy::ptr_arg)] // edit in place inside the owned list
fn edit_omp_track(
    bodies: &mut Vec<Vec<u8>>,
    body: usize,
    track: usize,
    edit_track_fn: impl FnOnce(&[u8]) -> anyhow::Result<Vec<u8>>,
) -> anyhow::Result<()> {
    use treovl_core::engine::assets::world::map as m;
    let body_ref = bodies
        .get_mut(body)
        .ok_or_else(|| anyhow::anyhow!("no body"))?;
    let body_bytes = body_ref.clone();
    let mut tracks = m::raw_tracks_in_body(&body_bytes);
    let track_ref = tracks
        .get_mut(track)
        .ok_or_else(|| anyhow::anyhow!("no track"))?;
    *track_ref = edit_track_fn(track_ref)?;
    *body_ref = m::rebuild_body_tracks(&body_bytes, &tracks)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{chunk_rel_path, instance_glam};
    use std::path::{Path, PathBuf};

    #[test]
    fn instance_matrix_keeps_the_translation_in_the_fourth_column() {
        let inst: treovl_core::engine::assets::world::map::MapInstance =
            serde_json::from_str(
                r#"{"id":1,"name":"x","category":"y","mesh_ref":"z","position":[10.0,20.0,30.0],"rotation":[0.0,0.0,0.0,1.0]}"#,
            )
            .expect("instance");
        let matrix = instance_glam(&inst, 1.0);
        // The display correction maps the origin to (x, z, -y); the vertex
        // shader's (x, -z, y) turns that back into the raw position.
        let placed = matrix.transform_point3(glam::Vec3::ZERO);
        assert!((placed - glam::Vec3::new(10.0, 30.0, -20.0)).length() < 1e-5);
        // A unit offset along x stays a unit offset (no perspective divide).
        let offset = matrix.transform_point3(glam::Vec3::X) - placed;
        assert!((offset.length() - 1.0).abs() < 1e-5);
    }

    /// FaceFX clip dumps are written by the external FaceFX dump pipeline;
    /// without them no face clip can be discovered.
    fn has_facefx_dumps(character: &treovl_core::engine::project::CharacterInfo) -> bool {
        let dir = Path::new(&character.source_file)
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .map(|dir| dir.join("edit/facefx"));
        dir.is_some_and(|dir| {
            std::fs::read_dir(dir).ok().is_some_and(|entries| {
                entries.flatten().any(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .ends_with(".facefx.json")
                })
            })
        })
    }

    #[test]
    fn instance_world_maps_local_vertices_into_game_space() {
        use treovl_core::engine::assets::world::map::placement::instance_matrix;
        let inst: treovl_core::engine::assets::world::map::MapInstance =
            serde_json::from_str(
                r#"{"id":1,"name":"x","category":"y","mesh_ref":"z","position":[10.0,20.0,30.0],"rotation":[0.0,0.7071068,0.0,0.7071068]}"#,
            )
            .expect("instance");
        let matrix = super::instance_world(&inst, 1.0);
        let m = instance_matrix(inst.position, inst.rotation, 1.0);
        for v in [
            [0.0f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [2.0, 3.0, 4.0],
        ] {
            // What the shader does: convert the Z-up vertex, then the instance.
            let shader_input = glam::Vec3::new(v[0], -v[2], v[1]);
            let got = matrix.transform_point3(shader_input);
            // What the game does: row-vector p * M.
            let want = glam::Vec3::new(
                v[0] * m[0][0] + v[1] * m[1][0] + v[2] * m[2][0] + m[3][0],
                v[0] * m[0][1] + v[1] * m[1][1] + v[2] * m[2][1] + m[3][1],
                v[0] * m[0][2] + v[1] * m[1][2] + v[2] * m[2][2] + m[3][2],
            );
            assert!(
                (got - want).length() < 1e-4,
                "v={v:?} got={got:?} want={want:?}"
            );
        }
    }

    #[test]
    fn maps_absolute_chunk_to_data_relative() {
        let project = Path::new(r"E:\Games\Overlord\Extract\TestProject");
        let path = project.join("data/0/26/48/chunk_0055_id0x30.bin");
        assert_eq!(
            chunk_rel_path(&path, project).as_deref(),
            Some("data/0/26/48/chunk_0055_id0x30.bin")
        );
    }

    #[test]
    fn leaves_paths_without_data_component_untouched_for_fallback() {
        let project = PathBuf::from(r"C:\tmp\project");
        let outside = PathBuf::from(r"C:\elsewhere\file.bin");
        assert_eq!(chunk_rel_path(&outside, &project), None);
    }

    #[test]
    fn named_cutscene_clip_overrides_default_selection() {
        use treovl_core::engine::assets::world::map::{
            collect_actor_clip_bindings, extract_all_cutscenes,
        };
        use treovl_core::engine::project::{AssetLibrary, normalize_asset_tag};

        let root = treovl_base::data::test_game_root();
        let omp = root
            .join("Expansion/RaisingHellPack/Maps/domain_01/Main Domain/Exp - HalflingMain.omp");
        let (Ok(bytes), Ok(library)) = (std::fs::read(&omp), AssetLibrary::scan(&root)) else {
            return;
        };
        let bindings = collect_actor_clip_bindings(&extract_all_cutscenes(&bytes));
        let Some(entry) = bindings.get("minionmaster") else {
            return;
        };
        let Some(character) = library
            .characters
            .iter()
            .find(|c| normalize_asset_tag(&c.name) == "minionmaster")
        else {
            return;
        };
        let (body, face) = super::actor_clips(&library, character, Some(entry));
        let body = body.expect("named body clip");
        if let Some(face_name) = entry.face.as_deref()
            && has_facefx_dumps(character)
        {
            let face = face.expect("named FaceFX clip");
            assert_eq!(
                normalize_asset_tag(&face.name),
                normalize_asset_tag(face_name)
            );
        }
        // The `ActorAnimation` label is the engine identity `[MINION_MASTER]ANIM\1`,
        // which resolves to the clip named `Point`, not the FaceFX cue in `animation`.
        assert_eq!(
            normalize_asset_tag(&body.name),
            normalize_asset_tag("Point")
        );
    }

    #[test]
    fn actor_clips_are_discovered_for_authored_characters() {
        let Ok(library) =
            treovl_core::engine::project::AssetLibrary::scan(&treovl_base::data::test_game_root())
        else {
            return;
        };
        let Some(character) = library
            .characters
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case("Minion master") && !c.mesh_parts.is_empty())
        else {
            return;
        };
        let (body, face) = super::actor_clips(&library, character, None);
        assert!(body.is_some(), "no body animation discovered");
        if has_facefx_dumps(character) {
            assert!(face.is_some(), "no FaceFX clip discovered");
        }
    }
}
