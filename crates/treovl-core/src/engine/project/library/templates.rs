use super::*;

impl AssetLibrary {
    /// Index every object template of the whole installation by its global id.
    ///
    /// A template record has flag byte 2 == 70 (`0x0046xxxx` type ids) and a
    /// u32 global id in field 22: `(creator pack id << 22) | index`. This is
    /// the same index TowerHeart builds from all packs; it resolves markers
    /// whose creator pack differs from the OMP dependency slot.
    pub fn build_global_template_index(&self) -> HashMap<u32, PathBuf> {
        self.build_object_template_catalog(&[]).global_meshes
    }

    /// Everything an OMP marker can reach through its field-11 template id,
    /// built in a single pass over the library:
    ///
    /// * `meshes`, `labels`, `kinds`, `asset_paths`: the template asset keyed
    ///   by `(dependency index, object index)` (both the OMP dependency index
    ///   and the table position are accepted);
    /// * `global_meshes`: the same mesh keyed by the template global id;
    /// * `records`: the template fields (model links, scales, states) by
    ///   global id.
    ///
    /// One pass reads every asset file once instead of once per index.
    pub fn build_object_template_catalog(
        &self,
        dependencies: &[OmpDependency],
    ) -> ObjectTemplateCatalog {
        let projects: HashMap<String, Vec<u32>> = dependencies
            .iter()
            .enumerate()
            .filter_map(|(pos, dep)| {
                Path::new(&dep.rpk_filename).file_stem().map(|stem| {
                    (
                        stem.to_string_lossy().into_owned(),
                        vec![dep.index, pos as u32],
                    )
                })
            })
            .collect();
        let mut catalog = ObjectTemplateCatalog::default();
        // Some field-11 references point straight at a MESH entry instead of
        // going through an OBJ asset (e.g. dep 61 object 40 = MESH\40). Seed
        // those first; OBJ-derived identities below take precedence.
        for asset in &self.assets {
            if asset.kind != LibraryKind::Mesh {
                continue;
            }
            let Some(deps) = projects.get(&asset.project) else {
                continue;
            };
            let Some((_, mesh_id)) = asset.key.rsplit_once("MESH\\") else {
                continue;
            };
            let Ok(mesh_id) = mesh_id.parse::<u32>() else {
                continue;
            };
            for dep in deps {
                catalog
                    .meshes
                    .entry((*dep, mesh_id))
                    .or_insert_with(|| asset.chunk_path.clone());
            }
        }
        for asset in &self.assets {
            let Some(bytes) = self.read_asset(asset) else {
                continue;
            };
            if let Ok((type_id, fields)) = parse_typed_container(&bytes) {
                match type_id {
                    // environment preset: the global id names it
                    0x0400_0083 => {
                        if let Some(id) = fields
                            .iter()
                            .find(|(id, _)| *id == 22)
                            .and_then(|(_, data)| data.get(0..4))
                            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                            .filter(|id| *id != 0 && *id != u32::MAX)
                        {
                            catalog
                                .environment_presets
                                .entry(id)
                                .or_insert_with(|| asset.chunk_path.clone());
                        }
                    }
                    // environment influencer: template id 22, preset id in
                    // the link 50 -> { 19 -> id }
                    0x0046_2103 => {
                        let template_id = fields
                            .iter()
                            .find(|(id, _)| *id == 22)
                            .and_then(|(_, data)| data.get(0..4))
                            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                            .unwrap_or(0);
                        let environment_id = fields
                            .iter()
                            .find(|(id, _)| *id == 50)
                            .and_then(|(_, data)| {
                                let list = treovl_base::format::list::parse_list(data, 0)?;
                                let entry = list.find(19)?;
                                let value = entry.data(data);
                                value
                                    .get(0..4)
                                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                            })
                            .filter(|id| *id != u32::MAX && *id != 0)
                            .unwrap_or(0);
                        if template_id != 0 {
                            catalog
                                .environment_influencers
                                .insert(template_id, environment_id);
                        }
                    }
                    _ if (type_id >> 16) & 0xFF == 0x46 => {
                        if let Some(record) = parse_template_record(type_id, &fields)
                            && record.global_id != 0
                        {
                            catalog.records.entry(record.global_id).or_insert(record);
                        }
                    }
                    _ => {}
                }
            }
            if asset.key.contains("OBJ\\")
                && let Some(object) = asset
                    .key
                    .rsplit_once("OBJ\\")
                    .and_then(|(_, object)| object.parse::<u32>().ok())
            {
                // A compound OBJ names many mesh parts: keep every one of
                // them, the level loader draws each part.
                let mut parts: Vec<PathBuf> = Vec::new();
                let mut first_label: Option<(String, String, PathBuf)> = None;
                for key in mesh_identity_keys(&bytes) {
                    let Some(resolved) = self.resolve_identity(&key) else {
                        continue;
                    };
                    if resolved.kind == LibraryKind::Mesh && !parts.contains(&resolved.chunk_path) {
                        parts.push(resolved.chunk_path.clone());
                    }
                    if first_label.is_none() {
                        first_label = Some((
                            resolved.display_name.clone(),
                            format!("{:?}", resolved.kind),
                            resolved.chunk_path.clone(),
                        ));
                    }
                }
                let identity_key = normalize_asset_tag(&asset.key);
                if let Some(first) = parts.first() {
                    catalog
                        .obj_models
                        .entry(identity_key.clone())
                        .or_insert_with(|| first.clone());
                }
                catalog
                    .obj_model_parts
                    .insert(identity_key.clone(), parts.clone());
                // Materials the model binds (the MESH records name none).
                let materials: Vec<String> = identity_refs(&bytes)
                    .into_iter()
                    .filter(|reference| reference.contains("]MAT\\"))
                    .collect();
                catalog.obj_materials.insert(identity_key, materials);
                if let Some((label, kind_name, path)) = first_label
                    && let Some(deps) = projects.get(&asset.project)
                {
                    for dep in deps {
                        if !parts.is_empty() && !catalog.meshes.contains_key(&(*dep, object)) {
                            catalog.meshes.insert((*dep, object), path.clone());
                        }
                        catalog.labels.insert((*dep, object), label.clone());
                        catalog.kinds.insert((*dep, object), kind_name.clone());
                        catalog.asset_paths.insert((*dep, object), path.clone());
                    }
                }
            }
        }
        // A mesh part may itself be an OBJ wrapper: expand until stable so a
        // nested model lists its real meshes.
        for _ in 0..4 {
            let mut changed = false;
            let keys: Vec<String> = catalog.obj_model_parts.keys().cloned().collect();
            for key in keys {
                let parts = catalog
                    .obj_model_parts
                    .get(&key)
                    .cloned()
                    .unwrap_or_default();
                let mut expanded: Vec<PathBuf> = Vec::new();
                for part in &parts {
                    let nested = self
                        .asset_for_path(part)
                        .map(|asset| normalize_asset_tag(&asset.key))
                        .and_then(|nested_key| catalog.obj_model_parts.get(&nested_key))
                        .cloned()
                        .filter(|nested| !nested.is_empty());
                    match nested {
                        Some(nested) => {
                            expanded.extend(nested);
                            changed = true;
                        }
                        None => expanded.push(part.clone()),
                    }
                }
                expanded.dedup();
                catalog.obj_model_parts.insert(key, expanded);
            }
            if !changed {
                break;
            }
        }

        /// Every drawable mesh part of one model link of the installation.
        fn model_parts(
            library: &AssetLibrary,
            catalog: &ObjectTemplateCatalog,
            chunk: &str,
        ) -> Vec<PathBuf> {
            let key = normalize_asset_tag(chunk);
            if let Some(parts) = catalog.obj_model_parts.get(&key) {
                return parts.clone();
            }
            match library.resolve_identity(chunk) {
                Some(asset) if asset.kind == LibraryKind::Mesh => {
                    vec![asset.chunk_path.clone()]
                }
                _ => Vec::new(),
            }
        }

        // Global-id fallback: the marker's field-11 value already is the
        // template id. The template's own model link resolves through the
        // identity map (an OBJ wrapper through all of its inner meshes), and
        // the result is also filed under the dependency id and table position
        // the creator pack matches.
        let template_parts: Vec<(u32, Vec<PathBuf>)> = catalog
            .records
            .iter()
            .map(|(global_id, record)| {
                let mut parts: Vec<PathBuf> = Vec::new();
                for chunk in &record.model_refs {
                    for part in model_parts(self, &catalog, chunk) {
                        if !parts.contains(&part) {
                            parts.push(part);
                        }
                    }
                }
                (*global_id, parts)
            })
            .collect();
        for (global_id, parts) in template_parts {
            let Some(mesh) = parts.first() else {
                continue;
            };
            catalog
                .global_meshes
                .entry(global_id)
                .or_insert_with(|| mesh.clone());
            catalog.global_model_parts.insert(global_id, parts.clone());
            for (pos, dep) in dependencies.iter().enumerate() {
                let creator = global_id >> 22;
                if creator != dep.index && creator != pos as u32 {
                    continue;
                }
                let object = global_id & 0x003F_FFFF;
                catalog
                    .meshes
                    .entry((dep.index, object))
                    .or_insert_with(|| mesh.clone());
                catalog
                    .meshes
                    .entry((pos as u32, object))
                    .or_insert_with(|| mesh.clone());
            }
        }
        // Every model link a template can show (default and per state), so a
        // state switch finds its mesh without re-resolving the library.
        let refs: Vec<String> = catalog
            .records
            .values()
            .flat_map(|record| {
                record
                    .model_refs
                    .iter()
                    .chain(record.states.iter().map(|(chunk, _)| chunk))
                    .cloned()
            })
            .collect();
        let resolved: Vec<(String, Vec<PathBuf>)> = refs
            .into_iter()
            .filter(|chunk| !chunk.is_empty())
            .map(|chunk| {
                (
                    normalize_asset_tag(&chunk),
                    model_parts(self, &catalog, &chunk),
                )
            })
            .collect();
        for (key, parts) in resolved {
            if parts.is_empty() || catalog.resolved_models.contains_key(&key) {
                continue;
            }
            catalog
                .resolved_models
                .insert(key.clone(), parts[0].clone());
            catalog.resolved_model_parts.insert(key, parts);
        }
        catalog
    }

    /// Parse every object template record of the installation and index it by
    /// global id. Unlike [`Self::build_global_template_index`], this keeps the
    /// template fields (name, chunk, model refs, distances, scales and state
    /// count) instead of only the resolved mesh path.
    pub fn build_template_records(&self) -> HashMap<u32, TemplateRecord> {
        self.build_object_template_catalog(&[]).records
    }

    /// Follow OMP marker template references to real mesh chunks.
    ///
    /// A marker stores a template global id in field 11. The template record
    /// names its model chunk, which resolves through the identity map; the
    /// result is also filed under `(dependency index, object index)` for the
    /// older spelling. This is data-driven: no per-map hardcoding.
    pub fn build_object_template_index(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), PathBuf> {
        self.build_object_template_catalog(dependencies).meshes
    }

    /// Names of template assets (mesh, VFX, light, parameter, ...) reachable
    /// from an OMP marker. Used to label locators that cannot be drawn as a
    /// mesh.
    pub fn build_object_template_labels(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), String> {
        self.build_object_template_catalog(dependencies).labels
    }

    /// Chunk paths of template assets of any kind, keyed by marker reference.
    pub fn build_object_template_asset_paths(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), PathBuf> {
        self.build_object_template_catalog(dependencies).asset_paths
    }

    /// Kind name of the template asset reachable from an OMP marker.
    /// Used by the GUI to pick a gizmo shape for VFX/light/parameter markers.
    pub fn build_object_template_kinds(
        &self,
        dependencies: &[OmpDependency],
    ) -> HashMap<(u32, u32), String> {
        self.build_object_template_catalog(dependencies).kinds
    }
}
