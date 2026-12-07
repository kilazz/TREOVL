//! Shared data types of the project layer.

use std::path::PathBuf;
use std::sync::Arc;

use crate::engine::assets::animation::ObjectBone;
use crate::engine::assets::sniffer::AssetKind;
use crate::engine::math::{Vector2, Vector3, Vector4};

/// A rig that can be used to animate a mesh.
#[derive(Clone, Debug)]
pub struct AvailableRig {
    pub name: String,
    pub bone_count: usize,
    pub bones: Vec<ObjectBone>,
    pub source_file: String,
}

/// A chunk that was sniffed during the project scan.
#[derive(Clone)]
pub struct CachedAsset {
    pub path: PathBuf,
    pub kind: AssetKind,
}

/// A decoded texture, ready to be uploaded to the GPU.
pub struct ResolvedTexture {
    pub filename: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// How the alpha channel of a mesh's diffuse texture is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum AlphaMode {
    /// Alpha is opaque everywhere: draw as before.
    #[default]
    Opaque,
    /// Alpha is mostly one bit (foliage, fences): discard the transparent
    /// fragments, keep hard edges.
    Cutout,
    /// Alpha carries soft opacity (glass, ghosts): draw in the blended pass.
    Blend,
}

/// A mesh prepared for rendering.
///
/// The bones in here are the ones the mesh was authored with. The joint indices of the
/// vertex buffer address exactly this bone order, so it must never be replaced by a
/// different rig - picking a different rig happens through the animation rig, which is
/// matched by bone name.
#[derive(Clone)]
pub struct RenderSubmesh {
    pub name: String,
    /// Vertex positions in bind space.
    pub rest_positions: Vec<Vector3>,
    pub rest_normals: Vec<Vector3>,
    pub rest_tangents: Vec<Vector4>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<Vector4>,
    /// The bones the mesh itself embeds.
    pub bones: Vec<ObjectBone>,
    pub indices: Vec<u32>,
    pub uvs: Vec<Vector2>,
    pub texture: Option<Arc<(u32, u32, Vec<u8>)>>,
    pub normal_texture: Option<Arc<(u32, u32, Vec<u8>)>>,
    /// Specular/mask texture (R = gloss) for roughness-driven shading.
    pub mask_texture: Option<Arc<(u32, u32, Vec<u8>)>>,
    /// Per-vertex colour (RGB multiplies the diffuse, A cuts out), empty when
    /// the mesh carries none.
    pub colors: Vec<Vector4>,
    /// How the diffuse alpha is used (decided from the texture's contents).
    pub alpha_mode: AlphaMode,
    /// Whether the mesh carries usable joint indices and skin weights.
    ///
    /// A mesh without skin data must stay in its bind pose; binding it to a single
    /// bone would drag the whole model along with that bone.
    pub has_skin_data: bool,
    /// Draw with the terrain splat pipeline (two atlas tiles blended per pixel).
    pub is_terrain: bool,
    /// Vertex stride of the source mesh (reporting only).
    pub stride: usize,
    /// Human readable list of the mesh vertex attributes (reporting only).
    pub attribute_names: Vec<String>,
    /// Bone names from the mesh's embedded palette table (sub-element 13).
    pub palette_names: Vec<String>,
    /// IDs of auxiliary mesh sub-elements that were parsed but are unused by rendering.
    pub aux_block_ids: Vec<u32>,
    /// Count of 4x4 matrices parsed from sub-element 15.
    pub auxiliary_matrix_count: usize,
    /// Translations of the vertex-lighting deformation clusters (sub-element 15).
    pub deform_centers: Vec<Vector3>,
}
