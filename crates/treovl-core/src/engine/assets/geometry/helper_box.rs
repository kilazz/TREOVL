//! Helper-box detection ported from TowerHeart
//! (`src/formats/geometry/helper_box.cpp`).

use super::model::Mesh;

const K_VERTICES: usize = 24;
const K_INDICES: usize = 36;
const K_HALF: f32 = 0.5;
const K_TOL: f32 = 1e-3;

/// A cube with a normal of its own on every face: four corners per face.
pub fn is_helper_box(mesh: &Mesh) -> bool {
    if mesh.vertices.len() != K_VERTICES || mesh.indices.len() != K_INDICES {
        return false;
    }
    let mut below = [false; 3];
    let mut above = [false; 3];
    for v in &mesh.vertices {
        let vv = [v.position.x, v.position.y, v.position.z, 1.0f32];
        for row in 0..3 {
            let mut p = 0.0f32;
            for (col, val) in vv.iter().enumerate() {
                p += mesh.placement.at(col, row) * val;
            }
            if (p.abs() - K_HALF).abs() > K_TOL {
                return false;
            }
            if p < 0.0 {
                below[row] = true;
            }
            if p > 0.0 {
                above[row] = true;
            }
        }
    }
    below.iter().all(|b| *b) && above.iter().all(|b| *b)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_mesh_not_helper() {
        let m = Mesh::default();
        assert!(!is_helper_box(&m));
    }
}
