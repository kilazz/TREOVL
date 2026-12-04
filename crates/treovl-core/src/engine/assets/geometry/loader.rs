//! Geometry loader ported from TowerHeart (`src/formats/geometry/loader.hpp/.cpp`).
//!
//! TowerHeart's loader is built on a `Pack`/`PackSource` abstraction that
//! TREOVL does not have (TREOVL loads through `project/library.rs`). This
//! module keeps the *algorithm* (locate, record-class filters, dangling-
//! reference `MatchByName` fallback and the by-name index) in a self-
//! contained form operating on plain `Pack`/`Record` values, so it can be
//! wired to real packs later without changing the call sites.

use std::collections::HashMap;

/// Record class flags understood by this module (TowerHeart recordClass).
pub mod record_class {
    pub const K_MESH: [u8; 4] = [53, 0, 65, 0];
    pub const K_MODEL: [u8; 4] = [75, 0, 65, 0];
    pub const K_ANIMATION: [u8; 4] = [5, 0, 65, 0];
    pub const K_TEXTURE: [u8; 4] = [61, 0, 65, 0];
    pub const K_CUBE_MAP: [u8; 4] = [153, 0, 65, 0];

    pub fn is_material(flag: &[u8; 4]) -> bool {
        flag[1] == 6 && flag[2] == 65 && flag[3] == 0
    }
    pub fn is_texture(flag: &[u8; 4]) -> bool {
        *flag == K_TEXTURE || *flag == K_CUBE_MAP
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub chunk: String,
    pub flag: [u8; 4],
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct Pack {
    pub records: Vec<Record>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DanglingReference {
    LeaveEmpty,
    MatchByName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
    pub pack: usize,
    pub record: usize,
}

impl Located {
    pub fn is_some(&self) -> bool {
        true
    }
}

pub struct GeometryLoader {
    packs: Vec<Pack>,
    primary: usize,
    dangling: DanglingReference,
    by_name: HashMap<String, Vec<usize>>,
}

impl Pack {
    /// Build a `Pack` from an iterable of (chunk, flag, name) triples.
    /// This is the bridge from TREOVL's record sources (project/library.rs,
    /// PRP item tables) into the geometry loader without forcing a full
    /// pack-format dependency.
    pub fn from_records<I>(records: I) -> Self
    where
        I: IntoIterator<Item = (String, [u8; 4], String)>,
    {
        Self {
            records: records
                .into_iter()
                .map(|(chunk, flag, name)| Record { chunk, flag, name })
                .collect(),
        }
    }
}

impl GeometryLoader {
    pub fn new(packs: Vec<Pack>, dangling: DanglingReference) -> Self {
        let primary = 0;
        let mut by_name = HashMap::new();
        if let Some(p) = packs.get(primary) {
            for (i, r) in p.records.iter().enumerate() {
                by_name
                    .entry(r.name.clone())
                    .or_insert_with(Vec::new)
                    .push(i);
            }
        }
        Self {
            packs,
            primary,
            dangling,
            by_name,
        }
    }

    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }

    pub fn primary_pack(&self) -> &Pack {
        &self.packs[self.primary]
    }

    pub fn dangling(&self) -> DanglingReference {
        self.dangling
    }

    /// Locate the record whose chunk string equals `chunk` (first match
    /// across all packs).
    pub fn locate(&self, chunk: &str) -> Option<Located> {
        if chunk.is_empty() {
            return None;
        }
        for (pi, pack) in self.packs.iter().enumerate() {
            if let Some(ri) = pack.records.iter().position(|r| r.chunk == chunk) {
                return Some(Located {
                    pack: pi,
                    record: ri,
                });
            }
        }
        None
    }

    /// Dangling-reference fallback: when `chunk` resolves to no record in any
    /// pack, and the owner lives in the primary pack, and exactly one record
    /// of the primary pack matching `wanted` carries `name`, return that
    /// record. Otherwise None.
    pub fn match_by_name(
        &self,
        owner: &Located,
        chunk: &str,
        name: &str,
        wanted: fn(&[u8; 4]) -> bool,
    ) -> Option<Located> {
        if self.dangling != DanglingReference::MatchByName {
            return None;
        }
        if owner.pack != self.primary {
            return None;
        }
        if chunk.is_empty() {
            return None;
        }
        // chunk must not resolve to any record.
        if self.locate(chunk).is_some() {
            return None;
        }
        let indices = self.by_name.get(name)?;
        let hits: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|&i| {
                self.packs[self.primary].records[i].flag[0..4]
                    .try_into()
                    .map(wanted)
                    .unwrap_or(false)
            })
            .collect();
        if hits.len() != 1 {
            return None;
        }
        Some(Located {
            pack: self.primary,
            record: hits[0],
        })
    }

    fn filter_primary(&self, pred: fn(&[u8; 4]) -> bool) -> Vec<Located> {
        self.packs[self.primary]
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| pred(&r.flag))
            .map(|(i, _)| Located {
                pack: self.primary,
                record: i,
            })
            .collect()
    }

    pub fn models(&self) -> Vec<Located> {
        self.filter_primary(|f| *f == record_class::K_MODEL)
    }
    pub fn meshes(&self) -> Vec<Located> {
        self.filter_primary(|f| *f == record_class::K_MESH)
    }
    pub fn animations(&self) -> Vec<Located> {
        self.filter_primary(|f| *f == record_class::K_ANIMATION)
    }
    pub fn materials(&self) -> Vec<Located> {
        self.filter_primary(record_class::is_material)
    }

    pub fn record(&self, loc: &Located) -> Option<&Record> {
        self.packs.get(loc.pack)?.records.get(loc.record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(chunk: &str, flag: [u8; 4], name: &str) -> Record {
        Record {
            chunk: chunk.to_string(),
            flag,
            name: name.to_string(),
        }
    }

    #[test]
    fn locate_finds_chunk() {
        let p = Pack {
            records: vec![rec("MESH\\1", record_class::K_MESH, "foo")],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        let loc = l.locate("MESH\\1").unwrap();
        assert_eq!(loc.pack, 0);
        assert_eq!(loc.record, 0);
    }

    #[test]
    fn locate_missing() {
        let p = Pack { records: vec![] };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        assert!(l.locate("nope").is_none());
    }

    #[test]
    fn match_by_name_single_candidate() {
        let p = Pack {
            records: vec![
                rec("MAT\\9", record_class::K_MESH, "mat"), // dangling chunk not present
                rec("MAT\\7", [8, 6, 65, 0], "mat"),        // candidate material
            ],
        };
        // Remove the dangling chunk reference by making "GHOST" unresolved.
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        let owner = Located { pack: 0, record: 1 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().record, 1);
    }

    #[test]
    fn match_by_name_ambiguous_returns_none() {
        let p = Pack {
            records: vec![
                rec("M1", [8, 6, 65, 0], "mat"),
                rec("M2", [10, 6, 65, 0], "mat"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        let owner = Located { pack: 0, record: 0 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_none());
    }

    #[test]
    fn match_by_name_disabled() {
        let p = Pack {
            records: vec![rec("M1", [8, 6, 65, 0], "mat")],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::LeaveEmpty);
        let owner = Located { pack: 0, record: 0 };
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_none());
    }

    #[test]
    fn match_by_name_resolving_chunk_returns_none() {
        let p = Pack {
            records: vec![
                rec("GHOST", record_class::K_MESH, "mat"),
                rec("M1", [8, 6, 65, 0], "mat"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        let owner = Located { pack: 0, record: 1 };
        // chunk resolves -> no fallback
        let hit = l.match_by_name(&owner, "GHOST", "mat", record_class::is_material);
        assert!(hit.is_none());
    }

    #[test]
    fn filters() {
        let p = Pack {
            records: vec![
                rec("MESH\\1", record_class::K_MESH, "a"),
                rec("MODEL\\1", record_class::K_MODEL, "b"),
                rec("MAT\\1", [8, 6, 65, 0], "c"),
            ],
        };
        let l = GeometryLoader::new(vec![p], DanglingReference::MatchByName);
        assert_eq!(l.meshes().len(), 1);
        assert_eq!(l.models().len(), 1);
        assert_eq!(l.materials().len(), 1);
    }
}
