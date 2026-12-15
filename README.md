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

Shipped-game integration tests are opt-in: `cargo test --workspace --features shipped-tests`
(the default `cargo test --workspace` runs only the fast embedded-data checks). Point them
at your installation with `TREOVL_TEST_GAME`, or put the path in a gitignored
`.treovl-test-game` file at the workspace root; without either, the game-data tests skip.
`TREOVL_DATA_DIR` overrides embedded JSON tables for a run and reports each override once
on stderr. Five whole-library scans in `treovl-core` are `#[ignore]` (too slow for the
default suite); run them explicitly with `cargo test -p treovl-core --lib -- --ignored`.

CI: `.github/workflows/ci.yml` runs `fmt`, `clippy -D warnings`, the fast test suite and a
release build on every push and pull request.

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
| Level viewport: preset lighting (items 27/28), sky dome, animated water, water basins | works |
| Map states (item 35), structure stages, cutscene cameras (item 102), click picking | works |
| Terrain point lights, environment zones | works; the light falloff law is the tool's own |
| Visibility buffer path (`VBuf` toggle, off by default): ID raster, Hi-Z occlusion, OIT composite | works; no measured speed gain yet |
| Texture upload: BC7 colour and mask, BC5 normals, mip chain | works |
| Asset library from the packs in place or from an unpacked `Extract`; `verify-extract` | works |
| FaceFX parse/eval/edit/write, graph compile, FXE writer | native, byte-exact on shipped data |
| Lua 5.0.3 source → game bytecode (`compile-lua`) | native, vendored C (MIT) |
| Lua 5.0 bytecode → source (`decompile-lua`) | structured source; byte-exact roundtrip on all 877 shipped scripts; built-in targets shipped subset, external `luadec50.exe` in `bin/lua` used if present |
| Lua call sites (`lua-calls`) | global callee and literal arguments read from bytecode |
| MCP server (`serve`) | stdio JSON-RPC, fenced read-only tools |
| Mod recipes (`capture-mod-recipe`, `apply-mod-recipe`) | byte patches replayable on another install |
| Save slots (`inspect-save`), meta table | works |
| Audio: IMA ADPCM / MP3 → PCM16 WAV (`decode-audio`) | works |
| Voice packages (`.pvp`): `inspect-voice`, `extract-voice-samples`, `export-voice` | works |
| Bink headers (`inspect-video`) | works, no frame decoding |
| Bink 1 frame image (`decode-video-frame`) | sidecar `ffmpeg.exe` (`bin/ffmpeg/`), optional; Bink 2 refused |
| Bink 1 → MP4 (`encode-video`) | H.264/AAC, sidecar ffmpeg; Bink 2 refused |
| Particle effects, sound actions (`inspect-effect`) | typed emitters/events, sound links, particle map, target priorities; `--links` on a pack walks its namespaces instead of scanning bytes |
| Shipped string tables (`inspect-l10n`) | `.8ld` cipher, `Language.dat`, `TAG@SCENE ID@TEXT ID` index, 5 languages |
| UI layouts (`inspect-ui-layout`), control trees | works |
| SpreadsheetML workbooks: `parse-sheet`, `rewrite-cell` | one cell rewritten byte-exactly; ported from TowerHeart |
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
- **Level objects:** a marker's field-11 template id resolves through the
  template catalogue, not through the archive names. Measured on the shipped
  maps (debug build, library scanned from `Extract`): Slave Camp 1465 of 1465
  markers, Tower 959 of 996, PlayerMap 618 of 630. In Tower 903 resolve by the
  dependency-and-position key and 56 more by the global template id. The rest
  are data gaps, not lookup misses: Tower 9 templates name a chunk key
  (`[OVERLORDTOWER_STATIC_OPTIMIZED]OBJ\267`) that no unpacked pack indexes and
  28 markers (mostly `ENV_*` zones) have no template record; PlayerMap 3 and 9
  the same way. A marker whose template is
  no mesh keeps a locator stand-in chosen by its category
  (`crates/treovl-imgui/assets/locator_models.json`); one with neither becomes
  a placeholder box. Resolving by the marker name alone, which the library does
  by default, finds far fewer: 120 of 1505, 316 of 1042, 40 of 642.
- **Terrain:** the viewport samples the ground atlas (4x4 tiles) and the side
  atlas (2x2) in the shader with world-space UVs; per-cell tile, side and ground
  come from the vertex data. This removes the old 8 texel/unit limit of the
  bake, which now stays for the debug views. The authored cell ground flag
  (byte 1, bit 1) and the four 2-bit B1..B4 side-texture weights (byte 3) pick
  the palette's four cliff diffuse textures; normal and specular side maps are
  not wired yet. OMP field `0x25` is a 1-bit vegetation-cover mask per 2x2
  sample (layout proven, meaning a hypothesis), used only to tune the ground
  blend — it is not a runtime lightmap. Exact shipped lighting and the
  projected `Texels1` are not reproduced; the additive term is off by default.
- **Terrain lightmap:** the projected lightmap is sampled with the `LM/MSK`
  sliders (`SclU`, `SclV`, `OffU`, `OffV`, `Rot`, `Int`, `Amb`) to tune and
  inspect the approximation.
- **Terrain point lights:** the terrain shader sums the five nearest lights of
  the level. How the game turns a light radius and its falloff flag into the
  three attenuation numbers is not in the files, so the tool uses a law of its
  own: half as bright at the radius (linear) or a fifth (quadratic).
- FaceFX graph-start heuristic is confidence-based for some FXE files; new
  rigs may need a runtime probe.
- **GPU state assertions:** the render paths deliberately `expect(...)` on
  optional resources (ID view, occlusion buffers, compaction counts, …) that
  are only populated by the matching `set_*/bake_*` call. Running a pass before
  its setup is a programmer error and panics by design; those `expect`s are not
  data-dependent parser failures. Binary parsers, by contrast, return `Result`
  and are covered by `tests/parser_robustness.rs`.
