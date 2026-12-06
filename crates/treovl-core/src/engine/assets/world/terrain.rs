use crate::engine::assets::{build_chunk_from_elements, parse_chunk_elements};
use crate::engine::format::{Endian, chunk_id};
use crate::utils::gltf_builder::GltfBuilder;
use anyhow::{Context, Result, bail};
use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use serde_json::json;
use std::io::Cursor;

#[derive(Debug, Clone, Copy)]
pub struct TerrainPoint {
    pub height: f32,
    pub main_texture_idx: u8,
    /// High nibble of byte 2: vegetation cover variant.
    pub foliage_value: u8,
    /// Low nibble of byte 3. Kept for legacy callers; byte 3 is really four
    /// 2-bit side-texture weights, see `side_weights` / `side_index`.
    pub cliff_texture_idx: u8,
    /// High nibble of byte 1. Bit 1 marks ground cells, clear on cliff faces.
    pub flags: u8,
    /// High nibble of byte 2, exposed under its old name as `foliage_value`.
    pub cover_variant: u8,
    /// Byte 3: four 2-bit weights of the side textures B1..B4.
    pub side_weights: u8,
}

impl TerrainPoint {
    pub fn ground(&self) -> bool {
        self.flags & 0x02 != 0
    }

    /// The side texture the four weights select; ties go to the earlier slot.
    pub fn side_index(&self) -> u8 {
        let mut best = self.side_weights & 0x03;
        let mut side = 0u8;
        for slot in 1..4 {
            let weight = (self.side_weights >> (slot * 2)) & 0x03;
            if weight > best {
                best = weight;
                side = slot as u8;
            }
        }
        side
    }
}

impl TerrainPoint {
    pub fn from_u32(raw: u32) -> Self {
        let b0 = raw & 0xFF;
        let b1 = (raw >> 8) & 0xFF;
        let b2 = (raw >> 16) & 0xFF;
        let b3 = (raw >> 24) & 0xFF;

        let high = (b1 & 0x0F) as i32;
        let mid = ((b0 >> 4) & 0x0F) as i32;
        let low = (b0 & 0x0F) as i32;

        let packed_height = (high << 8) | (mid << 4) | low;
        let height = packed_height as f32 / 32.0;

        let main_texture_idx = (b2 & 0x0F) as u8;
        let foliage_value = (b2 >> 4) as u8;
        let cliff_texture_idx = (b3 & 0x0F) as u8;

        Self {
            height,
            main_texture_idx,
            foliage_value,
            cliff_texture_idx,
            flags: (b1 >> 4) as u8,
            cover_variant: (b2 >> 4) as u8,
            side_weights: b3 as u8,
        }
    }

    /// The 12-bit fixed-point height as stored (1/32 world unit steps).
    pub fn raw_height(&self) -> u16 {
        (self.height * 32.0).round().clamp(0.0, 4095.0) as u16
    }

    /// Packs point values into Triumph's 32-bit bitfield format
    pub fn to_u32(&self) -> u32 {
        let packed_height = ((self.height * 32.0).round() as i32).clamp(0, 4095) as u32;
        let low = packed_height & 0x0F;
        let mid = (packed_height >> 4) & 0x0F;
        let high = (packed_height >> 8) & 0x0F;

        let b0 = (mid << 4) | low;
        let b1 = (high & 0x0F) | ((self.flags as u32 & 0x0F) << 4);
        let b2 = (self.main_texture_idx as u32 & 0x0F) | ((self.foliage_value as u32 & 0x0F) << 4);
        let b3 = self.side_weights as u32;

        b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)
    }
}

pub struct TerrainGeometry {
    pub width: usize,
    pub height: usize,
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    /// Per-vertex cell flags; bit 1 marks ground, a clear bit is a cliff face.
    pub cell_flags: Vec<u8>,
    /// Per-vertex four 2-bit B1..B4 side-texture weights.
    pub side_weights: Vec<u8>,
    pub indices: Vec<u32>,
    pub min_pos: [f32; 3],
    pub max_pos: [f32; 3],
    /// Field 36: the water surface height. 17 of the 37 maps store no field at
    /// all, and a stored zero is not the same as none.
    pub water_level: f32,
    pub has_water_level: bool,
}

impl TerrainGeometry {
    /// Water bodies read out of the height grid, for maps without a stored
    /// water level. See [`water_basins`].
    pub fn water_basins(&self) -> Vec<WaterBasin> {
        if self.width < 3
            || self.height < 3
            || self.positions.len() < self.width * self.height
            || self.colors.len() < self.width * self.height
        {
            return Vec::new();
        }
        let heights: Vec<u16> = self.positions[..self.width * self.height]
            .iter()
            .map(|p| (p[1] * 32.0).round().clamp(0.0, 4095.0) as u16)
            .collect();
        let palette: Vec<u8> = self.colors[..self.width * self.height]
            .iter()
            .map(|c| (c[0] * 15.0).round().clamp(0.0, 15.0) as u8)
            .collect();
        water_basins(&heights, &palette, self.width, self.height)
    }
}

/// A water body read out of the shape of the grid. This is a **heuristic, not
/// a fact of the format**: the height of the water of a map without field 36
/// is not stored in the file at all, so the flat bed a pond was carved as is
/// taken for its surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterBasin {
    /// World height of the bed, taken as the surface.
    pub level: f32,
    pub min_x: usize,
    pub min_z: usize,
    pub max_x: usize,
    pub max_z: usize,
    /// Cells of the bed.
    pub cells: u32,
    /// Of them, the share painted with a bank tile.
    pub bank_share: f32,
    /// Cells the water covers once it settles in the bed.
    pub drained_cells: u32,
}

/// Rows of the terrain palette that paint a river bank ("River bank" and
/// "river bank to dirt"); rows 8 and 9 in every shipped set that names one.
pub const BANK_TILES: [u8; 2] = [8, 9];
/// A bed has to be large and mostly painted as bank to be taken for water;
/// thresholds picked by TowerHeart over all shipped maps.
pub const WATER_BASIN_MIN_CELLS: u32 = 384;
pub const WATER_BASIN_BANK_SHARE: f32 = 0.5;

/// Water bodies of a map that stores no water level, largest bed first.
///
/// A bed is a connected run of cells of one raw height. It is taken for water
/// when it is large enough, painted with bank tiles over `WATER_BASIN_BANK_SHARE`
/// of itself, and does not drain: water poured on it must not reach the border
/// of the grid, which is what tells a pond from the floor of a cave or quarry.
pub fn water_basins(
    heights: &[u16],
    palette: &[u8],
    width: usize,
    height: usize,
) -> Vec<WaterBasin> {
    let mut found = Vec::new();
    let count = width * height;
    if width < 3 || height < 3 || heights.len() < count || palette.len() < count {
        return found;
    }
    let is_bank = |tile: u8| BANK_TILES.contains(&tile);

    let mut seen = vec![false; count];
    let mut bed: Vec<u32> = Vec::new();
    let mut stack: Vec<u32> = Vec::new();
    // Generation stamp instead of clearing a visited array per candidate bed.
    let mut flooded = vec![0u32; count];
    let mut generation = 0u32;
    for first in 0..count {
        if seen[first] {
            continue;
        }
        let level = heights[first];
        bed.clear();
        stack.push(first as u32);
        seen[first] = true;
        while let Some(index) = stack.pop() {
            bed.push(index);
            let x = index as usize % width;
            let z = index as usize / width;
            let mut visit = |neighbour: usize| {
                if !seen[neighbour] && heights[neighbour] == level {
                    seen[neighbour] = true;
                    stack.push(neighbour as u32);
                }
            };
            if x + 1 < width {
                visit(index as usize + 1);
            }
            if x > 0 {
                visit(index as usize - 1);
            }
            if z + 1 < height {
                visit(index as usize + width);
            }
            if z > 0 {
                visit(index as usize - width);
            }
        }
        if bed.len() < WATER_BASIN_MIN_CELLS as usize {
            continue;
        }
        let bank = bed
            .iter()
            .filter(|index| is_bank(palette[**index as usize]))
            .count();
        let share = bank as f32 / bed.len() as f32;
        if share < WATER_BASIN_BANK_SHARE {
            continue;
        }

        // water poured on the bed spreads over every cell at or below it; a
        // spread that reaches the border of the grid runs off the map, which
        // is the floor of a cave or a quarry rather than a pond
        generation += 1;
        for index in &bed {
            flooded[*index as usize] = generation;
        }
        stack.clear();
        stack.extend_from_slice(&bed);
        let mut drained = 0u32;
        let mut leaks = false;
        while let Some(index) = stack.pop() {
            drained += 1;
            let x = index as usize % width;
            let z = index as usize / width;
            if x == 0 || z == 0 || x + 1 == width || z + 1 == height {
                leaks = true;
                break;
            }
            for neighbour in [
                index as usize + 1,
                index as usize - 1,
                index as usize + width,
                index as usize - width,
            ] {
                if flooded[neighbour] != generation && heights[neighbour] <= level {
                    flooded[neighbour] = generation;
                    stack.push(neighbour as u32);
                }
            }
        }
        if leaks {
            continue;
        }

        let mut basin = WaterBasin {
            level: level as f32 / 32.0,
            min_x: bed[0] as usize % width,
            max_x: bed[0] as usize % width,
            min_z: bed[0] as usize / width,
            max_z: bed[0] as usize / width,
            cells: bed.len() as u32,
            bank_share: share,
            drained_cells: drained,
        };
        for index in &bed {
            let x = *index as usize % width;
            let z = *index as usize / width;
            basin.min_x = basin.min_x.min(x);
            basin.max_x = basin.max_x.max(x);
            basin.min_z = basin.min_z.min(z);
            basin.max_z = basin.max_z.max(z);
        }
        found.push(basin);
    }
    found.sort_by(|a, b| {
        b.cells
            .cmp(&a.cells)
            .then(a.min_z.cmp(&b.min_z))
            .then(a.min_x.cmp(&b.min_x))
    });
    found
}

pub fn parse_terrain_geometry(chunk_data: &[u8]) -> Result<TerrainGeometry> {
    parse_terrain_geometry_with_endian(chunk_data, Endian::Little)
}

pub fn parse_terrain_geometry_with_endian(
    chunk_data: &[u8],
    endian: Endian,
) -> Result<TerrainGeometry> {
    let (_, elements) = parse_chunk_elements(chunk_data)?;

    let width_bytes = elements
        .iter()
        .find(|(id, _)| *id == chunk_id::WIDTH)
        .map(|(_, d)| d)
        .context("Missing Width chunk (ID 30)")?;
    let height_bytes = elements
        .iter()
        .find(|(id, _)| *id == chunk_id::HEIGHT)
        .map(|(_, d)| d)
        .context("Missing Height chunk (ID 31)")?;
    let raw_points = elements
        .iter()
        .find(|(id, _)| *id == 33)
        .map(|(_, d)| d)
        .context("Missing TerrainPoints chunk (ID 33)")?;

    let width = endian.read_u32(&mut Cursor::new(width_bytes.as_slice()))? as usize;
    let height = endian.read_u32(&mut Cursor::new(height_bytes.as_slice()))? as usize;

    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        bail!("Invalid terrain grid dimensions: {}x{}", width, height);
    }

    let expected_points = width
        .checked_mul(height)
        .context("Terrain grid dimensions overflow arithmetic bounds")?;

    let max_possible_points = raw_points.len() / 4;
    if max_possible_points < expected_points {
        bail!(
            "Point count in binary data ({}) does not match grid dimensions ({}x{} = {})",
            max_possible_points,
            width,
            height,
            expected_points
        );
    }

    let mut points = Vec::with_capacity(expected_points);
    let mut cur = Cursor::new(raw_points.as_slice());
    while (cur.position() as usize) + 4 <= raw_points.len() && points.len() < expected_points {
        let raw = endian.read_u32(&mut cur)?;
        points.push(TerrainPoint::from_u32(raw));
    }

    let vertex_count = expected_points;
    // One cell is one world unit on both horizontal axes: entity positions of
    // the shipped maps sit on the terrain height sampled with this spacing
    // (median |dy| 0.005 over 2361 entities of HalflingMain.omp, 6.1 with 2.0).
    let spacing = 1.0f32;

    let mut min_pos = [f32::INFINITY, f32::INFINITY, f32::INFINITY];
    let mut max_pos = [f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];

    let mut indices = Vec::with_capacity((width - 1) * (height - 1) * 6);
    for y in 0..(height - 1) {
        for x in 0..(width - 1) {
            let p1 = (y * width + x) as u32;
            let p2 = (y * width + (x + 1)) as u32;
            let p3 = ((y + 1) * width + x) as u32;
            let p4 = ((y + 1) * width + (x + 1)) as u32;

            indices.push(p1);
            indices.push(p3);
            indices.push(p2);

            indices.push(p2);
            indices.push(p3);
            indices.push(p4);
        }
    }

    let mut positions = Vec::with_capacity(vertex_count);
    for y in 0..height {
        for x in 0..width {
            let pt = points[y * width + x];
            let px = x as f32 * spacing;
            let py = pt.height;
            let pz = y as f32 * spacing;

            min_pos[0] = min_pos[0].min(px);
            min_pos[1] = min_pos[1].min(py);
            min_pos[2] = min_pos[2].min(pz);
            max_pos[0] = max_pos[0].max(px);
            max_pos[1] = max_pos[1].max(py);
            max_pos[2] = max_pos[2].max(pz);

            // OMP levels are Y-up: spawners carry (x, height, z) and the
            // terrain heightfield uses the same basis. No axis conversion is
            // applied in the GUI (see bake_level_transform).
            positions.push([px, py, pz]);
        }
    }

    if min_pos[0].is_infinite() {
        min_pos = [0.0, 0.0, 0.0];
        max_pos = [0.0, 0.0, 0.0];
    }

    let mut colors = Vec::with_capacity(vertex_count);
    let mut cell_flags = Vec::with_capacity(vertex_count);
    let mut side_weights = Vec::with_capacity(vertex_count);
    for pt in &points {
        let r = pt.main_texture_idx as f32 / 15.0;
        let g = pt.foliage_value as f32 / 15.0;
        let b = pt.cliff_texture_idx as f32 / 15.0;
        colors.push([r, g, b]);
        cell_flags.push(pt.flags);
        side_weights.push(pt.side_weights);
    }

    let triangle_count = indices.len() / 3;
    let water_level = elements
        .iter()
        .find(|(id, _)| *id == 36)
        .and_then(|(_, d)| d.get(0..4))
        .map(|b| endian.f32_from_bytes(b.try_into().unwrap()))
        .filter(|level| level.is_finite())
        .unwrap_or(0.0);
    let has_water_level = elements.iter().any(|(id, _)| *id == 36);

    Ok(TerrainGeometry {
        width,
        height,
        vertex_count,
        triangle_count,
        positions,
        colors,
        cell_flags,
        side_weights,
        indices,
        min_pos,
        max_pos,
        water_level,
        has_water_level,
    })
}

pub fn add_terrain_to_builder(
    builder: &mut GltfBuilder,
    geom: &TerrainGeometry,
    node_name: &str,
) -> Result<usize> {
    let mut idx_bytes = Vec::with_capacity(geom.indices.len() * 4);
    for idx in &geom.indices {
        idx_bytes.write_u32::<LittleEndian>(*idx)?;
    }
    let idx_view = builder.add_buffer_view(&idx_bytes, Some(34963));
    let idx_acc = builder.add_accessor(idx_view, geom.indices.len(), 5125, "SCALAR", None, None);

    let mut pos_bytes = Vec::with_capacity(geom.positions.len() * 12);
    for p in &geom.positions {
        pos_bytes.write_f32::<LittleEndian>(p[0])?;
        pos_bytes.write_f32::<LittleEndian>(p[1])?;
        pos_bytes.write_f32::<LittleEndian>(p[2])?;
    }
    let pos_view = builder.add_buffer_view(&pos_bytes, Some(34962));
    let pos_acc = builder.add_accessor(
        pos_view,
        geom.vertex_count,
        5126,
        "VEC3",
        Some(geom.min_pos.to_vec()),
        Some(geom.max_pos.to_vec()),
    );

    let mut col_bytes = Vec::with_capacity(geom.colors.len() * 12);
    for c in &geom.colors {
        col_bytes.write_f32::<LittleEndian>(c[0])?;
        col_bytes.write_f32::<LittleEndian>(c[1])?;
        col_bytes.write_f32::<LittleEndian>(c[2])?;
    }
    let col_view = builder.add_buffer_view(&col_bytes, Some(34962));
    let col_acc = builder.add_accessor(col_view, geom.vertex_count, 5126, "VEC3", None, None);

    let mesh_idx = builder.add_mesh(json!({
        "name": "TerrainMesh",
        "primitives": [{
            "attributes": {
                "POSITION": pos_acc,
                "COLOR_0": col_acc
            },
            "indices": idx_acc,
            "mode": 4
        }]
    }));

    let node_idx = builder.add_node(json!({
        "name": node_name,
        "mesh": mesh_idx
    }));

    Ok(node_idx)
}

pub fn export_terrain_to_glb(chunk_data: &[u8]) -> Result<(Vec<u8>, usize, usize)> {
    let geom = parse_terrain_geometry(chunk_data)?;
    let mut builder = GltfBuilder::new();
    let node_idx = add_terrain_to_builder(&mut builder, &geom, "TerrainHeightmap")?;
    builder.add_scene(vec![node_idx]);
    let glb = builder.build("Overlord Modding Studio Terrain Exporter")?;
    Ok((glb, geom.vertex_count, geom.triangle_count))
}

pub fn export_terrain_to_obj(chunk_data: &[u8]) -> Result<(String, usize, usize)> {
    let geom = parse_terrain_geometry(chunk_data)?;
    let mut obj = String::new();
    obj.push_str("# Exported Overlord Terrain Heightmap\n");
    obj.push_str("o TerrainMesh\n\n");

    for p in &geom.positions {
        obj.push_str(&format!("v {:.3} {:.3} {:.3}\n", p[0], p[1], p[2]));
    }

    obj.push_str("\ns 1\n");
    for tri in geom.indices.as_chunks::<3>().0 {
        obj.push_str(&format!("f {} {} {}\n", tri[0] + 1, tri[1] + 1, tri[2] + 1));
    }

    Ok((obj, geom.vertex_count, geom.triangle_count))
}

/// Injects a new 2D array of height values into an existing terrain chunk.
pub fn import_terrain_heightmap(
    original_chunk: &[u8],
    height_grid: &[f32],
    new_width: usize,
    new_height: usize,
    endian: Endian,
) -> Result<Vec<u8>> {
    if height_grid.len() < new_width * new_height {
        bail!("Provided height array is smaller than the specified dimensions (width x height)");
    }

    let (has_magic, mut elements) = parse_chunk_elements(original_chunk)?;

    let existing_points: Vec<TerrainPoint> =
        if let Some((_, raw_points)) = elements.iter().find(|(id, _)| *id == 33) {
            let mut pts = Vec::new();
            let mut cur = Cursor::new(raw_points.as_slice());
            while (cur.position() as usize) + 4 <= raw_points.len() {
                if let Ok(raw) = endian.read_u32(&mut cur) {
                    pts.push(TerrainPoint::from_u32(raw));
                }
            }
            pts
        } else {
            Vec::new()
        };

    let total_points = new_width * new_height;
    let mut packed_points_data = Vec::with_capacity(total_points * 4);

    for (i, &h) in height_grid.iter().take(total_points).enumerate() {
        let (main_tex, foliage, cliff_tex, flags, side_weights) =
            if let Some(orig) = existing_points.get(i) {
                (
                    orig.main_texture_idx,
                    orig.foliage_value,
                    orig.cliff_texture_idx,
                    orig.flags,
                    orig.side_weights,
                )
            } else {
                (0, 0, 1, 0x02, 0x03)
            };

        let pt = TerrainPoint {
            height: h,
            main_texture_idx: main_tex,
            foliage_value: foliage,
            cliff_texture_idx: cliff_tex,
            flags,
            cover_variant: foliage,
            side_weights,
        };

        let raw = pt.to_u32();
        endian.write_u32(&mut packed_points_data, raw)?;
    }

    let mut w_bytes = Vec::new();
    endian.write_u32(&mut w_bytes, new_width as u32)?;

    let mut h_bytes = Vec::new();
    endian.write_u32(&mut h_bytes, new_height as u32)?;

    elements.retain(|(id, _)| *id != chunk_id::WIDTH && *id != chunk_id::HEIGHT && *id != 33);
    elements.push((chunk_id::WIDTH, w_bytes));
    elements.push((chunk_id::HEIGHT, h_bytes));
    elements.push((33, packed_points_data));
    elements.sort_by_key(|&(id, _)| id);

    Ok(build_chunk_from_elements(has_magic, &elements))
}

/// Imports height values from a glTF 2.0 Binary (.glb) file back into a terrain chunk
pub fn import_terrain_from_glb(
    original_chunk: &[u8],
    glb_bytes: &[u8],
    endian: Endian,
) -> Result<Vec<u8>> {
    let geom = parse_terrain_geometry_with_endian(original_chunk, endian)?;
    let width = geom.width;
    let height = geom.height;

    if glb_bytes.len() < 20 || &glb_bytes[0..4] != b"glTF" {
        bail!("Invalid .glb binary file (missing 'glTF' header)");
    }

    let mut cur = Cursor::new(&glb_bytes[12..]);
    let json_len = cur.read_u32::<LittleEndian>()? as usize;
    let mut json_type = [0u8; 4];
    std::io::Read::read_exact(&mut cur, &mut json_type)?;

    let json_slice = &glb_bytes[20..20 + json_len];
    let gltf: serde_json::Value = serde_json::from_slice(json_slice)?;

    let bin_header_pos = 20 + json_len;
    let bin_pos = bin_header_pos + 8;
    let bin_data = &glb_bytes[bin_pos..];

    let prim = gltf["meshes"]
        .get(0)
        .and_then(|m| m["primitives"].get(0))
        .context("No primitives found in terrain glTF mesh")?;

    let accessors = gltf["accessors"]
        .as_array()
        .context("Missing accessors array")?;
    let buffer_views = gltf["bufferViews"]
        .as_array()
        .context("Missing bufferViews array")?;

    let pos_acc_idx = prim["attributes"]["POSITION"]
        .as_u64()
        .context("Primitive missing POSITION")? as usize;
    let acc = &accessors[pos_acc_idx];
    let count = acc["count"].as_u64().unwrap_or(0) as usize;
    let bv_idx = acc["bufferView"].as_u64().unwrap_or(0) as usize;
    let bv = &buffer_views[bv_idx];

    let total_offset = bv["byteOffset"].as_u64().unwrap_or(0) as usize
        + acc["byteOffset"].as_u64().unwrap_or(0) as usize;

    if total_offset + count * 12 > bin_data.len() {
        bail!("Accessor points beyond the binary payload");
    }

    let mut pos_cur = Cursor::new(&bin_data[total_offset..]);
    let mut heights = vec![0.0f32; width * height];

    for h in heights.iter_mut().take(count) {
        let _px = pos_cur.read_f32::<LittleEndian>().unwrap_or(0.0);
        let py = pos_cur.read_f32::<LittleEndian>().unwrap_or(0.0);
        let _pz = pos_cur.read_f32::<LittleEndian>().unwrap_or(0.0);
        *h = py;
    }

    import_terrain_heightmap(original_chunk, &heights, width, height, endian)
}

#[cfg(test)]
mod cell_layout_tests {
    use super::TerrainPoint;

    #[test]
    fn ground_flag_and_side_weights_decode_from_the_authored_u32() {
        // First cell of PlayerMap.omp: 0x0300223f.
        let point = TerrainPoint::from_u32(0x0300223f);
        assert!(point.ground());
        assert_eq!(point.main_texture_idx, 0);
        assert_eq!(point.foliage_value, 0);
        assert_eq!(point.flags, 2);
        assert_eq!(point.side_weights, 3);
        assert_eq!(point.side_index(), 0);
        assert_eq!(point.to_u32(), 0x0300223f);
    }

    #[test]
    fn side_index_picks_the_largest_two_bit_weight() {
        // B4 weight 3 wins over B3 weight 2 and B1 weight 1.
        let weights = 0b11_10_00_01u32;
        let point = TerrainPoint::from_u32(weights << 24);
        assert!(!point.ground());
        assert_eq!(point.side_index(), 3);
    }

    #[test]
    fn water_level_comes_from_field_36_and_grid_uses_unit_spacing() {
        use crate::engine::assets::build_chunk_from_elements;
        let points: Vec<u8> = [0x0300223f_u32; 4]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        let chunk = build_chunk_from_elements(
            false,
            &[
                (30, 2u32.to_le_bytes().to_vec()),
                (31, 2u32.to_le_bytes().to_vec()),
                (33, points.clone()),
                (36, 5.0f32.to_le_bytes().to_vec()),
            ],
        );
        let geometry = super::parse_terrain_geometry(&chunk).expect("terrain");
        assert!(geometry.has_water_level);
        assert!((geometry.water_level - 5.0).abs() < 1e-6);
        assert!((geometry.max_pos[0] - 1.0).abs() < 1e-6);

        let without = build_chunk_from_elements(
            false,
            &[
                (30, 2u32.to_le_bytes().to_vec()),
                (31, 2u32.to_le_bytes().to_vec()),
                (33, points),
            ],
        );
        let geometry = super::parse_terrain_geometry(&without).expect("terrain");
        assert!(!geometry.has_water_level);
    }
}

#[cfg(test)]
mod actor_marker_diag {
    #[test]
    #[ignore = "requires shipped game maps"]
    fn player_map_actor_markers() {
        let root = treovl_base::data::test_game_root();
        let omp = std::fs::read(root.join("Maps/PlayerMap.omp")).unwrap();
        let insts = crate::engine::assets::world::map::extract_map_instances(&omp).unwrap();
        for inst in insts.iter().take(30) {
            println!(
                "MARKER {} cat={} pos={:?} group={:?} template={:?} tag22={:?} tag23={:?} ids={:?}",
                inst.name,
                inst.category,
                inst.position,
                inst.group_name,
                inst.template_ref,
                inst.tag22,
                inst.tag23,
                inst.mesh_ref_ids
            );
        }
    }
}
