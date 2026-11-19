#![allow(dead_code)]

use crate::engine::format::{calculate_crc32, calculate_triumph_crc32};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Keywords harvested from tag_tree dumps across all chunk types.
const KNOWN_KEYWORDS: &[&str] = &[
    // Engine / actors
    "Overlord",
    "Brown",
    "Minion",
    "Minion_Brown",
    "Minion_Red",
    "Minion_Green",
    "Minion_Blue",
    "Player",
    "Player1",
    "Archie",
    // Objects
    "Player_Spawn",
    "Gate_Wood",
    "Castle_Wall",
    "Spawning_Pool",
    "Collision_Box",
    "Trigger_Zone",
    "Waypoint",
    // Bones (skeleton)
    "Root",
    "Bip01",
    "Head",
    "Neck",
    "Spine",
    "Pelvis",
    "Waist",
    "Chest",
    "Back",
    "Back_High",
    "Back_Low",
    "L_Shoulder",
    "R_Shoulder",
    "L_Elbow",
    "R_Elbow",
    "L_Wrist",
    "R_Wrist",
    "L_Hand",
    "R_Hand",
    "L_Foot",
    "R_Foot",
    "L_Hip",
    "R_Hip",
    "L_Knee",
    "R_Knee",
    "L_Ankle",
    "R_Ankle",
    "L_Ball",
    "R_Ball",
    "L_Thumb_Finger1",
    "L_Thumb_Finger2",
    "L_Thumb_Finger3",
    "L_Index_Finger1",
    "L_Index_Finger2",
    "L_Index_Finger3",
    "L_Middle_Finger1",
    "L_Middle_Finger2",
    "L_Middle_Finger3",
    "L_Ring_Finger1",
    "L_Ring_Finger2",
    "L_Ring_Finger3",
    "L_Pinky_Finger1",
    "L_Pinky_Finger2",
    "L_Pinky_Finger3",
    "R_Thumb_Finger1",
    "R_Thumb_Finger2",
    "R_Thumb_Finger3",
    "R_Index_Finger1",
    "R_Index_Finger2",
    "R_Index_Finger3",
    "R_Middle_Finger1",
    "R_Middle_Finger2",
    "R_Middle_Finger3",
    "R_Ring_Finger1",
    "R_Ring_Finger2",
    "R_Ring_Finger3",
    "R_Pinky_Finger1",
    "R_Pinky_Finger2",
    "R_Pinky_Finger3",
    // Materials / shaders
    "Diffuse_Texture",
    "Normal_Map",
    "Specular_Color",
    "Reflection_Map",
    "Flow_Speed",
    "Wave_Amplitude",
    "UV_Tiling_X",
    "UV_Tiling_Y",
    "Roughness",
    "Metalness",
    "Alpha_Threshold",
    // Animation events
    "Footstep_Left",
    "Footstep_Right",
    "Attack_Light",
    "Attack_Heavy",
    "Death",
    "Hit",
    "Idle",
    "Walk",
    "Run",
    "Jump",
    "Fall",
    "Strike_High",
    "Strike_Low",
    "Strike_Med",
    // Effect receptors
    "Character_Burn",
    "Hold",
    "Flesh Impact",
    "Held (Target)",
];

pub struct HashDictionary {
    triumph_crc_map: HashMap<u32, &'static str>,
    standard_crc_map: HashMap<u32, &'static str>,
}

impl HashDictionary {
    pub fn new() -> Self {
        let mut triumph_crc_map = HashMap::new();
        let mut standard_crc_map = HashMap::new();

        for &word in KNOWN_KEYWORDS {
            let bytes = word.as_bytes();
            standard_crc_map.insert(calculate_crc32(bytes), word);
            triumph_crc_map.insert(calculate_triumph_crc32(bytes), word);
        }

        Self {
            triumph_crc_map,
            standard_crc_map,
        }
    }

    pub fn lookup(&self, hash: u32) -> Option<&'static str> {
        self.triumph_crc_map
            .get(&hash)
            .copied()
            .or_else(|| self.standard_crc_map.get(&hash).copied())
    }

    pub fn lookup_any(&self, value: u32) -> Vec<(&'static str, &'static str)> {
        let mut hits = Vec::new();
        if let Some(s) = self.triumph_crc_map.get(&value) {
            hits.push(("triumph_crc32", *s));
        }
        if let Some(s) = self.standard_crc_map.get(&value) {
            hits.push(("standard_crc32", *s));
        }
        hits
    }
}

impl Default for HashDictionary {
    fn default() -> Self {
        Self::new()
    }
}

pub static DICTIONARY: LazyLock<HashDictionary> = LazyLock::new(HashDictionary::new);
