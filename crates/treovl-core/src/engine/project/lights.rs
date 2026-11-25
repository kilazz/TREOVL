//! Discovery of engine light objects from an unpacked project.
//!
//! Point/spot shadows need actual light entities. This index collects them
//! from `edit/objects/*.json` and from light-shaped chunks, so the renderer
//! has somewhere to attach cube/spot shadow maps.

use std::fs;
use std::path::Path;

use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKind {
    Directional,
    Point,
    Spot,
}

#[derive(Clone, Debug)]
pub struct LightInfo {
    pub name: String,
    pub kind: LightKind,
    /// World-space position (Y-up, same space as the renderer).
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub range: f32,
    pub color: [f32; 3],
    pub source_file: String,
}

#[derive(Clone, Debug, Default)]
pub struct LightIndex {
    pub lights: Vec<LightInfo>,
}

fn array3(value: Option<&Value>, fallback: [f32; 3]) -> [f32; 3] {
    let Some(value) = value.and_then(Value::as_array) else {
        return fallback;
    };
    let get = |i: usize| {
        value
            .get(i)
            .and_then(Value::as_f64)
            .map(|v| v as f32)
            .unwrap_or(fallback[i])
    };
    [get(0), get(1), get(2)]
}

fn classify(name: &str) -> LightKind {
    let n = name.to_lowercase();
    if n.contains("spot") || n.contains("cone") {
        LightKind::Spot
    } else if n.contains("point") || n.contains("omni") {
        LightKind::Point
    } else {
        LightKind::Directional
    }
}

/// Build the light index from the unpacked project directory.
pub fn build_light_index(project_dir: &Path) -> LightIndex {
    let mut index = LightIndex::default();
    let objects_dir = project_dir.join("edit/objects");
    let Ok(entries) = fs::read_dir(&objects_dir) else {
        return index;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let name = value
            .get("entity_name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if name.is_empty() || !name.to_lowercase().contains("light") {
            continue;
        }
        let kind = classify(&name);
        let position = array3(
            value
                .get("bounding_box")
                .and_then(|b| b.get("center"))
                .or_else(|| value.get("position"))
                .or_else(|| value.get("translation")),
            [0.0; 3],
        );
        let direction = array3(
            value.get("direction").or_else(|| value.get("forward")),
            [0.0, -1.0, 0.0],
        );
        let range = value
            .get("range")
            .and_then(Value::as_f64)
            .map(|v| v as f32)
            .unwrap_or(20.0);
        let color = array3(value.get("color"), [1.0; 3]);
        index.lights.push(LightInfo {
            name,
            kind,
            position,
            direction,
            range,
            color,
            source_file: path.to_string_lossy().into_owned(),
        });
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_project_yields_empty_light_index() {
        let dir = std::env::temp_dir().join(format!("treovl_lights_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        assert!(build_light_index(&dir).lights.is_empty());
    }
}
