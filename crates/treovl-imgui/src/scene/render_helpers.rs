//! Extracted render helpers: palette remap, texture sizing, debug overlays,
//! and render-option assembly. Keeps `scene.rs` focused on scene state.
use super::*;
use treovl_core::engine::assets::animation::map_rigs_by_name;
/// Map mesh bones into a shared palette slot range by name.
pub(crate) fn remap_bones(
    base: &[ObjectBone],
    bones: &[ObjectBone],
    offset: u16,
) -> Option<Vec<u16>> {
    if base.is_empty() || bones.is_empty() {
        return None;
    }
    let mapping = map_rigs_by_name(base, bones);
    Some(
        mapping
            .target_to_source
            .iter()
            .map(|&src| {
                if src == usize::MAX {
                    u16::MAX
                } else {
                    src as u16 + offset
                }
            })
            .collect(),
    )
}

impl SceneRenderer {
    pub(crate) fn ensure_texture(&mut self) {
        let (w, h) = (self.width, self.height);
        if self.texture.width() != w || self.texture.height() != h {
            self.texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("scene-framebuffer-render"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.texture_view = self.texture.create_view(&Default::default());
        }
    }

    /// Debug crosses for waypoints from the loaded `.omp`.
    pub(crate) fn level_overlay_lines(&self) -> Vec<GridVertex> {
        let mut lines = Vec::new();
        const D: f32 = 0.35;
        let color = [0.30, 0.85, 1.0, 0.9];
        for p in &self.level_waypoints {
            for axis in 0..3 {
                let mut a = *p;
                let mut b = *p;
                a[axis] -= D;
                b[axis] += D;
                lines.push(GridVertex { position: a, color });
                lines.push(GridVertex { position: b, color });
            }
        }
        const EDGES: [(usize, usize); 12] = [
            (0, 1),
            (0, 2),
            (0, 4),
            (1, 3),
            (1, 5),
            (2, 3),
            (2, 6),
            (3, 7),
            (4, 5),
            (4, 6),
            (5, 7),
            (6, 7),
        ];
        if let Some(index) = self.selected_level_part
            && let Some(part) = self.level_parts.get(index)
        {
            let color = [1.0, 0.72, 0.16, 1.0];
            let corners: Vec<[f32; 3]> = (0..8u32)
                .map(|i| {
                    let raw = [
                        if i & 1 == 0 {
                            part.bounds[0][0]
                        } else {
                            part.bounds[1][0]
                        },
                        if i & 2 == 0 {
                            part.bounds[0][1]
                        } else {
                            part.bounds[1][1]
                        },
                        if i & 4 == 0 {
                            part.bounds[0][2]
                        } else {
                            part.bounds[1][2]
                        },
                    ];
                    // Baked bounds are Z-up; the vertex shader converts them
                    // to the Y-up camera space with (x, -z, y).
                    [raw[0], -raw[2], raw[1]]
                })
                .collect();
            for (a, b) in EDGES {
                lines.push(GridVertex {
                    position: corners[a],
                    color,
                });
                lines.push(GridVertex {
                    position: corners[b],
                    color,
                });
            }
        }
        let light_color = [1.0, 0.78, 0.20, 0.95];
        const LD: f32 = 0.6;
        for p in &self.level_lights {
            for axis in 0..3 {
                let mut a = p.position;
                let mut b = p.position;
                a[axis] -= LD;
                b[axis] += LD;
                lines.push(GridVertex {
                    position: a,
                    color: light_color,
                });
                lines.push(GridVertex {
                    position: b,
                    color: light_color,
                });
            }
        }
        // Environment influencer zones: a ring at the outer radius and a
        // fainter one at the inner radius.
        const RING_SEGMENTS: usize = 48;
        let mut ring = |centre: [f32; 3], radius: f32, color: [f32; 4]| {
            if radius <= 0.0 {
                return;
            }
            for segment in 0..RING_SEGMENTS {
                let a0 = segment as f32 / RING_SEGMENTS as f32 * std::f32::consts::TAU;
                let a1 = (segment + 1) as f32 / RING_SEGMENTS as f32 * std::f32::consts::TAU;
                let p0 = [
                    centre[0] + a0.cos() * radius,
                    centre[1],
                    centre[2] + a0.sin() * radius,
                ];
                let p1 = [
                    centre[0] + a1.cos() * radius,
                    centre[1],
                    centre[2] + a1.sin() * radius,
                ];
                lines.push(GridVertex {
                    position: p0,
                    color,
                });
                lines.push(GridVertex {
                    position: p1,
                    color,
                });
            }
        };
        for zone in &self.level_zones {
            let color = if zone.environment.is_some() {
                [0.35, 0.8, 1.0, 0.85]
            } else {
                [0.7, 0.6, 0.3, 0.6]
            };
            ring(zone.position, zone.range_end, color);
            ring(zone.position, zone.range_start, [0.25, 0.5, 0.7, 0.45]);
        }
        // Cutscene cameras: a cross plus a forward needle.
        let camera_color = [0.9, 0.4, 1.0, 0.95];
        for (position, forward) in &self.level_cameras {
            const CD: f32 = 1.5;
            for axis in 0..3 {
                let mut a = *position;
                let mut b = *position;
                a[axis] -= CD;
                b[axis] += CD;
                lines.push(GridVertex {
                    position: a,
                    color: camera_color,
                });
                lines.push(GridVertex {
                    position: b,
                    color: camera_color,
                });
            }
            let length =
                (forward[0] * forward[0] + forward[1] * forward[1] + forward[2] * forward[2])
                    .sqrt();
            if length > 1e-5 {
                let tip = [
                    position[0] + forward[0] / length * 12.0,
                    position[1] + forward[1] / length * 12.0,
                    position[2] + forward[2] / length * 12.0,
                ];
                lines.push(GridVertex {
                    position: *position,
                    color: camera_color,
                });
                lines.push(GridVertex {
                    position: tip,
                    color: camera_color,
                });
            }
        }
        lines
    }

    pub(crate) fn collision_overlay_lines(&self) -> Vec<GridVertex> {
        let mut lines = Vec::new();
        if self.show_collision {
            // OBB edges in the same Y-up world space as the rendered mesh.
            const EDGES: [(usize, usize); 12] = [
                (0, 1),
                (1, 3),
                (3, 2),
                (2, 0),
                (4, 5),
                (5, 7),
                (7, 6),
                (6, 4),
                (0, 4),
                (1, 5),
                (2, 6),
                (3, 7),
            ];
            let color = [0.30, 1.0, 0.55, 0.95];
            for b in &self.collision_boxes {
                let mut corners = [[0.0f32; 3]; 8];
                for (idx, corner) in corners.iter_mut().enumerate() {
                    let local = [
                        if idx & 1 == 0 {
                            -b.half_extents[0]
                        } else {
                            b.half_extents[0]
                        },
                        if idx & 2 == 0 {
                            -b.half_extents[1]
                        } else {
                            b.half_extents[1]
                        },
                        if idx & 4 == 0 {
                            -b.half_extents[2]
                        } else {
                            b.half_extents[2]
                        },
                    ];
                    let mut world = [0.0f32; 3];
                    for axis in 0..3 {
                        world[axis] = b.center[axis]
                            + b.rotation[axis][0] * local[0]
                            + b.rotation[axis][1] * local[1]
                            + b.rotation[axis][2] * local[2];
                    }
                    *corner = [world[0], -world[2], world[1]];
                }
                for (a, c) in EDGES {
                    lines.push(GridVertex {
                        position: corners[a],
                        color,
                    });
                    lines.push(GridVertex {
                        position: corners[c],
                        color,
                    });
                }
            }
        }
        lines
    }

    pub(crate) fn render_options(&self, w: u32, h: u32) -> RenderOptions {
        let has_skinned_submesh = self.parts.iter().any(|p| p.enabled && p.mesh.has_skin_data)
            || self.mesh.as_ref().is_some_and(|m| m.is_skinned);
        RenderOptions {
            is_skinning_enabled: self.skinning && has_skinned_submesh,
            show_grid: self.show_grid,
            show_axes: self.show_axes,
            show_wire: self.wireframe,
            visibility_buffer: self.visibility_buffer,
            show_xray: self.xray,
            skin_debug: self.skin_debug,
            smooth_weights: self.smooth_weights,
            shadows: self.shadows,
            ao: self.ao,
            skin_debug_bone: self.skin_debug_bone,
            surface_wire: self.surface_wire,
            wire_opacity: 1.0,
            brightness: self.brightness,
            ssr_strength: self.ssr_strength,
            far_plane: self.far_plane,
            light_set: self.light_set,
            point_lights: {
                let mut lights = [treovl_render::PointLight::default(); 8];
                // The level can hold thousands of lights; the game lights the
                // terrain with the ones nearest the view, so sort by distance
                // to the camera eye and upload the eight closest.
                let eye = self.camera_eye();
                let mut sorted: Vec<&crate::scene::LevelLight> = self.level_lights.iter().collect();
                sorted.sort_by(|a, b| {
                    let da: f32 = (0..3).map(|k| (a.position[k] - eye[k]).powi(2)).sum();
                    let db: f32 = (0..3).map(|k| (b.position[k] - eye[k]).powi(2)).sum();
                    da.total_cmp(&db)
                });
                for (slot, p) in sorted.into_iter().take(8).enumerate() {
                    lights[slot] = treovl_render::PointLight {
                        position: p.position,
                        color: p.color,
                        radius: p.radius,
                        intensity: p.intensity,
                    };
                }
                lights
            },
            point_light_count: self.level_lights.len().min(8),
            debug_view: self.debug_view,
            size: (w, h),
            bounds_min: self.bounds_min,
            bounds_max: self.bounds_max,
            lightmap_uv: self.lightmap_uv,
            lightmap_extra: self.lightmap_extra,
            mask_debug0: [
                self.mask_debug[0],
                self.mask_debug[1],
                self.mask_debug[2],
                self.mask_debug[3],
            ],
            mask_debug1: [
                self.mask_debug[4].to_radians(),
                self.mask_debug[5],
                if self.has_terrain_mask { 1.0 } else { 0.0 },
                0.0,
            ],
            tile_debug0: [
                self.tile_debug[0],
                self.tile_debug[1],
                self.tile_debug[2],
                0.0,
            ],
            tile_debug1: [
                self.tile_debug[3],
                self.tile_debug[4],
                self.tile_debug[5],
                0.0,
            ],
            lighting: {
                let active = self.active_environment();
                let mut lighting = active
                    .map(|environment| environment.lighting)
                    .unwrap_or_default();
                // Underwater: below the stored surface the scene fogs to the
                // water colour instead of the preset's open-air fog.
                if let Some(level) = active.and_then(|environment| environment.water_level)
                    && self.camera_eye()[1] < level
                {
                    let water = active
                        .and_then(|environment| environment.water)
                        .map(|water| water.color)
                        .unwrap_or([0.2, 0.4, 0.5, 1.0]);
                    lighting.fog_color = [water[0], water[1], water[2]];
                    lighting.fog_start = 0.0;
                    lighting.fog_end = 60.0;
                    lighting.background = [water[0], water[1], water[2]];
                }
                lighting
            },
            time: self.water_time,
            terrain_grid: {
                let (w, h) = self.terrain_grid.unwrap_or((0, 0));
                [w as f32, h as f32, 1.0, 0.0]
            },
        }
    }
}
