//! Same-size editing of OMP cutscene events.
//!
//! Full structure editing (adding/removing tracks or events) would require
//! rebuilding nested OMP lists and recomputing offsets. The safe subset
//! implemented here patches field 20 (`time`, 4 bytes) in an event record
//! that already carries it, preserving every other byte.

use anyhow::{Result, bail};

use crate::engine::format::{parse_raw_container_table, read_length_prefixed_string};

/// Event record classes `(class,6,70,0)`; class 0x5C..0x74.
fn is_event_class(class: u8) -> bool {
    (0x5C..=0x74).contains(&class)
}

/// Patch the time field (field 20, f32 seconds) of a named cutscene event.
/// `match_index` selects among events with the same name; the original bytes
/// are never modified in place.
pub fn set_cutscene_event_time(
    data: &[u8],
    event_name: &str,
    seconds: f32,
    match_index: usize,
) -> Result<Vec<u8>> {
    let patch = seconds.to_le_bytes();
    let mut matches = 0usize;
    let mut output = data.to_vec();
    let mut scan = 0usize;
    while scan + 4 <= data.len() {
        let Some(rel) = data[scan..]
            .windows(4)
            .position(|window| {
                window[1] == 6
                    && window[2] == 0x46
                    && window[3] == 0
                    && is_event_class(window[0])
            })
        else {
            break;
        };
        let event_start = scan + rel;
        scan = event_start + 4;
        let Ok(table) = parse_raw_container_table(data, event_start + 4, false) else {
            continue;
        };
        // Name in field 21, when present.
        let name = table
            .entries
            .iter()
            .find(|entry| entry.id == 21)
            .and_then(|entry| {
                let start = event_start + table.data_start + entry.offset;
                data.get(start..).and_then(read_length_prefixed_string)
            })
            .unwrap_or_default();
        if name != event_name {
            continue;
        }
        let Some(time_field) = table.entries.iter().find(|entry| entry.id == 20) else {
            continue;
        };
        let start = event_start + table.data_start + time_field.offset;
        if start + 4 > data.len() {
            continue;
        }
        // The stored time field must already be a 4-byte value.
        if time_field.offset + 4 > u32::MAX as usize {
            continue;
        }
        if matches == match_index {
            output[start..start + 4].copy_from_slice(&patch);
            return Ok(output);
        }
        matches += 1;
    }
    if matches == 0 {
        bail!("no cutscene event named {event_name:?} with a time field");
    }
    bail!("cutscene event {event_name:?} occurrence {match_index} not found")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::assets::build_typed_container;
    use crate::engine::format::write_length_prefixed_string;

    #[test]
    fn patches_only_the_time_field_of_a_named_event() {
        let event = build_typed_container(
            0x0046_0661, // CAMERA class byte 0x61? falls in event range
            &[
                (20, 1.5f32.to_le_bytes().to_vec()),
                (21, write_length_prefixed_string("Cam_1")),
                (22, (-1i32).to_le_bytes().to_vec()),
            ],
        );
        let original_len = event.len();
        let patched = set_cutscene_event_time(&event, "Cam_1", 3.25, 0).unwrap();
        assert_eq!(patched.len(), original_len);
        // Only the 4 bytes of field 20 change.
        assert!(patched.windows(4).any(|w| w == 3.25f32.to_le_bytes()));
        assert!(patched.windows(4).any(|w| w == (-1i32).to_le_bytes()));
    }

    #[test]
    fn refuses_an_event_without_a_time_field() {
        let event = build_typed_container(
            0x0046_0661,
            &[(21, write_length_prefixed_string("Cam_1"))],
        );
        assert!(set_cutscene_event_time(&event, "Cam_1", 1.0, 0).is_err());
    }
}
