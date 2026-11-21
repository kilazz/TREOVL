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
| FaceFX: rig/clip/curve names, curve keys | native, no DLL |
| FaceFX: bone tracks | native for all 389 O1 clips and 22 O2 face graphs; no runtime probe required |
| FaceFX: compiled graph parser + evaluator | native (`treovl-facefx`) |
| FaceFX: graph editor + `Compile` port | native, byte-exact; roundtrip verified on all 22 shipped graphs |
| FaceFX: FXE writer from scratch + clip keyframe writer | native, byte-exact on all 22 shipped animation sets |
| FaceFX: playback runtime (states, transitions, crossfade) | native (`FxActorInstance`) |
| FaceFX: phoneme → viseme lip sync | native (`lipsync`) |
| Dependency graph | shown in GUI |
| Mod manager: apply/revert/package/install zstd | works |
| Mass unpack of `.prp` folder | works |
| Hex values in JSON | `type_id`/masks decoded directly, byte-encoded `flags_hex` little-endian; raw blobs decoded to ASCII strings with hex/offset, u32/f32 words and nested elements; original hex preserved |

## Build / run

```bat
cargo build --release
cargo run --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The workspace has six crates with a strictly acyclic dependency graph:

```
treovl-base ← treovl-facefx ← treovl-core ← {treovl-cli, treovl-render, treovl-gui} ← TREOVL
```

| Crate | Role |
|---|---|
| `treovl-base` | Math types, format primitives, chunk containers, animation data model |
| `treovl-facefx` | Static FaceFX SDK + its 8 CLI tools |
| `treovl-core` | Engine/asset pipeline; re-exports FaceFX and base types under the old paths |
| `treovl-cli`, `treovl-render`, `treovl-gui` | CLI front end, WGPU backend, Slint GUI |
| root `TREOVL` | Re-exports; GUI behind the optional `gui` feature (default on) |

GUI needs Slint/WGPU; CLI is available without GUI via `cargo run -- <command>`.

## FaceFX

All FaceFX code now lives in the standalone crate `crates/treovl-facefx/`. It is a
static reimplementation of the FaceFX runtime + editor format — **FaceFXDLL is
not required** for parsing, evaluation, editing or writing.

Modules:

| Module | Purpose |
|---|---|
| `facefx_archive` | FACE archive header, name table, curve palette, clip segments |
| `facefx_graph_eval` | Compiled graph parser/evaluator, bone modifiers, curve sampling, node-array writer |
| `facefx_container` | FXE container writer from scratch (byte-exact roundtrip) |
| `facefx_sdk::editable` | Editable graph + port of `FxCompiledFaceGraph::Compile` (`FUN_00A5B800`) + JSON property editor |
| `facefx_sdk::runtime` | `FxActorInstance`: states, transitions, crossfade blending, bone poses, `bake_to_facefx_clip()` |
| `facefx_sdk::objects` | Generic tagged `FxObject` serialization |
| `facefx_sdk::lipsync` | Phoneme events → `Visime_*` curves |
| `facefx_semantics` | Morph-target / phoneme / material channel classification |
| `facefx_mapping`, `facefx_type_map` | Static type → curve and curve → bone tables |

CLI tools (build/run with `-p treovl-facefx`):

```bat
cargo run -p treovl-facefx --bin facefx_validate
cargo run -p treovl-facefx --bin fxgraph_author -- decompile <graph.fxa> <out.json>
cargo run -p treovl-facefx --bin facefx_play -- <anim.fxe> <graph.fxa> <clip> [steps]
cargo run -p treovl-facefx --bin facefx_semantics -- <graph.fxa>
cargo run -p treovl-facefx --bin lipsync_build -- <events.json> <out.json>
cargo run -p treovl-facefx --bin fxe_create -- <out.fxe>
cargo run -p treovl-facefx --bin fxgraph_edit -- <in.fxe> <out.fxe> list
cargo run -p treovl-facefx --bin facefx_blobs -- <file.prp> <out_dir>
```

`facefx_validate` checks every shipped file: 22/22 face graphs decompile→compile
byte-identical and 22/22 animation sets parse→reserialize byte-identical.

Generating a new rig mapping is still supported but **optional** — the static
pipeline derives bindings from the face graph directly:

```bat
python python\facefx_mapping_probe.py --actor <face.fxe> --set <anim.fxe> --rig <name> --out python\out\<name>.json
python python\gen_facefx_mapping_all.py python\out\*.json --out crates\treovl-facefx\src\facefx_mapping.rs
cargo build
```

`facefx_dump.exe` + `FaceFXDLL.dll` are kept only as ground-truth probe helpers,
not as runtime dependencies. Binary format research: `docs/TREOVL.md`.

## GUI

- Body Animations and FaceFX Animations are separate lists.
- FaceFX list has `Together: ON/OFF` to play FaceFX with the body clip.
- Per-clip `.facefx.json` dumps are generated automatically during unpack — no `Gen FaceFX dumps` button / DLL needed.
- `Mass Unpack (folder)` unpacks all `.prp` files from a folder.

## Docs

All research, format notes, Ghidra findings and the roadmap are consolidated into a single document:

- [`docs/TREOVL.md`](docs/TREOVL.md) — status & roadmap, workspace architecture, Ghidra findings (type IDs, family predicates, attribute schema), FaceFX concepts + binary format + static SDK, mapping workflow, mod manager and raw hex handling.
