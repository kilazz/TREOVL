//! Window layouts from `Interface.prp` (item 39, records of class 35,0,113,0).
//!
//! A layout is a tree of controls in a 1920x1080 design space. The field ids
//! and record classes follow the format notes imported from TowerHeart (MIT).

use anyhow::{Result, bail};

use crate::engine::assets::{parse_chunk_elements, parse_typed_container};
use crate::engine::format::read_length_prefixed_string;

/// One control of a window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiControl {
    pub kind: String,
    pub name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub children: Vec<UiControl>,
}

impl UiControl {
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(UiControl::count).sum::<usize>()
    }
    pub fn depth(&self) -> usize {
        1 + self
            .children
            .iter()
            .map(UiControl::depth)
            .max()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiLayout {
    pub name: String,
    pub roots: Vec<UiControl>,
}

impl UiLayout {
    pub fn control_count(&self) -> usize {
        self.roots.iter().map(UiControl::count).sum()
    }
    pub fn depth(&self) -> usize {
        self.roots.iter().map(UiControl::depth).max().unwrap_or(0)
    }
}

const CONTAINER_MAGIC: &[u8; 3] = b"\x01\x01\x00";

/// Parse either a typed record (`flag` + table) or a magic-prefixed list.
fn elements(data: &[u8]) -> Result<Vec<(u32, Vec<u8>)>> {
    if data.starts_with(CONTAINER_MAGIC) {
        Ok(parse_chunk_elements(data)?.1)
    } else {
        Ok(parse_typed_container(data)?.1)
    }
}

fn field(fields: &[(u32, Vec<u8>)], id: u32) -> Option<&[u8]> {
    fields
        .iter()
        .find(|(found, _)| *found == id)
        .map(|(_, data)| data.as_slice())
}

fn number(fields: &[(u32, Vec<u8>)], id: u32) -> i32 {
    field(fields, id)
        .and_then(|data| data.get(..4))
        .and_then(|bytes| bytes.try_into().ok())
        .map(i32::from_le_bytes)
        .unwrap_or(0)
}

fn kind_name(type_id: u32) -> &'static str {
    match type_id & 0xFF {
        4 => "Panel",
        8 => "Label",
        10 => "Button",
        21 => "ListBox",
        23 => "VScrollBar",
        25 => "Edit",
        26 => "Gauge",
        29 => "Memo",
        30 => "Image",
        34 => "Effect",
        38 => "Model",
        42 => "TabControl",
        43 => "HScrollBar",
        _ => "Unknown",
    }
}

/// Parse one control record and everything nested in it.
pub fn parse_control(bytes: &[u8]) -> Result<UiControl> {
    let (type_id, fields) = parse_typed_container(bytes)?;
    let mut control = UiControl {
        kind: kind_name(type_id).to_string(),
        name: field(&fields, 22)
            .and_then(read_length_prefixed_string)
            .unwrap_or_default(),
        left: number(&fields, 23),
        top: number(&fields, 24),
        width: number(&fields, 25),
        height: number(&fields, 26),
        children: Vec::new(),
    };
    for child_field in [20u32, 61, 68] {
        let Some(payload) = field(&fields, child_field) else {
            continue;
        };
        let Ok(entries) = elements(payload) else {
            continue;
        };
        for (_, data) in entries {
            if let Ok(child) = parse_control(&data) {
                control.children.push(child);
            }
        }
    }
    Ok(control)
}

/// Parse one window-layout record.
pub fn parse_layout(bytes: &[u8]) -> Result<UiLayout> {
    let (type_id, fields) = parse_typed_container(bytes)?;
    if type_id != 0x0071_0023 {
        bail!("not a layout record: 0x{type_id:08X}");
    }
    let Some(payload) = field(&fields, 1) else {
        bail!("layout record keeps no payload");
    };
    // Field 1 is a plain chunk list (optionally magic-prefixed), not a typed record.
    let payload_fields = parse_chunk_elements(payload)?.1;
    let Some(roots_payload) = field(&payload_fields, 30) else {
        bail!("layout payload keeps no root control list");
    };
    let roots_list = elements(roots_payload)?;
    let mut roots = Vec::new();
    for (_, data) in roots_list {
        roots.push(parse_control(&data)?);
    }
    Ok(UiLayout {
        name: field(&fields, 21)
            .and_then(read_length_prefixed_string)
            .unwrap_or_default(),
        roots,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_non_layout_chunk() {
        assert!(parse_layout(&[0; 16]).is_err());
    }

    #[test]
    fn shipped_layout_is_parsed() {
        let path = std::env::var_os("TREOVL_TEST_UI_LAYOUT");
        let Some(path) = path else { return };
        let bytes = std::fs::read(std::path::Path::new(&path)).unwrap();
        let layout = parse_layout(&bytes).unwrap();
        assert!(!layout.name.is_empty());
        assert!(!layout.roots.is_empty());
        println!(
            "UI_LAYOUT {} roots={} controls={} depth={}",
            layout.name,
            layout.roots.len(),
            layout.control_count(),
            layout.depth()
        );
    }

    #[test]
    fn all_shipped_layouts_parse() {
        let root = treovl_base::data::test_game_root();
        let dir = root.join("Extract/Interface/data/0/39/21");
        if !dir.is_dir() {
            return;
        }
        let mut parsed = 0usize;
        let mut controls = 0usize;
        fn walk(dir: &std::path::Path, parsed: &mut usize, controls: &mut usize) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, parsed, controls);
                    continue;
                }
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                if bytes.get(..4) != Some(&[0x23, 0x00, 0x71, 0x00]) {
                    continue;
                }
                let layout = parse_layout(&bytes)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                assert!(!layout.roots.is_empty(), "{} has no roots", path.display());
                *controls += layout.control_count();
                *parsed += 1;
            }
        }
        walk(&dir, &mut parsed, &mut controls);
        println!("UI_LAYOUTS parsed={parsed} controls={controls}");
        assert!(parsed > 10);
    }
}
