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
    let low_byte = (raw_u32 & 0xFF) as u8;
    let uid_normal = raw_u32 & 0x00FF_FFFF;

    // Two encodings are used in the assets:
    //  * the normal one, where the high byte is the domain tag and the low 24 bits
    //    carry the uid;
    //  * the "inverted" one, where the high byte carries the uid and the low byte
    //    carries the domain tag.
    if high_byte.is_ascii_alphanumeric() {
        if uid_normal > 0 && uid_normal <= 0x0000_FFFF {
            return Some(EntityHandleJson {
                uid: uid_normal,
                domain_tag: (high_byte as char).to_string(),
                raw_hex: format!("0x{:08X}", raw_u32),
            });
        }
    } else if high_byte > 0 && low_byte.is_ascii_alphanumeric() {
        let uid = high_byte as u32;
        return Some(EntityHandleJson {
            uid,
            domain_tag: (low_byte as char).to_string(),
            raw_hex: format!("0x{:08X}", raw_u32),
        });
    }

    None
}
