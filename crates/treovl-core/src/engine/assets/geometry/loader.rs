//! Geometry loader ported from TowerHeart (`src/formats/geometry/loader.hpp/.cpp`).
//!
//! A loader owns its pack and resolves chunks the pack does not hold through a
//! [`PackSource`], the way TowerHeart hands a `GeometryLoader` the packs of the
//! whole installation. Records read their bytes from the unpacked chunk file
//! they carry; tests can attach bytes in memory instead.
//!
//! Parsed records are cached for the life of the loader. Models attach their
//! meshes, materials resolve their texture slots, and skeletons/animations are
//! parsed from the record containers.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::{Context, Result, bail};

use super::model::{
    Animation, Bone, BoneTrack, Mat4, Material, MaterialScalar, Mesh, Model, ModelMesh, Obb,
    PositionKey, Quat, Skeleton, Sphere, TextureSlot, Vertex, VertexAttribute,
};
use crate::engine::assets::mesh::extract_mesh_geometry;
use crate::engine::assets::parse_typed_container;
use crate::engine::container::header::PrpHeader;
use crate::engine::format::{
    extract_slices_from_table, parse_raw_container_table, read_length_prefixed_string,
};
use crate::engine::math::{Vector3, Vector4};

/// Record class flags understood by this module (TowerHeart recordClass).
pub mod record_class {
    pub const K_MESH: [u8; 4] = [53, 0, 65, 0];
    pub const K_MODEL: [u8; 4] = [75, 0, 65, 0];
    pub const K_ANIMATION: [u8; 4] = [5, 0, 65, 0];
    pub const K_TEXTURE: [u8; 4] = [61, 0, 65, 0];
    pub const K_CUBE_MAP: [u8; 4] = [153, 0, 65, 0];

    pub fn is_material(flag: &[u8; 4]) -> bool {
        flag[1] == 6 && flag[2] == 65 && flag[3] == 0
    }
    pub fn is_texture(flag: &[u8; 4]) -> bool {
        *flag == K_TEXTURE || *flag == K_CUBE_MAP
    }
}

/// One asset record. `data` holds the chunk bytes when the record was built in
/// memory; otherwise `path` names the unpacked chunk file to read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    pub chunk: String,
    pub flag: [u8; 4],
    pub name: String,
    pub path: Option<PathBuf>,
    pub data: Option<Vec<u8>>,
    /// Byte range of the record inside `path` when the record lives in a pack.
    pub range: Option<(u64, usize)>,
}

impl Record {
    pub fn bytes(&self) -> Result<Vec<u8>> {
        if let Some(data) = &self.data {
            return Ok(data.clone());
        }
        let path = self
            .path
            .as_ref()
            .with_context(|| format!("record {} has no chunk file", self.chunk))?;
        match self.range {
            Some((offset, len)) => {
                let mut file = std::fs::File::open(path)
                    .with_context(|| format!("read {}", path.display()))?;
                file.seek(SeekFrom::Start(offset))?;
                let mut bytes = vec![0u8; len];
                file.read_exact(&mut bytes)?;
                Ok(bytes)
            }
            None => std::fs::read(path).with_context(|| format!("read {}", path.display())),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Pack {
    pub records: Vec<Record>,
}

impl Pack {
    /// Build a `Pack` from (chunk, flag, name) triples without chunk bytes.
    pub fn from_records<I>(records: I) -> Self
    where
        I: IntoIterator<Item = (String, [u8; 4], String)>,
    {
        Self {
            records: records
                .into_iter()
                .map(|(chunk, flag, name)| Record {
                    chunk,
                    flag,
                    name,
                    ..Record::default()
                })
                .collect(),
        }
    }

    /// Open a shipped `.prp`/`.psp` and index its main asset list (top item 26).
    /// Records keep their byte range, so geometry is read from the pack only
    /// when a loader asks for it.
    pub fn open_prp(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
        Self::from_prp_bytes(&bytes, path)
    }

    /// Parse a pack image already in memory.
    pub fn from_prp_bytes(bytes: &[u8], path: &Path) -> Result<Self> {
        let header = PrpHeader::read(bytes)?;
        if header.magic != "RPK" {
            bail!("{} has no RPK signature", path.display());
        }
        let mut end = bytes.len();
        if end >= 16 {
            let first =
                u32::from_le_bytes(bytes[end - 16..end - 12].try_into().unwrap_or_default());
            let second =
                u32::from_le_bytes(bytes[end - 12..end - 8].try_into().unwrap_or_default());
            if first == 0xDEAD_BEEF && second == 0xFEED_DEAF {
                end -= 16;
            }
        }
        let body = &bytes[..end];
        let top = parse_raw_container_table(body, 176, false)
            .with_context(|| format!("{} top level list is malformed", path.display()))?;
        let mut records = Vec::new();
        for (id, _, item) in extract_slices_from_table(body, &top) {
            if id != 26 {
                continue;
            }
            for (_, _, wrapper) in item_records(item) {
                parse_wrapper_records(wrapper, body, path, &mut records);
            }
        }
        Ok(Self { records })
    }

    /// Build a `Pack` from unpacked chunk files: the display name is the file
    /// stem, the chunk string is the `identity` key when one is known.
    pub fn from_paths<I>(records: I) -> Self
    where
        I: IntoIterator<Item = (String, String, [u8; 4], PathBuf)>,
    {
        Self {
            records: records
                .into_iter()
                .map(|(chunk, name, flag, path)| Record {
                    chunk,
                    flag,
                    name,
                    path: Some(path),
                    data: None,
                    range: None,
                })
                .collect(),
        }
    }
}

/// Wrapper list of item 26: each element is a list of records.
fn item_records(item: &[u8]) -> Vec<(u32, bool, &[u8])> {
    parse_raw_container_table(item, 0, false)
        .map(|table| extract_slices_from_table(item, &table))
        .unwrap_or_default()
}

fn parse_wrapper_records(wrapper: &[u8], body: &[u8], path: &Path, out: &mut Vec<Record>) {
    let Ok(table) = parse_raw_container_table(wrapper, 0, false) else {
        return;
    };
    for (_, _, record) in extract_slices_from_table(wrapper, &table) {
        if record.len() < 5 {
            continue;
        }
        let flag = [record[0], record[1], record[2], record[3]];
        let Ok(list) = parse_raw_container_table(record, 4, false) else {
            continue;
        };
        let fields = extract_slices_from_table(record, &list);
        let chunk = fields
            .iter()
            .find(|(id, _, _)| *id == 20)
            .and_then(|(_, _, data)| read_length_prefixed_string(data))
            .unwrap_or_default();
        let name = fields
            .iter()
            .find(|(id, _, _)| *id == 21)
            .and_then(|(_, _, data)| read_length_prefixed_string(data))
            .unwrap_or_default();
        let offset = (record.as_ptr() as usize - body.as_ptr() as usize) as u64;
        out.push(Record {
            chunk,
            flag,
            name,
            path: Some(path.to_path_buf()),
            data: None,
            range: Some((offset, record.len())),
        });
    }
}

/// Resolves a chunk no pack of the loader holds to the pack of the
/// installation that does. The index addresses the loader's pack list.
pub trait PackSource {
    fn pack_for(&self, chunk: &str) -> Option<usize>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DanglingReference {
    LeaveEmpty,
    MatchByName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
    pub pack: usize,
    pub record: usize,
}

impl Located {
    pub fn is_some(&self) -> bool {
        true
    }
}

type ClassCheck = fn(&[u8; 4]) -> bool;
type PaletteKey = (String, Vec<i32>);
type RecordFields = Vec<(u32, Vec<u8>)>;

struct IndexedSource {
    by_chunk: HashMap<String, usize>,
}

impl PackSource for IndexedSource {
    fn pack_for(&self, chunk: &str) -> Option<usize> {
        self.by_chunk.get(chunk).copied()
    }
}

pub struct GeometryLoader {
    packs: Vec<Pack>,
    primary: usize,
    dangling: DanglingReference,
    source: Option<Box<dyn PackSource>>,
    by_name: HashMap<String, Vec<usize>>,
    meshes: RwLock<HashMap<String, Arc<Mesh>>>,
    palettes: RwLock<HashMap<PaletteKey, Arc<Mesh>>>,
    materials: RwLock<HashMap<String, Arc<Material>>>,
}

impl GeometryLoader {
    pub fn new(packs: Vec<Pack>, dangling: DanglingReference) -> Self {
        let primary = 0;
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        if let Some(pack) = packs.get(primary) {
            for (i, record) in pack.records.iter().enumerate() {
                if !record.name.is_empty() {
                    by_name.entry(record.name.clone()).or_default().push(i);
                }
            }
        }
        Self {
            packs,
            primary,
            dangling,
            source: None,
            by_name,
            meshes: RwLock::new(HashMap::new()),
            palettes: RwLock::new(HashMap::new()),
            materials: RwLock::new(HashMap::new()),
        }
    }

    pub fn with_source(mut self, source: Box<dyn PackSource>) -> Self {
        self.source = Some(source);
        self
    }

    /// A loader over several installed packs: the first pack is the own pack,
    /// and the rest answer chunks it does not hold, like the installation
    /// packs behind a `GeometryLoader` in TowerHeart.
    pub fn from_installation(packs: Vec<Pack>, dangling: DanglingReference) -> Self {
        let mut by_chunk = HashMap::new();
        for (index, pack) in packs.iter().enumerate() {
            for record in &pack.records {
                if !record.chunk.is_empty() {
                    by_chunk.entry(record.chunk.clone()).or_insert(index);
                }
            }
        }
        let mut loader = Self::new(packs, dangling);
        loader.source = Some(Box::new(IndexedSource { by_chunk }));
        loader
    }

    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }

    pub fn primary_pack(&self) -> &Pack {
        &self.packs[self.primary]
    }

    pub fn dangling(&self) -> DanglingReference {
        self.dangling
    }

    /// Locate the record whose chunk string equals `chunk`: the own pack first,
    /// then the pack the source names.
    pub fn locate(&self, chunk: &str) -> Option<Located> {
        if chunk.is_empty() {
            return None;
        }
        if let Some(record) = self.packs[self.primary]
            .records
            .iter()
            .position(|r| r.chunk == chunk)
        {
            return Some(Located {
                pack: self.primary,
                record,
            });
        }
        let pack = self.source.as_ref()?.pack_for(chunk)?;
        let record = self
            .packs
            .get(pack)?
            .records
            .iter()
            .position(|r| r.chunk == chunk)?;
        Some(Located { pack, record })
    }

    /// Dangling-reference fallback: the chunk resolves to no record of any
    /// pack, the owner lives in the primary pack, and exactly one record of the
    /// primary pack of the wanted class carries `name`.
    pub fn match_by_name(
        &self,
        owner: &Located,
        chunk: &str,
        name: &str,
        wanted: ClassCheck,
    ) -> Option<Located> {
        if self.dangling != DanglingReference::MatchByName
            || self.source.is_none()
            || owner.pack != self.primary
            || chunk.is_empty()
            || name.is_empty()
            || self.locate(chunk).is_some()
        {
            return None;
        }
        let indices = self.by_name.get(name)?;
        let mut found = None;
        for &index in indices {
            if !wanted(&self.packs[self.primary].records[index].flag) {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some(index);
        }
        found.map(|record| Located {
            pack: self.primary,
            record,
        })
    }

    fn filter_primary(&self, pred: ClassCheck) -> Vec<Located> {
        self.packs[self.primary]
            .records
            .iter()
            .enumerate()
            .filter(|(_, record)| pred(&record.flag))
            .map(|(record, _)| Located {
                pack: self.primary,
                record,
            })
            .collect()
    }

    pub fn models(&self) -> Vec<Located> {
        self.filter_primary(|flag| *flag == record_class::K_MODEL)
    }
    pub fn meshes(&self) -> Vec<Located> {
        self.filter_primary(|flag| *flag == record_class::K_MESH)
    }
    pub fn animations(&self) -> Vec<Located> {
        self.filter_primary(|flag| *flag == record_class::K_ANIMATION)
    }
    pub fn materials(&self) -> Vec<Located> {
        self.filter_primary(record_class::is_material)
    }

    pub fn record(&self, loc: &Located) -> Option<&Record> {
        self.packs.get(loc.pack)?.records.get(loc.record)
    }

    fn bytes_of(&self, loc: &Located) -> Result<Vec<u8>> {
        self.record(loc)
            .with_context(|| format!("record {} is not in the loader", loc.record))?
            .bytes()
    }

    /// Load and cache a mesh record, without a model palette.
    pub fn load_mesh(&self, chunk: &str) -> Result<Mesh> {
        let located = self
            .locate(chunk)
            .with_context(|| format!("mesh chunk not found: {chunk}"))?;
        let record = self.record(&located).expect("located record");
        if record.flag != record_class::K_MESH {
            bail!("not a mesh record: {chunk}");
        }
        Ok((*self.mesh_of(located)?).clone())
    }

    /// A mesh with the bone palette of one model slot applied.
    pub fn mesh(&self, chunk: &str, skin_ids: &[i32]) -> Result<Arc<Mesh>> {
        let located = self
            .locate(chunk)
            .with_context(|| format!("mesh chunk not found: {chunk}"))?;
        self.mesh_of(located)
            .and_then(|mesh| self.apply_palette(chunk, mesh, skin_ids))
    }

    fn mesh_of(&self, located: Located) -> Result<Arc<Mesh>> {
        let record = self.record(&located).expect("located record");
        if record.flag != record_class::K_MESH {
            bail!(
                "mesh reference {} points at a non-mesh record",
                record.chunk
            );
        }
        if let Some(cached) = self.meshes.read().expect("mesh cache").get(&record.chunk) {
            return Ok(cached.clone());
        }
        let bytes = self.bytes_of(&located)?;
        let mut mesh = parse_mesh(&bytes, &record.chunk, &record.name)
            .with_context(|| format!("malformed mesh {}", record.chunk))?;
        if let Some(named) = self.match_by_name(
            &located,
            &mesh.material_chunk,
            &mesh.material_name,
            record_class::is_material,
        ) {
            mesh.stored_material_chunk = mesh.material_chunk.clone();
            mesh.material_chunk = self.record(&named).expect("located record").chunk.clone();
        }
        let mesh = Arc::new(mesh);
        let mut cache = self.meshes.write().expect("mesh cache");
        Ok(cache
            .entry(record.chunk.clone())
            .or_insert_with(|| mesh.clone())
            .clone())
    }

    fn apply_palette(&self, chunk: &str, mesh: Arc<Mesh>, skin_ids: &[i32]) -> Result<Arc<Mesh>> {
        if skin_ids.is_empty() {
            return Ok(mesh);
        }
        let key = (chunk.to_string(), skin_ids.to_vec());
        if let Some(cached) = self.palettes.read().expect("palette cache").get(&key) {
            return Ok(cached.clone());
        }
        let rigid = mesh.inverse_bind.is_empty() && skin_ids.len() == 1;
        if !rigid && skin_ids.len() != mesh.inverse_bind.len() {
            bail!(
                "bone map of {chunk} holds {} skin ids for {} inverse bind matrices",
                skin_ids.len(),
                mesh.inverse_bind.len()
            );
        }
        let mut variant = (*mesh).clone();
        variant.skin_ids = skin_ids.to_vec();
        let variant = Arc::new(variant);
        let mut cache = self.palettes.write().expect("palette cache");
        Ok(cache.entry(key).or_insert_with(|| variant.clone()).clone())
    }

    /// Load and cache a material with its texture slots resolved.
    pub fn load_material(&self, chunk: &str) -> Result<Material> {
        Ok((*self.material(chunk)?).clone())
    }

    pub fn material(&self, chunk: &str) -> Result<Arc<Material>> {
        let located = self
            .locate(chunk)
            .with_context(|| format!("material chunk not found: {chunk}"))?;
        let record = self.record(&located).expect("located record");
        if !record_class::is_material(&record.flag) {
            bail!("not a material record: {chunk}");
        }
        if let Some(cached) = self.materials.read().expect("material cache").get(chunk) {
            return Ok(cached.clone());
        }
        let bytes = self.bytes_of(&located)?;
        let mut material = parse_material(&bytes, chunk, &record.name, record.flag[0])
            .with_context(|| format!("malformed material {chunk}"))?;
        for slot in &mut material.textures {
            if slot.chunk.is_empty() {
                continue;
            }
            let mut target = self.locate(&slot.chunk);
            if target.is_none() {
                target =
                    self.match_by_name(&located, &slot.chunk, &slot.name, record_class::is_texture);
                if target.is_none() {
                    continue;
                }
                let target_record = self
                    .record(&target.expect("target"))
                    .expect("located record");
                slot.stored_chunk = slot.chunk.clone();
                slot.chunk = target_record.chunk.clone();
            }
            let target_record = self
                .record(&target.expect("target"))
                .expect("located record");
            if !record_class::is_texture(&target_record.flag) {
                bail!("material {chunk} texture slot points at a non-texture record");
            }
            slot.resolved = true;
        }
        let material = Arc::new(material);
        let mut cache = self.materials.write().expect("material cache");
        Ok(cache
            .entry(chunk.to_string())
            .or_insert_with(|| material.clone())
            .clone())
    }

    /// Parse a model and attach its meshes with their palettes.
    pub fn load_model(&self, chunk: &str) -> Result<Model> {
        let located = self
            .locate(chunk)
            .with_context(|| format!("model chunk not found: {chunk}"))?;
        let record = self.record(&located).expect("located record");
        if record.flag != record_class::K_MODEL {
            bail!("not a model record: {chunk}");
        }
        let bytes = self.bytes_of(&located)?;
        let mut model = parse_model(&bytes, chunk, &record.name)
            .with_context(|| format!("malformed model {chunk}"))?;

        for slot in &mut model.meshes {
            if slot.chunk.is_empty() {
                continue;
            }
            let mut target = self.locate(&slot.chunk);
            if target.is_none() {
                target = self.match_by_name(&located, &slot.chunk, &slot.name, is_mesh);
                if target.is_none() {
                    continue;
                }
                let target_record = self
                    .record(&target.expect("target"))
                    .expect("located record");
                slot.stored_chunk = slot.chunk.clone();
                slot.chunk = target_record.chunk.clone();
            }
            let target = target.expect("target");
            let mesh = self.mesh_of(target)?;
            if mesh.inverse_bind.is_empty() && slot.skin_ids.len() > 1 {
                continue;
            }
            if !mesh.inverse_bind.is_empty() && mesh.inverse_bind.len() != slot.skin_ids.len() {
                continue;
            }
            slot.mesh = Some(self.apply_palette(&slot.chunk, mesh, &slot.skin_ids)?);
        }

        let copied = model.meshes.iter().any(|slot| {
            slot.mesh.as_ref().is_some_and(|mesh| {
                !mesh.bounding_sphere.empty()
                    && mesh.bounding_sphere.center.x == model.volume_sphere.center.x
                    && mesh.bounding_sphere.center.y == model.volume_sphere.center.y
                    && mesh.bounding_sphere.center.z == model.volume_sphere.center.z
                    && mesh.bounding_sphere.radius == model.volume_sphere.radius
            })
        });
        if !copied {
            model.volume_sphere = Sphere::default();
        }
        Ok(model)
    }

    pub fn load_skeleton(&self, model_chunk: &str) -> Result<Skeleton> {
        let located = self
            .locate(model_chunk)
            .with_context(|| format!("model chunk not found: {model_chunk}"))?;
        let record = self.record(&located).expect("located record");
        if record.flag != record_class::K_MODEL {
            bail!("not a model record: {model_chunk}");
        }
        let bytes = self.bytes_of(&located)?;
        let skeleton = model_skeleton_field(&bytes)
            .with_context(|| format!("model has no skeleton: {model_chunk}"))?;
        parse_skeleton(&skeleton).with_context(|| format!("malformed skeleton of {model_chunk}"))
    }

    pub fn load_animation(&self, chunk: &str) -> Result<Animation> {
        let located = self
            .locate(chunk)
            .with_context(|| format!("animation chunk not found: {chunk}"))?;
        let record = self.record(&located).expect("located record");
        if record.flag != record_class::K_ANIMATION {
            bail!("not an animation record: {chunk}");
        }
        let bytes = self.bytes_of(&located)?;
        parse_animation(&bytes, chunk, &record.name)
            .with_context(|| format!("malformed animation {chunk}"))
    }
}

fn is_mesh(flag: &[u8; 4]) -> bool {
    *flag == record_class::K_MESH
}

fn fields_of(bytes: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    parse_typed_container(bytes)
        .map(|(_, fields)| fields)
        .context("record is not a typed container")
}

fn elements_of(bytes: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    let table =
        parse_raw_container_table(bytes, 0, false).context("block is not a container list")?;
    Ok(extract_slices_from_table(bytes, &table)
        .into_iter()
        .map(|(id, _, data)| (id, data.to_vec()))
        .collect())
}

fn field(fields: &[(u32, Vec<u8>)], id: u32) -> Option<&[u8]> {
    fields
        .iter()
        .find(|(field, _)| *field == id)
        .map(|(_, data)| data.as_slice())
}

fn i32_at(data: &[u8], offset: usize) -> Option<i32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(i32::from_le_bytes(bytes.try_into().ok()?))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

fn u64_at(data: &[u8], offset: usize) -> Option<u64> {
    let bytes = data.get(offset..offset + 8)?;
    Some(u64::from_le_bytes(bytes.try_into().ok()?))
}

fn f32_at(data: &[u8], offset: usize) -> Option<f32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(f32::from_le_bytes(bytes.try_into().ok()?))
}

fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_le_bytes(bytes.try_into().ok()?))
}

fn vec3_at(data: &[u8], offset: usize) -> Option<Vector3> {
    Some(Vector3 {
        x: f32_at(data, offset)?,
        y: f32_at(data, offset + 4)?,
        z: f32_at(data, offset + 8)?,
    })
}

fn quat_at(data: &[u8], offset: usize) -> Option<Quat> {
    Some(Quat {
        x: f32_at(data, offset)?,
        y: f32_at(data, offset + 4)?,
        z: f32_at(data, offset + 8)?,
        w: f32_at(data, offset + 12)?,
    })
}

fn mat4_at(data: &[u8], offset: usize) -> Option<Mat4> {
    let mut matrix = Mat4::default();
    for (row, values) in matrix.m.iter_mut().enumerate() {
        for (col, value) in values.iter_mut().enumerate() {
            *value = f32_at(data, offset + (row * 4 + col) * 4)?;
        }
    }
    Some(matrix)
}

fn obb_at(data: &[u8], offset: usize) -> Option<Obb> {
    Some(Obb {
        axes: [
            vec3_at(data, offset)?,
            vec3_at(data, offset + 12)?,
            vec3_at(data, offset + 24)?,
        ],
        half_size: vec3_at(data, offset + 36)?,
        center: vec3_at(data, offset + 48)?,
    })
}

fn fixed_string(data: &[u8], len: usize) -> String {
    let slice = &data[..data.len().min(len)];
    let end = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn reference(data: &[u8]) -> (String, String) {
    let Ok(elements) = elements_of(data) else {
        return (String::new(), String::new());
    };
    let chunk = field(&elements, 20)
        .and_then(read_length_prefixed_string)
        .unwrap_or_default();
    let name = field(&elements, 21)
        .and_then(read_length_prefixed_string)
        .unwrap_or_default();
    (chunk, name)
}

/// A chunk that starts with `[]` borrows the namespace of the record naming
/// it: `[]MESH\1` inside `[FIRE_BEETLE]OBJ\10` means `[FIRE_BEETLE]MESH\1`.
fn resolve_chunk(reference: &str, owner: &str) -> String {
    let Some(rest) = reference.strip_prefix("[]") else {
        return reference.to_string();
    };
    let Some(close) = owner.find(']') else {
        return reference.to_string();
    };
    format!("{}{}", &owner[..=close], rest)
}

fn counted_block(data: &[u8], item_size: usize, what: &str) -> Result<(i32, Option<Vec<u8>>)> {
    let elements = elements_of(data).with_context(|| format!("{what} block is not a list"))?;
    let (Some(count), Some(bytes)) = (field(&elements, 21), field(&elements, 22)) else {
        return Ok((0, None));
    };
    let count = i32_at(count, 0).with_context(|| format!("{what} count is truncated"))?;
    if count < 0 || count as usize * item_size != bytes.len() {
        bail!(
            "{what} buffer holds {} bytes for {count} items",
            bytes.len()
        );
    }
    Ok((count, Some(bytes.to_vec())))
}

fn multiply(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = Mat4::default();
    for (row, values) in out.m.iter_mut().enumerate() {
        for (col, value) in values.iter_mut().enumerate() {
            *value = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

fn nearly(a: &Mat4, b: &Mat4) -> bool {
    (0..4).all(|row| (0..4).all(|col| (a[row][col] - b[row][col]).abs() <= 1e-4))
}

fn skin_to_game() -> Mat4 {
    let mut out = Mat4::identity();
    out[1][1] = 0.0;
    out[1][2] = 1.0;
    out[2][1] = -1.0;
    out[2][2] = 0.0;
    out
}

/// World matrix of the local node the mesh hangs on: local * world(parent).
fn node_placement(mesh: &Mesh) -> Mat4 {
    let mut out = Mat4::identity();
    let mut index = mesh.local_attach_node;
    for _ in 0..mesh.local_nodes.len() {
        if index < 0 || index as usize >= mesh.local_nodes.len() {
            break;
        }
        let node = &mesh.local_nodes[index as usize];
        out = multiply(&out, &node.matrix);
        index = node.parent();
    }
    out
}

fn space_of(placement: &Mat4) -> super::model::Space {
    if nearly(placement, &Mat4::identity()) {
        super::model::Space::Game
    } else if nearly(placement, &skin_to_game()) {
        super::model::Space::Skin
    } else {
        super::model::Space::Local
    }
}

fn parse_skin_block(skin: &[u8], mesh: &mut Mesh) -> Result<()> {
    let elements = elements_of(skin)?;
    if let Some(root) = field(&elements, 20).and_then(|data| i32_at(data, 0)) {
        mesh.local_node_of_mesh = root;
    }
    if let Some(attach) = field(&elements, 23).and_then(|data| i32_at(data, 0)) {
        mesh.local_attach_node = attach;
    }
    if let Some(count) = field(&elements, 21).and_then(|data| i32_at(data, 0))
        && let Some(data) = field(&elements, 22)
        && count >= 0
        && count as usize * 160 == data.len()
    {
        for index in 0..count as usize {
            let base = index * 160;
            let node = &data[base..base + 160];
            let mut links = [-1i32; 6];
            for (slot, link) in links.iter_mut().enumerate() {
                *link = i32_at(node, 136 + slot * 4).unwrap_or(-1);
            }
            mesh.local_nodes.push(super::model::LocalNode {
                name: fixed_string(node, 32),
                matrix: mat4_at(node, 32).context("local node matrix truncated")?,
                scale: vec3_at(node, 96).context("local node scale truncated")?,
                translation: vec3_at(node, 108).context("local node translation truncated")?,
                rotation: quat_at(node, 120).context("local node rotation truncated")?,
                links,
            });
        }
    }
    if let Some(matrices) = field(&elements, 24)
        && let Ok((count, Some(data))) = counted_block(matrices, 64, "inverse bind")
    {
        for index in 0..count as usize {
            mesh.inverse_bind
                .push(mat4_at(&data, index * 64).context("inverse bind matrix truncated")?);
        }
    }
    if let Some(boxes) = field(&elements, 25)
        && let Ok((count, Some(data))) = counted_block(boxes, 60, "bone box")
    {
        for index in 0..count as usize {
            mesh.bone_boxes
                .push(obb_at(&data, index * 60).context("bone box truncated")?);
        }
    }
    Ok(())
}

fn parse_boxes(data: &[u8], mesh: &mut Mesh) -> Result<()> {
    let Ok((count, data)) = counted_block(data, 60, "box array") else {
        return Ok(()); // an unused field stores the one byte empty list
    };
    if let Some(data) = data {
        for index in 0..count as usize {
            mesh.boxes
                .push(obb_at(&data, index * 60).context("box truncated")?);
        }
    }
    Ok(())
}

fn parse_bvh(data: &[u8], mesh: &mut Mesh) -> Result<()> {
    let elements = elements_of(data)?;
    let (Some(count), Some(nodes)) = (field(&elements, 20), field(&elements, 21)) else {
        return Ok(());
    };
    let count = i32_at(count, 0).context("hierarchy count truncated")?;
    if count < 0 || count as usize * 64 != nodes.len() {
        bail!("hierarchy holds {} bytes for {count} nodes", nodes.len());
    }
    for index in 0..count as usize {
        let base = index * 64;
        let node = &nodes[base..base + 64];
        mesh.bvh.nodes.push(super::model::BvhNode {
            bx: obb_at(node, 0).context("hierarchy box truncated")?,
            first: u16_at(node, 60).unwrap_or(0),
            second: u16_at(node, 62).unwrap_or(0),
        });
    }
    if let Some(order) = field(&elements, 22) {
        let block = elements_of(order)?;
        if let (Some(triangles), Some(data)) = (field(&block, 22), field(&block, 23)) {
            let count = i32_at(triangles, 0).context("triangle order count truncated")?;
            if count < 0 || count as usize * 2 != data.len() {
                bail!(
                    "triangle order holds {} bytes for {count} triangles",
                    data.len()
                );
            }
            for index in 0..count as usize {
                mesh.bvh.order.push(u16_at(data, index * 2).unwrap_or(0));
            }
        }
    }
    Ok(())
}

fn element_size(ty: u8) -> u32 {
    match ty {
        1 => 8,
        2 => 12,
        3 => 16,
        4 | 7 => 1,
        15 => 4,
        _ => 0,
    }
}

fn expected_type(usage: u8) -> u8 {
    match usage {
        1 | 4 | 13 => 2,
        5 => 1,
        6 => 15,
        9 => 3,
        10 => 7,
        11 => 4,
        _ => 0,
    }
}

/// Field 11.20: the vertex declaration. Byte pairs are usage index, stream,
/// usage and type; elements follow one another and their sizes sum to the
/// declared stride.
fn parse_declaration(data: &[u8]) -> Result<(u8, Vec<VertexAttribute>)> {
    let elements = elements_of(data)?;
    let kind = field(&elements, 20)
        .and_then(|data| data.first().copied())
        .context("vertex declaration has no kind")?;
    let stride = field(&elements, 21)
        .and_then(|data| i32_at(data, 0))
        .context("vertex declaration has no stride")?;
    let count = field(&elements, 22)
        .and_then(|data| i32_at(data, 0))
        .context("vertex declaration has no element count")?;
    let descriptors = field(&elements, 23).context("vertex declaration has no elements")?;
    if count < 0 || count as usize * 4 != descriptors.len() {
        bail!(
            "vertex declaration holds {} bytes for {count} elements",
            descriptors.len()
        );
    }
    let mut attributes = Vec::with_capacity(count as usize);
    let mut offset = 0u32;
    for index in 0..count as usize {
        let raw = u32_at(descriptors, index * 4).context("vertex element truncated")?;
        let attribute = VertexAttribute {
            usage_index: (raw & 0xFF) as u8,
            stream: ((raw >> 8) & 0xFF) as u8,
            usage: ((raw >> 16) & 0xFF) as u8,
            ty: ((raw >> 24) & 0xFF) as u8,
            offset,
            size: 0,
        };
        let size = element_size(attribute.ty);
        if size == 0 {
            bail!("unknown vertex element type {}", attribute.ty);
        }
        let want = expected_type(attribute.usage);
        if want != 0 && want != attribute.ty {
            bail!(
                "vertex usage {} has type {} instead of {want}",
                attribute.usage,
                attribute.ty
            );
        }
        attributes.push(VertexAttribute { size, ..attribute });
        offset += size;
    }
    if offset == 0 {
        bail!("vertex declaration is empty");
    }
    if stride != offset as i32 {
        bail!("vertex stride is {stride}, the elements take {offset} bytes");
    }
    Ok((kind, attributes))
}

fn validate_vertices(data: &[u8], layout: &super::model::VertexLayout) -> Result<usize> {
    let elements = elements_of(data)?;
    let declaration = field(&elements, 20).context("vertex block is incomplete")?;
    let count = field(&elements, 21)
        .and_then(|data| i32_at(data, 0))
        .context("vertex block is incomplete")?;
    let vertices = field(&elements, 22).context("vertex block is incomplete")?;
    let (_, attributes) = parse_declaration(declaration)?;
    if attributes.len() != layout.attributes.len() {
        bail!("vertex declaration disagrees with the decoded buffer");
    }
    if count < 0 || count as usize * layout.stride as usize != vertices.len() {
        bail!(
            "vertex buffer holds {} bytes, {count} vertices of {} bytes do not fit",
            vertices.len(),
            layout.stride
        );
    }
    Ok(count as usize)
}

fn validate_indices(data: &[u8], vertex_count: usize) -> Result<()> {
    let elements = elements_of(data)?;
    let primitive = field(&elements, 20)
        .and_then(|data| data.first().copied())
        .context("index block is incomplete")?;
    if primitive != 1 {
        bail!("unsupported primitive type {primitive}");
    }
    let count = field(&elements, 21)
        .and_then(|data| i32_at(data, 0))
        .context("index block is incomplete")?;
    let indices = field(&elements, 22).context("index block is incomplete")?;
    if count < 0 || count % 3 != 0 {
        bail!("index count {count} is not a whole number of triangles");
    }
    // Overlord I stores 16-bit indices; several Overlord II meshes store 32.
    let width = if count as usize * 2 == indices.len() {
        2
    } else if count as usize * 4 == indices.len() {
        4
    } else {
        bail!(
            "index buffer holds {} bytes for {count} indices",
            indices.len()
        );
    };
    for index in 0..count as usize {
        let value = if width == 2 {
            u16_at(indices, index * 2).context("index truncated")? as u32
        } else {
            u32_at(indices, index * 4).context("index truncated")?
        } as usize;
        if value >= vertex_count {
            bail!("index {value} addresses {vertex_count} vertices");
        }
    }
    Ok(())
}

/// Parse a mesh record. Vertex data comes from the shared mesh parser; the
/// declaration, index buffer, record references, bounds and palette matrices
/// are validated and read here.
pub fn parse_mesh(bytes: &[u8], chunk: &str, name: &str) -> Result<Mesh> {
    let parsed = extract_mesh_geometry(bytes)?;
    let mut mesh = Mesh {
        chunk: chunk.to_string(),
        name: name.to_string(),
        skinned: parsed.is_skinned,
        raw_vertices: Vec::new(),
        ..Mesh::default()
    };

    for index in 0..parsed.positions.len() {
        mesh.vertices.push(Vertex {
            position: parsed.positions[index],
            normal: parsed.normals.get(index).copied().unwrap_or_default(),
            uv: parsed.uvs.get(index).copied().unwrap_or_default(),
            tangent: parsed.tangents.get(index).copied().unwrap_or(Vector4 {
                w: 1.0,
                ..Vector4::default()
            }),
            bone_index: parsed
                .joints
                .get(index)
                .map(|joint| joint.map(|value| value as u8))
                .unwrap_or([0; 4]),
            bone_weight: parsed
                .weights
                .get(index)
                .map(|weight| [weight.x, weight.y, weight.z, weight.w])
                .unwrap_or([1.0, 0.0, 0.0, 0.0]),
            color: parsed.colors.get(index).copied().unwrap_or(0xFFFF_FFFF),
        });
    }
    mesh.indices = parsed.indices;
    mesh.sprite_anchors = parsed.sprite_anchors;

    let fields = fields_of(bytes)?;
    let geometry = field(&fields, 1).context("mesh record carries no geometry")?;
    let parts = elements_of(geometry)?;
    let vertices_block = field(&parts, 11).context("mesh has no vertex buffer")?;
    let vertex_elements = elements_of(vertices_block)?;
    let declaration = field(&vertex_elements, 20)
        .context("vertex block is incomplete")?
        .to_vec();
    let (kind, attributes) = parse_declaration(&declaration)?;
    let stride: u32 = attributes.iter().map(|attribute| attribute.size).sum();
    mesh.layout = super::model::VertexLayout {
        attributes,
        stride,
        kind,
    };
    let vertex_count = validate_vertices(vertices_block, &mesh.layout)?;
    if let Some(indices_block) = field(&parts, 10) {
        validate_indices(indices_block, vertex_count)?;
    }
    if let Some(bounds) = field(&parts, 14).and_then(|data| obb_at(data, 0)) {
        mesh.bounds = bounds;
    }
    if let Some(bounds) = field(&parts, 16).and_then(|data| obb_at(data, 0)) {
        mesh.game_bounds = bounds;
    }
    if let Some(skin) = field(&parts, 13) {
        parse_skin_block(skin, &mut mesh)?;
    }
    if let Some(hierarchy) = field(&parts, 15) {
        parse_bvh(hierarchy, &mut mesh)?;
    }
    if let Some(boxes) = field(&fields, 50) {
        parse_boxes(boxes, &mut mesh)?;
    }
    if let Some(material) = field(&parts, 18) {
        let (chunk, name) = reference(material);
        mesh.material_chunk = resolve_chunk(&chunk, &mesh.chunk);
        mesh.material_name = name;
    }
    if let Some(sphere) = field(&fields, 51) {
        mesh.bounding_sphere = Sphere {
            center: vec3_at(sphere, 0).unwrap_or_default(),
            radius: f32_at(sphere, 12).unwrap_or(0.0),
        };
    }
    mesh.placement = if mesh.local_nodes.is_empty() {
        if mesh.skinned {
            skin_to_game()
        } else {
            Mat4::identity()
        }
    } else {
        node_placement(&mesh)
    };
    mesh.space = space_of(&mesh.placement);
    Ok(mesh)
}

/// Parse a material record. Slots are the `{20 chunk, 21 name}` blocks, numbers
/// four bytes, and an unused slot the one byte empty list.
pub fn parse_material(bytes: &[u8], chunk: &str, name: &str, shader_class: u8) -> Result<Material> {
    let fields = fields_of(bytes)?;
    let mut material = Material {
        chunk: chunk.to_string(),
        name: name.to_string(),
        shader_class,
        ..Material::default()
    };
    for (id, data) in fields {
        if matches!(id, 1 | 19 | 20 | 21) {
            continue;
        }
        if id == 40 && data.len() == 1 {
            material.flags = Some(data[0]);
            continue;
        }
        if data.len() == 1 {
            if data[0] != 0 {
                bail!(
                    "material field {id} holds a one byte list of {} entries",
                    data[0]
                );
            }
            continue;
        }
        if data.len() == 4 {
            material.scalars.push(MaterialScalar {
                field: id,
                value: f32_at(&data, 0).unwrap_or(0.0),
            });
            continue;
        }
        let (slot_chunk, slot_name) = reference(&data);
        if slot_chunk.is_empty() && slot_name.is_empty() {
            bail!("material field {id} is neither a number nor a texture slot");
        }
        material.textures.push(TextureSlot {
            field: id,
            chunk: resolve_chunk(&slot_chunk, chunk),
            name: slot_name,
            ..TextureSlot::default()
        });
    }
    Ok(material)
}

/// Field 33 of a model: `{21 bone count, 22 bones}`.
pub fn parse_skeleton(data: &[u8]) -> Result<Skeleton> {
    let elements = elements_of(data)?;
    let count = field(&elements, 21)
        .and_then(|data| i32_at(data, 0))
        .context("skeleton block is incomplete")?;
    let bones = field(&elements, 22).context("skeleton block is incomplete")?;
    if bones.len() % 144 != 0 {
        bail!(
            "bone blob holds {} bytes, not a whole number of bones",
            bones.len()
        );
    }
    let bone_count = (bones.len() / 144) as i32;
    if count != bone_count {
        bail!("skeleton declares {count} bones and stores {bone_count}");
    }
    let mut skeleton = Skeleton::default();
    for index in 0..bone_count as usize {
        let base = index * 144;
        let bone = &bones[base..base + 144];
        let parent = i32_at(bone, 128).unwrap_or(-1);
        if parent < -1 || parent >= index as i32 {
            bail!("bone {index} names bone {parent} as its parent");
        }
        skeleton.bones.push(Bone {
            name: fixed_string(bone, 32),
            local_rest: mat4_at(bone, 32).context("bone matrix truncated")?,
            rotation: quat_at(bone, 96).context("bone rotation truncated")?,
            translation: vec3_at(bone, 112).context("bone translation truncated")?,
            skin_id: i32_at(bone, 124).unwrap_or(-1),
            parent,
            next_sibling: i32_at(bone, 132).unwrap_or(-1),
            first_child: i32_at(bone, 136).unwrap_or(-1),
        });
    }
    Ok(skeleton)
}

fn model_skeleton_field(bytes: &[u8]) -> Option<Vec<u8>> {
    let fields = fields_of(bytes).ok()?;
    let skeleton = field(&fields, 33)?;
    (skeleton.len() > 1).then(|| skeleton.to_vec())
}

fn wrapped_records(data: &[u8]) -> Result<Vec<RecordFields>> {
    let outer = elements_of(data).context("record block is not a list")?;
    let mut records = Vec::new();
    for (_, wrapper) in outer {
        let inner = elements_of(&wrapper).context("record block holds a non-list element")?;
        for (_, record) in inner {
            records.push(fields_of(&record).context("record block holds a non-record element")?);
        }
    }
    Ok(records)
}

/// Parse a model record: scale, bounds, skeleton, mesh slots with bone maps,
/// and animation references.
pub fn parse_model(bytes: &[u8], chunk: &str, name: &str) -> Result<Model> {
    let fields = fields_of(bytes)?;
    let mut model = Model {
        chunk: chunk.to_string(),
        name: name.to_string(),
        scale: Vector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
        ..Model::default()
    };
    if let Some(scale) = field(&fields, 32).and_then(|data| vec3_at(data, 0)) {
        model.scale = scale;
    }
    if let Some(bounds) = field(&fields, 34).and_then(|data| obb_at(data, 0)) {
        model.bounds = bounds;
    }
    if let Some(sphere) = field(&fields, 37) {
        model.volume_sphere = Sphere {
            center: vec3_at(sphere, 0).unwrap_or_default(),
            radius: f32_at(sphere, 12).unwrap_or(0.0),
        };
    }
    if let Some(skeleton) = field(&fields, 33)
        && skeleton.len() > 1
    {
        model.skeleton = Some(parse_skeleton(skeleton)?);
    }
    if let Some(animations) = field(&fields, 36)
        && animations.len() > 1
    {
        for (id, data) in elements_of(animations)? {
            if id == 20
                && let Some(reference) = read_length_prefixed_string(&data)
            {
                model.animations.push(resolve_chunk(&reference, chunk));
            }
        }
    }

    let mut palettes: Vec<Vec<i32>> = Vec::new();
    if let Some(maps) = field(&fields, 35) {
        for map in wrapped_records(maps)? {
            let ids = field(&map, 23).context("bone map has no ids")?;
            if ids.len() % 4 != 0 {
                bail!("bone map holds {} bytes of skin ids", ids.len());
            }
            let mut palette = Vec::with_capacity(ids.len() / 4);
            for index in 0..ids.len() / 4 {
                palette.push(i32_at(ids, index * 4).context("bone map id truncated")?);
            }
            if let Some(declared) = field(&map, 22).and_then(|data| i32_at(data, 0))
                && declared >= 0
                && declared as usize != palette.len()
            {
                bail!(
                    "bone map declares {declared} ids and stores {}",
                    palette.len()
                );
            }
            palettes.push(palette);
        }
    }

    if let Some(references) = field(&fields, 30) {
        for reference in wrapped_records(references)? {
            let mut slot = ModelMesh::default();
            if let Some(mesh) = field(&reference, 31) {
                let (slot_chunk, slot_name) = self::reference(mesh);
                slot.chunk = resolve_chunk(&slot_chunk, chunk);
                slot.name = slot_name;
            }
            if let Some(material) = field(&reference, 33) {
                let (material_chunk, _) = self::reference(material);
                slot.material_chunk = resolve_chunk(&material_chunk, chunk);
            }
            model.meshes.push(slot);
        }
    }

    if model.meshes.len() != palettes.len() {
        bail!(
            "model names {} meshes and carries {} bone maps",
            model.meshes.len(),
            palettes.len()
        );
    }
    for (slot, palette) in model.meshes.iter_mut().zip(palettes) {
        model.skinned |= palette.len() > 1;
        slot.skin_ids = palette;
    }
    Ok(model)
}

fn parse_track(record: &[(u32, Vec<u8>)]) -> Result<BoneTrack> {
    let bone = field(record, 20)
        .and_then(read_length_prefixed_string)
        .context("track names no bone")?;
    let duration = field(record, 21)
        .and_then(|data| u64_at(data, 0))
        .with_context(|| format!("track {bone} has no duration"))?;
    let mut track = BoneTrack {
        bone,
        duration_us: duration,
        ..BoneTrack::default()
    };
    for id in [22, 23, 24, 25] {
        let Some(holder) = field(record, id) else {
            continue;
        };
        if let Ok(elements) = elements_of(holder)
            && let Some(value) = field(&elements, 20).and_then(|data| f32_at(data, 0))
        {
            track.frames_per_us = value;
            break;
        }
        if let Some(value) = f32_at(holder, 0) {
            track.frames_per_us = value;
            break;
        }
    }
    if let Some(positions) = field(record, 24) {
        let (count, data) = counted_block(positions, 16, "position")?;
        if let Some(data) = data {
            for index in 0..count as usize {
                let base = index * 16;
                let time_us = u32_at(&data, base).context("position key truncated")?;
                if track
                    .positions
                    .last()
                    .is_some_and(|key| time_us < key.time_us)
                {
                    bail!("position key {index} goes back in time");
                }
                track.positions.push(PositionKey {
                    time_us,
                    value: vec3_at(&data, base + 4).context("position key truncated")?,
                });
            }
        }
    }
    if let Some(rotations) = field(record, 25) {
        let elements = elements_of(rotations)?;
        if let Some(frames) = field(&elements, 21) {
            let block = elements_of(frames)?;
            let count = field(&block, 22)
                .and_then(|data| i32_at(data, 0))
                .context("rotation frame block is incomplete")?;
            let data = field(&block, 23).context("rotation frame block is incomplete")?;
            let signs = field(&block, 24).context("rotation frame block is incomplete")?;
            if count < 0 || count as usize * 6 != data.len() {
                bail!(
                    "rotation buffer holds {} bytes for {count} frames",
                    data.len()
                );
            }
            let sign_bytes = (count as usize).div_ceil(8);
            if signs.len() != sign_bytes {
                bail!(
                    "sign bit array holds {} bytes for {count} frames",
                    signs.len()
                );
            }
            for index in 0..count as usize {
                let base = index * 6;
                let x = u16_at(data, base).unwrap_or(0) as i16 as f32;
                let y = u16_at(data, base + 2).unwrap_or(0) as i16 as f32;
                let z = u16_at(data, base + 4).unwrap_or(0) as i16 as f32;
                let scale = 32767.0f32;
                let rest = scale * scale - x * x - y * y - z * z;
                let w = if rest > 0.0 { rest.sqrt() / scale } else { 0.0 };
                let negative = (signs[index / 8] >> (index % 8)) & 1 != 0;
                track.rotations.push(Quat {
                    x: x / scale,
                    y: y / scale,
                    z: z / scale,
                    w: if negative { -w } else { w },
                });
            }
        }
    }
    Ok(track)
}

/// Parse an animation record: fps, duration and the wrapped track records.
pub fn parse_animation(bytes: &[u8], chunk: &str, name: &str) -> Result<Animation> {
    let fields = fields_of(bytes)?;
    let mut animation = Animation {
        chunk: chunk.to_string(),
        name: name.to_string(),
        ..Animation::default()
    };
    if let Some(fps) = field(&fields, 30).and_then(|data| f32_at(data, 0)) {
        animation.fps = Some(fps);
    }
    animation.duration_us = field(&fields, 31)
        .and_then(|data| u64_at(data, 0))
        .context("animation has no duration")?;
    let tracks = field(&fields, 1).context("animation carries no track block")?;
    let outer = elements_of(tracks)?;
    let wrapped = field(&outer, 10).context("track block is incomplete")?;
    for record in wrapped_records(wrapped)? {
        animation.tracks.push(parse_track(&record)?);
    }
    Ok(animation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::{build_chunk_from_elements, build_typed_container};
    use crate::engine::format::write_length_prefixed_string;

    fn rec(chunk: &str, flag: [u8; 4], name: &str) -> Record {
        Record {
            chunk: chunk.to_string(),
            flag,
            name: name.to_string(),
            ..Record::default()
        }
    }

    fn list(elements: Vec<(u32, Vec<u8>)>) -> Vec<u8> {
        build_chunk_from_elements(false, &elements)
    }

    #[test]
    fn locate_finds_chunk() {
        let p = Pack {
            records: vec![rec("MESH\\1", record_class::K_MESH, "foo")],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        let loc = l.locate("MESH\\1").unwrap();
        assert_eq!(loc.pack, 0);
        assert_eq!(loc.record, 0);
    }

    #[test]
    fn locate_missing() {
        let p = Pack { records: vec![] };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        assert!(l.locate("nope").is_none());
    }

    struct Source(Vec<usize>);
    impl PackSource for Source {
        fn pack_for(&self, chunk: &str) -> Option<usize> {
            (!chunk.is_empty()).then_some(self.0[0])
        }
    }

    #[test]
    fn match_by_name_single_candidate() {
        let p = Pack {
            records: vec![
                rec("MAT\\9", record_class::K_MESH, "mat"),
                rec("MAT\\7", [8, 6, 65, 0], "mat"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName)
            .with_source(Box::new(Source(vec![0])));
        let owner = Located { pack: 0, record: 1 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().record, 1);
    }

    #[test]
    fn match_by_name_ambiguous_returns_none() {
        let p = Pack {
            records: vec![
                rec("M1", [8, 6, 65, 0], "mat"),
                rec("M2", [10, 6, 65, 0], "mat"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName)
            .with_source(Box::new(Source(vec![0])));
        let owner = Located { pack: 0, record: 0 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_none());
    }

    #[test]
    fn match_by_name_disabled() {
        let p = Pack {
            records: vec![rec("M1", [8, 6, 65, 0], "mat")],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::LeaveEmpty);
        let owner = Located { pack: 0, record: 0 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_none());
    }

    #[test]
    fn match_by_name_resolving_chunk_returns_none() {
        let p = Pack {
            records: vec![
                rec("GHOST", record_class::K_MESH, "mat"),
                rec("M1", [8, 6, 65, 0], "mat"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName)
            .with_source(Box::new(Source(vec![0])));
        let owner = Located { pack: 0, record: 1 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_none());
    }

    #[test]
    fn filters() {
        let p = Pack {
            records: vec![
                rec("MESH\\1", record_class::K_MESH, "a"),
                rec("MODEL\\1", record_class::K_MODEL, "b"),
                rec("MAT\\1", [8, 6, 65, 0], "c"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        assert_eq!(l.meshes().len(), 1);
        assert_eq!(l.models().len(), 1);
        assert_eq!(l.materials().len(), 1);
    }

    #[test]
    fn parses_material_slots_scalars_and_flags() {
        let slot = list(vec![
            (20, write_length_prefixed_string("[]TEX\\3")),
            (21, write_length_prefixed_string("Green.DDS")),
        ]);
        let bytes = build_typed_container(
            0,
            &[
                (30, slot),
                (40, vec![0x06]),
                (42, 2.5f32.to_le_bytes().to_vec()),
                (44, vec![0]),
            ],
        );
        let material = parse_material(&bytes, "[BUG]MAT\\9", "Bug", 36).expect("material");
        assert_eq!(material.shader_class, 36);
        assert_eq!(material.flags, Some(0x06));
        assert_eq!(material.textures.len(), 1);
        assert_eq!(material.textures[0].field, 30);
        assert_eq!(material.textures[0].chunk, "[BUG]TEX\\3");
        assert_eq!(material.textures[0].name, "Green.DDS");
        assert_eq!(material.scalars.len(), 1);
        assert_eq!(material.scalars[0].value, 2.5);
    }

    #[test]
    fn parses_model_meshes_palettes_and_skeleton() {
        let mut bone = vec![0u8; 144];
        bone[..4].copy_from_slice(b"Root");
        for (index, value) in [1.0f32, 0.0, 0.0, 0.0].iter().enumerate() {
            bone[32 + index * 4..36 + index * 4].copy_from_slice(&value.to_le_bytes());
        }
        bone[124..128].copy_from_slice(&7i32.to_le_bytes());
        bone[128..132].copy_from_slice(&(-1i32).to_le_bytes());
        for offset in [132, 136] {
            bone[offset..offset + 4].copy_from_slice(&(-1i32).to_le_bytes());
        }
        let skeleton = list(vec![(21, 1i32.to_le_bytes().to_vec()), (22, bone)]);

        let mesh_ref = build_typed_container(
            0,
            &[(
                31,
                list(vec![
                    (20, write_length_prefixed_string("[]MESH\\1")),
                    (21, write_length_prefixed_string("body")),
                ]),
            )],
        );
        let meshes = list(vec![(0, list(vec![(0, mesh_ref)]))]);
        let bone_map = build_typed_container(
            0,
            &[
                (22, 1i32.to_le_bytes().to_vec()),
                (23, 7i32.to_le_bytes().to_vec()),
            ],
        );
        let maps = list(vec![(0, list(vec![(0, bone_map)]))]);
        let animations = list(vec![(20, write_length_prefixed_string("[]ANIM\\2"))]);

        let bytes = build_typed_container(
            0,
            &[(30, meshes), (33, skeleton), (35, maps), (36, animations)],
        );
        let model = parse_model(&bytes, "[BUG]OBJ\\9", "Bug").expect("model");
        assert_eq!(model.meshes.len(), 1);
        assert_eq!(model.meshes[0].chunk, "[BUG]MESH\\1");
        assert_eq!(model.meshes[0].skin_ids, vec![7]);
        assert_eq!(model.animations, vec!["[BUG]ANIM\\2"]);
        let skeleton = model.skeleton.expect("skeleton");
        assert_eq!(skeleton.bones.len(), 1);
        assert_eq!(skeleton.bones[0].name, "Root");
        assert_eq!(skeleton.bones[0].skin_id, 7);
        assert_eq!(skeleton.bones[0].parent, -1);
    }

    fn shipped_pack(name: &str) -> Option<Pack> {
        let path = treovl_base::data::test_game_root()
            .join("Resources")
            .join(name);
        if !path.exists() {
            return None;
        }
        Some(Pack::open_prp(&path).expect("shipped pack opens"))
    }

    #[test]
    fn validates_16_and_32_bit_triangle_lists() {
        let indices = |values: &[u32]| -> Vec<u8> {
            values
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect()
        };
        let wide = list(vec![
            (20, vec![1]),
            (21, 3i32.to_le_bytes().to_vec()),
            (22, indices(&[0, 1, 2])),
        ]);
        assert!(validate_indices(&wide, 4).is_ok());
        let wide_bad = list(vec![
            (20, vec![1]),
            (21, 3i32.to_le_bytes().to_vec()),
            (22, indices(&[0, 1, 9])),
        ]);
        assert!(validate_indices(&wide_bad, 4).is_err());

        let narrow: Vec<u8> = [0u16, 1, 2]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let narrow = list(vec![
            (20, vec![1]),
            (21, 3i32.to_le_bytes().to_vec()),
            (22, narrow),
        ]);
        assert!(validate_indices(&narrow, 3).is_ok());
    }

    #[test]
    fn loads_vertex_colours_and_sprite_anchors_from_shipped_meshes() {
        let Some(pack) = shipped_pack("Env Halfling.prp") else {
            return;
        };
        let loader = GeometryLoader::from_installation(vec![pack], DanglingReference::MatchByName);
        let mut coloured = 0;
        let mut sheets = 0;
        for loc in loader.meshes() {
            let chunk = loader.record(&loc).expect("record").chunk.clone();
            let Ok(mesh) = loader.load_mesh(&chunk) else {
                continue;
            };
            if mesh
                .vertices
                .iter()
                .any(|vertex| vertex.color != 0xFFFF_FFFF)
            {
                coloured += 1;
            }
            if !mesh.sprite_anchors.is_empty() {
                assert_eq!(
                    mesh.sprite_anchors.len(),
                    mesh.vertices.len(),
                    "{chunk} anchors every vertex"
                );
                sheets += 1;
            }
        }
        assert!(coloured > 0, "no shipped mesh carried vertex colours");
        assert!(sheets > 0, "no shipped sprite sheet carried anchors");
    }

    #[test]
    fn opens_shipped_pack_and_loads_real_meshes() {
        let Some(pack) = shipped_pack("Character Beetle.prp") else {
            return;
        };
        assert!(!pack.records.is_empty(), "pack asset list is empty");
        let loader = GeometryLoader::from_installation(vec![pack], DanglingReference::MatchByName);
        let meshes = loader.meshes();
        assert!(!meshes.is_empty(), "pack holds no mesh records");
        let mut loaded = 0;
        let mut bvh_nodes = 0;
        let mut local_nodes = 0;
        for loc in meshes.iter().take(20) {
            let chunk = loader.record(loc).expect("record").chunk.clone();
            if let Ok(mesh) = loader.load_mesh(&chunk) {
                assert!(!mesh.vertices.is_empty(), "{chunk} has no vertices");
                assert!(!mesh.indices.is_empty(), "{chunk} has no indices");
                assert!(mesh.layout.stride > 0);
                bvh_nodes += mesh.bvh.nodes.len();
                local_nodes += mesh.local_nodes.len();
                loaded += 1;
            }
        }
        assert!(loaded > 0, "no shipped mesh parsed");
        assert!(
            bvh_nodes > 0,
            "no shipped mesh carried a triangle hierarchy"
        );
        assert!(local_nodes > 0, "no shipped mesh carried local nodes");
    }

    #[test]
    fn opens_shipped_pack_and_attaches_model_meshes() {
        let Some(pack) = shipped_pack("Character Beetle.prp") else {
            return;
        };
        let loader = GeometryLoader::from_installation(vec![pack], DanglingReference::MatchByName);
        let models = loader.models();
        assert!(!models.is_empty(), "pack holds no model records");
        let mut attached = 0;
        for loc in models.iter().take(8) {
            let chunk = loader.record(loc).expect("record").chunk.clone();
            if let Ok(model) = loader.load_model(&chunk) {
                attached += model
                    .meshes
                    .iter()
                    .filter(|slot| slot.mesh.is_some())
                    .count();
            }
        }
        assert!(attached > 0, "no model mesh attached from the shipped pack");
    }

    #[test]
    fn parses_animation_tracks_and_rotations() {
        let record = build_typed_container(
            0,
            &[
                (20, write_length_prefixed_string("Root")),
                (21, 1_000_000u64.to_le_bytes().to_vec()),
                (22, 0.001f32.to_le_bytes().to_vec()),
                (
                    24,
                    list(vec![
                        (21, 1i32.to_le_bytes().to_vec()),
                        (
                            22,
                            [
                                1u32.to_le_bytes(),
                                1.0f32.to_le_bytes(),
                                0.0f32.to_le_bytes(),
                                2.0f32.to_le_bytes(),
                            ]
                            .concat(),
                        ),
                    ]),
                ),
            ],
        );
        let bytes = build_typed_container(
            0,
            &[
                (30, 30.0f32.to_le_bytes().to_vec()),
                (31, 1_000_000u64.to_le_bytes().to_vec()),
                (
                    1,
                    list(vec![(10, list(vec![(0, list(vec![(0, record)]))]))]),
                ),
            ],
        );
        let animation = parse_animation(&bytes, "ANIM\\1", "Clip").expect("animation");
        assert_eq!(animation.fps, Some(30.0));
        assert_eq!(animation.duration_us, 1_000_000);
        assert_eq!(animation.tracks.len(), 1);
        assert_eq!(animation.tracks[0].bone, "Root");
        assert_eq!(animation.tracks[0].frames_per_us, 0.001);
        assert_eq!(animation.tracks[0].positions.len(), 1);
        assert_eq!(animation.tracks[0].positions[0].value.z, 2.0);
    }
}
