//! In-place reader of Triumph Engine pack archives (`.prp`, `.rpk`, `.psp`).
//!
//! The module is self-contained on purpose: it only needs the container
//! primitives of this crate ([`super::container`], [`super::endian`],
//! [`super::magic`]) and the file's own header, so it can be lifted into
//! another project without the rest of the toolkit.
//!
//! A pack is a 176-byte header, a nested container tree and an optional
//! 16-byte footer. Every leaf of the tree is one record; its bytes live in the
//! archive and are read on demand through [`PackArchive::read`].

use std::path::Path;

use anyhow::{Result, bail};

use super::container::{extract_slices_from_table, parse_raw_container_table};
use super::endian::Endian;
use super::magic;

/// Fixed header: magic[4], major u16, minor u16, file id u32, data size u32,
/// pack name[160].
pub const PACK_HEADER_SIZE: usize = 176;
/// Optional footer: two magic words, a CRC and a hash.
pub const PACK_FOOTER_SIZE: usize = 16;
const FOOTER_MAGIC_1: u32 = 0xDEAD_BEEF;
const FOOTER_MAGIC_2: u32 = 0xFEED_DEAF;

/// Header of a pack archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackHeader {
    pub magic: String,
    pub major_version: u16,
    pub minor_version: u16,
    pub file_id: u32,
    pub data_size: u32,
    pub pack_name: String,
    pub endian: Endian,
}

/// One leaf record of a pack: the entry ids from the root and the byte range
/// of its data inside the archive file.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PackRecord {
    pub path: Vec<u32>,
    pub offset: usize,
    pub len: usize,
}

impl PackRecord {
    /// Id of the record in its parent container.
    pub fn id(&self) -> u32 {
        self.path.last().copied().unwrap_or(0)
    }

    /// The path as text, `0/26/32/20`.
    pub fn path_text(&self) -> String {
        self.path
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join("/")
    }
}

/// A pack archive read in place: header plus every leaf record.
#[derive(Debug, Clone)]
pub struct PackArchive {
    data: Vec<u8>,
    records: Vec<PackRecord>,
    header: PackHeader,
}

impl PackArchive {
    /// Reads and indexes one archive file.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let data = std::fs::read(path)?;
        Self::from_bytes(data)
    }

    /// Indexes an archive already in memory.
    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        if data.len() < PACK_HEADER_SIZE {
            bail!(
                "pack is too small ({} bytes) for its {} byte header",
                data.len(),
                PACK_HEADER_SIZE
            );
        }
        let endian = super::endian::detect_endianness(&data);
        let header = read_header(&data, endian)?;
        let mut end = data.len();
        if end >= PACK_HEADER_SIZE + PACK_FOOTER_SIZE {
            let footer = &data[end - PACK_FOOTER_SIZE..];
            let first = u32::from_le_bytes(footer[0..4].try_into().unwrap());
            let second = u32::from_le_bytes(footer[4..8].try_into().unwrap());
            let first_be = u32::from_be_bytes(footer[0..4].try_into().unwrap());
            let second_be = u32::from_be_bytes(footer[4..8].try_into().unwrap());
            if (first, second) == (FOOTER_MAGIC_1, FOOTER_MAGIC_2)
                || (first_be, second_be) == (FOOTER_MAGIC_1, FOOTER_MAGIC_2)
            {
                end -= PACK_FOOTER_SIZE;
            }
        }
        let payload = &data[PACK_HEADER_SIZE..end];
        let mut records = Vec::new();
        let mut path = Vec::new();
        collect_records(&data, payload, true, &mut path, &mut records);
        Ok(Self {
            data,
            records,
            header,
        })
    }

    pub fn header(&self) -> &PackHeader {
        &self.header
    }

    /// Every leaf record, in file order.
    pub fn records(&self) -> &[PackRecord] {
        &self.records
    }

    /// Bytes of one record.
    pub fn read(&self, record: &PackRecord) -> &[u8] {
        let start = record.offset.min(self.data.len());
        let end = (record.offset + record.len).min(self.data.len());
        &self.data[start..end]
    }

    /// First record whose path equals `path`.
    pub fn find(&self, path: &[u32]) -> Option<&PackRecord> {
        self.records.iter().find(|record| record.path == path)
    }

    /// Records whose own id is `id`, whatever their parent.
    pub fn records_with_id(&self, id: u32) -> impl Iterator<Item = &PackRecord> {
        self.records.iter().filter(move |record| record.id() == id)
    }

    /// Raw archive bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

fn read_header(data: &[u8], endian: Endian) -> Result<PackHeader> {
    let magic = String::from_utf8_lossy(&data[0..4])
        .trim_matches(char::from(0))
        .to_string();
    let major_version = endian.u16_from_bytes(data[4..6].try_into().unwrap());
    let minor_version = endian.u16_from_bytes(data[6..8].try_into().unwrap());
    let file_id = endian.u32_from_bytes(data[8..12].try_into().unwrap());
    let data_size = endian.u32_from_bytes(data[12..16].try_into().unwrap());
    let pack_name = String::from_utf8_lossy(&data[16..176])
        .trim_matches(char::from(0))
        .to_string();
    Ok(PackHeader {
        magic,
        major_version,
        minor_version,
        file_id,
        data_size,
        pack_name,
        endian,
    })
}

/// Container test shared with the archive tree reader: the root is parsed
/// leniently, a child must look like a table (magic or a big-list header).
/// Slices of one container level: (entry id, is_large, payload).
type ContainerSlices<'a> = Vec<(u32, bool, &'a [u8])>;

fn container_slices(node: &[u8], is_root: bool) -> Option<(bool, ContainerSlices<'_>)> {
    if node.is_empty() {
        return None;
    }
    if !is_root && !node.starts_with(magic::CONTAINER_MAGIC) && (node[0] & 0x80) == 0 {
        return None;
    }
    let table = parse_raw_container_table(node, 0, true).ok()?;
    let slices = extract_slices_from_table(node, &table);
    if slices.len() != table.entries.len() {
        return None;
    }
    Some((table.has_magic, slices))
}

fn collect_records(
    data: &[u8],
    node: &[u8],
    is_root: bool,
    path: &mut Vec<u32>,
    records: &mut Vec<PackRecord>,
) {
    if let Some((_, children)) = container_slices(node, is_root) {
        for (id, _, slice) in children {
            path.push(id);
            collect_records(data, slice, false, path, records);
            path.pop();
        }
    } else if !node.is_empty() {
        records.push(PackRecord {
            path: path.clone(),
            offset: offset_in(node, data),
            len: node.len(),
        });
    }
}

fn offset_in(slice: &[u8], whole: &[u8]) -> usize {
    slice.as_ptr() as usize - whole.as_ptr() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected leaves of the synthetic pack: record path and bytes.
    type BuiltRecords = Vec<(Vec<u32>, Vec<u8>)>;

    /// Builds a pack file: 176-byte header, one container with two leaves
    /// (one nested), and the optional footer.
    fn build_pack(with_footer: bool) -> (Vec<u8>, BuiltRecords) {
        use crate::format::{Endian, serialize_container_payload_with_endian};
        let inner_leaf = b"inner-record".to_vec();
        let mut inner_list = magic::CONTAINER_MAGIC.to_vec();
        inner_list.extend_from_slice(&serialize_container_payload_with_endian(
            [(21u32, false, inner_leaf.as_slice())],
            Endian::Little,
        ));
        let outer_leaf = b"outer-record".to_vec();
        let root = serialize_container_payload_with_endian(
            [
                (20u32, false, outer_leaf.as_slice()),
                (26u32, false, inner_list.as_slice()),
            ],
            Endian::Little,
        );
        let mut bytes = vec![0u8; PACK_HEADER_SIZE];
        bytes[..4].copy_from_slice(b"RPK\0");
        bytes[4..6].copy_from_slice(&6u16.to_le_bytes());
        bytes[6..8].copy_from_slice(&70u16.to_le_bytes());
        bytes[16..19].copy_from_slice(b"Pkg");
        bytes.extend_from_slice(&root);
        if with_footer {
            bytes.extend_from_slice(&FOOTER_MAGIC_1.to_le_bytes());
            bytes.extend_from_slice(&FOOTER_MAGIC_2.to_le_bytes());
            bytes.extend_from_slice(&[0u8; 8]);
        }
        let expected = vec![(vec![20], outer_leaf), (vec![26, 21], inner_leaf)];
        (bytes, expected)
    }

    #[test]
    fn indexes_and_reads_records() {
        for with_footer in [false, true] {
            let (bytes, expected) = build_pack(with_footer);
            let archive = PackArchive::from_bytes(bytes).expect("archive");
            assert_eq!(archive.header().magic, "RPK");
            assert_eq!(archive.header().pack_name, "Pkg");
            assert_eq!(archive.records().len(), expected.len());
            for (path, payload) in &expected {
                let record = archive.find(path).expect("record");
                assert_eq!(archive.read(record), payload);
            }
            assert_eq!(archive.records_with_id(21).count(), 1);
            assert_eq!(archive.records()[1].path_text(), "26/21");
        }
    }

    #[test]
    fn rejects_a_short_file() {
        assert!(PackArchive::from_bytes(vec![0u8; 8]).is_err());
    }
}
