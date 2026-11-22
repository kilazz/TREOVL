//! Presentation helpers for the mesh inspector.

use treovl_core::engine::math::Vector3;
use treovl_core::engine::project::types::RenderSubmesh;

pub fn build_stats_lines(submeshes: &[RenderSubmesh]) -> Vec<slint::SharedString> {
    let mut stats_lines: Vec<slint::SharedString> = Vec::new();
    let total_verts: usize = submeshes.iter().map(|s| s.rest_positions.len()).sum();
    let total_tris: usize = submeshes.iter().map(|s| s.indices.len() / 3).sum();

    let mut min = Vector3 {
        x: f32::INFINITY,
        y: f32::INFINITY,
        z: f32::INFINITY,
    };
    let mut max = Vector3 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
        z: f32::NEG_INFINITY,
    };

    for sm in submeshes {
        for p in &sm.rest_positions {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            min.z = min.z.min(p.z);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
            max.z = max.z.max(p.z);
        }
    }

    let sx = (max.x - min.x).abs();
    let sy = (max.y - min.y).abs();
    let sz = (max.z - min.z).abs();

    stats_lines.push(format!("Total Vertices: {}", total_verts).into());
    stats_lines.push(format!("Total Triangles: {}", total_tris).into());
    stats_lines.push(format!("Submesh Count: {}", submeshes.len()).into());
    stats_lines.push(format!("Size: {:.2}m × {:.2}m × {:.2}m", sx, sy, sz).into());
    stats_lines.push(format!("Bounds Min: [{:.2}, {:.2}, {:.2}]", min.x, min.y, min.z).into());
    stats_lines.push(format!("Bounds Max: [{:.2}, {:.2}, {:.2}]", max.x, max.y, max.z).into());

    // Surface the fields that used to be silently skipped by the mesh parser.
    let authored_tangents: usize = submeshes
        .iter()
        .filter(|sm| sm.rest_tangents.len() == sm.rest_positions.len())
        .count();
    stats_lines.push(
        format!(
            "Authored tangents: {}/{} submeshes",
            authored_tangents,
            submeshes.len()
        )
        .into(),
    );
    for (i, sm) in submeshes.iter().enumerate() {
        if !sm.palette_names.is_empty() || !sm.aux_block_ids.is_empty() {
            stats_lines.push(
                format!(
                    "Mesh [{}] palette: {} bones, aux ids {:?}, matrices {}",
                    i,
                    sm.palette_names.len(),
                    sm.aux_block_ids,
                    sm.auxiliary_matrix_count,
                )
                .into(),
            );
        }
    }

    for (i, sm) in submeshes.iter().enumerate() {
        let tex_status = match (sm.texture.is_some(), sm.normal_texture.is_some()) {
            (true, true) => "Diffuse + Normal Map Linked",
            (true, false) => "Diffuse Linked (Flat Normal)",
            (false, _) => "Neutral Slate (No Texture)",
        };
        stats_lines.push(format!("Submesh [{}]: {} ({})", i, sm.name, tex_status).into());
    }

    stats_lines
}
