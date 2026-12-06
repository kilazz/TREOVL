//! Map states: the named layer configurations of an OMP (main list item 35).
//!
//! Item 35 holds records `(186,0,0,4)` naming a state and the object groups
//! it switches:
//!
//! ```text
//! record -> { 20 -> name,
//!             21 -> list { 20 -> i32 count + count x (i32 len + bytes),
//!                          22 -> { 22 -> count, 23 -> count x i32 },
//!                          23 -> { 22 -> count, 23 -> count x i32 },
//!                          24 -> one byte } }
//! ```
//!
//! The strings of field 20 are qualified group names (`MAPID@GROUP`), field 22
//! holds the state number of each layer (-1 leaves it as it is, 0 off, 1 on)
//! and field 23 the order the state lists them in.

use treovl_base::format::list::{List, Record, entry_string, parse_list_at};

/// One layer of a map state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapStateLayer {
    /// Qualified group name, `MAPID@GROUP`.
    pub group: String,
    /// State number of the layer: -1 unchanged, 0 off, 1 on (2..4 occur).
    pub value: i32,
    /// Position in the state's list.
    pub order: i32,
}

impl MapStateLayer {
    /// The group name without the map id in front of it.
    pub fn group_name(&self) -> &str {
        self.group
            .split_once('@')
            .map(|(_, name)| name)
            .unwrap_or(&self.group)
    }
}

/// One record of item 35.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapState {
    pub name: String,
    pub layers: Vec<MapStateLayer>,
    /// Field 24, one byte, zero on every shipped record.
    pub flag: u8,
}

/// Class bytes of a map state record.
pub const MAP_STATE_FLAG: [u8; 4] = [186, 0, 0, 4];

/// The item-35 chunk of an OMP file or of an already extracted payload.
pub fn map_states_chunk(data: &[u8]) -> Option<Vec<u8>> {
    super::package::omp_item_chunk(data, 35)
}

/// `list { 22 -> count, 23 -> count x i32 }`.
fn state_numbers(list: &List, file: &[u8]) -> Vec<i32> {
    let Some(count_entry) = list.find(22) else {
        return Vec::new();
    };
    let Some(values_entry) = list.find(23) else {
        return Vec::new();
    };
    let count_data = count_entry.data(file);
    if count_data.len() < 4 {
        return Vec::new();
    }
    let count = i32::from_le_bytes(count_data[..4].try_into().unwrap());
    let values = values_entry.data(file);
    if count < 0 || count as usize * 4 > values.len() {
        return Vec::new();
    }
    values[..count as usize * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| i32::from_le_bytes(*b))
        .collect()
}

/// Length-prefixed strings: `i32 count, count x (i32 len + bytes)`.
fn state_names(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    if data.len() < 4 {
        return out;
    }
    let count = i32::from_le_bytes(data[..4].try_into().unwrap());
    let mut pos = 4usize;
    for _ in 0..count.max(0) {
        let Some(len_bytes) = data.get(pos..pos + 4) else {
            break;
        };
        let len = i32::from_le_bytes(len_bytes.try_into().unwrap());
        pos += 4;
        if len < 0 || len as usize > data.len() - pos {
            break;
        }
        let text = &data[pos..pos + len as usize];
        pos += len as usize;
        let text = text.strip_suffix(&[0]).unwrap_or(text);
        out.push(String::from_utf8_lossy(text).into_owned());
    }
    out
}

fn parse_state(record: &Record, file: &[u8]) -> MapState {
    let mut state = MapState::default();
    if let Some(name) = record.list.find(20) {
        state.name = entry_string(name.data(file)).unwrap_or_default();
    }
    let Some(body) = record.list.find(21) else {
        return state;
    };
    let Some(fields) = parse_list_at(file, body.offset, body.end) else {
        return state;
    };
    let names = fields
        .find(20)
        .map(|entry| state_names(entry.data(file)))
        .unwrap_or_default();
    let values = fields
        .find(22)
        .and_then(|entry| parse_list_at(file, entry.offset, entry.end))
        .map(|list| state_numbers(&list, file))
        .unwrap_or_default();
    let order = fields
        .find(23)
        .and_then(|entry| parse_list_at(file, entry.offset, entry.end))
        .map(|list| state_numbers(&list, file))
        .unwrap_or_default();
    if let Some(flag) = fields.find(24).and_then(|entry| file.get(entry.offset)) {
        state.flag = *flag;
    }
    for (index, group) in names.into_iter().enumerate() {
        state.layers.push(MapStateLayer {
            group,
            value: values.get(index).copied().unwrap_or(-1),
            order: order.get(index).copied().unwrap_or(index as i32),
        });
    }
    state
}

/// Parses every map state of an OMP file or of an item-35 chunk.
pub fn parse_map_states(data: &[u8]) -> Vec<MapState> {
    let Some(chunk) = map_states_chunk(data) else {
        return Vec::new();
    };
    let mut states = Vec::new();
    super::entities::for_each_wrapped_record(&chunk, |record, file| {
        if record.flag == MAP_STATE_FLAG {
            states.push(parse_state(record, file));
        }
    });
    states
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::build_chunk_from_elements;

    fn int_array(values: &[i32]) -> Vec<u8> {
        let count: Vec<u8> = (values.len() as i32).to_le_bytes().to_vec();
        let raw: Vec<u8> = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        build_chunk_from_elements(false, &[(22, count), (23, raw)])
    }

    fn name_block(names: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&(names.len() as i32).to_le_bytes());
        for name in names {
            data.extend_from_slice(&(name.len() as i32).to_le_bytes());
            data.extend_from_slice(name.as_bytes());
        }
        data
    }

    #[test]
    fn one_state_switches_its_layers() {
        let body = build_chunk_from_elements(
            false,
            &[
                (20, name_block(&["D1_MAIN@A1_DEFAULT", "D1_MAIN@CS_ON"])),
                (22, int_array(&[0, 1])),
                (23, int_array(&[0, 1])),
                (24, vec![0u8]),
            ],
        );
        let record = {
            let mut bytes = MAP_STATE_FLAG.to_vec();
            bytes.extend_from_slice(&build_chunk_from_elements(
                false,
                &[
                    (20, {
                        let mut name = 5u32.to_le_bytes().to_vec();
                        name.extend_from_slice(b"Start");
                        name
                    }),
                    (21, body),
                ],
            ));
            bytes
        };
        let records = build_chunk_from_elements(false, &[(0u32, record)]);
        let outer = build_chunk_from_elements(false, &[(0u32, records)]);
        let states = parse_map_states(&outer);
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].name, "Start");
        assert_eq!(states[0].layers.len(), 2);
        assert_eq!(states[0].layers[0].group_name(), "A1_DEFAULT");
        assert_eq!(states[0].layers[0].value, 0);
        assert_eq!(states[0].layers[1].value, 1);
    }
}
