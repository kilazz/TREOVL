//! Domain-specific GUI action handlers.
use super::*;

impl App {
    pub(crate) fn texture_chunk_path(&self) -> Option<PathBuf> {
        if let Some(p) = self.selected_chunk() {
            let kind = self
                .selected
                .and_then(|i| self.resources.get(i))
                .map(|r| r.kind_name.to_lowercase())
                .unwrap_or_default();
            if kind.contains("texture") || p.extension().and_then(|e| e.to_str()) == Some("bin") {
                return Some(p);
            }
        }
        rfd::FileDialog::new()
            .add_filter("Texture chunk", &["bin", "dds", "tga"])
            .pick_file()
    }

    pub(crate) fn export_texture_dds(&mut self) {
        let Some(path) = self.texture_chunk_path() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        match treovl_core::engine::assets::texture::export_to_dds(&bytes) {
            Ok(data) => {
                let is_tga = bytes.len() >= 4 && &bytes[..4] == b"\x98\x00\x41\x00";
                let ext = if is_tga { "tga" } else { "dds" };
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "texture".into());
                if let Some(out) = save_dialog(&format!("{stem}.{ext}"), ext) {
                    match std::fs::write(&out, &data) {
                        Ok(_) => self.log(format!("[+] Exported texture -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            Err(e) => self.log(format!("[!] Texture export failed: {e}")),
        }
    }

    pub(crate) fn export_texture_image(&mut self) {
        let Some(path) = self.texture_chunk_path() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        use treovl_core::engine::assets::texture::parse_texture_chunk;
        use treovl_core::utils::dds_decoder::decode_to_rgba;
        let tex = match parse_texture_chunk(&bytes) {
            Ok(t) => t,
            Err(e) => {
                self.log(format!("[!] Texture parse failed: {e}"));
                return;
            }
        };
        let rgba = decode_to_rgba(tex.width, tex.height, tex.format, &tex.pixel_data);
        let png = treovl_core::utils::png::encode_rgba_to_png(tex.width, tex.height, &rgba);
        match png {
            Ok(data) => {
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "texture".into());
                if let Some(out) = save_dialog(&format!("{stem}.png"), "png") {
                    match std::fs::write(&out, &data) {
                        Ok(_) => self.log(format!("[+] Exported image -> {}", out.display())),
                        Err(e) => self.log(format!("[!] Export failed: {e}")),
                    }
                }
            }
            Err(e) => self.log(format!("[!] PNG encode failed: {e}")),
        }
    }

    pub(crate) fn replace_texture_image(&mut self) {
        let Some(target) = self.texture_chunk_path() else {
            return;
        };
        let Some(image) = rfd::FileDialog::new()
            .add_filter("DDS / TGA / PNG", &["dds", "tga", "png"])
            .pick_file()
        else {
            return;
        };
        let (Ok(chunk), Ok(img)) = (std::fs::read(&target), std::fs::read(&image)) else {
            return;
        };
        // PNG is converted to an uncompressed DDS, which the chunk importer
        // accepts for both 2D and cubemap textures.
        let img = if image.extension().and_then(|e| e.to_str()) == Some("png") {
            match crate::png_decode::decode_png(&img) {
                Ok((w, h, rgba)) => {
                    use treovl_core::utils::dds_decoder::TextureFormat;
                    use treovl_core::utils::dds_encoder::generate_dds_header;
                    let mut dds =
                        generate_dds_header(w, h, TextureFormat::UncompressedRGBA, 1, false);
                    dds.extend_from_slice(&rgba);
                    dds
                }
                Err(e) => {
                    self.log(format!("[!] PNG decode failed: {e}"));
                    return;
                }
            }
        } else {
            img
        };
        match treovl_core::engine::assets::texture::replace_texture_in_chunk(&chunk, &img) {
            Ok(new_chunk) => match self.write_chunk(&target, &new_chunk) {
                Ok(_) => {
                    self.log(format!("[+] Replaced texture -> {}", target.display()));
                    self.tex_preview.pending = None;
                    self.refresh_after_edit();
                }
                Err(e) => self.log(format!("[!] Write failed: {e}")),
            },
            Err(e) => self.log(format!("[!] Texture replace failed: {e}")),
        }
    }

    pub(crate) fn validate_selected_chunk(&mut self) {
        let Some(path) = self.selected_chunk() else {
            self.log("[!] Select a resource first");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        match treovl_core::engine::container::validator::validate_container(&bytes) {
            Some(r) => self.log(format!(
                "[?] {} | {} bytes | {} elements | roundtrip={} | issues={} | unknown tags={}",
                r.type_id_hex,
                r.file_len,
                r.element_count,
                r.roundtrip_ok,
                r.issues.len(),
                r.unknown_tags.len()
            )),
            None => self.log("[!] Not a typed container chunk"),
        }
    }

    pub(crate) fn dump_selected_tag_tree(&mut self) {
        let Some(path) = self.selected_chunk() else {
            self.log("[!] Select a resource first");
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return;
        };
        use treovl_core::engine::container::validator::{build_tag_tree, tag_tree_dump};
        match build_tag_tree(&bytes).map(|t| tag_tree_dump(&t, Some(200))) {
            Some(dump) => {
                for line in dump.lines().take(200) {
                    self.log(line.to_string());
                }
            }
            None => self.log("[!] Cannot build tag tree for this chunk"),
        }
    }

    pub(crate) fn reset_selected_to_vanilla(&mut self) {
        let (Some(dir), Some(path)) = (self.project_dir.clone(), self.selected_chunk()) else {
            self.log("[!] No project or selection");
            return;
        };
        let Some(name) = path.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            return;
        };
        let Some(rel) = chunk_rel_path(&path, &dir) else {
            self.log("[!] Chunk is outside project data/");
            return;
        };
        match treovl_core::engine::container::baseline::restore_chunk_at(&dir, &rel, &name) {
            Ok(_) => {
                self.log(format!("[+] Restored vanilla chunk: {name}"));
                self.tex_preview.pending = None;
                self.refresh_after_edit();
            }
            Err(e) => self.log(format!("[!] Reset failed: {e}")),
        }
    }
}
