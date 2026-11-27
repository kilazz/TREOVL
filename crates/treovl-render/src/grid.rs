use glam::Vec3;

pub use treovl_core::engine::math::GridVertex;

/// Blender-style global ground grid.
///
/// The grid lives in world space at `y = 0`, is centred on the camera target
/// snapped to the current step, and uses an adaptive step so it stays useful
/// from close-up mesh editing to whole-level overviews.
pub fn build_gpu_grid_vertices(
    center: Vec3,
    floor_y: f32,
    view_radius: f32,
    far_plane: f32,
) -> Vec<GridVertex> {
    let step = if view_radius > 800.0 {
        100.0
    } else if view_radius > 80.0 {
        10.0
    } else {
        1.0
    };
    // The Far slider controls how far the grid extends: more visible range
    // means more lines, while the step stays tied to the current zoom.
    let half_count = (far_plane.max(1.0) / (step * view_radius.max(1.0)))
        .round()
        .clamp(10.0, 20_000.0) as i32;
    let center_x = (center.x / step).round() * step;
    let center_z = (center.z / step).round() * step;
    let radius = step * half_count as f32;
    let min_x = center_x - radius;
    let max_x = center_x + radius;
    let min_z = center_z - radius;
    let max_z = center_z + radius;

    let minor = [0.18, 0.20, 0.25, 0.75];
    let major = [0.28, 0.35, 0.48, 1.0];
    let axis_x = [0.55, 0.22, 0.24, 1.0];
    let axis_z = [0.22, 0.38, 0.60, 1.0];

    let mut lines = Vec::with_capacity((half_count as usize * 2 + 1) * 4);
    for i in -half_count..=half_count {
        let offset = i as f32 * step;
        let world = center_x + offset;
        let color_x = if world.abs() < 0.001 {
            axis_z
        } else if (world / step).round() as i32 % 10 == 0 {
            major
        } else {
            minor
        };
        let world_z = center_z + offset;
        let color_z = if world_z.abs() < 0.001 {
            axis_x
        } else if (world_z / step).round() as i32 % 10 == 0 {
            major
        } else {
            minor
        };

        // Lines parallel to X (fixed Z) and parallel to Z (fixed X).
        lines.push(GridVertex {
            position: [min_x, floor_y, world_z],
            color: color_z,
        });
        lines.push(GridVertex {
            position: [max_x, floor_y, world_z],
            color: color_z,
        });
        lines.push(GridVertex {
            position: [world, floor_y, min_z],
            color: color_x,
        });
        lines.push(GridVertex {
            position: [world, floor_y, max_z],
            color: color_x,
        });
    }
    lines
}
