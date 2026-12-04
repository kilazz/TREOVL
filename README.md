# TREOVL

Rust toolkit for Overlord I/II (Triumph Engine): CLI + Dear ImGui workbench.

## Build / run

```bat
cargo build --release --workspace
target\release\TREOVL.exe --help
target\release\TREOVL-ImGui.exe
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Workspace: `treovl-base`, `treovl-facefx`, `treovl-lua`, `treovl-core`,
`treovl-cli`, `treovl-render`, `treovl-imgui`, root `TREOVL` (CLI).
No Slint feature flag.

## Works

| Feature | State |
|---|---|
| PRP/PSP/RPK unpack/pack, sync, patch, mass-unpack | byte-exact roundtrip |
| JSON asset export/import, typed containers, raw hex views | works |
| PNG decode (`decode_png_rgba8`) | bit depths 1/2/4/8/16, gray / RGB / palette+tRNS / gray+alpha / RGBA, filters 0-4, Adam7 interlace; the encoder writes RGBA8, non-interlaced |
| 3D viewport: meshes, skinning, textures, skeleton, anim/NLA | works |
| Composite full (body + cloth + face + attachments) | works |
| FaceFX parse/eval/edit/write, graph compile, FXE writer | native, byte-exact on shipped data |
| Lua 5.0.3 source → game bytecode (`compile-lua`) | native, vendored C (MIT) |
| Lua 5.0 bytecode → source (`decompile-lua`) | structured source; byte-exact roundtrip on all 877 shipped scripts; built-in targets shipped subset, external `luadec50.exe` in `bin/lua` used if present |
| Lua call sites (`lua-calls`) | global callee and literal arguments read from bytecode |
| MCP server (`serve`) | stdio JSON-RPC, fenced read-only tools |
| Mod recipes (`capture-mod-recipe`, `apply-mod-recipe`) | byte patches replayable on another install |
| Save slots (`inspect-save`), meta table | works |
| Audio: IMA ADPCM / MP3 → PCM16 WAV (`decode-audio`) | works |
| Bink headers (`inspect-video`) | works, no frame decoding |
| Bink 1 frame image (`decode-video-frame`) | sidecar `ffmpeg.exe` (`bin/ffmpeg/`), optional; Bink 2 refused |
| Bink 1 → MP4 (`encode-video`) | H.264/AAC, sidecar ffmpeg; Bink 2 refused |
| Particle effects, sound actions (`inspect-effect`) | typed emitters/events, sound links, particle map, target priorities; `--links` on a pack walks its namespaces instead of scanning bytes |
| Shipped string tables (`inspect-l10n`) | `.8ld` cipher, `Language.dat`, `TAG@SCENE ID@TEXT ID` index, 5 languages |
| UI layouts (`inspect-ui-layout`), control trees | works |
| System table scalar edits (`edit-table-field`) | same-size patch, byte-exact elsewhere |
| Add/remove table fields (`add-table-field`, `remove-table-field`) | table rebuilt, payloads preserved |
| Level terrain GPU bake, soil/cliff mask, debug views | works (approximation, see below) |
| Class Browser (200 classes), Material Editor, Level Explorer | works |
| Cutscene structure editing (`set-cutscene-event-time`, `cutscene-*`, ImGui `Logic` editor) | raw-preserving rebuild of OMP item 120 |

FaceFX tools: `cargo run -p treovl-facefx --bin <facefx_validate|facefx_play|fxgraph_edit|...>`.
`TREOVL.exe lua-api <name> [--all]` searches the imported script-function catalogue.
Research and format notes: `docs/TREOVL.md`. An imported Overlord I knowledge
base from TowerHeart (MIT, with attribution) lives in `docs/towerheart/`.

## Known limitations

- **Opening locations:** `.omp` levels load only with the game's unpacked
  dependencies. Run `Unpack Deps` for the level and scan the whole-game library
  (`Scan Asset Library` on the game root, not a single project folder). A copied
  level outside the game tree (e.g. `F:\zzzz\baseline.omp`) has no dependency
  context: most meshes stay unresolved.
- **Level objects:** field-11 references resolve ~780/1285 placed markers to
  real meshes. The rest point at an engine character registry not present in
  the unpacked archives; those markers use substitute meshes from
  `crates/treovl-imgui/assets/locator_models.json`. 421 references remain
  unresolvable.
- **Terrain:** the GPU bake uses the authored cell ground flag (byte 1, bit 1)
  and the four 2-bit B1..B4 side-texture weights (byte 3), with the palette's
  four cliff diffuse textures; normal/specular side maps are not wired yet.
  OMP field `0x25` is a 1-bit vegetation-cover mask per 2x2 sample (layout
  proven, meaning a hypothesis), used only to tune the ground blend — it is
  not a runtime lightmap. Exact shipped lighting/projected `Texels1` is not
  reproduced; additive term is off by default.
- **Terrain UV/lightmap:** original vertex `TEXCOORD`/`TEXCOORD1` streams are not
  in the OMP chunk; UVs come from the GPU bake. `LM`/`MSK`/`TIDX` toolbar rows
  exist to tune and inspect the approximation.
- FaceFX graph-start heuristic is confidence-based for some FXE files; new
  rigs may need a runtime probe.
