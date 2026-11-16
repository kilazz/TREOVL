//! Parsing and serialization of the Triumph Engine container tables.

use anyhow::{Result, bail};
use byteorder::ReadBytesExt;

use super::endian::Endian;
use super::magic;

#[derive(Debug, Clone, Copy)]
pub struct ContainerTableEntry {
    pub id: u32,
    pub offset: usize,
    pub is_large: bool,
}

#[derive(Debug)]
pub struct ParsedContainerTable {
    pub has_magic: bool,
    pub data_start: usize,
    pub entries: Vec<ContainerTableEntry>,
    pub endian: Endian,
}

pub fn parse_raw_container_table(
    data: &[u8],
    pos: usize,
    allow_magic: bool,
) -> Result<ParsedContainerTable> {
    let mut endian = Endian::Little;

    let mut temp_pos = pos;
    if allow_magic
        && data.len() >= temp_pos + 3
        && &data[temp_pos..temp_pos + 3] == magic::CONTAINER_MAGIC
    {
        temp_pos += 3;
    }

    if data.len() > temp_pos + 4 {
        let control_byte = data[temp_pos];
        if (control_byte & 0x80) != 0 {
            let l_le = u32::from_le_bytes(
                data[temp_pos + 1..temp_pos + 5]
                    .try_into()
                    .unwrap_or_default(),
            );
            let l_be = u32::from_be_bytes(
                data[temp_pos + 1..temp_pos + 5]
                    .try_into()
                    .unwrap_or_default(),
            );
            if l_le > 10_000 && l_be < 10_000 {
                endian = Endian::Big;
            }
        }
    }

    parse_raw_container_table_with_endian(data, pos, allow_magic, endian)
}

pub fn parse_raw_container_table_with_endian(
    data: &[u8],
    mut pos: usize,
    allow_magic: bool,
    endian: Endian,
) -> Result<ParsedContainerTable> {
    let mut has_magic = false;
    if allow_magic && data.len() >= pos + 3 && &data[pos..pos + 3] == magic::CONTAINER_MAGIC {
        has_magic = true;
        pos += 3;
    }

    if pos >= data.len() {
        bail!("Container header truncated");
    }

    let control_byte = data[pos];
    let has_large = (control_byte & 0x80) != 0;
    let small_count = (control_byte & 0x7F) as usize;
    pos += 1;

    let mut large_count = 0;
    if has_large {
        if pos + 4 > data.len() {
            bail!("Corrupted container header: truncated large count");
        }
        let mut cur = std::io::Cursor::new(&data[pos..pos + 4]);
        large_count = endian.read_u32(&mut cur)? as usize;
        pos += 4;
    }

    let total_entries = small_count + large_count;
    if total_entries == 0 || total_entries > 4096 {
        bail!("Invalid entry count in container table: {}", total_entries);
    }

    let table_size = (small_count * 2) + (large_count * 8);
    let data_start = pos + table_size;
    if data_start > data.len() {
        bail!("Table offsets exceed data bounds");
    }

    let mut cur = std::io::Cursor::new(&data[pos..data_start]);
    let mut entries = Vec::with_capacity(total_entries);

    for _ in 0..small_count {
        let id = cur.read_u8()? as u32;
        let offset = cur.read_u8()? as usize;
        entries.push(ContainerTableEntry {
            id,
            offset,
            is_large: false,
        });
    }

    for _ in 0..large_count {
        let id = endian.read_u32(&mut cur)?;
        let offset = endian.read_u32(&mut cur)? as usize;
        entries.push(ContainerTableEntry {
            id,
            offset,
            is_large: true,
        });
    }

    entries.sort_by_key(|e| e.offset);

    // Some Triumph map entity containers have a 1-byte header byte before element 0 (offset <= 64)
    if entries.is_empty() || entries[0].offset > 64 {
        bail!("First table offset out of bounds");
    }

    Ok(ParsedContainerTable {
        has_magic,
        data_start,
        entries,
        endian,
    })
}

pub fn extract_slices_from_table<'a>(
    data: &'a [u8],
    table: &ParsedContainerTable,
) -> Vec<(u32, bool, &'a [u8])> {
    let mut elements = Vec::with_capacity(table.entries.len());
    for i in 0..table.entries.len() {
        let entry = &table.entries[i];
        let start = table.data_start + entry.offset;
        let end = if i + 1 < table.entries.len() {
            table.data_start + table.entries[i + 1].offset
        } else {
            data.len()
        };

        if start <= data.len() && end <= data.len() && start <= end {
            elements.push((entry.id, entry.is_large, &data[start..end]));
        }
    }
    elements
}

pub fn extract_elements_from_table(
    data: &[u8],
    table: &ParsedContainerTable,
) -> Vec<(u32, Vec<u8>)> {
    extract_slices_from_table(data, table)
        .into_iter()
        .map(|(id, _, slice)| (id, slice.to_vec()))
        .collect()
}

pub fn serialize_container_payload<'a, I>(elements: I) -> Vec<u8>
where
    I: IntoIterator<Item = (u32, bool, &'a [u8])>,
{
    serialize_container_payload_with_endian(elements, Endian::Little)
}

pub fn serialize_container_payload_with_endian<'a, I>(elements: I, endian: Endian) -> Vec<u8>
where
    I: IntoIterator<Item = (u32, bool, &'a [u8])>,
{
    let mut small_entries = Vec::new();
    let mut large_entries = Vec::new();
    let mut current_offset = 0usize;
    let mut data_segment = Vec::new();

    for (id, force_large, data) in elements {
        if !force_large && id <= 255 && current_offset <= 255 {
            small_entries.push((id as u8, current_offset as u8));
        } else {
            large_entries.push((id, current_offset as u32));
        }
        data_segment.extend_from_slice(data);
        current_offset += data.len();
    }

    let has_large = !large_entries.is_empty();
    let mut control_byte = (small_entries.len() & 0x7F) as u8;
    if has_large {
        control_byte |= 0x80;
    }

    let mut out = Vec::with_capacity(
        1 + 4 + small_entries.len() * 2 + large_entries.len() * 8 + data_segment.len(),
    );
    out.push(control_byte);

    if has_large {
        let _ = endian.write_u32(&mut out, large_entries.len() as u32);
    }
    for (id, offset) in small_entries {
        out.push(id);
        out.push(offset);
    }
    for (id, offset) in large_entries {
        let _ = endian.write_u32(&mut out, id);
        let _ = endian.write_u32(&mut out, offset);
    }
    out.extend_from_slice(&data_segment);
    out
}

pub struct ChunkReader<'a> {
    pub data: &'a [u8],
    pub pos: usize,
    pub endian: Endian,
}

impl<'a> ChunkReader<'a> {
    pub fn new(data: &'a [u8], endian: Endian) -> Self {
        Self {
            data,
            pos: 0,
            endian,
        }
    }

    pub fn is_eof(&self) -> bool {
        self.pos >= self.data.len()
    }

    pub fn skip(&mut self, len: usize) {
        self.pos += len;
    }

    pub fn read_u8(&mut self) -> Result<u8> {
        if self.pos >= self.data.len() {
            bail!("EOF reached");
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    pub fn read_u16(&mut self) -> Result<u16> {
        if self.pos + 2 > self.data.len() {
            bail!("EOF reached");
        }
        let v = self
            .endian
            .u16_from_bytes(self.data[self.pos..self.pos + 2].try_into().unwrap());
        self.pos += 2;
        Ok(v)
    }

    pub fn read_u32(&mut self) -> Result<u32> {
        if self.pos + 4 > self.data.len() {
            bail!("EOF reached");
        }
        let v = self
            .endian
            .u32_from_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        Ok(v)
    }

    pub fn read_f32(&mut self) -> Result<f32> {
        if self.pos + 4 > self.data.len() {
            bail!("EOF reached");
        }
        let v = self
            .endian
            .f32_from_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        Ok(v)
    }

    pub fn read_f32_safe(&mut self) -> Option<f32> {
        if self.pos + 4 > self.data.len() {
            return None;
        }
        let val = self
            .endian
            .f32_from_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        if val.is_finite() && !val.is_subnormal() && (1e-4..=500_000.0).contains(&val.abs()) {
            Some(val)
        } else {
            None
        }
    }

    pub fn read_string(&mut self) -> Option<String> {
        let len = self.read_u32().ok()? as usize;
        if len == 0 || len > 2048 || self.pos + len > self.data.len() {
            return None;
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;

        let clean = slice.strip_suffix(&[0]).unwrap_or(slice);
        if clean
            .iter()
            .all(|&b| (0x20..=0x7E).contains(&b) || b == b'\t' || b == b'\r' || b == b'\n')
        {
            std::str::from_utf8(clean)
                .ok()
                .map(|s| s.trim().to_string())
        } else {
            None
        }
    }
}
