# TREOVL

Rust/Slint toolkit for Overlord I/II (Triumph Engine).
evil will always find a way

## Status

| Feature | State |
|---|---|
| PRP/RPK unpack/pack, sync, patch | works |
| Asset export/import to JSON | works |
| 3D viewport: meshes, skinning, textures, skeleton | works |
| Composite Full (body + cloth + face + attachments) | works, skinning uses selected rig as common palette |
| Body animations | works |
| FaceFX: rig/clip/curve names, curve keys | native |
| FaceFX: bone tracks | native for rigs with generated mapping (`minionmaster`, `scarecrow`); other rigs need one runtime probe |
| Dependency graph | shown in GUI |
| Mod manager: apply/revert/package/install zstd | works |
| Mass unpack of `.prp` folder | works |
| Hex values in JSON | `type_id`/masks decoded directly, byte-encoded `flags_hex` little-endian; raw blobs decoded to ASCII strings with hex/offset, u32/f32 words and nested elements; original hex preserved |
| Fully static universal `FxCompiledFaceGraph` parser | **not implemented** |

## Build / run

```bat
cargo build --release
cargo run --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The workspace now contains `crates/treovl-core` (`engine` + `utils`) and the root
crate (`cli`, `gui`, `render`).

GUI needs Slint/WGPU; CLI is available without GUI via `cargo run -- <command>`.

## FaceFX

Native parser lives in `src/engine/assets/media/facefx_archive.rs`:

- `parse_facefx_name_table()`
- `parse_facefx_curve_palette()`
- `parse_facefx_curve_stream()` — `[time, value, tangent_in, tangent_out]`
- `parse_facefx_named_curves()`

Bone tracks are produced from generated link-function → bone mappings in
`src/engine/assets/media/facefx_mapping.rs`. To add a rig:

```bat
python python\facefx_mapping_probe.py --actor <face.fxe> --set <anim.fxe> --rig <name> --out python\out\<name>.json
python python\gen_facefx_mapping_all.py python\out\*.json --out src\engine\assets\media\facefx_mapping.rs
cargo build
```

The probe uses `facefx_dump.exe` + `FaceFXDLL.dll` once; after that the editor
does not load the DLL. See `python/FACEFX_MAPPING.md`.

Binary format research: `docs/facefx_binary.md`.

## GUI

- Body Animations and FaceFX Animations are separate lists.
- FaceFX list has `Together: ON/OFF` to play FaceFX with the body clip.
- `Gen FaceFX dumps` generates a runtime dump for a rig when needed.
- `Mass Unpack (folder)` unpacks all `.prp` files from a folder.

## Docs

- `docs/facefx.md`
- `docs/facefx_binary.md`
- `python/FACEFX_MAPPING.md`
- `docs/mods.md`
- `docs/raw_hex.md`
- `docs/ghidra_findings.md` — Confirmed `type_id` class IDs and family predicates from `Overlord.exe.unpacked.exe`
