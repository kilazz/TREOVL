//! The universal container structure of the game files, as a nested tree.
//!
//! This is the strict model (`parseList`/`parseRecord` of the TowerHeart
//! reference): a list is a header of `(id, offset)` pairs followed by the data
//! of its entries, and a record is four class bytes followed by a list. Entry
//! data runs to the next entry by offset, or to the end of the enclosing span.
//!
//! The older [`super::container`] helpers keep a heuristic that treats a
//! leading `01 01 00` as a magic signature and skips it. The engine's writer
//! emits no such magic: those bytes are an ordinary one-entry list header
//! (`type 1`, entry `(1, 0)`), and skipping them merges two nesting levels.
//! Code that walks a nested structure (map object groups, templates) must use
//! this module instead.

/// One entry of a list: a numeric field id and the byte range of its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListEntry {
    pub id: u32,
    /// Absolute start of the entry data in the buffer the list was parsed from.
    pub offset: usize,
    /// Absolute end (exclusive): the next entry by offset, or the span end.
    pub end: usize,
    /// Section of the header the entry was read from: byte pairs (false)
    /// or `(u32 id, i32 offset)` pairs of a big list (true).
    pub wide: bool,
}

impl ListEntry {
    pub fn data<'a>(&self, file: &'a [u8]) -> &'a [u8] {
        &file[self.offset.min(file.len())..self.end.min(file.len())]
    }

    pub fn size(&self) -> usize {
        self.end.saturating_sub(self.offset)
    }
}

/// A list: the header at `header_offset`, data entries merged by offset.
#[derive(Debug, Clone, Default)]
pub struct List {
    pub type_byte: u8,
    pub header_offset: usize,
    /// First byte after the header; entry offsets are relative to it.
    pub data_base: usize,
    /// End of the span the list was parsed within.
    pub end: usize,
    pub entries: Vec<ListEntry>,
}

impl List {
    pub fn find(&self, id: u32) -> Option<&ListEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn find_all(&self, id: u32) -> impl Iterator<Item = &ListEntry> {
        self.entries.iter().filter(move |entry| entry.id == id)
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A record: four class bytes followed by a list.
#[derive(Debug, Clone)]
pub struct Record {
    pub flag: [u8; 4],
    pub list: List,
}

impl Record {
    /// The class bytes as the little-endian u32 the typed-container helpers use.
    pub fn type_id(&self) -> u32 {
        u32::from_le_bytes(self.flag)
    }
}

const MAX_ENTRIES: i32 = 2_000_000;

/// Parses the list that starts at `offset` and must end within `end`.
///
/// Returns `None` when the bytes cannot be a list: a negative or absurd entry
/// count, a header that runs past the span, offsets out of order inside a
/// section, or an offset beyond the span.
pub fn parse_list_at(file: &[u8], offset: usize, end: usize) -> Option<List> {
    let end = end.min(file.len());
    if offset >= end || offset >= file.len() {
        return None;
    }
    let mut pos = offset;
    let type_byte = *file.get(pos)?;
    pos += 1;

    let mut raw: Vec<(u32, usize, bool)> = Vec::new();
    let small_count: usize;
    if type_byte >= 128 {
        let count = i32::from_le_bytes(file.get(pos..pos + 4)?.try_into().ok()?);
        pos += 4;
        if !(0..=MAX_ENTRIES).contains(&count) {
            return None;
        }
        let small = (type_byte - 128) as usize;
        small_count = small;
        if (small * 2 + count as usize * 8) > end.checked_sub(pos)? {
            return None;
        }
        for _ in 0..small {
            let id = *file.get(pos)? as u32;
            let off = *file.get(pos + 1)? as usize;
            pos += 2;
            raw.push((id, off, false));
        }
        for _ in 0..count {
            let id = u32::from_le_bytes(file.get(pos..pos + 4)?.try_into().ok()?);
            let off = i32::from_le_bytes(file.get(pos + 4..pos + 8)?.try_into().ok()?);
            pos += 8;
            if off < 0 {
                return None;
            }
            raw.push((id, off as usize, true));
        }
    } else {
        small_count = type_byte as usize;
        if small_count * 2 > end.checked_sub(pos)? {
            return None;
        }
        for _ in 0..small_count {
            let id = *file.get(pos)? as u32;
            let off = *file.get(pos + 1)? as usize;
            pos += 2;
            raw.push((id, off, false));
        }
    }

    let data_base = pos;
    // each section is ascending on its own and stays inside the span
    let mut previous_byte: i64 = -1;
    let mut previous_big: i64 = -1;
    for (index, (_, off, wide)) in raw.iter().enumerate() {
        let previous = if index < small_count {
            &mut previous_byte
        } else {
            debug_assert!(*wide);
            &mut previous_big
        };
        if (*off as i64) < *previous {
            return None;
        }
        *previous = *off as i64;
        if data_base + *off > end {
            return None;
        }
    }

    // merge the two sections by offset, keeping stored order on ties
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by_key(|index| raw[*index].1);

    let entries = order
        .iter()
        .enumerate()
        .map(|(place, index)| {
            let (id, off, wide) = raw[*index];
            let entry_end = order
                .get(place + 1)
                .map(|next| data_base + raw[*next].1)
                .unwrap_or(end);
            ListEntry {
                id,
                offset: data_base + off,
                end: entry_end,
                wide,
            }
        })
        .collect();

    Some(List {
        type_byte,
        header_offset: offset,
        data_base,
        end,
        entries,
    })
}

/// Parses the list that starts at `offset` and runs to the end of `file`.
pub fn parse_list(file: &[u8], offset: usize) -> Option<List> {
    parse_list_at(file, offset, file.len())
}

/// Parses a record (four class bytes + list) at `offset`, ending within `end`.
pub fn parse_record_at(file: &[u8], offset: usize, end: usize) -> Option<Record> {
    if offset + 5 > file.len().min(end) {
        return None;
    }
    let flag: [u8; 4] = file.get(offset..offset + 4)?.try_into().ok()?;
    let list = parse_list_at(file, offset + 4, end)?;
    Some(Record { flag, list })
}

/// Parses a record at `offset` that runs to the end of `file`.
pub fn parse_record(file: &[u8], offset: usize) -> Option<Record> {
    parse_record_at(file, offset, file.len())
}

/// Reads a length-prefixed string stored in an entry, tolerating an empty one.
pub fn entry_string(data: &[u8]) -> Option<String> {
    let len = u32::from_le_bytes(data.get(0..4)?.try_into().ok()?) as usize;
    if len > data.len() - 4 {
        return None;
    }
    let slice = &data[4..4 + len];
    let clean = slice.strip_suffix(&[0]).unwrap_or(slice);
    if !clean
        .iter()
        .all(|&b| (0x20..=0x7E).contains(&b) || b == b'\t' || b == b'\r' || b == b'\n')
    {
        return None;
    }
    Some(String::from_utf8_lossy(clean).trim().to_string())
}

/// Reads a u32 stored little-endian at the start of an entry.
pub fn entry_u32(data: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(0..4)?.try_into().ok()?))
}

/// Reads an f32 stored little-endian at the start of an entry.
pub fn entry_f32(data: &[u8]) -> Option<f32> {
    Some(f32::from_le_bytes(data.get(0..4)?.try_into().ok()?))
}

/// Reads three f32 at the start of an entry.
pub fn entry_vec3(data: &[u8]) -> Option<[f32; 3]> {
    Some([
        entry_f32(data)?,
        entry_f32(data.get(4..)?)?,
        entry_f32(data.get(8..)?)?,
    ])
}

/// Reads four f32 at the start of an entry.
pub fn entry_vec4(data: &[u8]) -> Option<[f32; 4]> {
    Some([
        entry_f32(data)?,
        entry_f32(data.get(4..)?)?,
        entry_f32(data.get(8..)?)?,
        entry_f32(data.get(12..)?)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list of `(id, payload)` entries, the way the engine's writer lays it out.
    fn build_list(entries: &[(u32, &[u8])]) -> Vec<u8> {
        let mut small = Vec::new();
        let mut big = Vec::new();
        let mut data = Vec::new();
        for (id, payload) in entries {
            if *id < 128 && data.len() < 256 {
                small.push((*id as u8, data.len() as u8));
            } else {
                big.push((*id, data.len() as u32));
            }
            data.extend_from_slice(payload);
        }
        let mut out = Vec::new();
        if big.is_empty() {
            out.push(small.len() as u8);
        } else {
            out.push(128 | small.len() as u8);
            out.extend_from_slice(&(big.len() as u32).to_le_bytes());
        }
        for (id, off) in &small {
            out.push(*id);
            out.push(*off);
        }
        for (id, off) in &big {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&off.to_le_bytes());
        }
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn one_entry_list_is_not_magic() {
        // 01 01 00 is a list of one entry (1, 0), not a magic to skip
        let bytes = [0x01u8, 0x01, 0x00, 0xAA, 0xBB];
        let list = parse_list(&bytes, 0).expect("list");
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].id, 1);
        assert_eq!(list.entries[0].data(&bytes), &[0xAA, 0xBB]);
    }

    #[test]
    fn record_roundtrip() {
        let inner = build_list(&[(31, b"BASE"), (32, &[0; 8])]);
        let mut record = vec![9, 0, 70, 0];
        record.extend_from_slice(&inner);
        let parsed = parse_record(&record, 0).expect("record");
        assert_eq!(parsed.flag, [9, 0, 70, 0]);
        assert_eq!(parsed.type_id(), 0x0046_0009);
        let name = parsed.list.find(31).expect("field 31");
        assert_eq!(name.data(&record), b"BASE");
    }

    #[test]
    fn unsorted_offsets_are_rejected() {
        // two byte pairs with descending offsets
        let bytes = [0x02u8, 0x01, 0x04, 0x00, 0x00, 1, 2, 3, 4];
        assert!(parse_list(&bytes, 0).is_none());
    }

    #[test]
    fn entry_data_runs_to_next_offset() {
        let bytes = build_list(&[(10, &[1, 2, 3, 4]), (20, &[5, 6])]);
        let list = parse_list(&bytes, 0).expect("list");
        assert_eq!(list.find(10).unwrap().data(&bytes), &[1, 2, 3, 4]);
        assert_eq!(list.find(20).unwrap().data(&bytes), &[5, 6]);
    }

    #[test]
    fn entry_readers() {
        assert_eq!(entry_u32(&7u32.to_le_bytes()), Some(7));
        assert_eq!(entry_vec3(&[0u8; 12]), Some([0.0; 3]));
        assert_eq!(entry_vec4(&[0u8; 16]), Some([0.0; 4]));
        assert_eq!(entry_string(&[2, 0, 0, 0, b'h', b'i']), Some("hi".into()));
        assert_eq!(entry_string(&[0, 0, 0, 0]), Some(String::new()));
    }
}
