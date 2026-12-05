//! Core geometry data structures ported from TowerHeart
//! (`src/formats/geometry/model.hpp`): the in-memory representation of
//! meshes, skeletons, materials and animations exactly as the files store
//! them. Parsing/loading lives elsewhere; this module is the shared shape.

use std::sync::Arc;

use crate::engine::math::{Vector2, Vector3, Vector4};

/// Coordinate space of stored vertex data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Space {
    #[default]
    Game,
    Skin,
    Local,
}

impl Space {
    pub fn as_str(self) -> &'static str {
        match self {
            Space::Game => "game",
            Space::Skin => "skin",
            Space::Local => "local",
        }
    }
}

/// Usage byte of a declaration element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AttributeUsage {
    Position = 1,
    Normal = 4,
    TexCoord = 5,
    Color = 6,
    Tangent = 9,
    BoneWeights = 10,
    BoneIndices = 11,
    SpriteAnchor = 13,
}

impl AttributeUsage {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(AttributeUsage::Position),
            4 => Some(AttributeUsage::Normal),
            5 => Some(AttributeUsage::TexCoord),
            6 => Some(AttributeUsage::Color),
            9 => Some(AttributeUsage::Tangent),
            10 => Some(AttributeUsage::BoneWeights),
            11 => Some(AttributeUsage::BoneIndices),
            13 => Some(AttributeUsage::SpriteAnchor),
            _ => None,
        }
    }
}

/// One element of the vertex declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VertexAttribute {
    pub usage_index: u8,
    pub stream: u8,
    pub usage: u8, // kept as read (AttributeUsage value or other)
    pub ty: u8,    // 1->8, 2->12, 3->16, 4->1, 7->1, 15->4
    pub offset: u32,
    pub size: u32,
}

impl VertexAttribute {
    pub fn has_color(&self) -> bool {
        self.usage == AttributeUsage::Color as u8
    }
}

/// Elements follow one another inside every vertex in declaration order.
#[derive(Debug, Clone, Default)]
pub struct VertexLayout {
    pub attributes: Vec<VertexAttribute>,
    pub stride: u32,
    pub kind: u8,
}

impl VertexLayout {
    pub fn has_color(&self) -> bool {
        self.attributes.iter().any(|a| a.has_color())
    }
}

/// One vertex, decoded into its semantic fields.
#[derive(Debug, Clone, Default)]
pub struct Vertex {
    pub position: Vector3,
    pub normal: Vector3,
    pub uv: Vector2,
    pub tangent: Vector4,
    pub bone_index: [u8; 4],
    pub bone_weight: [f32; 4],
    /// Stored as blue, green, red, alpha packed (0xAARRGGBB with B in low byte).
    pub color: u32,
}

impl Vertex {
    pub fn red(&self) -> f32 {
        ((self.color >> 16) & 0xFF) as f32 / 255.0
    }
    pub fn green(&self) -> f32 {
        ((self.color >> 8) & 0xFF) as f32 / 255.0
    }
    pub fn blue(&self) -> f32 {
        (self.color & 0xFF) as f32 / 255.0
    }
    pub fn alpha(&self) -> f32 {
        ((self.color >> 24) & 0xFF) as f32 / 255.0
    }
}

/// Row-major 4x4 matrix (translation in the last row), matching game convention.
#[derive(Debug, Clone, Copy)]
pub struct Mat4 {
    pub m: [[f32; 4]; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self { m: [[0.0; 4]; 4] }
    }
}

impl Mat4 {
    pub fn identity() -> Self {
        Self {
            m: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
    pub fn at(&self, row: usize, col: usize) -> f32 {
        self.m[row][col]
    }
}

impl std::ops::Index<usize> for Mat4 {
    type Output = [f32; 4];
    fn index(&self, i: usize) -> &Self::Output {
        &self.m[i]
    }
}

impl std::ops::IndexMut<usize> for Mat4 {
    fn index_mut(&mut self, i: usize) -> &mut Self::Output {
        &mut self.m[i]
    }
}

/// Quaternion (x, y, z, w).
#[derive(Debug, Clone, Copy, Default)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

/// Oriented box: three axes, half sizes, centre.
#[derive(Debug, Clone, Default)]
pub struct Obb {
    pub axes: [Vector3; 3],
    pub half_size: Vector3,
    pub center: Vector3,
}

/// Centre and radius.
#[derive(Debug, Clone, Default)]
pub struct Sphere {
    pub center: Vector3,
    pub radius: f32,
}

impl Sphere {
    pub fn empty(&self) -> bool {
        self.radius <= 0.0
    }
}

/// One node of the triangle BVH.
#[derive(Debug, Clone, Default)]
pub struct BvhNode {
    pub bx: Obb,
    pub first: u16,
    pub second: u16,
}

impl BvhNode {
    pub fn leaf(&self) -> bool {
        (self.second & 0x8000) != 0
    }
    pub fn start(&self) -> u32 {
        self.first as u32
    }
    pub fn count(&self) -> u32 {
        (self.second & 0x7FFF) as u32
    }
    pub fn left(&self) -> u32 {
        self.first as u32
    }
    pub fn right(&self) -> u32 {
        self.second as u32
    }
}

/// Bounding volume hierarchy over mesh triangles.
#[derive(Debug, Clone, Default)]
pub struct TriangleBvh {
    pub nodes: Vec<BvhNode>,
    pub order: Vec<u16>,
}

impl TriangleBvh {
    pub fn empty(&self) -> bool {
        self.nodes.is_empty()
    }
    pub fn leaf_count(&self) -> usize {
        self.nodes.iter().filter(|n| n.leaf()).count()
    }
    /// Longest path (edges) from root to a leaf; 0 for a lone leaf.
    pub fn depth(&self) -> u32 {
        if self.nodes.is_empty() {
            return 0;
        }
        // recursive depth via children indices
        fn rec(nodes: &[BvhNode], idx: usize, memo: &mut Vec<Option<u32>>) -> u32 {
            if idx >= nodes.len() {
                return 0;
            }
            if let Some(v) = memo[idx] {
                return v;
            }
            let node = &nodes[idx];
            let d = if node.leaf() {
                0
            } else {
                let l = node.left() as usize;
                let r = node.right() as usize;
                1 + rec(nodes, l, memo).max(rec(nodes, r, memo))
            };
            memo[idx] = Some(d);
            d
        }
        let mut memo = vec![None; self.nodes.len()];
        rec(&self.nodes, 0, &mut memo)
    }
}

/// One local node of the modelling-tool hierarchy (160 bytes).
#[derive(Debug, Clone)]
pub struct LocalNode {
    pub name: String,
    pub matrix: Mat4,
    pub scale: Vector3,
    pub translation: Vector3,
    pub rotation: Quat,
    pub links: [i32; 6],
}

impl Default for LocalNode {
    fn default() -> Self {
        Self {
            name: String::new(),
            matrix: Mat4::identity(),
            scale: Vector3::default(),
            translation: Vector3::default(),
            rotation: Quat::default(),
            links: [-1, -1, -1, -1, -1, -1],
        }
    }
}

impl LocalNode {
    pub fn bind_matrix(&self) -> i32 {
        self.links[0]
    }
    pub fn bone_box(&self) -> i32 {
        self.links[1]
    }
    pub fn parent(&self) -> i32 {
        self.links[2]
    }
    pub fn next_sibling(&self) -> i32 {
        self.links[3]
    }
    pub fn first_child(&self) -> i32 {
        self.links[4]
    }
    pub fn flag(&self) -> i32 {
        self.links[5]
    }
}

/// One bone record (144 bytes).
#[derive(Debug, Clone, Default)]
pub struct Bone {
    pub name: String,
    pub local_rest: Mat4,
    pub translation: Vector3,
    pub rotation: Quat,
    pub skin_id: i32,
    pub parent: i32,
    pub next_sibling: i32,
    pub first_child: i32,
}

/// Mesh skeleton.
#[derive(Debug, Clone, Default)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
}

impl Skeleton {
    pub fn find_bone(&self, name: &str) -> i32 {
        self.bones
            .iter()
            .position(|bone| bone.name == name)
            .map_or(-1, |index| index as i32)
    }

    pub fn find_skin_id(&self, skin_id: i32) -> i32 {
        self.bones
            .iter()
            .position(|bone| bone.skin_id == skin_id)
            .map_or(-1, |index| index as i32)
    }
}

/// Model mesh slot: the mesh chunk plus the palette the model puts on it.
#[derive(Debug, Clone, Default)]
pub struct ModelMesh {
    pub chunk: String,
    pub name: String,
    /// Chunk as stored when the loader substituted a same-named record.
    pub stored_chunk: String,
    /// Material override named by the model slot.
    pub material_chunk: String,
    /// Bone palette: vertex bone indices select entries here.
    pub skin_ids: Vec<i32>,
    /// Attached mesh; `None` when the chunk is out of reach.
    pub mesh: Option<Arc<Mesh>>,
}

/// Mesh container (minimal fields; parsing lives elsewhere).
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub chunk: String,
    pub name: String,
    pub material_chunk: String,
    pub material_name: String,
    pub stored_material_chunk: String,
    pub space: Space,
    pub placement: Mat4,
    pub skinned: bool,
    pub layout: VertexLayout,
    pub vertices: Vec<Vertex>,
    pub raw_vertices: Vec<u8>,
    pub indices: Vec<u32>,
    pub skin_ids: Vec<i32>,
    pub inverse_bind: Vec<Mat4>,
    pub bounds: Obb,
    pub game_bounds: Obb,
    pub bvh: TriangleBvh,
    pub boxes: Vec<Obb>,
    pub bounding_sphere: Sphere,
    pub local_nodes: Vec<LocalNode>,
    pub local_node_of_mesh: i32,
    pub local_attach_node: i32,
    pub bone_boxes: Vec<Obb>,
    pub sprite_anchors: Vec<Vector3>,
}

impl Mesh {
    pub fn is_sprite_sheet(&self) -> bool {
        !self.sprite_anchors.is_empty()
    }
}

/// Model container.
#[derive(Debug, Clone, Default)]
pub struct Model {
    pub chunk: String,
    pub name: String,
    pub skinned: bool,
    pub scale: Vector3,
    pub meshes: Vec<ModelMesh>,
    pub skeleton: Option<Skeleton>,
    /// Animation chunk references, `[]` already substituted.
    pub animations: Vec<String>,
    pub bounds: Obb,
    pub volume_sphere: Sphere,
}

impl Model {
    pub fn has_skeleton(&self) -> bool {
        self.skeleton.is_some()
    }
}

/// One texture slot of a material, kept under the field id that held it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextureSlot {
    pub field: u32,
    pub chunk: String,
    pub name: String,
    /// Stored chunk when the loader resolved the slot by display name.
    pub stored_chunk: String,
    /// A record for the chunk was found.
    pub resolved: bool,
}

/// Numeric material parameter under its field id.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialScalar {
    pub field: u32,
    pub value: f32,
}

/// Material record: shader class from flag byte 0, texture slots and numbers.
#[derive(Debug, Clone, Default)]
pub struct Material {
    pub chunk: String,
    pub name: String,
    pub shader_class: u8,
    pub flags: Option<u8>,
    pub textures: Vec<TextureSlot>,
    pub scalars: Vec<MaterialScalar>,
}

impl Material {
    /// The slot of that field id, or `None` when the material leaves it empty.
    pub fn slot(&self, field: u32) -> Option<&TextureSlot> {
        self.textures.iter().find(|slot| slot.field == field)
    }

    pub fn diffuse(&self) -> Option<&TextureSlot> {
        self.slot(30)
    }
}

/// One sparse position key (microseconds plus the local position).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PositionKey {
    pub time_us: u32,
    pub value: Vector3,
}

/// One animated bone: sparse position keys and one rotation per frame.
#[derive(Debug, Clone, Default)]
pub struct BoneTrack {
    pub bone: String,
    pub duration_us: u64,
    pub frames_per_us: f32,
    pub positions: Vec<PositionKey>,
    pub rotations: Vec<Quat>,
}

/// Animation record.
#[derive(Debug, Clone, Default)]
pub struct Animation {
    pub chunk: String,
    pub name: String,
    pub duration_us: u64,
    pub fps: Option<f32>,
    pub tracks: Vec<BoneTrack>,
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

/// Rotation matrix of a quaternion in row-vector form, translation in the last
/// row: the composition bone records use for their rest matrix.
fn compose(q: &Quat, t: &Vector3) -> Mat4 {
    let mut m = Mat4::default();
    m[0][0] = 1.0 - 2.0 * (q.y * q.y + q.z * q.z);
    m[0][1] = 2.0 * (q.x * q.y + q.z * q.w);
    m[0][2] = 2.0 * (q.x * q.z - q.y * q.w);
    m[1][0] = 2.0 * (q.x * q.y - q.z * q.w);
    m[1][1] = 1.0 - 2.0 * (q.x * q.x + q.z * q.z);
    m[1][2] = 2.0 * (q.y * q.z + q.x * q.w);
    m[2][0] = 2.0 * (q.x * q.z + q.y * q.w);
    m[2][1] = 2.0 * (q.y * q.z - q.x * q.w);
    m[2][2] = 1.0 - 2.0 * (q.x * q.x + q.y * q.y);
    m[3][0] = t.x;
    m[3][1] = t.y;
    m[3][2] = t.z;
    m[3][3] = 1.0;
    m
}

fn transform_point(v: &Vector3, m: &Mat4) -> Vector3 {
    Vector3 {
        x: v.x * m[0][0] + v.y * m[1][0] + v.z * m[2][0] + m[3][0],
        y: v.x * m[0][1] + v.y * m[1][1] + v.z * m[2][1] + m[3][1],
        z: v.x * m[0][2] + v.y * m[1][2] + v.z * m[2][2] + m[3][2],
    }
}

/// Rotation frames sit on the fps grid of the record; the track scale only
/// substitutes on records that store no fps. A time past the last frame holds
/// that frame.
fn sample_rotation(track: &BoneTrack, fps: Option<f32>, bone: &Bone, time_us: u64) -> Quat {
    if track.rotations.is_empty() {
        return bone.rotation;
    }
    let rate = fps.map_or(track.frames_per_us as f64 * 1e6, |fps| fps as f64);
    let last = track.rotations.len() as i64 - 1;
    let frame = if rate > 0.0 {
        (time_us as f64 * rate / 1e6).round() as i64
    } else {
        0
    }
    .clamp(0, last);
    track.rotations[frame as usize]
}

/// Sparse keys interpolate linearly; a lone key holds for the whole clip and a
/// track without keys keeps the rest translation.
fn sample_position(track: &BoneTrack, bone: &Bone, time_us: u64) -> Vector3 {
    let keys = &track.positions;
    let Some(first) = keys.first() else {
        return bone.translation;
    };
    if keys.len() == 1 || time_us <= first.time_us as u64 {
        return first.value;
    }
    let last = keys.last().expect("non-empty keys");
    if time_us >= last.time_us as u64 {
        return last.value;
    }
    let mut next = 1;
    while (keys[next].time_us as u64) < time_us {
        next += 1;
    }
    let a = keys[next - 1];
    let b = keys[next];
    let span = b.time_us.saturating_sub(a.time_us) as f32;
    let t = if span > 0.0 {
        (time_us.saturating_sub(a.time_us as u64)) as f32 / span
    } else {
        1.0
    };
    Vector3 {
        x: a.value.x + (b.value.x - a.value.x) * t,
        y: a.value.y + (b.value.y - a.value.y) * t,
        z: a.value.z + (b.value.z - a.value.z) * t,
    }
}

/// Bone index of every track of the animation, matched by name; -1 when the
/// skeleton holds no bone of that name.
pub fn bind(animation: &Animation, skeleton: &Skeleton) -> Vec<i32> {
    animation
        .tracks
        .iter()
        .map(|track| skeleton.find_bone(&track.bone))
        .collect()
}

/// World matrix of every bone at `time_us`, in game space, row vectors:
/// world = local * world(parent). The track scale substitutes only when the
/// record stores no fps. A bone without a track keeps its local rest matrix.
pub fn pose_skeleton(
    skeleton: &Skeleton,
    animation: &Animation,
    bone_indices: &[i32],
    time_us: u64,
) -> Vec<Mat4> {
    let bone_count = skeleton.bones.len();
    let mut track_of = vec![-1i32; bone_count];
    for (track, bone) in bone_indices
        .iter()
        .take(animation.tracks.len())
        .enumerate()
    {
        if *bone >= 0 && (*bone as usize) < bone_count {
            track_of[*bone as usize] = track as i32;
        }
    }

    let mut worlds = vec![Mat4::default(); bone_count];
    for (index, bone) in skeleton.bones.iter().enumerate() {
        let mut local = bone.local_rest;
        if track_of[index] >= 0 {
            let track = &animation.tracks[track_of[index] as usize];
            // a track with nothing in it leaves the rest matrix whole: the
            // quaternion of a bone is not unit on some bones of the game
            if !track.rotations.is_empty() || !track.positions.is_empty() {
                local = compose(
                    &sample_rotation(track, animation.fps, bone, time_us),
                    &sample_position(track, bone, time_us),
                );
            }
        }
        worlds[index] = if bone.parent < 0 {
            local
        } else {
            multiply(&local, &worlds[bone.parent as usize])
        };
    }
    worlds
}

/// Per-slot skin matrices for one mesh: `inverseBind[slot] * world(bone)` (or
/// the world matrix alone for a rigid slot), in the game's row-vector space.
/// The order matches the mesh's local joint indices.
pub fn skin_palette(mesh: &Mesh, skeleton: &Skeleton, worlds: &[Mat4]) -> Vec<Mat4> {
    let mut bone_of = std::collections::HashMap::new();
    for (index, bone) in skeleton.bones.iter().enumerate() {
        if bone.skin_id != -1 {
            bone_of.entry(bone.skin_id).or_insert(index);
        }
    }
    mesh.skin_ids
        .iter()
        .enumerate()
        .map(|(index, skin_id)| {
            let world = bone_of
                .get(skin_id)
                .filter(|bone| **bone < worlds.len())
                .map_or_else(Mat4::default, |bone| worlds[*bone]);
            if index < mesh.inverse_bind.len() {
                multiply(&mesh.inverse_bind[index], &world)
            } else {
                world
            }
        })
        .collect()
}

/// Deformed vertex positions in game space: the weighed sum of
/// `position * inverseBind(entry) * world(bone of entry)`. A rigid mesh
/// (palette of one, no inverse bind matrices) rides its bone whole, and a mesh
/// without a palette comes back unchanged.
pub fn skin_vertices(mesh: &Mesh, skeleton: &Skeleton, worlds: &[Mat4]) -> Vec<Vector3> {
    if mesh.skin_ids.is_empty() {
        return mesh.vertices.iter().map(|vertex| vertex.position).collect();
    }
    let palette = skin_palette(mesh, skeleton, worlds);

    if mesh.inverse_bind.is_empty() && palette.len() == 1 {
        return mesh
            .vertices
            .iter()
            .map(|vertex| transform_point(&vertex.position, &palette[0]))
            .collect();
    }

    let mut out = Vec::with_capacity(mesh.vertices.len());
    for vertex in &mesh.vertices {
        let mut acc = Vector3::default();
        for k in 0..4 {
            let weight = vertex.bone_weight[k];
            if weight <= 0.0 || vertex.bone_index[k] as usize >= palette.len() {
                continue;
            }
            let point = transform_point(&vertex.position, &palette[vertex.bone_index[k] as usize]);
            acc.x += weight * point.x;
            acc.y += weight * point.y;
            acc.z += weight * point.z;
        }
        out.push(acc);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bvh_leaf_bits() {
        let mut n = BvhNode {
            second: 0x8003,
            ..Default::default()
        };
        assert!(n.leaf());
        assert_eq!(n.count(), 3);
        n = BvhNode {
            first: 1,
            second: 0x0002,
            ..Default::default()
        };
        assert!(!n.leaf());
        assert_eq!(n.left(), 1);
        assert_eq!(n.right(), 2);
    }

    #[test]
    fn sphere_empty() {
        let s = Sphere::default();
        assert!(s.empty());
    }

    #[test]
    fn local_node_accessors() {
        let n = LocalNode {
            links: [5, 6, 1, 2, 3, 1],
            ..Default::default()
        };
        assert_eq!(n.bind_matrix(), 5);
        assert_eq!(n.parent(), 1);
        assert_eq!(n.first_child(), 3);
    }

    #[test]
    fn bind_matches_tracks_by_bone_name() {
        let skeleton = Skeleton {
            bones: vec![
                Bone {
                    name: "Root".into(),
                    ..Bone::default()
                },
                Bone {
                    name: "Head".into(),
                    ..Bone::default()
                },
            ],
        };
        let animation = Animation {
            tracks: vec![
                BoneTrack {
                    bone: "Head".into(),
                    ..BoneTrack::default()
                },
                BoneTrack {
                    bone: "Missing".into(),
                    ..BoneTrack::default()
                },
            ],
            ..Animation::default()
        };
        assert_eq!(bind(&animation, &skeleton), vec![1, -1]);
        assert_eq!(skeleton.find_bone("Root"), 0);
        assert_eq!(skeleton.find_skin_id(7), -1);
    }

    #[test]
    fn poses_a_bone_from_its_track_translation() {
        let skeleton = Skeleton {
            bones: vec![Bone {
                name: "Root".into(),
                local_rest: Mat4::identity(),
                translation: Vector3 {
                    x: 9.0,
                    y: 9.0,
                    z: 9.0,
                },
                parent: -1,
                ..Bone::default()
            }],
        };
        let animation = Animation {
            tracks: vec![BoneTrack {
                bone: "Root".into(),
                positions: vec![PositionKey {
                    time_us: 0,
                    value: Vector3 {
                        x: 1.0,
                        y: 2.0,
                        z: 3.0,
                    },
                }],
                ..BoneTrack::default()
            }],
            ..Animation::default()
        };
        let pixels = pose_skeleton(&skeleton, &animation, &[0], 0);
        assert_eq!(pixels[0][3][0], 1.0);
        assert_eq!(pixels[0][3][1], 2.0);
        assert_eq!(pixels[0][3][2], 3.0);
    }

    #[test]
    fn skins_a_rigid_mesh_and_a_weighted_vertex() {
        let skeleton = Skeleton {
            bones: vec![Bone {
                name: "Root".into(),
                skin_id: 7,
                parent: -1,
                ..Bone::default()
            }],
        };
        let mut world = Mat4::identity();
        world[3][0] = 10.0;
        let worlds = vec![world];

        let mut mesh = Mesh {
            skin_ids: vec![7],
            vertices: vec![Vertex {
                position: Vector3 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                },
                ..Vertex::default()
            }],
            ..Mesh::default()
        };
        let rigid = skin_vertices(&mesh, &skeleton, &worlds);
        assert_eq!(rigid[0].x, 11.0);

        mesh.inverse_bind.push(Mat4::identity());
        mesh.vertices[0].bone_index = [0, 0, 0, 0];
        mesh.vertices[0].bone_weight = [0.5, 0.0, 0.0, 0.0];
        let weighted = skin_vertices(&mesh, &skeleton, &worlds);
        assert_eq!(weighted[0].x, 5.5);
    }

    #[test]
    fn triangle_bvh_depth_lone_leaf() {
        let mut bvh = TriangleBvh::default();
        let n = BvhNode {
            second: 0x8001,
            ..Default::default()
        };
        bvh.nodes.push(n);
        assert_eq!(bvh.depth(), 0);
        assert_eq!(bvh.leaf_count(), 1);
    }
}
