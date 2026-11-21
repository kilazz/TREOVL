use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read, Write};

use crate::engine::format::{Endian, detect_endianness};

pub const HEADER_SIZE: usize = 176;

/// Game generation, derived from the PRP header version.
///
/// Overlord I ships `major=6, minor=0x46` (70); Overlord II ships
/// `major=6, minor=0x6A4` (1700). Keeping this as a tag instead of forking the
/// engine lets both games share the container/asset code while making the
/// game-specific schemas (`OVERLORD1_*` in `field_schema`) explicit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GameVersion {
    Overlord1,
    Overlord2,
    #[default]
    Unknown,
}

impl GameVersion {
    pub fn from_header(major: u16, minor: u16) -> Self {
        match (major, minor) {
            (6, 0x46) => Self::Overlord1,
            (6, 0x6a4) => Self::Overlord2,
            _ => Self::Unknown,
        }
    }

    /// Detects the game from FaceFX archives inside an extracted project.
    ///
    /// The PRP header cannot distinguish the games: every `.prp` in both
    /// installations carries `major=6, minor=0x46`. The `.fxe` header version
    /// is decisive — Overlord I writes `1700`, Overlord II writes `1720`
    /// (verified on 3 O1 and 24 O2 archives). Returns `Unknown` when no FXE is
    /// present, so callers can keep the header-derived fallback.
    pub fn from_extracted_dir(project_dir: &std::path::Path) -> Self {
        let dir = project_dir.join("assets").join("facefx");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Self::Unknown;
        };
        let mut o1 = false;
        let mut o2 = false;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("fxe") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes.len() < 8 || &bytes[0..4] != b"FACE" {
                continue;
            }
            match u32::from_le_bytes(bytes[4..8].try_into().unwrap_or_default()) {
                1700 => o1 = true,
                1720 => o2 = true,
                _ => {}
            }
        }
        if o2 {
            Self::Overlord2
        } else if o1 {
            Self::Overlord1
        } else {
            Self::Unknown
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Overlord1 => "overlord1",
            Self::Overlord2 => "overlord2",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PrpHeader {
    pub magic: String,
    pub major_version: u16,
    pub minor_version: u16,
    pub file_id: u32,
    pub data_size: u32,
    pub pack_name: String,
    #[serde(default)]
    pub endian: Endian,
}

impl PrpHeader {
    pub fn game(&self) -> GameVersion {
        GameVersion::from_header(self.major_version, self.minor_version)
    }

    pub fn read(data: &[u8]) -> Result<Self> {
        if data.len() < HEADER_SIZE {
            bail!(
                "Package file is too small ({} bytes) to contain a valid header",
                data.len()
            );
        }

        let endian = detect_endianness(data);
        let mut cur = Cursor::new(&data[..HEADER_SIZE]);
        let mut magic_bytes = [0u8; 4];
        cur.read_exact(&mut magic_bytes)?;

        let magic = String::from_utf8_lossy(&magic_bytes)
            .trim_matches(char::from(0))
            .to_string();

        let major_version = endian.read_u16(&mut cur)?;
        let minor_version = endian.read_u16(&mut cur)?;
        let file_id = endian.read_u32(&mut cur)?;
        let data_size = endian.read_u32(&mut cur)?;

        let mut name_bytes = [0u8; 160];
        cur.read_exact(&mut name_bytes)?;
        let pack_name = String::from_utf8_lossy(&name_bytes)
            .trim_matches(char::from(0))
            .to_string();

        Ok(Self {
            magic,
            major_version,
            minor_version,
            file_id,
            data_size,
            pack_name,
            endian,
        })
    }

    pub fn write(&self, payload_size: u32) -> Result<Vec<u8>> {
        let mut header_bytes = vec![0u8; HEADER_SIZE];
        let mut cur = Cursor::new(&mut header_bytes);

        let mut magic = self.magic.clone().into_bytes();
        magic.resize(4, 0);
        cur.write_all(&magic)?;
        self.endian.write_u16(&mut cur, self.major_version)?;
        self.endian.write_u16(&mut cur, self.minor_version)?;
        self.endian.write_u32(&mut cur, self.file_id)?;
        self.endian.write_u32(&mut cur, payload_size)?;

        let mut pack_name = self.pack_name.clone().into_bytes();
        pack_name.resize(160, 0);
        cur.write_all(&pack_name)?;

        Ok(header_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::{GameVersion, PrpHeader};

    #[test]
    fn game_version_from_header() {
        assert_eq!(GameVersion::from_header(6, 0x46), GameVersion::Overlord1);
        assert_eq!(GameVersion::from_header(6, 0x6a4), GameVersion::Overlord2);
        assert_eq!(GameVersion::from_header(6, 100), GameVersion::Unknown);
    }

    #[test]
    fn game_detected_from_facefx_version_in_extracted_project() {
        let base =
            std::env::temp_dir().join(format!("treovl_fxe_game_test_{}", std::process::id()));
        let dir = base.join("assets/facefx");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&dir).expect("facefx dir");

        assert_eq!(GameVersion::from_extracted_dir(&base), GameVersion::Unknown);

        let write_fxe = |name: &str, version: u32| {
            let mut bytes = b"FACE".to_vec();
            bytes.extend_from_slice(&version.to_le_bytes());
            bytes.extend_from_slice(b"rest");
            std::fs::write(dir.join(name), bytes).expect("write fxe");
        };

        write_fxe("o1.fxe", 1700);
        assert_eq!(
            GameVersion::from_extracted_dir(&base),
            GameVersion::Overlord1
        );

        write_fxe("o2.fxe", 1720);
        assert_eq!(
            GameVersion::from_extracted_dir(&base),
            GameVersion::Overlord2
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn header_versions_remain_as_before() {
        assert_eq!(GameVersion::from_header(6, 0x46), GameVersion::Overlord1);
        assert_eq!(GameVersion::Overlord1.as_str(), "overlord1");
    }

    #[test]
    fn reads_real_overlord1_header_version() {
        // HEADER: RPK\0 | major u16 | minor u16 | file_id | data_size | name[160]
        let mut bytes = vec![0u8; 176];
        bytes[..4].copy_from_slice(b"RPK\0");
        bytes[4..6].copy_from_slice(&6u16.to_le_bytes());
        bytes[6..8].copy_from_slice(&70u16.to_le_bytes());
        bytes[16..19].copy_from_slice(b"Pkg");
        let header = PrpHeader::read(&bytes).expect("header");
        assert_eq!(header.game(), GameVersion::Overlord1);
    }
}
