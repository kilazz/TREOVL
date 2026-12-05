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
