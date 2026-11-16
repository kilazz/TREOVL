//! Map entity handles (UID plus domain tag) shared by characters, objects and projectiles.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct EntityHandleJson {
    pub uid: u32,
    pub domain_tag: String,
    pub raw_hex: String,
}

pub fn parse_entity_handle(raw_u32: u32) -> Option<EntityHandleJson> {
    let high_byte = ((raw_u32 >> 24) & 0xFF) as u8;
    let uid = raw_u32 & 0x00FF_FFFF;

    if uid > 0 && uid <= 0x0000_FFFF && high_byte > 0 {
        let domain_tag = if high_byte.is_ascii_alphanumeric() {
            (high_byte as char).to_string()
        } else {
            format!("L{:02X}", high_byte)
        };

        return Some(EntityHandleJson {
            uid,
            domain_tag,
            raw_hex: format!("0x{:08X}", raw_u32),
        });
    }

    None
}
