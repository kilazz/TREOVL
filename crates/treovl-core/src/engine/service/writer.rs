use anyhow::Result;
use std::fs;
use std::path::Path;

use crate::engine::assets::codec::{AssetCodec, ReencodeInput};
use crate::engine::assets::sniffer::AssetKind;
use crate::engine::format::Endian;

pub fn save_asset(kind: AssetKind, chunk_path: &Path, payload: &[u8]) -> Result<()> {
    let baseline = if chunk_path.exists() {
        fs::read(chunk_path)?
    } else {
        Vec::new()
    };
    let updated = kind.reencode(&ReencodeInput {
        baseline_chunk: &baseline,
        asset_bytes: payload,
        endian: Endian::Little,
        project_dir: chunk_path.parent(),
        rel_asset_path: None,
    })?;
    fs::write(chunk_path, updated)?;
    Ok(())
}
