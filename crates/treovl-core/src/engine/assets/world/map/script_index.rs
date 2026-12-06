//! Port of TowerHeart `script_index.cpp` (`MapScriptIndex`) to TREOVL.

use std::collections::HashMap;

use treovl_base::format::list::{entry_string, parse_list_at};

use crate::engine::assets::logic::lua::model::parse_lua_chunk;
use crate::engine::assets::logic::lua::script_index::chunk_names;
use crate::engine::assets::world::map::model::{Entity, Map, ScriptEntry};

/// Scripts of an OMP: main list item 25. Each record keeps the script id in
/// field 10 and a `{20 name, 21 source lines, 22 size, 23 byte code}` block in
/// field 30.
pub fn parse_map_scripts(data: &[u8]) -> Vec<ScriptEntry> {
    let Some(chunk) = super::package::omp_item_chunk(data, 25) else {
        return Vec::new();
    };
    let mut scripts = Vec::new();
    super::entities::for_each_wrapped_record(&chunk, |record, file| {
        let Some(body) = record.list.find(30) else {
            return;
        };
        let Some(fields) = parse_list_at(file, body.offset, body.end) else {
            return;
        };
        let name = fields
            .find(20)
            .and_then(|entry| entry_string(entry.data(file)))
            .unwrap_or_default();
        let bytecode = fields
            .find(23)
            .map(|entry| entry.data(file).to_vec())
            .unwrap_or_default();
        if !bytecode.is_empty() || !name.is_empty() {
            scripts.push(ScriptEntry { name, bytecode });
        }
    });
    scripts
}

#[derive(Debug, Clone, Default)]
pub struct Mention {
    pub value: String,
    pub entities: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct MapScriptIndex {
    pub entity_ids: HashMap<String, Vec<u32>>,
    pub mentions: Vec<Vec<Mention>>,
    pub by_name: HashMap<String, Vec<usize>>,
    pub named_entities: usize,
    pub scripts_with_mention: usize,
}

impl MapScriptIndex {
    pub fn build(map: &Map) -> Self {
        let mut index = MapScriptIndex::default();
        for group in &map.groups {
            for entity in &group.entities {
                for name in [&entity.script_name, &entity.display_name] {
                    if !name.is_empty() {
                        let key = name.to_lowercase();
                        let ids = index.entity_ids.entry(key).or_default();
                        if !ids.contains(&entity.id) {
                            ids.push(entity.id);
                        }
                    }
                }
            }
        }
        index.mentions = vec![Vec::new(); map.scripts.len()];
        let mut named: Vec<u32> = Vec::new();
        for (i, entry) in map.scripts.iter().enumerate() {
            if entry.bytecode.is_empty() {
                continue;
            }
            let chunk = match parse_lua_chunk(&entry.bytecode) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let names = chunk_names(&chunk.main);
            let mut any = false;
            for value in &names.strings {
                let key = value.to_lowercase();
                if let Some(ids) = index.entity_ids.get(&key) {
                    index.mentions[i].push(Mention {
                        value: value.clone(),
                        entities: ids.clone(),
                    });
                    index.by_name.entry(key).or_default().push(i);
                    for id in ids {
                        if !named.contains(id) {
                            named.push(*id);
                        }
                    }
                    any = true;
                }
            }
            if any {
                index.scripts_with_mention += 1;
            }
        }
        named.sort();
        named.dedup();
        index.named_entities = named.len();
        index
    }

    pub fn mentions(&self, index: usize) -> &[Mention] {
        self.mentions
            .get(index)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn scripts_naming(&self, name: &str) -> Vec<usize> {
        let key = name.to_lowercase();
        let mut scripts = self.by_name.get(&key).cloned().unwrap_or_default();
        scripts.sort();
        scripts.dedup();
        scripts
    }

    pub fn entities(&self, name: &str) -> Option<&[u32]> {
        self.entity_ids
            .get(&name.to_lowercase())
            .map(|v| v.as_slice())
    }

    pub fn scripts_of(&self, entity: &Entity) -> Vec<usize> {
        let mut scripts = self.scripts_naming(&entity.script_name);
        for s in self.scripts_naming(&entity.display_name) {
            if !scripts.contains(&s) {
                scripts.push(s);
            }
        }
        scripts
    }
}
