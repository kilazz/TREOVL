# TREOVL — Unified Technical Reference

> Consolidated English reference. Merged and rewritten from the former
> `ROADMAP.md`, `ghidra_findings.md`, `facefx.md`, `facefx_binary.md`, `mods.md`,
> `raw_hex.md` and `python/FACEFX_MAPPING.md`. Facts are separated from inferences;
> negative results are kept explicitly so the same dead ends are not retried.
>
> **Tooling shorthand:** **REA** = Reverse Engineering Agent, an MCP wrapper around
> Ghidra used read-only for decompilation; first use in §3.5, full cookbook in §7.14.
>
> **Document revision:** 2026-12-14 · GUI sections updated for commit **`f09e674`**.
> Line-number references to source files are relative to commit `107e275`
> (2026-11-21); function names are stable across refactors, line numbers are not.
>
> **Frontend note:** the GUI was migrated from Slint to Dear ImGui after this
> document was first written. Format, archive and research sections remain
> valid; paragraphs that still describe `treovl-gui`, `app.slint`, Slint widgets
> or wgpu 30 are historical. The current application is `TREOVL-ImGui.exe`
> (`treovl-imgui`, Dear ImGui + wgpu 31); see `README.md` for the current build
> and command surface.
>
> **Evidence markers** (used where provenance matters):
> `✅ VERIFIED` — reproduced on real files/tests ·
> `🔬 DECOMPILED` — read from Ghidra pseudocode/bytes, not run ·
> `📖 CODE` — fact about TREOVL's own Rust code ·
> `⚠ INFERRED` — best explanation, not proven ·
> `🧪 CONTROL` — a control experiment that falsified a tempting pattern, or a bounded
> negative result that prevents re-trying a dead end. Used as a section marker in
> §5.3, §6.10 and §7.14; elsewhere negative results are marked by prose headings
> (`False positives fixed:`, `Negative results:`).
>
> **Default by section when no marker is shown:** §1–4 `✅ VERIFIED` (reproduced on
> real files/tests, or mechanical format facts) · §5 `📖 CODE` (TREOVL behaviour) ·
> §6.1–6.8 `🔬 DECOMPILED` unless stated · §6.9+ `🔬 DECOMPILED` unless the prose
> says "verified on real files/tests" (`✅`) or describes TREOVL code (`📖`) ·
> §7 `🔬 DECOMPILED` ·
> §9–10 `📖 CODE`.

TREOVL is a Rust toolkit for inspecting, editing and repacking Overlord I and
Overlord II archives (Triumph Engine): a CLI (`TREOVL.exe`) and a Dear ImGui
workbench (`TREOVL-ImGui.exe`) on top of a wgpu 31 3D viewport. This document is
the reference for the archive format, the v2 JSON schema, the asset pipeline,
FaceFX research, and the Ghidra findings that back the tag tables.

## Table of contents

1. [Overview](#1-overview)
2. [Quick start](#2-quick-start)
3. [PRP/RPK format](#3-prprpk-format)
4. [v2 JSON format](#4-v2-json-format)
5. [Asset pipeline](#5-asset-pipeline)
6. [FaceFX](#6-facefx)
7. [Ghidra findings](#7-ghidra-findings)
8. [Status and roadmap](#8-status-and-roadmap)
9. [Tooling and paths](#9-tooling-and-paths)
10. [Appendices and machine-readable data](#10-appendices-and-machine-readable-data)

---

## 1. Overview

### 1.1 What TREOVL is

- Rust toolkit for **Overlord I** and **Overlord II** (Triumph Engine): CLI + Dear ImGui workbench.
- Provides archive unpack/pack, smart JSON assets, a 3D viewport (meshes, skinning,
  textures, skeletons), FaceFX lip sync, a dependency graph, and a mod manager.
- One codebase for both games; the game is **tagged**, not split into forks (§1.4).

#### 1.1.1 Four-layer workspace architecture

The project directory has four distinct layers. Only the third is edited; the
first is byte-exact and must never be hand-edited.

| Layer | Path | Role | Written by |
|---|---|---|---|
| Storage | `baseline.prp`, `data/<leaf_path>/chunk_NNNN.bin`, `project.json` | Byte-exact mirror of the archive tree; pack source | `unpack`, never edited |
| Identity | `named_map.json` | `canonical path -> {chunk, leaf_path, key, category, source}`; the tag20 string is the engine's own resource key (§3.6) | `export_named` |
| Edit | `edit/<kind>/<Name>.<ext>` | Human-readable editable assets inside the original `<kind>` folders; `_chunk_NNNN` suffix removed for unique names | `migrate_edit_names`, then the user |
| State | `state.json` | `edit path -> {chunk_rel_path, leaf_path, kind, CRC, is_modified}` | `pack`/`import` |
| Graph | `ResourceGraph` (in-memory, CLI dump) | Identity-aware dependency model: chunk vertices + typed edges + tag20 `by_key` | `resource_graph` CLI / GUI on demand |

Tools (all verified end-to-end on the shipped `System.psp`):

```
export_named <project>                     # build named_map.json (read-only on storage)
migrate_edit_names <project> [--dry-run]   # rename edit/<kind>/ files in place using the map
import_named <project> <named_path>        # resolve a named path back to a chunk
resource_graph <project> [--key k] [--json out]  # dump the identity-aware graph
pack <project> <out.prp>                   # reads edit assets via state.json keys
```

Authoring from scratch (no baseline archive):

```
new_project <dir> --name MyMod [--major 6] [--minor 70] [--big-endian] [--no-footer]
add_leaf <project> <raw.bin> [--parent 0/23] [--id 0x64]
add_leaf <project> --container [--parent 0/23] [--id 0x64]
```

`new_project` creates an empty `project.json` (root container), empty `data/`,
`edit/` and `state.json`. `add_leaf` copies raw bytes into `data/<path>/` and
renumbers all leaves in traversal order; `add_container` grows the tree.
Verified roundtrip: scratch project with one leaf -> `pack` -> `unpack` ->
leaf bytes SHA-256 identical.

GUI exposes the same authoring via menus: **File → New Project…** creates a
scratch project (browse folder; name defaults to `NewPackage`), and
**Project → Add Leaf (raw .bin)…** / **Add Container…** grow the tree. Both
refresh the workspace list and log to Terminal Log. The docked panels live in
`crates/treovl-imgui/src/ui/docks.rs`; their actions live in
`crates/treovl-imgui/src/actions/`.

The workspace follows a Blender-style layout: the top menu bar and the quick
toolbar can collapse the left explorer and the right inspector. The centred 3D
viewport keeps the maximum area by default; dock visibility is persisted in
`imgui.ini` next to the executable.

All user-visible GUI text lives in `i18n/en.po` (gettext-style). The catalog is
embedded at compile time by `treovl-imgui/src/i18n.rs::Catalog::embedded()` and
parsed at startup; unknown keys fall back to the key itself. Adding a language
means adding `i18n/<lang>.po` and selecting it at startup — no parser changes.

Name resolution is three-tier and covers all 1985 leaves (§3.6): direct tag20/21
(1798), sibling container name (150), structural type/value (37). Verified:
migrating 1651 names in `edit/<kind>/` (334 case-insensitive collisions keep the
chunk suffix) and re-packing produced a **byte-identical** archive (changed=0
chunks vs baseline). `ResourceGraph` replaced the legacy `DependencyGraph`:
1983 nodes, ~5758 edges, 1533 tag20 keys; `[15]0\1` resolves to
`chunk_0004_id0x0.bin` (`Burning_Head_Normal`).

### 1.2 Workspace layout

The root `Cargo.toml` declares a seven-member workspace plus a root package:

```toml
[workspace]
members = ["crates/treovl-base", "crates/treovl-facefx", "crates/treovl-lua",
           "crates/treovl-core", "crates/treovl-cli", "crates/treovl-imgui",
           "crates/treovl-render"]
resolver = "2"
```

| Crate | Role |
|---|---|
| `crates/treovl-base` | Shared foundation: binary format primitives, math types, chunk-container helpers, animation clip data model |
| `crates/treovl-facefx` | Static FaceFX SDK: parser, runtime, compiler, editor, writer, lip sync (§6.15) + research binaries |
| `crates/treovl-lua` | Lua 5.0.3 game-format compiler (vendored C, built with `cc` + `bindgen`) |
| `crates/treovl-core` | Engine and utilities (`engine` + `utils`): container, assets, media, codec, schemas, scanners |
| `crates/treovl-cli` | Command-line front end (clap `Commands`, `handle_cli`) and the read-only MCP server |
| `crates/treovl-render` | wgpu 31 rendering backend (pipelines, visibility buffer, texture upload) |
| `crates/treovl-imgui` | Dear ImGui workbench (`TREOVL-ImGui.exe`, depends on base/core/lua/render/facefx) |
| root crate `TREOVL` | CLI binary and a thin façade re-exporting `cli`, `engine`, `utils`; no `gui` feature flag |

The dependency direction is strictly acyclic:
`treovl-base ← treovl-facefx ← treovl-core ← {cli, render, imgui} ← TREOVL`.
Core re-exports the FaceFX modules (`engine::assets::media::facefx*`) and the
base types (`engine::math`, `engine::format`), so all pre-existing paths keep
working unchanged. The FaceFX tools are built with
`cargo build -p treovl-facefx --bin <name>` (e.g. `facefx_validate`,
`fxgraph_author`, `facefx_play`, `facefx_semantics`, `lipsync_build`,
`fxe_create`, `fxgraph_edit`, `facefx_blobs`).

The root `[features] default = ["gui"]` pulls in `treovl-gui` and `treovl-render`
as optional dependencies. CLI-only use is available without the GUI.

**Root package files (`src/`):**

| File | Role |
|---|---|
| `src/lib.rs` | Re-exports `treovl_core::engine` / `::utils` as `engine` / `utils`, `treovl_cli` as `cli`, and — with the `gui` feature — `treovl_gui::gui` and `treovl_render` as `render` |
| `src/main.rs` | Entry point: with any CLI arguments calls `cli::handle_cli()`; with none launches the GUI (or reports headless mode when the `gui` feature is disabled) |
| `src/bin/facefx_dump.rs` | Separate binary target: 32-bit runtime helper that calls `FaceFXDLL.dll` to dump FaceFX curves (§2.3, §6.3). Built with `cargo build --release --bin facefx_dump --target i686-pc-windows-msvc` |

All workspace binaries are built by `cargo build --workspace`; the `facefx_dump`
helper additionally requires the `i686-pc-windows-msvc` target.

### 1.3 Data flow

```
 .prp / .rpk archive
        │  unpack
        ▼
 project.json     tree structure (authoritative for layout)
 baseline.prp     the source archive itself (single pristine baseline)
 data/0/26/32/..  leaf bytes, directory tree mirrors the archive tree
 edit/**          editable projections of those leaf bytes
 state.json       asset -> {leaf path, kind, source CRC} (the sync gate)
        │  GUI edits (character inspector, viewport, etc.)
        ▼  sync: crc32(asset) != source_crc32 -> reencode leaf from baseline.prp
 data/0/26/32/..  (updated leaf bytes)
        │  pack: project.json tree + data/**/*.bin
        ▼
 .prp archive  (byte-exact: 248/248 byte-identical roundtrips)
```

- `unpack` copies the source archive once to `baseline.prp` (or `baseline.omp`).
  There is no per-chunk baseline folder; leaf bytes are recovered from the
  archive by the same traversal order that named the `chunk_NNNN_*` files.
- `pack` preserves the original footer (including `hash2`, §3.5), which is why the
  roundtrip is byte-exact.
- Verified sweep: **248/248** archives byte-identical after `unpack → pack → SHA256`
  (results in `E:\Temp\TREOVL_rt_all`, §7.12).

### 1.3.1 State ownership at a glance

A `.prp`/`.psp` is **a tree, not a virtual filesystem**. There is no VFS in
TREOVL. Its physical layout is:

```
[ HEADER 176 B ][ PAYLOAD = recursive container tree ][ FOOTER 16 B (optional) ]
```

The payload **is** the root container. Every container holds a small table of
`(id, offset)` entries followed by its children's bytes concatenated in offset
order. **There are no length fields**: an element's length is the difference to
the next offset, and the last element runs to the end of the buffer. This same
table format is reused inside typed containers.

Three distinct concepts are easy to confuse:

| Term | Meaning |
|---|---|
| container node | part of the archive tree; `(id, offset)` TOC. A leading `01 01 00` is not a magic signature: it is an ordinary one-entry list header (`type 1`, entry `(1, 0)`) and must be parsed as a level, not skipped |
| chunk file | a **leaf** of that tree saved as `data/<leaf_path>/chunk_NNNN_id0xXX.bin`, e.g. `data/0/26/32/chunk_0657_id0x20.bin` (`NNNN` = 1-based traversal order, `XX` = the id in the parent TOC) |
| typed container | a **payload format** inside a leaf: `u32 type_id` + another TOC, e.g. `0x00410002` VS / `0x00410003` PS shader with sub-element 61 = bytecode |

A shader leaf therefore looks like: `root(0) -> container 26 -> leaf 32 ->
chunk_0657_id0x20.bin`, whose bytes are
`type_id 0x00410002 + elements 20/21/61/66/62/67/19/1`, with element 1 a
nested TOC holding the 996-byte bytecode in sub-element 61.

Owner of each fact in a project directory — **one fact, one home**:

| Path | Role | Read by pack? |
|---|---|---|
| `project.json` | tree structure, ids, order, magic flags, header/footer | **yes** — authoritative |
| `data/**/*.bin` | leaf bytes, nested exactly like the archive tree | **yes** — authoritative |
| `baseline.prp` / `baseline.omp` | pristine source archive | indirectly, via sync/revert |
| `edit/**` | human-editable projections of leaf bytes | only via `state.json` |
| `state.json` | `asset path -> {leaf_path, nested leaf file, kind, source_crc32, is_modified}` | **yes** — sync gate |
| `.treovl/derived/**` | tag trees, schema dumps, validation report | **no** — disposable, `--diagnostics` only |

`pack` never reads `edit/**` directly. It walks `project.json`, runs sync
(which reencodes changed assets from `baseline.prp` into `data/`), then
serializes the tree plus the leaf bytes. Deleting `state.json` makes edits in
`edit/` silently inert; editing a chunk directly always affects the output.

Each `state.json` entry carries `leaf_path`, the slash-joined node ids from the
root, e.g. `0/26/32` for the shader above. It is computed by the same
`collect_leaves()` walk that names the chunk files, and it **is** the directory
path under `data/` — `data/0/26/32/chunk_0657_id0x20.bin`. `chunk_rel_path`
stores the same full path. Consumers that used to scan `data/` flat now use
`baseline::data_chunk_files()` (recursive) or `baseline::data_path_of(name)`.
`import_shader` resolves the owning asset by `leaf_path` first and falls back
to the filename; the GUI asset list includes `leaf_path` in its search token.

Two endian fields remain deliberately distinct: `header.endian` is the byte
order of the header fields, `project.endian` the byte order of payload and
footer. They normally agree; the footer is allowed to override the header.

**2026-11-22 workspace simplification (Phase 1).** The old layout duplicated
every leaf into `chunks_vanilla/`, kept a dotted `.asset_cache.json`, and wrote
`tag_trees/`, `schema/` and `validation_report.json` into the project root as
if they were authoritative. All of that is gone: unpack writes one
`baseline.prp`, `state.json` is the only sync index, and derived dumps live in
`.treovl/derived/` behind the CLI `--diagnostics` flag. No legacy read paths
were kept. Re-verified after the change: `TutorialMessages.prp` and
`System.psp` unpack→pack are byte-identical; a material edit reaches the packed
chunk; `import_shader` still survives pack; `clean-rebuild` and `revert` work
from `baseline.prp`.

**2026-11-22 structural linkage (Phase 2).** The workspace directories are now
named by role: `chunks/` -> `data/`, `assets/` -> `edit/`. `state.json` entries
gained `leaf_path`, the structural path of the owning leaf in the archive tree.
No legacy names are read. Re-verified: byte-identical roundtrips for both
`TutorialMessages.prp` and `System.psp`, material edit reaches the packed chunk,
`import_shader` edit survives pack, `clean-rebuild`/`revert`/`--diagnostics` all
work with the new paths.

**2026-11-22 nested tree mirror (Phase 2b).** `data/` is no longer flat: each
leaf now lives at `data/<leaf_path>/chunk_NNNN_id0xXX.bin`, so the working tree
on disk is a 1:1 mirror of the archive tree (the other two layers being
`project.json` for structure and `baseline.prp` for pristine bytes). All flat
`read_dir("data")` scans were replaced by `baseline::data_chunk_files()` and
`baseline::data_path_of()`. Re-verified: byte-identical roundtrips for
`TutorialMessages.prp` and `System.psp`, material edit reaches the nested chunk,
`import_shader` survives pack, `clean-rebuild` and `revert` resolve nested
paths.

**2026-11-22 native container editor (Phase 3).** A third GUI tab, *Native
Editor*, works on leaves directly with no JSON projection. Its left pane is a
flattened `PrpNode` tree read from `project.json` (containers and leaves with
depth indentation); selecting a leaf calls
`native_edit::open_leaf(project_dir, "data/0/26/32/chunk_0657_id0x20.bin")`.
The right pane shows the decoded element table (tag id, payload size, first
bytes as hex), an editable hex field for the selected element and a second
field for the entire leaf. "Apply element" rebuilds the container via
`native_edit::save_leaf()`; "Apply whole leaf" calls `write_leaf_bytes()`;
"Restore element" reloads one tag from the original bytes. All three mark the
owning `state.json` entry as native via `sync::mark_leaf_custom()`, so the next
`pack` keeps the edit instead of rebuilding from `baseline.prp`. The commands
are `NativeCmd::{RefreshTree, FilterTree, SelectTreeRow, SelectElement,
ApplyElement, RestoreElement, ApplyLeaf}` dispatched through
`WorkerCommand::Native`.
Headless CLI `native_leaf dump|save <project> <chunk_rel_path> [edited.json]`
exercises the same core API. Verified: an element's length-prefixed string was
changed from `Back menu` to `Back menu EDITED` through `native_leaf save`,
packed and re-unpacked with the edit intact; unmodified roundtrips remain
byte-identical.

**Readable tree without a second source of truth.** The numeric `data/`
directory tree is faithful to the archive but unreadable (1983 folders in
`System.psp`). No index file is written: labels are derived on demand by
`embedded_name_hint()` (length-prefixed strings inside the chunk), falling back
to the asset path in `state.json` and then `sniff_asset()`. The CLI
`chunk_tree <project_dir> [filter]` prints the hierarchy with those labels,
sizes and `[MOD]` flags, pruning branches that do not match; e.g. `chunk_tree
... "VS\Metal"` shows only the two Metal shaders and their ancestors. The Native
Editor tree uses the same labels and has a live filter field. Both work on
`project.json` + `state.json` + chunk bytes that already exist, so nothing can
drift out of sync.

### 1.4 Game-version policy: tag, do not fork

Overlord I and II share the container engine. TREOVL keeps **one codebase** and tags
the game instead of splitting crates:

- `engine::container::header::GameVersion` is derived from the PRP header:
  `major = 6, minor = 0x46 (70)` → `Overlord1`; `major = 6, minor = 0x6A4 (1700)` →
  `Overlord2`; anything else → `Unknown`.
  **Caveat (2026-11-21):** all **223** `.prp` files in `Overlord II\Resources`
  actually carry `major=6, minor=0x46` — the same as Overlord I — so this check
  tags O2 archives as `overlord1`. The `0x6A4 (1700)` value belongs to the FaceFX
  `.fxe` header (§6.6), not the PRP container.
- **Fixed:** after smart-asset export, `unpack` calls
  `GameVersion::from_extracted_dir()`, which reads the version from
  `edit/facefx/*.fxe` (`FACE` + u32: **1700 = Overlord I**, **1720 = Overlord II**;
  verified on 3 O1 and 24 O2 archives). The header value remains only a fallback
  when no FXE exists. End-to-end verified: `Char Empire - Regular.prp` →
- The shipped `System.psp` shader package is `7.70` (`major = 7`), unlike the
  `6.70` level/character PRPs in the same install.
- **Engine runtime shader compilation (REA, `Overlord.exe.unpacked.exe`,
  sha256 `f73684ae...`):** the executable imports `D3DX9_29.DLL::D3DXCompileShader`
  and calls it from `FUN_0046dc80` with `vs_2_0`/`ps_2_0` and defines
  `NUMEXTRAFILTERSAMPLES=4`, `USEFILTERNOISE=0`. HLSL source is read from a
  virtual method at device vtable offset `0x8c`. The chunks `VSTypes`, `VSProc`,
  `PSTypes`, `PSProc` (type `0x004100BB`, tags 20 `[SHADERS]IS\N`) contain raw
  HLSL text, confirmed in `chunk_0658_id0x21.bin`: `struct TDirection ...`.
  The engine also calls `D3DXCompileShader` from `FUN_004124f0` for two built-in
  shaders. There is no `RPK\0` literal in the executable: package parsing is
  positional. The RPK loader `FUN_00415f00` references `System Content1.rpk`,
  `System Content2.rpk`, `Interface.rpk`, `TutorialMessages.rpk`, `PC Pack.rpk`.
  End-to-end verified: `Char Empire - Regular.prp` →
  `"overlord2"`, `Character Beetle.prp` → `"overlord1"`.
- `unpack` writes `"game": "overlord1" | "overlord2" | "unknown"` into
  `project.json` (`ProjectManifest::game`, `#[serde(default)]` so old manifests
  still load) and prints the game in the extraction log.
- Game-specific knowledge stays **explicitly named**:
  - `field_schema::OVERLORD1_COMBAT_FIELDS` — 49 fields, struct-word indices.
  - `field_schema::OVERLORD1_MATERIAL_FIELDS` — 6 fields, byte offsets.
  - These are Overlord I only; the generic schema/type-id tables are Overlord II.
- Future game-specific parsers (e.g. Overlord I sockets) must be added as separate
  functions selected by the `game` tag, not as branches scattered through shared code.

---

## 2. Quick start

### 2.1 Build / run / test

```bat
cargo build --release
cargo run --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Both `cargo test --workspace` and `cargo clippy -D warnings` are green (exit 0).
The GUI needs Dear ImGui/WGPU 31; the CLI works without the GUI via `target\release\TREOVL.exe <command>`.

### 2.2 CLI commands

Command names are the kebab-case forms of the clap `Commands` enum in
`crates/treovl-cli/src/lib.rs`. The commands referenced throughout this document:

| Command | Arguments | Purpose |
|---|---|---|
| `unpack` | `<archive> <out_dir>` | Extract `.prp`/`.pvp`/`.psp`/`.rpk` into a project folder and populate smart assets |
| `pack` | `<project_dir> <out_archive> [-c LEVEL]` | Sync and pack a project back into an archive; compression 0=store (default), 1, 6, 9 |
| `sync` | `<project_dir>` | Rebuild `data/` from edited `edit/` using `baseline.prp` |
| `validate` | `<path>` | Validate typed-container structure (roundtrip, coverage, unknown tags) |
| `cross-validate` | `<dir>` | Compare tag type signatures across many chunks |
| `dump-tag-tree` | `<chunk> [out] [--full]` | Dump raw tag tree (offset/tag/type/raw bytes) |
| `dump-schema` | `<chunk> [out]` | Dump schema-driven parsed value tree as JSON |
| `dump-face-bones` | `<file> [offset]` | Extract a FaceFX master-bone list; offset is hex (`0x...`) or decimal |
| `split-face-fx-dump` | `<dump.json> [out_dir] [--keep-full]` | Split a monolithic FaceFX dump into one `*.facefx.json` per clip |

Related maintenance commands: `clean-rebuild`, `revert`, `export-assets`. Asset
conversion commands include `export-glb`/`import-glb`, `export-obj`/`import-obj`,
`export-terrain-glb`/`import-terrain-glb`, `export-collision-glb`/`import-collision-glb`,
`export-level-glb`/`assemble-level`, `export-anim`/`export-anim-json`/`inspect-anim`,
`inspect-map`, `inspect-library`, `inspect-voice`/`export-voice`/`extract-voice-samples`,
`export-localization`, `inspect-spf`/`export-spf`/`import-spf`,
`export-dta`/`import-dta`/`inspect-dta`,
`inspect-lua`/`disasm-lua`, `export-dds`/`import-dds`, `export-shader`,
`create-patch`/`apply-patch`.

`inspect-spf <file>` prints every quest in `System_Quests.spf`; `export-spf <file>
<out.json>` writes the full archive (names, localization keys, stage, embedded Lua
source lines and bytecode) as JSON. The parser lives in
`engine/assets/logic/spf.rs` and `SpfArchive::rebuild()` is byte-exact.

`dump-face-bones` parses via `parse_facefx_master_bones()` and emits JSON with
`file`, `offset`, `bone_count`, and per-bone `name`, `bone_id`, `parent`,
`translation`.

### 2.3 FaceFX dump helper (binary target)

`facefx_dump` is a **binary target** at `src/bin/facefx_dump.rs` (not an example).
Build it with `--bin`:

```bat
cargo build --release --bin facefx_dump --target i686-pc-windows-msvc
target\i686-pc-windows-msvc\release\facefx_dump.exe ^
    "E:\Games\SteamLibrary\steamapps\common\Overlord II\FaceFXDLL.dll" ^
    assets\facefx\chunk_0063_id0x0_face.fxe ^
    assets\facefx\minionmaster.fxe ^
    assets\facefx\minionmaster.facefx.json 30
```

Arguments: runtime DLL, face graph, animation set, output file, sampling rate
(30 — the game's playback rate), optional clip limit, optional name filter. The
32-bit target is required because the runtime DLL is 32-bit (§6.3).

**Splitting large dumps.** A full character dump is ~96 MB / 389 clips
(`minionmaster.facefx.json`). The GUI's "Generate FaceFX Dumps" action now splits it
automatically; for an existing dump use:

```bat
TREOVL split-face-fx-dump assets\facefx\minionmaster.facefx.json
```

`split_animation_set()` (`media/facefx_animation.rs`) writes
`<rig>__NNN_<clip>.facefx.json` — each file keeps `version`, `actor_file`, `rig_name`
and all 29 `bones`, with exactly one clip, so it is a valid standalone animation set.
The monolithic file is renamed to `*.facefx.full` (`full` is not `.json`, so the clip
discoverer skips it); `--keep-full` keeps the original in place. Combined size grows
slightly (~98 MB) because the 29-bone header is duplicated in each file, but no clip
is lost and each animation can be inspected or replaced independently.

---

## 3. PRP/RPK format

### 3.1 File layout

```
[ HEADER 176 bytes ][ PAYLOAD — recursive container tree ][ FOOTER 16 bytes ]
```

The binary structure is fully understood; no further binary-format parsing research
is needed. Leaf containers are written as `chunk_XXXX_id0xXX.bin`.

### 3.2 Header (176 bytes)

```text
magic[4]          "RPK\0"
major_version u16
minor_version u16
file_id       u32
data_size     u32
pack_name[160]
```

Raw byte constants also observed in the binary:

```text
DEADBEEF little-endian  ef be ad de   (footer magic 1)
FEEDDEAF little-endian  ad de ed fe   (footer magic 2)
DEADBEEF big-endian     de ad be ef
FEEDDEAF big-endian     fe ed de af
```

### 3.3 Payload

The payload is a recursive tree of containers. A container consists of a **TOC**
followed by data at relative offsets:

- **TOC control byte** = `small_count | (0x80 if any large entries)`.
  A small entry is `id u8 + offset u8`; a large entry is `id u32 + offset u32`
  (**no size field** — the earlier "large carries size" note was wrong).
  `table_size = small*2 + large*8`; entries must be sorted by offset and the
  first offset must be ≤ 64. The serializer emits a small entry only when
  `id ≤ 255 && offset ≤ 255`. Endianness is inferred when bit `0x80` is set and
  the LE count is > 10000 while the BE count is < 10000
  (`engine/format/container.rs:24-139,179-222`).
- Two element kinds:
  1. **Chunk element** — `(tag u32, bytes)`, parsed in `schema_fields` /
     `semantic_view` (§4).
  2. **Typed container** — a 4-byte `type_id` (virtual C++ class id, e.g.
     `0x00464003` = Actor) followed by an inner TOC of the same shape.

`type_id → parser` dispatch in the game goes through `FUN_00665780` (full table),
`FUN_00582350` (AI actions) and `FUN_0056a5d0` (UI screens) — §7.4.

### 3.4 Footer (16 bytes)

```text
offset  size  field
0       4     0xDEADBEEF   magic1
4       4     0xFEEDDEAF   magic2
8       4     original_crc32
12      4     hash2
```

Magic handling code: `0x448168` / `0x448251`; `FUN_0087C45E` near the `DEADBEEF`
XORs is only a signed-division helper, not the hash. The `hash2` field's
provenance and the writer/reader analysis are in **§3.5** (see also §8.3).

### 3.5 Footer `hash2` — formula still unknown

**2026-11-21 REA update (unpacked Overlord.exe).** The footer writer
`FUN_004481b0` calls `FUN_00447dc0(&local_2c, 1, …)` — a reflected CRC32 over a
lookup table at `0xA5D368` — then builds a 16-byte stack buffer and writes it with
`FUN_004488b0` (a thin `WriteFile` wrapper):

```text
local_20 = 0xDEADBEEF   (magic1)
local_1c = 0xFEEDDEAF   (magic2)
local_18 = local_2c     (original_crc32)
local_14 = /* never assigned in the decompiled function */   <- hash2
```

The footer reader `FUN_00448140` checks **only** the two magics (`DAT_deadbeef`
and `-0x1122151 == 0xFEEDEEAF`) and returns 0; it never validates `hash2`. This
explains both observations: no CRC formula matches `hash2`, and packing can
preserve it verbatim without any problem. A real PRP footer is
`DEADBEEF FEEDDEAF 2891C921 0000010C`.

- Overlord does **not** recompute `hash2` when packing — it preserves the original
  footer value (`pack → unpack → pack` is byte-identical). The formula lives in the
  original game packer, which is not present (the game only copies the value).
- Empirical candidates, all different from `hash2`: `crc32(header)`,
  `crc32(payload)`, `crc32(magic)`, `crc32(pack_name)`, `crc32(crc)`,
  `crc32(crc + DEADBEEF)`, `crc32(file)` variants.
- Observed values:
  - `0x10c` (268) — Character Archie, Human Standard [Shared], plus 166 other
    archives (168 total). Archibald and Human Standard [Shared] share `0x10c`
    despite different pack names and CRCs.
  - `0x110` (272) — `Exp - System` and others (~78).
  - `0x7c809b8b` — Interface Patch, Interface, System Content1, System Content2,
    TutorialMessages (the five system archives).
- Status: **not identified**. It does not block TREOVL because packing preserves it.
- Related checksum facts from source: `original_crc32` is the **bitwise
  complement** of CRC32 (`!crc32`, `engine/format/crc.rs:5-13`); the sync cache
  uses plain CRC32. DTA files hardcode `hash2 = 0x0012FD34` ("Default Triumph
  package hash"), `DTA_HEADER_SIZE = 48`, `DEFAULT_CHUNK_SIZE = 2048`
  (`assets/world/dta.rs`). **Verified on a real file**: for
  `Character Minion Master.prp`, footer `original_crc = 0x2891C921` equals
  `!crc32(payload)` (`payload = file[..len-16]`). When an archive has no valid footer, `footer_hash2`
  defaults to `0x7C809B8B` (`container/project.rs:69`). Files starting with
  `OMP` are routed to the level-project unpack path; `pack` detects OMP by
  magic or by the manifest's `omp_header`.

### 3.6 Type IDs and version tags

- `type_id` in a chunk header is a game class identifier (§7.2). Several ids belong
  to the same family, which is why different `type_id_hex` values can yield nearly
  identical container structures.
- The shader include library is stored as four HLSL-source chunks of type
  `0x004100BB` with `[SHADERS]IS\N` addresses: `VSTypes` (`chunk_0658_id0x21`,
  tag 21), `VSProc` (`chunk_0660_id0x23`, tag 50), `PSTypes` (`chunk_0691_id0x42`)
  and `PSProc` (`chunk_0709_id0x54`). Verified contents:
  - `VSTypes` defines `TDirectionalLight { float3 Dir; float4 Color; }`,
    `TPointLight { float4 Color; float3 Pos; float4 Att; }` and `TShadowInfo`
    with `SettingsA.x = FadeStart`, `.y = FadeRange`, `.z = ShadowStrength`,
    `.w = ShadowBias`; macros `siFADE_START`, `siFADE_RANGE`,
    `siSHADOW_STRENGTH`, `siSHADOW_BIAS_Z` map onto those fields.
  - `VSProc` defines `DoDirectionalLight`, `DoPointLight`, `CalcAttenuation`,
    `DoPointLightPP`, `GenerateShadowBlendValue`, `GenerateShadowBias` and
    `TransformToTangentSpace`. The original shadow-bias formula is
    `Bias = clamp((Bias-0.6)/0.4,0,1); return Bias*0.02+0.002;`.
  - `PSProc` defines saturating variants of the light helpers plus
    `ColumnMatrixTransform`.
  The engine passes this source to `D3DXCompileShader` at runtime (§1.4), which
  is why the SM2 register bindings are conventional and why the shader source
  lives inside the archive rather than in the executable.
- **Runtime resource resolution of tag20 addresses (REA, `Overlord.exe.unpacked.exe`):**
  the `[CATEGORY]GROUP\INDEX` string is used directly as a lookup key.
  `FUN_0044cf70(char *addr)` walks a registry backwards with `stricmp` and
  returns an integer index:
  ```c
  for (i = count-1; i >= 0; i--)
      if (!stricmp(entries[i]->name, addr)) return i;
  ```
  Callers (13 incoming refs) then dereference `*(void**)(*(int*)(registry+8) + i*4)`
  and log `"Not Found:"` + the address on failure before aborting. Verified
  call sites: `FUN_00461b30` pushes `[SYSTEM]TX\17` at `0x461c0d` before calling
  `FUN_0044cf70`; `FUN_00526130` resolves `[INTERFACE]IMG\103`;
  `FUN_0061b410` resolves `[SYSTEM]TX\20`. 17 literal addresses exist in the
  executable, with categories `[PACK]` (7), `[SYSTEM]` (3), `[INTERFACE]` (2),
  `[INTERFACE]RH` (1), `[PARTICLES]` (1), `[UNUSED]` (2), `[OLD]` (1).
  Numeric categories such as `[15]` and `[SHADERS]` are built at runtime and do
  not appear as literals. This closes the question of how `[15]0\1` resolves:
  it is a **case-insensitive linear string lookup**, not numeric or hashed.
  Consequently a human-readable export should preserve the tag20 string as
  the canonical resource key; the numeric leaf path is only the storage layout.
- **Unnamed leaves are fields, not junk.** Of 1985 leaves, 1798 expose a direct
  tag20/tag21 name. The remaining 187 split into:
  - **150** leaves that are fields inside a container whose sibling already has
    a name (e.g. container `0/60` holds `Resurrectable Minion - Blue Only` plus
    36 unnamed field leaves 19B/4B/1B; top sibling names also include
    `SYSTEM_RPK@ARMORY_DESCRIPTIONS@UPGRADE_ITEM_DESC` (43 fields),
    `System` (21), `Nuberia` (15), `Fire_Small_Outside` (13)). These should be
    named `<sibling-name>/field_<leaf_id>`.
  - **37** true orphans with no named sibling, in three groups:
    - 25 raw 4-byte floats under `0/66` (values 50.0, 0.3, 0.7, 1.5, 9.0, 40.0,
      6.0, 4.0, 15.0, 0.25, 30.0, 12.0, 1.0 ...): character physics/AI fields;
      the float value is self-documenting, name as `f32_<leaf_id>_<value>`.
    - 9 identical 19-byte typed containers type `0x24002103` under `0/81/51..59`,
      payload `03 21 00 24 04 28 08 AA AA AA 00 00 00 80 BF 00` (8x `0xAA`,
      `0xBF800000` = -1.0f): entity defaults / "unset" sentinels.
    - 3 coefficient tables under `0/81/48..50` (types `0x22002109/08/05`,
      55/49/31 bytes) with tag-offset pairs `04 23 08 24 0C 25 10 26 ...`:
      progressive detail-level curves.
  All 1985 leaves therefore have a meaningful name under a three-tier resolver:
  direct tag → sibling container → structural type/value. No leaf needs a
  bare `node_<id>.bin` fallback.
- Version tags: Overlord I = `6.70` (`minor = 0x46`); Overlord II = `6.1700`
  (`minor = 0x6A4`). `GameVersion` lives in `engine/container/header.rs`.
  The shipped `System.psp` shader package is `7.70` (`major = 7, minor = 70`);
  ordinary PRP level/character packages in the same install are `6.70`. The
  header version alone does not select the game: `GameVersion::from_extracted_dir`
  reads the `.fxe` version (`1700` = O1, `1720` = O2) from exported FaceFX data.
- Unpack writes the `game` tag into `project.json`; game-specific parsers are
  selected by that tag (§1.4).

---

## 4. v2 JSON format

### 4.1 Structure

Smart assets use `format_version: 2`. The JSON holds:

- a **schema tree** — the parsed chunk elements keyed by tag with `schema_fields`;
- a `type_name` for typed containers;
- a **`semantic_view`** — grouped, human-meaningful fields. Groups used so far
  include `identity`, `model_binding`, and `attachments.socket_offsets`.

Example (abridged):

```json
{
  "format_version": 2,
  "type_name": "TREActor",
  "semantic_view": {
    "identity": { "character_name": "Archie", "resource_tag": "..." },
    "model_binding": { "model": "...", "tag": 30 },
    "attachments": { "socket_offsets": [] }
  },
  "schema_fields": { "...": "..." }
}
```

### 4.2 v1 compatibility

v1 fields are retained for **import compatibility** only. In particular, the
top-level fields of `CharacterActorJson` are kept for import/compat; they are no
longer duplicated by the export path (§8.1).

### 4.3 Field helpers

In `crates/treovl-core/src/engine/assets/codec.rs`:

| Helper | Direction | Reads / writes |
|---|---|---|
| `entity_fields_from_v2` | v2 → struct | `character_name`, `resource_tag`, `model_binding` from `semantic_view` (`identity` / `model_binding`) |
| `entity_fields_to_v2` | struct → v2 | writes `model_binding` (+ socket fields) back into `semantic_view` |
| `entity_socket_offsets_from_v2` | v2 → struct | `semantic_view.attachments.socket_offsets`, with v1 fallback in `entity.rs` |

The character inspector (`gui/worker/inspectors/entity.rs`) reads v2 only for the
identity fields.

**Generic v2 re-import rules** (`container/schema.rs:184-321`, `codec.rs:299-465`):
chunks are rebuilt byte-for-byte from `schema.children[]` using keys `tag_id`,
`large`, `raw` (hex). Only `semantic_view` edits whose field name appears in
`tag_for_field()` are applied: strings → length-prefixed, bools → one byte,
f32/u32 → four bytes. String/socket patches must be **equal length** to keep
the 248/248 roundtrip invariant. Type id resolution order:
`_engine_metadata.type_id_hex` → top-level `type_id` → `type_id_hex`.
Export additionally emits `tag_%02X` keys, `missing_inferred_blocks`,
`texture_slots`, `raw_flags.meanings` and `schema`.

`tag_for_field()` is an explicit editable-field whitelist, e.g. actor
`character_name→21`, `entity_handle→22`, `threat_level→100`,
`is_elite_or_boss→101`; projectile `damage_per_sec→250`, `inner_radius→253`,
`outer_radius→254`. `scalar_preference_for_property()` also marks tags
`70, 108, 111, 112, 115` as u32 (in addition to f32 tags `80..93/250..254`).
Not every field shown in JSON is editable.

### 4.4 GUI save path

`save_character_from_form` reads `form_char_name`, `form_char_tag` and `form_model_*`
from the form and applies `entity_fields_to_v2()` before saving, so name, tag and
model binding land in `semantic_view`. `on_apply_semantic_edits` (`assets.rs`) writes
`model_binding` and `socket_offsets` only to `semantic_view`. Roundtrip through
`entity_fields_from_v2` is covered by unit tests (2 tests).

`combat_attributes` / `actor_flags` cannot be migrated: no `semantic_view`
descriptors exist for them. `scalar_preference` yields tags `80..93` / `250..254`
as `f32`, but the field meanings are unknown (§8.2).

---

## 5. Asset pipeline

### 5.1 Export / import chain

```
chunk (*.bin)
  → sniffer          (detect asset type from type_id / byte patterns)
  → codec export/import
  → field_schema     (tag semantics with confidence: observed / inferred / unknown)
```

`raw_decode` has been removed from the main path (§8.1). Hex fields in exported
JSON are raw bytes; `type_id` and masks are decoded directly, `flags_hex` is
byte-encoded little-endian (§5.6).

`probe_material` requires a real typed container (at least 16 bytes and at
least one element). Previously its loose `data[1..3]` check matched bare
4-byte floats such as `0x40400000` (3.0f) in `System.psp`, producing seven
`Shader Material: export failed` errors during unpack; those chunks are now
correctly exported as `Parameter`. Guard test: `sniffer::tests::bare_float_is_not_a_material`.

### 5.2 Processors

Asset-specific processors handle meshes, skeletons, animations, characters,
textures, shaders, terrain, collisions, maps, UI screens, lighting sets (`.dta`),
and Lua bytecode. The CLI exposes the corresponding export/import/inspect commands
(§2.2).

`ObjectProcessor` writes `edit/objects/*.json`. Its skeleton used to be lost:
`export_object()` puts the 116 bones in `ExtractedObject::bones`, while
`ObjectEntityJson::bones` is skipped when empty, and the processor serialized the
entity directly. All JSON exports now go through
`object_json_with_bones()` (`object/export.rs`), which moves the bones into the
entity before serialization. `Minion master_chunk_0010_id0x0.json` was regenerated
and now contains all 116 bones (the matching `*_MASTER_RIG.glb` had them all along).

### 5.3 Validator and tag tree

- `validate_container` — structural validation of a single chunk.
- `build_tag_tree` / `tag_tree_dump` — raw tag tree (`dump-tag-tree`).
- `cross_validate` — signature conflicts across chunks (`cross-validate`).
- `parse_ui_screen_table` (`validator.rs:375`) builds `TagNode`s with context
  `"ui_screen_entry"` (§7.9).

**🧪 CONTROL — False positives fixed during the 2026-11-21 audit:**

- A short payload whose TOC parses to only empty elements is no longer classified
  `nested` (`validator.rs:classify_bytes`). `01 00 40 15` and `05 00 40 15` are both
  the scalar u32 `0x15400001`/`0x15400005` (VFX `trigger_flags`); previously the low
  byte alone decided between `nested` and `scalar4`, producing a bogus
  `cross-validate` conflict in type `0x00464003`. Now: **0 conflicts** on the project.
- `_engine_metadata.type_id` is a **hex string** in VFX JSON (`"0x00730034"`). Both
  `enrich_with_schema()` and the v2 re-import path now parse it; previously the
  former fell back to `parse_chunk_elements_as_values()` and wrote a 52-child schema
  with empty `raw` blocks, and the latter rebuilt the chunk without its type header.
  The two VFX JSONs were regenerated and now roundtrip **byte-exactly**.
- `dump-tag-tree` no longer underflows on nodes with more children than the display
  limit (§9 note).
- The `coverage` example now enriches Character/VFX exports with the v2 schema the
  real sync writes; its former GROWN/NEW reports were audit artifacts, not data loss.
  Final result: **58 chunks, 0 lost, 0 shrunk, 0 import errors**.

### 5.4 Rig discovery

`discover_all_project_rigs` scans `data/*.bin` and exposes rigs to the GUI. Order
is deliberate:

1. **Mesh (body) rigs first.**
2. **FaceFX master rigs last**, as separate `FaceFX Master Rig [...]` entries.

This keeps the GUI's default `current_rig_index = 0` on a body/mesh rig, which is
required for Composite Full (body + cloth + face + attachments) and root motion.

**Classification and dedup.** A run of 144-byte records is classified by its names:

- A plausible FaceFX run has ≥5 face-marker names (`Lips`, `Jaw`, `Wink`, `Eye_`,
  …) and all names are ASCII identifiers. Garbage records named `D"` / `@#` are
  rejected.
- A run with ≥3 body-marker names (`Root`, `Back_Low`, `R_Shoulder`, …) is a
  body/master skeleton, never a face rig.
- Two rigs are the same skeleton when their sizes differ by ≤10% and ≥80% of the
  smaller one's names occur in the larger one. This drops the duplicate
  "115-bone FaceFX Master Rig" that was really `Minion master` (116 bones) read
  from the second record.

On `Resources\Character Minion Master.prp` this leaves exactly two rigs:
`Embedded Mesh Rig (56 bones)` and `Minion master [chunk_0010_id0x0] (116 bones)`.

**Composite palette.** A composite assembly has separate body, cloth and face
submeshes with different bone sets. The palette must be the rig that covers **all**
of them — the character's master skeleton. Measured coverage on the project above:

| palette | body (48) | cloth (56) | face (45) |
|---|---|---|---|
| embedded (56) | 15 | 56 | 15 |
| master (116) | 47 | 55 | 44 |

`toggle_composite_view` therefore auto-selects the best-coverage rig (and refreshes
its clip list), and `render.rs` keeps that rig as the palette even if a poorly
covering rig is selected manually. Without this, most submesh joints fall back to
unrelated palette slots and the mesh distorts.

**Root motion.** The viewport toggle is wired through
`compute_skinning_matrices(..., root_motion)` with the **UI convention**: **OFF** lets
the clip drive the root so the character travels through the scene; **ON** pins the
root to its rest translation so the animation plays in place. (This is the inverse of
the engine-side "root motion extraction" wording.) The skinning matrix is
`animated_global × inverse_bind`, so its translation is the displacement from the
rest pose, not the absolute world position.

**Fixed camera:** both the GUI projection and `RenderOptions.bounds_min/max` now use
**rest** bounds (`cam.target` / unskinned `rest_positions`). Deriving the camera from
skinned bounds each frame made it chase the root, hiding root motion and making the
character appear to float while the world slid by.

**Verified on `Idle_Count`**: every non-root translation key is *absolute* and equals
the master skeleton's rest translation (e.g. `Head` `(0.071, 0, -0.120)`), so the
root-only translation policy loses nothing. Only `Root` differs from its rest
`(0, 0.81, -0.144)` with the clip's `(0, 0.737, -0.088)` — that delta *is* the root
motion. Skin matrices stayed finite with `max|elem| ≈ 1.4`, confirming the "geometry
explodes" symptom came from the bogus rigs, not from the skinning math.

### 5.4.1 FaceFX Together (body + face at once)

The `play_facefx_with_body` toggle merges the selected body and face clips:

- `select_animation` / `select_facefx_animation` **preserve** the other clip while the
  toggle is on; previously each cleared the other, so both were never active and
  "Together" did nothing. Toggling off clears the face clip when a body clip exists.
- The toggle redraws the viewport immediately.
- `merge_clips()` combines a body clip (absolute translations) with a FaceFX clip
  (offsets from rest). `BoneTrack.offset_to_rest` (`#[serde(default)]`) carries the
  per-track convention so one clip can hold both. For shared bones, only **facial
  expression bones** (`Jaw`, `Lips*`, `Eye*`, `Wink*`, `Squint*`, `Eyebrow*`, `Nostril`,
  `Mouth*`, `Sideburn*`) take the FaceFX rotation; body-chain bones keep theirs.
  `Back_High_Attach` is a FaceFX attach point that also lives in the master skeleton —
  using its FaceFX rotation twists the whole head/neck chain (confirmed by screenshots),
  so the body value is kept. Body absolute translations (root motion) always stay;
  **2026-11-22:** `Head25` was also in the facial list but is the head-chain bone in
  the body skeleton — FaceFX animates it in face-rig space with nonzero rotation in
  every key, so overriding the body rotation twisted the head. Removed from
  `is_face_feature_bone`; regression test added.
  face-only bones are appended verbatim.

### 5.5 Face-master-bone parser and `dump-face-bones`

- `animation::parse_facefx_master_bones()` scans for an **unaligned run of ≥8
  144-byte records** with ASCII face-bone names and finite transforms.
- On `Resources\Character Minion Master.prp` the blob at file offset **`0x3ca9`**
  yields **29 face bones** (§6.13).
- `bone::is_face_master_bone_blob()` makes `try_parse_bones()` silently skip
  face-rig blobs. Markers: `Lips`, `Jaw`, `Wink`, `Squint`, `Eyebrow`, `Eye_`,
  `Back_High_Attach`, … After this change unpacking the prp no longer prints
  `try_parse_bones: 43/50 invalid bone records; rejecting container`.
- CLI: `TREOVL dump-face-bones <prp> 0x3ca9` (JSON).

### 5.6 Raw hex normalization

Hex fields are raw bytes, not encrypted data. `src/engine/assets/raw_decode.rs`
performs structural normalization, not semantic interpretation.

| `DecodedRaw.kind` | Meaning |
|---|---|
| `byte` | One byte; value in `byte`. |
| `scalar` | Four bytes; both `u32` and `f32` candidates; `preferred = ambiguous` without field context. |
| `ascii` | Plain or length-prefixed ASCII string; value in `ascii`. |
| `tlv` | Strict Triumph container; `tlv_count` equals the number of `elements`. |
| `words` | Raw 4-byte groups without valid TLV structure. |
| `unknown` | Too short or unrecognized. |

Mechanical views (`u32s`, `f32s`, `words`, `nested`) remain for compatibility and
are also grouped under `mechanical`.

Strict TLV rules — a blob is TLV only when:

- the declared count from the control byte equals `elements.len()`;
- all element offsets are inside the payload;
- all elements together consume the whole payload;
- recursion is limited to depth 4.

Length-prefixed strings inside an element decode as `kind = ascii`, e.g.
`0A0000005B31363032305D305C30` → `[16020]0\0`.

Known ambiguity: `00000040` can be `u32 1073741824` or `f32 2.0`; `01010000` can
be flags or a one-element TLV. Without the owning field there is no safe choice,
so both candidates are reported and no guess is made.

### 5.7 Mod manager

A mod is a folder that mirrors the project root:

```
mods/<mod_id>/
  manifest.json
  overlay/
    data/chunk_XXXX_id0xY.bin
    edit/textures/...
```

`manifest.json` fields: `id`, `name`, `version`, `author`, `description`,
`touched_files` (used by revert), `dependencies`. `overlay/` mirrors the project
root; applying copies every overlay file into the project.

GUI actions:

- **Apply Mod…** — select `mods` folder, project folder, then mod folder.
- **Revert Mod…** — same selection; restores files from `baseline.prp` or removes
  overlay-created files.
- **Apply Mod Profile…** — applies `mods_profile.json` (ordered `mods` list).
- **Package Mod…** — zstd-compresses `manifest.json` + `overlay/` into one file.
- **Install Mod Package…** — unpacks a zstd package into the project.
- **Mass Unpack (folder)…** — unpacks all `.prp` files in a folder.

Applied mods are recorded in `<project>/.applied_mods.json`; profiles in
`<project>/mods_profile.json`.

Limits: no virtual filesystem (mods modify unpacked project files directly);
revert is best-effort via `touched_files` + `baseline.prp`; load order exists
only through profiles and there is no conflict resolution.

### 5.8 Binary asset conventions recorded in source

These are implementation facts from `treovl-core` that complement §3–§5.
**Provenance:** they come from reading shipped Rust code and its comments; only
some were independently reproduced against real files. In particular the 8LD
XOR key is inherited from the standalone tool's comment (not re-derived here),
and the sniffer/validator tables are code constants, not empirical surveys.
Treat them as "what the code does", not as independently proven game behavior.

- **8LD level logic** (`assets/logic/m8ld.rs`): repeating 7-byte XOR key
  `[0x4F,0x4E,0xE2,0x99,0xA5,0x4D,0x38]` (recovered from CDPR's O2Tools.exe),
  key index = `seed % 7`; byte 4 of the file is the one-byte seed (default
  `0x91`, resolved from `.meta.json` → old file byte → default). Markers:
  `A7 A8 47 18` / `72 CD DD C4`. Losing the seed changes the whole stream.
- **Mesh bone palette** (`assets/mesh/palette.rs`): records are 160 bytes —
  name[32], 16-f32 column-major matrix @32, scale @96, translation @108,
  quaternion @120, **skin index** @136 (`-1` = unskinned), first-child @140,
  parent @144, aux flags @148, bone id @152. Palette lives in element 13 →
  element 22 of the mesh container. `palette_to_bones()` reorders records so
  skinned bones come first in skin-index order, appends unskinned ancestors,
  remaps parent indices and inserts placeholder identity bones for missing
  slots — vertex joint indices address this reordered array directly.
- **Mesh vertex formats** (`assets/mesh/packing.rs`, `fvf.rs`): FVF semantic is
  `(desc>>16)&0xFF` (1 position, 4 normal, 5 UV, 6 color, 9 tangent quat,
  10 weights, 11 indices) and flags `(desc>>24)&0xFF` → byte size 8/12/16/1/4.
  Strides **53/54** have a hardcoded layout (3-byte joints, 2 quantized u8
  weights, tangent quat, +1 pad byte for 54). 32-bit indices are used when
  `max_idx > 0xFFFF || pos_count > 0xFFFF` (flag byte 1 vs 0). Mesh elements:
  10 = indices, 11 = vertex buffer; info tags 20/21/22/23.
- **Coordinate systems** (`math.rs`, `gui/worker/render.rs`):
  `dx9_to_world(v) = (x, -z, y)` (meshes Z-up, world Y-up), but **skeleton
  chunks are already Y-up and must not be converted**. `MAX_SKIN_BONES = 256`
  because vertex joint indices are one byte; over-bone meshes are clamped.
- **Bind pose / skinning** (`assets/animation/rig.rs`, `kinematics.rs`): the
  stored 4×4 matrix is preferred if its rotation agrees with the quaternion
  within `1e-3`, otherwise the pose is rebuilt from quaternion+translation;
  matrix layout is auto-detected by voting row-major vs column-major.
  Bone-name matching strips all non-alphanumerics and lowercases (a renamed
  bone silently stays in rest pose). Root bones: `parent < 0` or names
  `root`/`bip01`. Skinning matrix = `animated_global × inverse_bind`, with
  quaternion sign flipped when `dot < 0` and bind-pose scale carried.
  FaceFX sets `offsets_to_rest_pose = true` to add curve translations to the
  rest translation instead.
- **Animation clip tags** (`assets/animation/clip.rs`): 20 = target rig,
  21 = name, 30 = frame rate (f32, only `0 < fps < 240`, default **15**),
  31 = duration as `u64` microseconds (default 1.0 s); bone-track tags
  22/24 = translation, 23/25 = rotation. Raw translation key = 16 bytes
  `{micros:u32, px,py,pz:f32}`.
- **Entity handles** (`assets/handle.rs`): two encodings — normal: high byte
  ASCII-alphanumeric domain tag, low 24 bits uid (`1..=0xFFFF`); inverted:
  high byte uid, low byte tag.
- **Validator policy** (`container/validator.rs`): explicit `known_tag` set
  (1, 19–23, 25, 28–33, 36–39, 41–49, 50, 52–54, 56, 70, 71, 74, 75, 77, 78,
  80–93, 98, 100, 102–115, 128, 146, 201–203, 250–254, 300–301); tags `0` and
  `0xFF` are padding/terminators; context `bone_tlv` allows `0x14..=0x19`,
  `array_entry` only `7`; a 16-byte slice with squared norm in `(0.25,4.0)`
  and `|norm−1| > 0.01` raises `quaternion_norm`; type ids must be ≥
  `0x00010000` with top byte 0 or 4.
- **Compression** (`container/builder.rs`, `utils/zlib.rs`): only chunks >128
  bytes that are not RIFF/WAV are compressed, and only when smaller; zlib
  detection validates CM=8, CINFO≤7, `FCHECK % 31 == 0`, FDICT=0.
- **Sniffer magics** (`format/magic.rs`, `assets/sniffer/probes.rs`): `TEX_*`
  (`3D 00 41 00`, `99 00 41 00`, `98 00 41 00`, `24 00 41 00`, …),
  `41 00 41 00` mesh geometry, `7E 00 00 04` terrain palette,
  `72/76/77/71 00 41 00` font/UI-slice/UI-state/UI-layout, `0B 01 41 00`
  event, `83 00 00 04` environment, `CRL\0`/`CPTX`, `M8LD`, `DDS `.
  Object families: `hi ∈ {0x004646,0x004621,0x004650}` (e.g. `0x00462107`
  point light, `0x00464181` minion gate); character `0x00463018/5B/0D`;
  projectile `0x00463063/65/28`. Sprite collections: `0x00410060`
  collection / `0x00410078` slice, `CRL\0` header 24 bytes.
- **Numeric safety** (`format/endian.rs`, `format/container.rs`): endianness is
  also detected from header bytes `[12..16]` (`data_size > 0x7FFF_FFFF` →
  Big); `parse_f32_safe` accepts only finite, non-subnormal values with
  `1e-4 ≤ |v| ≤ 500_000`; printable strings are ≤2048 bytes, ASCII 0x20–0x7E
  plus tab/CR/LF.

---

## 6. FaceFX

### 6.1 Concepts and files

Overlord characters carry a FaceFX rig: a face graph (rig, bones, phonemes,
compiled graph) plus an animation set of lip-sync clips.

| File | Size | Content |
|---|---|---|
| `edit/facefx/chunk_0063_id0x0_face.fxe` | 33 KB | face **graph** of the character, embedded in the character chunk (element 166) |
| `edit/facefx/minionmaster.fxe` | 1 MB | **animation set** of the actor, 389 lip-sync clips |

Both start with the same header:

```
FACE | version:u32 | app:string | project:string | u32 | u16 | top_level_count:u32
```

The face graph file holds tagged objects `FxMasterBoneList`, `FxNamedObject`,
`FxName`, `FxPhonemeMap`, `FxAnimGroup`, `FxLinkFnParameters`,
`FxCompiledFaceGraph`, `FxActor`, `FxObject`, `FxBone`. The animation set file
holds `FxObject`, `FxAnim`, `FxAnimSet`, `FxAnimCurve`, `FxAnimGroup`.

The objects form a tagged graph: each starts with a length-prefixed class name and
carries a flag word, payload size, child count and children. `FxLinkFnParameters`
carries the plain list of the rig.

### 6.2 What TREOVL reads natively

`media/facefx.rs::parse_face_rig_names()` reads the rig list without any external
library:

```
[0]  NewActor          <- the actor
[1]  Back_High_Attach  <- 29 bones of the face rig
[..] 4Eat, Earth, If    <- 157 phonemes of the lip sync
```

The bones use the same names as the mesh bone palette, so the two can be
cross-checked. For `chunk_0063_id0x0_face.fxe` and `polySurface21`, 25 of the 45
palette bones are FaceFX bones; the rest (head, hands, items) belong to the body
rig.

```bat
cargo run --example fxrig -- <fxe> [mesh.bin] [dump.json] [project]
```

### 6.3 Runtime DLL and FFX API

`bin/FaceFXDLL.dll` (Overlord II, 32-bit) exposes the old OC3 C API. Signatures
recovered with Ghidra (a decompiler script whose target list is preserved in §9.1):

```c
int   FFXInitialize(void);
int   FFXActorLoadFromFile(const char *file, void **actor);
int   FFXActorGetBoneCount(void *actor);
const char *FFXActorGetBoneName(void *actor, int index);
int   FFXActorGetAnimationCount(void *actor);
int   FFXAnimationSetLoadFromFile(const char *file, void **set);
int   FFXAnimationSetGetCount(void *set);
const char *FFXAnimationSetGetName(void *set, int index);
float FFXAnimationSetGetDuration(void *set, const char *name);
int   FFXActorMount(void *actor, void *set);
int   FFXActorCreateInstance(void *actor, void **instance);
int   FFXActorInstancePlayAnimation(void *instance, void *set, const char *name);
int   FFXActorInstanceBeginFrame(void *instance);
int   FFXActorInstanceTick(void *instance, float time, float clip_time);
int   FFXActorInstanceRetrieveBoneTransform(void *instance, int bone, float *matrix);
int   FFXActorInstanceEndFrame(void *instance);
```

Four non-obvious conventions:

- **stdcall.** Every export cleans its own arguments (`ret $0x4`, `$0x8`, `$0xc`);
  only `FFXInitialize` is cdecl (no args). Calling them as cdecl shifts the stack
  and yields plausible-but-wrong results.
- **`FFXActorInstancePlayAnimation` takes the animation set, not the actor.** The
  second argument is the set searched for the clip; the name is looked up inside it.
- **`FFXActorInstanceTick` takes absolute time *and* clip time.** Third argument is
  the clip time, second is game time. A constant third argument freezes the pose.
- **`FFXActorMount` refuses a set the actor already carries.** The face graph
  embeds its character's animation set, so re-mounting the same set returns `-1`;
  clips still play using the owned set.

`FFXActorInstanceRetrieveBoneTransform` writes the local bone transform into the
first eight floats: quaternion `(x, y, z, w)`, translation `(x, y, z)`, scale.

FXE parse chain in the DLL: `FFXActorLoadFromFile` @ `0x100015c0` →
`FUN_10015380(this, 0x60a4)` → `FUN_100023a0` → `FUN_100031f0` (FXE parse/validate);
`FUN_10009a40` loads from `FxArchiveStoreFileFast` (allocates 0x24 bytes, sets vtable
`OC3Ent::Face::FxArchiveStoreFileFast::vftable`).

**`facefx_dump` internals** (`src/bin/facefx_dump.rs`, binary target):

- Exports are resolved with `LoadLibraryA` + `GetProcAddress`; the helper first
  tries the undecorated name, then stdcall-decorated `_name@4`, `@8`, …, `@16`.
- CLI: `<dll> <actor.fxe> <set.fxe> <out.json> [fps] [max_clips] [filter]`;
  defaults: `fps = 30`, `max_clips = 0` (meaning unlimited), empty filter.
  The rest pose is captured **before** playing any clip; a `FFXActorMount`
  failure is tolerated when the actor already owns the set.
- Per clip: `BeginFrame → Tick(time, time) → RetrieveBoneTransform × bones →
  EndFrame` for every `step = 0..=ceil(duration × fps)`, with
  `time = step / fps`. Quaternion signs are aligned to the previous sample to
  avoid curve flips. Curves are simplified with rotation tolerance `5e-3` and
  translation tolerance `3e-4`; emitted key times are `index / fps`.
- Output JSON (`FaceFxAnimationSet`, `FACEFX_ANIMATION_SET_VERSION`) contains:
  `version`, `actor_file`, `rig_name` (set file stem), `bones` (rest
  name/translation/rotation) and `clips` (`name`, `duration_seconds`,
  `frame_rate`, `tracks[].keys[].time_seconds/rotation/translation`).

### 6.4 Lip sync in the viewport

`media/facefx_animation.rs` reads the dump and produces viewport clips;
`discover_companion_animations()` picks dumps from `edit/facefx/`, so lip sync
appears next to game clips in the mesh's animation list.

FaceFX and mesh rotations agree (local rotation identical, identity at rest).
Positions differ because FaceFX is a face-only rig with its own rest pose, so curve
translations become offsets to the mesh rest pose (`translations_are_deltas`) added
by the skinner.

The dump holds the rest pose and, per clip, bone curves reduced to the needed keys.

### 6.5 Modern SDK (not usable)

`bin/FaceFX_Runtime_Binaries_3.1.0` contains `facefx.h` (`fxActorCreate`,
`fxBoneSetCreate`, `fxFrameStateCreate`, `fxActorProcessFrame`,
`fxFrameStateComputeBoneTransforms`), `samples/game/src/character.cpp`, and
`ffxc.exe`. It cannot open the Overlord files:

```
error: the input file "minionmaster.facefx" is in an unsupported format
       (it is a version 1070 file and the minimum supported version is 2013.2)
```

The version at offset 4 counts `major*1000 + minor*100 + patch*10 + build`, so the
files are SDK 1.7.0 and the compilers want 1.7.2+. Patching the field makes the
compiler read with the newer reader and fail with "The archive format is newer than
the current FaceFX SDK"; the files are runtime data, not authoring data.
`libfacefx.lib` is import-only and `facefx.dll` is not installed.

### 6.6 FXE binary format (1070)

**Archive header (observed).** All `.fxe` files start:
`FACE | u32 version | string app | string project | u32 1000 | u16 1 | ...`.
**Version-dependent header** (`facefx_archive.rs:37,46-56`): version 1700
(Overlord I) has **two** name strings after `FACE`; version 1720 (Overlord II)
has **three**. A fixed two-name reader misparses every Overlord II FXE. Full
header: `FACE | u32 version | strings | u32 1000 | u16 1 | u32 records`.
**Verified on real files**: both `minionmaster.fxe` and `chunk_0105_id0x0_face.fxe`
are version 1700 with two names (`Triumph Studios`, `Overlord`). The 1720 /
three-string variant is a code-level branch; no 1720 file was available to test.
Overlord uses `version = 1700` (SDK 1.7.0). A **type table** (class names with
counts) precedes the flat data stream.

Type-table example from `chunk_0063_id0x0_face.fxe`:

| class | count-ish field |
|---|---|
| `FxBone` | 17 |
| `FxCompiledFaceGraph` | 26 |
| `FxObject` | 28 |
| `FxActor` | 79 |
| `FxMasterBoneList` | 95 |
| `FxNamedObject` | 100 |
| `FxName` | 109 |
| `FxPhonemeMap` | 117 |
| `FxAnimGroup` | 121 |
| `FxLinkFnParameters` | 187 |

The trailing numbers' exact semantics are unknown (they look like indices/counts
into the flat stream). Version 1070 does **not** wrap objects in
`[len][class name][flags][size][count]` records; those names only appear in the
header type table.

A real FXE dump (v1700 header layout) reads:

```text
00000000  46 41 43 45 a4 06 00 00 10 00 00 00
          "FACE"  u32(0x6a4)  u32(16)  "Triumph Studios\0" (at 0x0C)
0000001C  09 00 00 00
00000020  "Overlord\0"                   (at 0x20)
00000029  E8 03 00 00 01 00 07 ...       (0x3E8 = 1000? follows)
```

`0x6a4` (1704) is constant across dumps — likely the static graph struct size, not
the file size (files range 19..88205 bytes).

**Name table.** After the type table: a flat list of length-prefixed strings.
Index 0 is the actor (`NewActor`); 1..29 are face-rig bones (`Back_High_Attach`,
`Jaw`, …); then phonemes (`4Eat`, `Earth`, `If`, …); then link functions
(`AU4-Brow Lowerer Right`, `Blink`, …). Name indices are used directly in records.
Raw inspection of `minionmaster.fxe` around `0xF0..0x160` confirms the flat
`[u32 len][ASCII]` shape: `Actor`, `idle_minionmaster`, `AU4-Brow Lowerer Right`,
`AU4-Brow Lowerer Left`, `Eyebrow_Raise_Right`, …

**Animation-set files** (`minionmaster.fxe`, `scarecrow.fxe`; object types include
`FxAnimCurve`). Data after the name table:

1. Curve palette: 8 bytes padding/version (`0,0,1,0`); `u32 clip_count`;
   `u32 flags = 2`; `u32 curve_count`; `u32 first_name_index`; then
   `curve_count - 1` pairs `(0, name_index)` with consecutive indices.
2. `u32 total_key_count`.
3. Continuous key stream: each key is `[time, value, tangent_in, tangent_out]`
   (4 × f32). Version 1070 has no per-key `u16` flag; curves are separated by a
   time reset (time decreases / goes negative). `minionmaster.fxe` has
   `0xB7 = 183` at the curve-stream start.

`parse_facefx_curve_palette()`, `parse_facefx_curve_stream()` and
`parse_facefx_named_curves()` implement this in Rust.

### 6.7 Compiled face graph

The compiled graph root is an `FxObject`: the file starts with
`46 78 4f 62 6a 65 63 74` = `"FxObject"` after the header; the rig name is an
`FxNamedObject` node (e.g. `scarecrow`, `female`).

Named curves observed in animation sets (the "universal static" set):
`Orientation Head Pitch/Roll/Yaw`, `Gaze Eye Pitch/Yaw`,
`Emphasis Head Pitch/Roll/Yaw`, `Eyebrow Raise`, `Blink`, `R_Lip_State`,
`L_Lip_state`, `Eyes_X_Rot/Eyes_Y_Rot`, `AU9-Nose Sneer`, …

Ghidra (`FaceFXDLL.dll`) load chain:
`FFXAnimationSetLoadFromFile` → `FUN_100031F0` → `FUN_10009A40` →
`FxArchiveStoreFileFast`. `FxCompiledFaceGraph` load dispatch `FUN_1000C6C0`
checks version `>= 0x6A4`, reads object data via `FUN_10008350` / `FUN_100085F0`,
then `FUN_1000D740` reads an array of `0x48`-byte records and `FUN_1000D8D0`
reads another array. Reader primitives: `FUN_10008020` (u32/float + progress),
`FUN_10015E30` (`FxName`), `FUN_10008080` (float), `FUN_100089F0` (4 bytes +
byte-swap for big-endian archives).

The FaceFX `type_id` is `0x46BA00` (getter `0x7781b0`); it is **not** in the
`FUN_00665780` dispatcher table, so FXE parsing does not go through the type-id
dispatcher.

### 6.8 24-byte record stream and `find_facefx_graph_start`

The compiled-face data between `0xF45` and ~`0x1300` is a sequence of **24-byte
records**, not one 72-byte record. Observed shapes:

```text
[u32 type][u32 bone_name_index][f32 x][f32 y][f32 z][f32 w]  contribution
   e.g. type=99, name=2, delta (0, -0.0222, 0, -1) at 0xF45
[0x80000000][0][0][0][0][0]                                separator/sentinel
[u32 bone_id][f32 pos.x][f32 pos.y][f32 pos.z][f32 q][f32 0] bone rest
   e.g. bone id 3, (0.1084, 0.026, 0.2773, -1) at 0xF75
[0][0][1][1][1][-1]                                        scale/flags
```

Three consecutive 24-byte records were once mistaken for one 72-byte record;
this explains the `0x48` in `FUN_1000D740` (arrays of three sub-records).
Observed `type` values: `6, 7, 14, 15, 24, 27, 31, 40, 79, 94, 95, 99, 100, 101,
102, 103, 104, 105, 106, 107, 108`. The value is constant for all contributions
of one curve (a per-rig source-node id):

- minionmaster: `99 → AU4-Brow Lowerer Right`, `95 → AU4-Brow Lowerer Left`,
  `94 → Eyebrow_Raise_Right`, `79 → AU10-Upper Lip Raiser`,
  `31 → AU30-Jaw Sideways`, `15 → Wink_Right`.
- scarecrow: `6 → Size`, `7 → Church`, `14 → Cage`, `40 → OpenWide`.

Ids are **not** universal across rigs; no direct `type ↔ name_index` table was
found (±64 bytes searched).

The stream start is **not** stored in the header and is **not 4-byte aligned**.
`find_facefx_graph_start(data, name_count, min_run)` in
`crates/treovl-facefx/src/facefx_archive.rs` scans every byte
offset, keeps the longest run of consecutive classified (non-`Unknown`) records,
and returns `(offset, records)`. The 24-byte records are parsed by
`parse_facefx_graph_records(data, start, name_count)` into `FaceFxGraphRecord`
values classified `Contribution`, `Sentinel`, `BoneRest`, `ScaleFlags`, `Unknown`.

Real result — `Expansion_RaisingHellPack_Resources_Exp - Character Bob\assets\facefx\chunk_0105_id0x0_face.fxe`
(27946 bytes, 118 names) → stream at **`0x44c7`, 24 records**:

```text
rec @0x44c7 Contribution first=54 second=25 values=[-0.009446766, 0.0, -0.0047622677, -1.0]
rec @0x44df Sentinel     first=0x80000000 second=0 values=[0,0,0,0]
rec @0x44f7 Contribution first=56 second=25 values=[-0.0035017338, 0.001364626, 0.0, -1.0]
rec @0x450f Sentinel     ...
```

11 contributions: `first = 54..64, 87` (rig node ids), `second = 25` (name index →
`names[25] = "Lips_Lower_Outer_L"`), values ≈ ±0.01, quaternion `w = -1`.
Terminal `BoneRest` (first=26, pos ≈ `[0.033, 0.0285, -1, -0]`) + `ScaleFlags`
`[0,0,1,1,1,-1]` at `0x46d7` / `0x46ef`; graph end `0x4707`. Tail from `0x4707`
(uninterpreted): `[0, 0x80000000, 0x80000000, 0x7fffffff, 1.0f]` then
`[28, 0, 26, floats...]`. The `w = -0` in BoneRest (2^-127) is the usual zero
quaternion w.

The classifier was tightened: subnormal floats (`f32::from_bits(1)`) must not
count as bone deltas (otherwise byte-wise scans find false runs). Unit tests:
`find_graph_stream_finds_unaligned_run`,
`find_graph_stream_rejects_subnormal_garbage`.

The Expansion file is **graph-only**: `parse_facefx_curve_palette(fg, 2451)` →
`None` (words at name-table end: `pad1=0, pad2=0, version=28, pad3=1`), so
`parse_facefx_named_curves` and `native_facefx_clips` return nothing; runtime curve
weights live in the game DLL. The `0x48`-node parser
(`FaceFxGraphNodeRecord` / `parse_facefx_graph_node_records()`) finds only 1 bogus
record on this file — the 24-byte stream has a different layout, as expected.

`minionmaster.fxe` (1079249 bytes) is the master **animation set** (452 names,
palette: 389 clips / 25 curves) and contains **no** compiled-face graph
(`FxCompiledFaceGraph` strings absent; those objects live in the game DLL, which
is not in the bundle).

### 6.9 Exact record grammar from FaceFXDLL.dll (2026-11-20)

Decompiled in the Ghidra project "FaceFX":

- `FUN_1000C6C0` — `FxCompiledFaceGraph` load: checks version `>= 0x6A4`.
- `FUN_1000D740` — reads an array of **0x48-byte records**.
- `FUN_1000B290` — parses one 0x48-byte record, in stream order:

```text
u32 id                         (FUN_10008020)
FxName name                    (FUN_10015E30)
f32 f0, f1, f2, f3             (4 × FUN_10008080)
u32 u14_count                  (FUN_10008020)
0x14-byte array (u14_count)    (FUN_1000D5E0)
0x20-byte array                (FUN_1000D480)
```

- `FUN_1000D5E0` — `u32 count` + `count` records; in-memory record = 5 u32 (20
  bytes): `[u32][u32][FxName][dynamic array count][dynamic array data]`.
  `FUN_1000AE90` reads two u32 + an `FxName` (via `FUN_10011810`) with a dynamic
  array at `[0xC]/[0x10]`. `FUN_1000DD40` default-initializes a record to
  `[-1, -1, 0, 0, 0]`. `+4 != 0` means "has dynamic array"; the array at `+12`
  is freed via `FUN_10015480(iVar1 * 4)`. Static (archive mode 4): `u32 count +
  count × 0x14` records.
- `FUN_1000D480` — `u32 count` + `count × 32-byte` polymorphic objects, each read
  via virtual `vtable+0xC`. `FUN_100105D0` constructs them as
  `OC3Ent::Face::FxFaceGraphNodeUserProperty` (per-node user properties).
- Archive mode is at `param_1 + 4`; modes 0/1 require version `>= 0x6A4`; modes
  2/3/4 use a different path. Version is at `param_1 + 0x14`.
- On-disk `FxName` is **not** a length-prefixed ASCII string: `FUN_10006150` reads
  `u32 count` then `count × u32` values (filled via `FUN_10005B40`). This is why an
  `[u32][u32][len][ASCII]` signature search returned 0 hits.

### 6.10 Mapping link functions to contributions

Differential probes (set one curve weight to 1, others 0, dump bone poses) showed
the face graph is linear: weight 0.5 gives exactly half the transform delta of
1.0. Results: minionmaster — 13 active link functions affect 29 bones; scarecrow —
26 curve segments affect 28 bones. These probes produced `python/out/*.json` and
`src/engine/assets/media/facefx_mapping.rs`.

Ghidra-confirmed runtime relation: `type` is the **curve index** in the frame
state. `FFXActorInstanceRetrieveBoneTransform` reads `curves[0x20 + type * 0x48]`
and multiplies the bone delta by that value. A 36-byte link-node table starts at
`0x4E1D` in minionmaster (verified ids `31, 43, 79, 94, 95, 99, 100, 111`); entries
look like `[u32 id][u32...8]`, e.g. id 99 = `[99, 0, 1, 1, 1, 0, 0, 0, 4]`.
`parse_facefx_link_nodes()` finds the longest run. The table has no curve names.
**2026-11-21 extra pass:** the FXE name table was decoded mechanically — 452
flat `[u32 len][ASCII]` records starting at `0xD9`; curve names begin at index 3
(`minionmaster`, `NewActor`, `idle_minionmaster` are the first three). The known
runtime bindings then read `99 → name[3]`, `95 → name[4]`, `94 → name[5]`,
`79 → name[12]`, `31 → name[9]`, i.e. **curve index = name index − 3**, but the
`type` values themselves are not a linear function of either index. A second
static path was tested: `find_facefx_graph_start()` on `chunk_0063_id0x0_face.fxe`
finds a graph at `0x1305` (22 records, 11 `Contribution` records with
`type → bone_index`), but only with a small `name_count` (10); with the real
count (452) the classifier finds no run, so its `second` field is not the FXE
name index in real files. The static `type → curve name` table remains open.

**2026-11-21 further negatives:** `type` is **not** a simple hash of the curve
name — CRC32/djb2/FNV low bytes and mod-128 values do not match any of the five
known bindings. The eight type ids are also **not stored as u32 constants** in the
animation-set FXE: a 4-byte scan of `minionmaster.fxe` found 0 occurrences of 31,
79, 94, 99, 100 and 111, and no 0x100-byte window contains four of them. The FXE
header at `0xD4` holds the name count (452) immediately before the `[len][ASCII]`
name run at `0xDC`. `FUN_10006150` (FaceFXDLL.dll) reads an `FxName` as `count ×
u32`, i.e. FxName values are IDs/hashes, not the ASCII names from the FXE header.
Together with the contribution-record finding above, the remaining hypothesis is
that `type` is an internal node ID whose curve binding is established by the
compiled graph at load time — which is exactly what the static parser lacks.

**Runtime hook path (2026-11-21, started).** Call chain from the exports:
`FFXActorLoadFromFile` (`0x100015C0`) → `FUN_100031F0` → `FUN_10002F90` →
`FUN_1000C6C0` (compiled face graph load) → `FUN_1000D740` (array of 0x48-byte
records). `FUN_10002F90` passes `this + 0x3C` as the graph object; `FUN_1000D740`
reads `[0] = records pointer`, `[1] = count`, `[2] = capacity`. In-memory record
layout per `FUN_1000B290`: `[0]=id u32`, `[4]=FxName data pointer`,
`[8]=count`, `[12]=capacity`, then four f32 and two nested arrays.
`src/bin/graph_probe.rs` (32-bit) was added to read this from a loaded actor;
on `chunk_0063_id0x0_face.fxe` it reaches `count=156` records, but the decoded
fields (`id=4`, `name_count=0`, `1.0/1.0/1.0`) are not yet the expected node-name
records — further layout work is needed before `type → curve name` can be dumped.

**2026-11-21 link-function-table test (definitive negative).** The
`[u32 len][name][u0][u1][u2]` table is parsed by `parse_facefx_link_functions()`
(150 entries in `chunk_0063_id0x0_face.fxe`, `u1` is a monotonically increasing
file offset, `u2` is a flag). It is **not** the missing `type → curve` table:

- `type=31` contributes the exact delta `(0, -0.0092086, -0.0104428)` to
  `Lips_Lower_C`, `Lips_Lower_Inner_R` and `Lips_Lower_C1`, which is byte-for-byte
  the `AU30-Jaw Sideways` translation in `minionmaster.json`. So the runtime
  binding `31 → AU30-Jaw Sideways` is confirmed — but `u0(AU30-Jaw Sideways)=43`.
- `u0=99` belongs to `AU4-Brow Lowerer Left`, while `type=99` has delta
  `(0, -0.0221964363, 0)` = `AU4-Brow Lowerer Right`'s translation.
- `type` is also **not an index** into the 150-entry table (`index[99]=Church`,
  `index[31]=Char_Neck_RotPos_X`).

These are two unrelated id spaces; the static `type → curve` table remains
missing. The regression is guarded by three unit tests in `facefx_archive.rs`.
`graph_probe.rs` was corrected to read the record count from `graph[2]`
(`FUN_1000D740`), not `graph[1]`; the compiled-graph node names are still not
decodable from the fields read so far.

**2026-11-21 runtime memory pass (graph_probe.rs, extended).** On
`chunk_0063_id0x0_face.fxe` the graph object at `actor+0x3C` has header
`[records=0x…, 156, 156, 0, …]`: a vector of **156 × 0x48-byte records**, all
decoding with `id=4` (the `sqrt` link-function id from `FUN_10011AA0`) and an
**empty** FxName at `+4`/`+8`/`+0xC` (`ptr`, `count=0`, `cap=1.0f`). All 156 were
scanned; **0/156** have a resolvable name. The `graph+0xC` array passed to
`FUN_1000D8D0` is empty. `parse_facefx_link_nodes()` returns 91 × 36-byte
records indexed by `type` (`[type][…link params…]`, last word `4` = sqrt) but
they hold parameters, not curve names. The actor object does contain ~170
FxName triples pointing at real curve names (`Eye Yaw`, `Wink_Left`,
`jaw_RotNegZ`, …), each isolated by zero words, with no adjacent `type`.
Two more negative correlations on the 6 known bindings: `type[i] == u0[i±1]`
in curve order matches only the first 3 AU curves; delta matching against
`minionmaster.json` resolves only 2/51 contribution types. The in-memory
0x48 records are therefore **link nodes, not the named curve nodes** — the
`type → curve` association the runtime uses is not exposed by any structure
reached from the actor graph object.

Ghidra follow-up on the record readers: `FUN_1000D5E0` reads the 0x14-array as
`count × 0x14` records, each parsed by `FUN_1000AE90` as
`[u32][u32][FxName(12)][array count][array cap]` — the FxName there is a
candidate curve name, but the 156 graph records all have `n14=0`, so on this FXE
the path contributes no names either. `type` also fails every tested name hash
(sum/XOR/CRC32/djb2/sdbm/FNV-1a low byte and mod-128). A complete answer needs
a runtime hook on the point that binds FxName to a graph node — not more static
structure decoding.

**2026-11-21 working detour hook (`src/bin/fx_hook.rs`).** The chosen tool is a
custom in-process detour (Frida/x64dbg are not installed). The tool loads
FaceFXDLL, patches `FUN_10015C90` (FxName-from-string, cdecl) with a 5-byte
`E9 rel32` jump to a generated stub that saves all registers, logs the second
stack argument as ASCII, and jumps through a trampoline running the original
7-byte prologue. `VirtualProtect` must be restored to `PAGE_EXECUTE_READWRITE`
after patching or returning to the target faults. The hook fires 281 times on
`chunk_0063_id0x0_face.fxe`.

`FUN_10016460` (FxName interning) was decompiled: it is **djb2** (seed `0x1505`,
multiplier `0x21`) masked to a 4096-bucket table. The hook confirms the buckets
(e.g. `AU30-Jaw Sideways = 1718`, `AU4-Brow Lowerer Right = 3828`). The
interning order is exactly the `u0`-sorted order of the link-function table
(`u0 = intern_index − 124` for all six known curves), so `u0` is the load-order
index. `type` is **not** the djb2 bucket, **not** the intern index, and **not**
`u0` or its neighbour. The `type → curve` association is therefore not made by
FaceFXDLL's FxName machinery; it must be resolved by the game EXE or by a point
further into graph compilation that this hook does not reach.

**2026-11-21 FULL RESOLUTION of the 0x48 node records.** The earlier graph
probe failed only because the FxName pointer layout was misread. Correct layout
(verified against `FUN_10015C90`/`FUN_10017D20` and the runtime bytes):

```text
0x48 node record: [u32 id][FxName node ptr][f32×4][u32 n14][...][u32 n20][...]
FxName is a doubly-linked list node: [FxRefString*][prev][next]
FxRefString object: [vtable][refcount][data ptr][capacity][length][...]
```

`graph_probe.rs` now decodes **156/156 named records** on
`chunk_0063_id0x0_face.fxe`. Crucially, **the record index equals the
link-function table `u0`**: `rec 28 = AU10-Upper Lip Raiser (u0=28)`,
`rec 43 = AU30-Jaw Sideways (u0=43)`, `rec 95 = Eyebrow_Raise_Right (u0=95)`,
`rec 99 = AU4-Brow Lowerer Left (u0=99)` and so on. This is the definitive
`u0 → curve name` mapping the static parser was missing — it can be rebuilt at
runtime from any loaded actor; on disk the 150-entry `[len][name][u0][u1][u2]`
link-function table already carries the same `u0 → name` pairs. All 156 names at
indices 0..155 were recovered; the 6 extra records vs. the 150 on-disk entries
are the synthetic `Default` node and 5 unused ids.

What remains open is only the final `type → u0` hop: the 24-byte record's
`type` is not the node index (type 99 → node 100 = AU4-Brow Lowerer Right, but
type 31 → node 43 = AU30-Jaw Sideways). That hop lives in the graph's link
structure (the `0x14`-byte array inside each node; all nodes here have `n14=0`,
so the links are encoded elsewhere in this build). The `u0 → name` half is now
solved; only `type → u0` is unresolved.

**2026-11-21 Overlord2.exe investigation.** The game statically links FaceFX
(source paths `d:\overlord2source\thirdparty\facefx\fxsdk\...`), with the same
djb2 FxName machinery (`FUN_00a53370`, seed `0x1505`, 4096 buckets) as the DLL.
The 0x48-record reader is `FUN_00a5cc90` and the per-record parser is
`FUN_00a5a2a0`; the compiled-graph string `FxCompiledFaceGraph` is xref'd at
`0xa51521`. No curve-name strings exist in either EXE (only `FxCompiledFaceGraph`),
so the `type → curve` mapping is not hardcoded there either. Attempts to find a
`type → u0` permutation array in the FXE (150 u32 values) or a `type`-indexed
pointer table in the actor's memory (checking `element[type] == records +
u0*0x48` for 6 known pairs) both failed. Delta-exact matching now yields 13
`type → curve` bindings, which expand to 13 `type → u0` pairs — all irregular.
The missing hop needs the link-function graph structure that the runtime builds
between node records; that is the single remaining unknown for a universal
static parser.

**2026-11-21 link structure decoded (graph_probe.rs).** The 0x48 node records do
have nested link arrays: the pointer at `+0x30`, count at `+0x34`, capacity at
`+0x38` (62 of 156 nodes have them). Each link is a 0x24-byte object built by
`FUN_100101C0` (`FxFaceGraphNodeLink`); per `FUN_100103B0` it holds two 0x14-byte
sub-records `[u32 id][u32 flag][FxName node*][u32 2][u32 2]`, each naming a
source/target node via FxName, plus a link-function type (`FUN_10011AA0`, 1..12).
Raw dumps show `w0 = node_id - 1` on the source sub-record (e.g. node 111 → 110,
node 100 → 98), i.e. the links encode **node ids**, not the 24-byte record's
`type`. Correlating all 13 delta-exact `type → curve` bindings against their
node link ids gives no consistent `type → node_id` function (type 99 and 95
both land on node id 98; type 94 → 93). The link graph is name/id based while
`type` is a separate per-curve source id whose assignment is still not
recovered. The `u0 → name` half stays solved; `type → u0` remains the single
open hop.

**2026-11-21 definitive `type` analysis (negative result).** Every static path
to `type → u0` was tested and closed:

- The 24-byte stream's contribution `type` values are exactly the `u0`-table
  keys (`99, 95, 100, 94, 27, 31, …`, all present in the 149-entry table), but
  the delta-exact curve for a given `type` is **not** `u0[type]`:
  `type 99` has delta `(0,-0.0221964364,0)` = `AU4-Brow Lowerer Right`, whose
  `u0 = 100`; `type 95` = `AU4-Brow Lowerer Left`, `u0 = 99`;
  `type 94` = `Eyebrow_Raise_Right`, `u0 = 95`; `type 79` = `AU10-Upper Lip
  Raiser`, `u0 = 28`; `type 31` = `AU30-Jaw Sideways`, `u0 = 43`. No linear
  function, offset, permutation array, or `type`-indexed pointer table exists.
- `FUN_1000D8D0`'s compiled-graph table (2048 slots, stride 3 at `graph+0xC`)
  is indexed by **`u1`** (the link-function table's file offset, values up to
  2041), not by `type`: populated slots `{25, 28, 99, 123, 1718, 1721, 1784, …}`
  are exactly the `u1` values. It is a name-by-offset lookup used at load time.
- The 24-byte `type` is the compiled link-function node id assigned by FaceFX's
  **graph compiler** (`FxFaceGraph::Compile`, not shipped as a public table).
  The runtime links nodes by FxName strings; the association is only observable
  behaviourally — play a clip, see which `type` contributions fire. That is
  precisely how the known bindings were obtained, and why a per-rig runtime
  probe is required.

**2026-11-21 resolution — embedded tables + automated probe.** The question is
now closed for practical purposes:

- `crates/treovl-facefx/src/facefx_type_map.rs` embeds the
  verified bindings for the two rigs that have them: **minionmaster** (6:
  `99`, `95`, `94`, `79`, `31`, `15`) and **scarecrow** (4: `6`, `7`, `14`,
  `40`). `curve_for_type()` resolves a contribution `type` statically, so the
  shipped rigs need no DLL. (The third bone-mapping rig, `expansion`, has no
  known type bindings — it is covered by the automatic probe below.)
- `python/facefx_mapping_probe.py` now derives `type → curve` automatically from
  the face graph's 24-byte contribution deltas against the probed per-curve bone
  changes and writes `<out>.types.json` (13 bindings on `minionmaster`).

- `handle_generate_facefx_dumps` (GUI) invokes that probe for every rig after
  the dump, when Python and the script are available, so a newly imported rig
  gets a `<rig>.types.json` map without any manual step. `clips.rs` exposes
  `facefx_curve_name_for_type()` which prefers a discovered map and falls back
  to the embedded tables.
- `handle_unpack_archive` also calls `generate_embedded_type_maps()` from
  `facefx_type_map.rs` right after extraction. For the shipped rigs it writes
  `<rig>.types.json` from the embedded tables immediately — no DLL, Python or
  probe run needed — so the map is present as soon as unpack finishes. Verified
  on `…\Overlord\Resources\zzzzzzzz`: `minionmaster.types.json` (6 bindings)
  appears automatically. Unknown rigs are left for the full probe above.
- The probe writes its richer type map to the same canonical `<rig>.types.json`
  (via `--types-out`), so unpack then "Generate FaceFX dumps" upgrades the
  6-binding embedded map to the full 13-binding probed one instead of creating a
  second `<rig>.mapping.types.json`. The old duplicate name was retired.
- **DLL is not required any more** (superseded 2026-11-22): the static pipeline
  in `clips.rs` derives bindings from the face graph + rig's bone mapping and
  builds bone tracks for all 389 O1 clips and all 22 O2 face graphs. Per-clip
  `.facefx.json` dumps are written automatically at unpack. `facefx_dump.exe` +
  `FaceFXDLL.dll` are kept only as ground-truth probe helpers, not runtime
  dependencies (see §6.15).

**2026-11-21 `type` located in the master bone list (decompiled + runtime).**
`FFXActorInstanceRetrieveBoneTransform` (`0x100017A0`) was decompiled:
```c
bone_rec = *(actor+0x10) + bone_index*0x58;
link = *(bone_rec+0x4c);
curve_weight = *(frame_curves + 0x20 + *link*0x48);
```
So `type` (`*link`) lives at `actor+0x10 → bone*0x58 → +0x4c → first u32` of an
array of 0x38-byte `FxFaceGraphNodeLink` objects (`[type][vtable][bone-name*][…]`).
`graph_probe.rs` confirms it on `chunk_0063`: bone 4 `Head25`→94, bone 14 `Eye_R`→
79, bone 18 `Wink_R`→85, bone 26 `Lips_Lower_C3`→123. The companion name in the
link object is the **bone name**, not the curve name — so this is the
`type → bone` half, which closes with the embedded `FaceFxBoneContribution`
mapping (bone→curve deltas) to give the full `type → curve` link statically.
The link array is reachable in memory only after loading the compiled face graph
into an actor, so a static parser must still read the from-disk contribution
records; this finding explains where `type` is stored but does not remove the
need for one authoring-time assignment table.

**2026-11-22 last DLL dependency — bone mapping for a new rig.**
`derive_type_curve_table_static()` gives `type → curve` and the raw 24-byte
contribution deltas give the **translation** part of a bone mapping. But
`FaceFxBoneContribution` also stores a rotation delta for 24/43 contributions on
minionmaster, and that rotation is **not** stored as a ready number in the FXE —
it is computed by the runtime when it evaluates the compiled face graph
(link-function math on quaternions, mostly type 4 = sqrt, plus bone-pose nodes).
On minionmaster only 15/25 curves are translation-only. So for a rig whose bone
mapping is **not** already embedded, a fully static export would require a
FaceFX graph interpreter (evaluate `FxFaceGraphNodeLink` chains + quaternion
math from the 0x48-node / 0x24-link records). That is a separate, larger project;
the single DLL-backed differential probe remains the practical way to produce
the rotation deltas. The embedded rigs (minionmaster, scarecrow, expansion) need
no DLL; O2's 24 character rigs still do.

**2026-11-22 STATIC type→curve SOLVED (no DLL, no probe).** The 24-byte
contribution records in the face-graph FXE already contain everything needed:
`[u32 type][u32 bone_index][f32 dx][f32 dy][f32 dz][f32 w]`. `bone_index` is
**1-based**; `w ≈ -1.0`; x/y/z are the bone deltas. `facefx_type_map.rs::
derive_type_curve_table_static()` scans every byte offset (records are unaligned),
classifies contributions by shape (finite deltas > 0.003, |x/y/z| < 0.5, w in
`-1.05..-0.95`), maps `bone_index → bone name` via the rig's `FaceFxRestBone`
list, and matches `(bone, quantized delta)` against every curve's
`FaceFxBoneContribution` in `FACEFX_RIG_MAPPINGS`. Result on
`chunk_0063_id0x0_face.fxe`: **exactly the 13 bindings** the differential probe
found (types 15, 25, 28, 31, 79, 80, 94, 95, 99, 123, 125, 127, 129).
`facefx_curve_name_for_type()` now uses this as a fallback when no `.types.json`
and no embedded binding exists, so a rig with a face graph + bone mapping needs
**no DLL at all** to resolve `type → curve`. Verified on the `zzzzzzzz` project
with the `.types.json` removed: types 99/31/94/15 still resolve. This closes the
practical "why is the DLL needed" question for all rigs with an embedded bone
mapping; generating that bone mapping for a *new* rig still needs one probe.

**2026-11-22 graph interpreter — ground truth captured.** `src/bin/curve_dump.rs`
loads the runtime, mounts actor+set, plays a clip, ticks one frame and dumps the
computed frame-state curve array at `*(instance+8)+0x3c`, values at
`+0x20 + type*0x48`. For `chunk_0063` + `minionmaster.fxe`, clip
`idle_minionmaster`, frame 0 (31 nonzero curves): `99=0.9999143`,
`100=1.0`, `31=0.011628`, `15=0.202908`, `16=0.5809768`, `25=0.145418`,
`43=0.0048638`, `111=0.0868185`, `126=-0.9021770`, `128=-0.4999990`,
`134=0.9021770`, `135=0.4999990`, plus small ±0.00277/0.00166/0.00968 groups.
This is the target output a static graph interpreter must reproduce. The link
function compute methods live in vtables registered by `FUN_10011AA0`
(globals `DAT_10020B60..`, vtable[3] = Compute); formulas from constructors:
linear `y=m*x+b` (m=1,b=0), quadratic `a*x²`, cubic `a*x³`, sqrt `a*sqrt(x)`,
negate `-x`, inverse `1/x`, oneclamp, constant, corrective, custom, perlin noise,
clamped linear. Full graph-format RE is in progress.

**2026-11-22 on-disk graph bytes located.** The FXE's compiled graph node array
was found in `chunk_0063_id0x0_face.fxe` starting near `0x5E00`. A node record is
variable-length: `[u32 tag][u32 nameIdx][f32 max][f32 ?][f32 min][f32 ?]`
`[u32 linkCount][linkCount × (u32 src; u32 linkFnType; u32 N; N×f32 params)]`
`[u32 propCount][props]`. Node 90 at `0x5EFD` has `linkCount=2`, links
`src=88` and `src=89` (both linear `[1.0, 0.0]`) — byte-for-byte the same as the
runtime dump. Node 99 at `0x6115` has `src=98`, node 100 at `0x614D` also
`src=98`, exactly matching the captured `99/100 = linear(98)` chain. 315 valid
link records were found in the file; link stride is 20 bytes (`0x14`). The
node stride varies with linkCount+propCount (node 90→91 = 104 bytes). The full
byte-level parser and evaluator implementation is in progress.

**2026-11-22 static graph evaluator implemented** (`facefx_graph_eval.rs`).
`parse_compiled_face_graph()` finds the node array by scanning for
`u32 nodeCount` (not 4-byte aligned) followed by a complete run of nodes, and
parses all 156 nodes + 187 names from `chunk_0063`. On-disk node layout
(32-byte header, corrected):
```
[u32 kind][u32 nameIdx][f32 a][f32 b][f32 c][f32 d][u32 flags=0][u32 linkCount]
[linkCount × (u32 src; u32 linkFnType; u32 N; N×f32 params)]
[u32 propCount][propCount × 0x20 objects]
```
`evaluate_graph()` runs nodes in stored index order with the 11 link formulas
and clamps to `[min(a,c), max(a,c)]`. Source nodes (no links) take their value
from the named animation curve of the same name; link nodes combine sources.
Validation against the runtime ground truth (`curve_dump` at frame 0) with
animation-set curve weights: nodes 15 (Squint_Left) = 0.2029080, 126
(L_Lip_state) = -0.4999990 and 128 (R_Lip_State) = 0.1454180 match exactly;
others differ because the test used the first keyframe of every curve rather
than the specific `idle_minionmaster` clip's frame-0 weights. Structural
correctness is confirmed — the remaining work is wiring the exact per-clip
curve weights into the source nodes, after which bone rotation deltas can be
computed statically (no DLL). 3 unit tests pass.

**2026-11-22 bone modifiers dumped at runtime.** `graph_probe.rs` now dumps the
master bone list at `actor+0x10` (0x58-byte records). Each bone has
`modifierCount @+0x54` and a modifier array `@+0x4c` of 0x34-byte records.
Dumped on minionmaster, e.g. `Eyebrow_Outer_L` has 3 modifiers with type ids
`26, 94, 99`; `Head25` has `94, 95`; `Squint_R` has 14. The modifier record:
`[u32 nodeId][vtable][name*][0][f32 trans?][0][f32 q.w≈-1][0x80000000][…quat/trans…]`.
`nodeId` is the weight source into `curves[0x20 + id*0x48]` — closing the chain
`node value → modifier weight → quaternion slerp → bone rotation delta`. The
slerscript formula is in §6.10 (RetrieveBoneTransform decompile). The remaining
static work is finding these modifier arrays on disk in the FXE.

**2026-11-22 FULL STATIC BONE MAPPING — DLL NOT NEEDED.** The on-disk
`FxMasterBoneList` modifier records were found in the face-graph FXE and
**they already store the ready per-curve translation AND rotation deltas** —
no slerp/evaluation needed. `parse_bone_modifiers()` in `facefx_graph_eval.rs`
extracts 510 records with layout `[u32 nodeIndex][u32 boneIndex][f32 tx,ty,tz]`
`[f32 qx,qy,qz,qw][12 zero pad]` (48 bytes). Verified byte-for-byte against
`python/out/minionmaster.json`: node 99 / bone `Eyebrow_Outer_L` translation
`(0,-0.0222,0)`; node 95 / `Eyebrow_Outer_R` rotation `(0.0679,0.0119,0.0832)`;
node 99 / `Eyebrow_Inner_L` rotation z `-0.1245`. This **overturns** the earlier
"rotation needs runtime graph evaluation/slerp" hypothesis — the FXE authoring
step bakes the final deltas. Consequently a new rig's bone mapping (both
translation and rotation) can be generated with **zero DLL dependency** by
reading its face-graph FXE. The only remaining DLL use is generating the
`facefx.json` bone-pose dumps for clips; those could alternatively be produced
by combining the static modifier deltas with the per-clip curve weights
(390 `FF FF FF FF`-delimited clip segments found in the animation-set FXE, each
`keyCount × 16-byte {time,value,inTan,outTan}` records — the next implementation
step).

**2026-11-22 per-clip parser (partial).** `parse_anim_clips()` in
`facefx_graph_eval.rs` parses the animation-set FXE's `FF FF FF FF`-delimited
segments: 144/389 clips parse with valid keyframes (16-byte
`{time,value,inTan,outTan}` records); e.g. `d1_main@100@20` yields keys
`(0.5317,0)`, `(0.6483,0.1784)`, `(0.7817,0)`. Two gaps remain: clip 0's start
is not found robustly (its keys decode as subnormal garbage) and per-clip keys
from multiple curves are not yet regrouped by curve (they share a time axis).
This affects only regenerating `facefx.json` bone poses; the static bone mapping
(translation + rotation modifiers) is complete without it.

**2026-11-22 per-clip parser COMPLETE — 389/389.** Rewrote `parse_anim_clips()`
to scan for clip headers `[u32 clipNameIdx][u32 curveCount][curveCount ×
{curveNameIdx, 0}]` directly (requiring `clipNameIdx` to name a clip containing
`@`), dedupe overlapping false positives in file order, and parse clip 0 from
the existing palette reader. Result on `minionmaster.fxe`: **389 clips** —
`idle_minionmaster` (25 curves via palette) plus 388 named clips. Keys are
**grouped into curves by time reset** (each curve's time axis restarts): e.g.
`d1_main@100@20` yields 20 curves, `d1_main@100@30` 22. A 16-byte key is
`{time, value, inTangent, outTangent}`. This completes the DLL-free data chain:
face graph → node values → bone modifier deltas, and animation set → 389 clips
→ per-curve weights. All 5 `facefx_graph_eval` unit tests pass.

**2026-11-22 per-curve grouping made EXACT (subagent RE).** The trailing u32
area after a clip's keyframes is `[u32 arrayLength][arrayLength × u32
perCurveKeyCount]` where `arrayLength == curveCount` and the counts sum exactly
to `keyCount` (the earlier "sum=136≠115" error came from including the
arrayLength word in the list). `parse_clip_segment()` now slices the flat 16-byte
keys using those counts; verified on `minionmaster.fxe`: `d1_main@100@10` →
15 curves / 115 keys, `d1_main@100@20` → 20 curves / 289 keys, total per clip
matches `keyCount` exactly. The 16-byte key is `{f32 time, value, inTan, outTan}`.

**2026-11-22 O2 face graphs found (subagent RE).** A whole-tree scan showed O2
does NOT use loose `*_face.fxe`: compiled face graphs + master bone lists are
stored as `FACE`-archive blobs inside **`.fxa` files** in `Resources\FaceFX\`
(22 files, v1720, e.g. `minionmaster.fxa` 33,205 bytes, node count 156 @0x5254)
and embedded at arbitrary offsets in character `.prp` files. The O1 node parser
finds the same graph signature there; a complete walk needs per-kind parameter
words (fixed-stride desyncs after ~node 92). Editor path fix still pending:
O2 FXE live in `Resources/FaceFX`, not `assets/facefx`, so the project
discoverer returns 0 clips for O2.

**2026-11-22 static pipeline wired into the editor.** `native_facefx_clips()`
in `clips.rs` now uses `parse_anim_clips()` (389 clips) + sibling face-graph
`parse_bone_modifiers()` (ready t+q deltas) to build bone tracks entirely
without FaceFXDLL. The `FACEFX_RIG_MAPPINGS` requirement is gone — it is only
a fallback when no face graph is present. Verified on the `zzzzzzzz` project:
`discover_facefx_animations("minionmaster")` now returns **389 clips** (before:
1), e.g. `idle_minionmaster` 55 tracks, duration 12.0s, built from static
modifiers. The unpack processor (`logic.rs::FaceFxProcessor`) additionally
writes static per-clip dumps via `split_animation_set`: one
`<stem>__NNN_<clip>.facefx.json` file per clip (389 files), exactly like the old
DLL helper — no "Generate FaceFX dumps" button / DLL needed. `discover_facefx_clips()`
skips native `.fxe` parsing when a dump already exists, so the clip list is
exactly 389 (not 389×2 + REST as when both sources were active). A visual issue
remains: head/twisted pose during playback — the static pipeline currently sums
modifier rotation components linearly; the correct DLL behavior is a weighted
slerp of base vs modifier quaternion (under RE).

**2026-11-22 exact modifier math implemented (subagent disassembly).**
`FFXActorInstanceRetrieveBoneTransform` (`0x100017A0`) math reproduced in
`clips.rs::apply_facefx_modifier()`: FaceFX left-handed quaternion product,
sign selection (`|B+q|<|B-q|` → negate base), lerp when `dot>0.55` else slerp
with `_CIacos`/`_CIsin`, two quaternion multiplies (`r ⊗ C ⊗ acc`), weighted
translation, normalization, and the `(-x,y,z,-w, -tx,ty,tz)` output flip.
FaceFX internal identity quaternion is `(-1,0,0,0)` (modifier quats carry
qw≈-1 for translation-only entries). Verified numerically against the DLL dump
on `idle_minionmaster` frame 0: translation matches exactly (`Eyebrow_Outer_L`
y=-0.0222) and `Eyebrow_Outer_L` rotation w=-1.0 matches. The base quaternion C
is taken as identity in rig space (DLL dump bones are all identity-rotation);
bones with non-identity rest rotations may still need the on-disk bone record's
C quaternion. Two unit tests for the quaternion math pass.

**2026-11-22 O2 compiled-graph support (subagent RE + fix).** The O2 face graph
format is IDENTICAL to O1 — no v1720 layout change. Three parser bugs were
fixed in `facefx_graph_eval.rs`: (1) prefer the largest valid node run in
`find_node_array` (small `u32=2` false positives used to win); (2) accept
nonzero `flags` at node+0x24 (O2 borius node 85 has flags=1); (3) read `N` per
link from the file (never infer from linkType/node index). Result: **all 22
O2 `.fxa` files parse** (node counts 80, 87, 88, 92, 96, 156) with names and
links — e.g. `minionmaster.fxa` 156 nodes / 187 names / 40 links. Bone modifier
layout is byte-identical to O1 (no change). `FxFaceGraph::Compile` is NOT
needed: FaceFXDLL is runtime-only, the editable `FxFaceGraph` is absent from
all shipped files, and all Compile outputs are already on disk. `discover_facefx_clips()`
now falls back to `Resources/FaceFX` for O2 project roots and pairs each
`<name>.fxe` with its same-named `<name>.fxa`. Verified: base_dir = `Overlord II`
→ 71 O2 `minionmaster` clips (37 from .fxe + 34 from embedded .prp FACE blobs),
`elf_florian` 22 clips. Some duplicate clip names remain across sources.

**2026-11-22 compiled-graph roundtrip writer + editor.** `facefx_graph_eval.rs`
now preserves every field of a node record (flags, props_raw) and provides
`serialize_node_array()` / `patch_node_array()`. Verified: an unmodified
roundtrip of `chunk_0063` (when present) and all 22 O2 `.fxa` files is
**byte-identical** to the source FXE. `src/bin/fxgraph_edit.rs` is a CLI that
patches link source indices in place: `--retarget <node> <old_src> <new_src>`
on `borius.fxa` node 16 (14→13) changed exactly **1 byte** of the 30 KB file,
preserving everything else. This gives graph editing without cloning
`FxFaceGraph::Compile`: the compiled node array is already on disk and can be
mutated directly. Full Compile (editable FxFaceGraph → compiled) exists in
`Overlord2.exe.unpacked.exe` as `FUN_00A5B800` (1780 bytes, `_preCompile`
hook, 21 callees) but is editor-only; under investigation whether a direct
compiled-node edit covers all practical cases.

**2026-11-22 `Compile` RE complete (subagent, snapshot saved).** The full
algorithm was decompiled from `FUN_00A5B800` (1780 B) + 21 callees: it walks
the editable graph post-order over input links, assigns each compiled node an
index at append time, resolves link source FxNames to integers via a 2048-bucket
djb2 name hash (`FUN_00A60F70`/`0xA610B0`), and asserts a 1:1 node mapping
(`numNodes == nodes.Length()`). The `kind` table at `0xBCB458` maps class names
to IDs (0=combiner, 1=delta, 2=current-time, 3=generic-target, 4=bone-pose,
5=morph-target, 6=material-param, 7=morph). Node floats are
`[min, 1/min, max, 1/max]` — verified 88/88 on borius.fxa. **Verdict: do NOT
clone Compile.** The shipped binaries contain no editable-graph serializer
(`FxFaceGraph` strings only at assert/RTTI sites; no archive I/O callers), so
an editable FxFaceGraph never appears in game data. A compiled link is
self-contained `{srcIndex, LFT 0..10, params[8]}`; editing it never touches
node layout, count, or the name hash. Added `validate_graph()` (invariants)
and `kind_name()`, integrated into `fxgraph_edit` — a retarget on borius.fxa
node 16 passes validation (88 nodes) and changes exactly 1 byte. Full Compile
would be 1–2 weeks with strictly more failure modes; direct compiled-node
editing (already implemented) covers 0.5–3 days of practical cases.

**2026-11-22 full graph mutation API implemented.** `facefx_graph_eval.rs`
now exposes `add_node`, `remove_node` (shifts all link `src` indices > removed),
`add_link`, `remove_link`, `set_node_clamp` (preserves the `1/x` reciprocal),
`find_node_by_name`, plus the earlier `retarget_node_links`, `validate_graph`,
`serialize_node_array`, `patch_node_array`. `src/bin/fxgraph_edit.rs` is now a
subcommand CLI: `retarget | add-link | remove-link | add-node | remove-node |
clamp | list | validate`. Verified on `borius.fxa`: `add-node` → 89 nodes / +36
bytes / validation OK; `remove-node 16` → 87 nodes, all references retargeted,
validation OK; `add-link` → validation OK. This covers the full
"add/remove nodes and everything else" request without an editable FxFaceGraph
or a Compile clone. The only operation still requiring a name-table rewrite is
introducing a *brand-new* curve name into the FXE name table — reuse an
existing name index instead.

**2026-11-22 new curve names now supported.** The FXE name table is
`[u16 flag][u32 nameCount][u32 len][ASCII]×count` and contains **no absolute
offsets** (verified: no u32 in the file equals the table start/end), so a name
can be appended by bumping the count and splicing bytes. `find_fxe_name_table()`
locates `(count_off, start, end)` and `add_fxe_name()` inserts a new name,
returning its index — all node references are by index so they survive the
shift. `fxgraph_edit add-name <name>` exposes this. Verified end-to-end on
`borius.fxa`: `add-name "MyBrandNewCurve"` → index 117, names 117→118; then
`add-node 4 117 0 1 1 1` → node 88 named `MyBrandNewCurve`; `validate` OK,
`list MyBrandNewCurve` finds node 88. This removes the last stated limitation —
full authoring of new nodes/curves/links is now possible directly on the
compiled graph without a Compile clone.

**2026-11-22 animation-set keyframe writer.** `facefx_archive.rs` now has
`parse_clip_segments()` (finds all clip byte ranges via the
`[nameIdx][curveCount][pairs][keyCount][16-byte keys][arrayLen][counts][6-word
trailer]` signature, with `sum(counts) == keyCount` validation) and
`write_clip_keyframes()` (replaces the key block, updates keyCount + counts,
splices the file). Verified on `borius.fxe` (O2): 5 clips found, clip 0
`nordberg_sanctuary@110@10` 211 keys / 23 curves; replaced all key values with
zero, output same size 17,188 bytes, reparsed 5 clips / 211 keys. This closes
"write new keyframes into .fxe" — no DLL needed. O2's loose FXE live in `Resources/FaceFX`, not `assets/facefx`, so
the project-layout discoverer still needs a path fix for O2 — that and O2's
face-graph storage are under investigation.

**2026-11-22 full FXE container writer from scratch.** Subagent RE of
FaceFXDLL.dll (header `0x10007710`, class registry `0x10008CF0`, hash
`0x10008350`) established the complete layout: header `FACE | u32 ver | u32
endian=0 | [u32 len][app+NUL] | [u32 len][proj+NUL] | u32 1000 | u16 1 | u32
classCount | [u32 hashBucket][u32 1][u32 nameLen][name][u16 ver]×count | u32
nameCount | [u32 len][ASCII]×count | u64 0`, then the FxAnimSet object (`u32
setIdx=1 | u32 groupIdx=0 | u32 animCount`) and per-clip records (`nameIdx,
curveCount, [curveNameIdx,0]×n, keyCount, 16-byte keys, arrayLen, counts×n,
24-byte trailer [f32 f1=0.16][f32 f2=0.22][u32 0][u32 0][u32 0][u32
FFFFFFFF]`). No absolute offsets anywhere. `facefx_container.rs` implements
`fx_hash()`, `write_facefx_container()`, `write_animation_fxe()` with
`FxKeyframe`/`FxAnim`. Verified: a full structured parse + from-scratch
reserialize of `borius.fxe` is **byte-for-byte identical** (17,188 bytes) —
test `full_animation_fxe_roundtrip_is_byte_exact`. `src/bin/fxe_create.rs`
creates a new v1720 FXE from nothing (437 B, 1 clip, 2 curves, 5 keys), and
the existing `parse_clip_segments` reads it back correctly. This closes the
"FXE container writer from scratch" gap.

**2026-11-22 all embedded FACE blobs extracted (O2 .prp).** A scan of all 223
O2 `.prp` files found **19 files containing 57 FACE archives** (valid version
1700/1720) — every one of those 19 files has 2-7 blobs. The old
`extract_embedded_facefx` returned only the first, silently losing the rest.
Added `extract_all_embedded_facefx()` (actor/embedded.rs), changed
`ExtractedCharacter.embedded_facefx` / `CharacterExport.embedded_facefx_bytes`
from `Option<Vec<u8>>` to `Vec<Vec<u8>>`, and wired the unpack processor to
write `<stem>_face.fxe`, `<stem>_face_1.fxe`, … plus the JSON field
`embedded_facefx_files`. Import was extended with
`import_character_from_json_with_external_blobs()` so re-import concatenates
all blobs back into element 166 (roundtrip preserved). `src/bin/facefx_blobs.rs`
extracts every blob from any binary: on `Character Minion FaceFX.prp` it found
**5 blobs** — 3 face graphs (88 nodes each) + 2 animation sets (9 and 5 clips),
i.e. 14 clips previously missed. Unit test `extracts_all_face_blobs_not_just_first`
covers the extraction/roundtrip invariant.

**2026-11-22 semantic channels (morph / phoneme / material).** RE showed the
shipped face graphs contain only `CombinerNode` (kind 0) and `BonePoseNode`
(kind 4) — the SDK's `FxMorphTargetNode` (kind 5), material-parameter (kind 6)
and morph (kind 7) node kinds are never instantiated in game data. Morph
targets and phonemes are encoded as *named* nodes instead: FACS Action Units
(`AU4-Brow Lowerer Left`, `AU26-Jaw Drop`) and visemes (`Visime_T,S`,
`Visime_IH`). `facefx_semantics.rs` adds `NodeSemantic`, `classify_node()` and
`SemanticGraph` (name+kind classification, indexed channels, `sample()` via
`evaluate_graph()`). `src/bin/facefx_semantics.rs` dumps the channels: on
`borius.fxa` it found **15 morph targets + 8 phonemes, 0 material params**
(correct — no kind-6 nodes in shipped data). This closes the
"morph targets / phoneme map / materials" gap at the format level: the values
are parsed, evaluated and named; wiring them to a target renderer's morph
slots or shader params remains application-side.")}

None of these eight ids could be bound to a curve name **through a static
`id → name-table` mapping**: the only known bindings come from runtime probes
(`99 → AU4-Brow Lowerer Right`, `95 → AU4-Brow Lowerer Left`,
`94 → Eyebrow_Raise_Right`, `79 → AU10-Upper Lip Raiser`,
`31 → AU30-Jaw Sideways`, §6.8); id `43` has no counterpart at all, and no stable
offset exists between any id and the name-table index (negative results below).
This does **not** contradict §6.8 — it only means the static table is still missing.

🧪 CONTROL — Negative results (kept so they are not retried):

- `type` is **not** an animation-set curve-palette index: `curve[0] = AU4-Brow
  Lowerer Right` ↔ `type 99`; `curve[2] = Eyebrow_Raise_Right` ↔ `type 94`;
  `curve[6] = AU30-Jaw Sideways` ↔ `type 31`.
- `type` is **not** an FXE name-table index: `names[99] = d0_cs_intro@100@90`,
  `names[31] = Oat`, `names[15] = Squint_Right`.
- The early misparsed `[len][name][u0][u1][u2]` table gives small `u0` values
  (`AU4-Brow Lowerer Right = 21`, `Eyebrow_Raise_Right = 18`, `Wink_Right = 9`,
  `Church = 6`) — not `type` either. `u0` is not a stable offset from `type`
  (some curves differ by 1, others by 68+), and sorting by `u0`/file order does not
  reproduce `type`. For scarecrow some names match (`Size 6`, `Church 7`, `Cage 14`)
  but `OpenWide` has `u0=87`, `type=40`.
- A second table around `0x7000..0x8000` (printable length-prefixed names + three
  u32, e.g. `"Eyebrow_Raise_Right", [95, 796, 1]`,
  `"AU4-Brow Lowerer Left", [99, 805, 1]`, `"Wink_Right", [111, 1342, 2]`, parsed
  by `parse_facefx_link_functions()`) has first values close to but not identical
  with `type`; the relation is unresolved.
- Raw inspection corrected the earlier misparse: the names at `0xF0..0x160` are a
  flat `[u32 len][ASCII]` run with **no** `u0/u1/u2` fields. The old
  `parse_facefx_link_functions()` read the next string length as `u0` and ASCII as
  `u1/u2` (e.g. `values = [21, 758404417, 2003792450]`). A plausibility filter
  (`values[1] < 0x10000 && values[2] < 0x10000`) cut false entries from 226 to 1 in
  `minionmaster.fxe`. The real `type → curve name` table is still missing.

**2026-11-21 REA/Ghidra pass on `FaceFXDLL.dll`** (PE x86,
SHA-256 `9ea22145…9bb726`, Ghidra 12.1.4; all findings are static observations):

- `FUN_10011aa0` registers the link-function type IDs in order **1..12**:
  `1=linear`, `2=quadratic`, `3=cubic`, `4=sqrt`, `5=negate`, `6=inverse`,
  `7=oneclamp`, `8=constant`, `9=corrective`, `10=custom`, `11=perlin noise`,
  `12=clamped linear`. Each has its own RTTI descriptor and a 0x3C-byte object.
  This is the **link-function type table**, not the missing curve-name table.
- Their formula/user-property names come from string data and the constructors:
  linear `y = m*x+b` → properties `m` (default `1.0f`), `b` (`0.0f`);
  quadratic `y = a*x²`; cubic `y = a*x³`; sqrt `y = a*sqrt(x)`; negate `y=-x`;
  inverse `y=1/x`; oneclamp `y=1 or 1/x`; constant `y=c`; corrective
  `x corrects for y` (property `Correction Factor`); clamped linear has
  `clampx` / `clampy` / `clampdir`. These are the named floats stored in
  `FxFaceGraphNodeUserProperty` (the `0x14`/`0x20` records). `FUN_10012270`
  (linear constructor) explicitly registers `m=1.0`, `b=0.0` via `FUN_10013840`.
- Graph node classes present in the DLL: `FxBonePoseNode`, `FxCombinerNode`,
  `FxCurrentTimeNode`, `FxDeltaNode`, `FxMorphTargetNode`, `FxGenericTargetNode`,
  `FxFaceGraphNodeLink`, `FxFaceGraphNodeUserProperty`, plus the Unreal-side
  morph/material-parameter nodes.

Not resolved by this pass: the `type → curve name` table, link-function relation to
bone contributions, and graph start offset. Those need either another RE pass over
the FXE loader or the existing runtime probes.

**2026-11-21 pass on `Overlord.exe.unpacked.exe`** (PE x86,
SHA-256 `f73684ae…c8cbfc7`, i.e. the Steam-DRM-free image). Earlier notes claiming
"no xrefs for Specular Power / shader params" were too strong: the strings exist
and are referenced by code:

- `Specular Power (1.0-64.0)` @ `0x9646c0`, xrefs at `0x494d8f…0x494df6` and
  `0x6bd4ab…0x6bd512` — two property-registration/binding sites.
- `Is Big Bad Boss!` @ `0x989c68`, xrefs at `0x656dc5…0x656e26`.
- Other property labels confirmed in the image: `Specular Color`, `Specular Size`,
  `Specular Strength`, `GlowColorR/G/B`, `Combat Idle Range (>=0.0m)`,
  `Boss Properties`, `Special properties that should only be available to boss
  characters`, `The value that determines which of two opposing characters will be
  driven back, for example in combat and charge.`

Ghidra 12.1.4 auto-analysis did **not** create procedure boundaries at those xref
addresses, so the tag IDs they bind to were not extracted in this pass; the bytes
there are x86 code (e.g. `MOV [EAX+ECX*4],0x989C68` followed by a `REPZ CMPSB` name
lookup), which means a follow-up pass must create/define the functions before
decompiling to recover the numeric field tags.

**2026-11-21 socket_offsets follow-up (byte search, not string search).**
The earlier "magic not found" claim was wrong: `0x0046105A` **is** present as
little-endian bytes `5A 10 46 00` at `0x582946` inside `FUN_00582350`, where it is
loaded with `MOV ESI,0x46105A` and passed to the class dispatcher `FUN_00443AF0`.

- **`0x0046105A` = `TAttachPointList`**, **`0x0046105B` = `TAttachPoint`**.
  `FUN_00587720` literally does `__stricmp("TAttachPointList", …)`;
  `FUN_00587710` returns `0x46105B`; `FUN_00587770` is the `IsKindOf` check.
- RTTI strings exist: `TAttachPointList` @ `0x974C98`, `TAttachPoint` @ `0x9B2364`,
  plus `.?AVTAttachPointList@@` @ `0xA6D2A8` and `.?AVTAttachPoint@@` @ `0xA73EF0`.
  So the earlier note "no `TRE...Socket` RTTI class" was simply looking for the
  wrong name — the engine calls them **attach points**, not sockets.
- Constructor `FUN_00587640` allocates 0x14 bytes per `TAttachPointList`;
  `FUN_005877B0` allocates 0x40 for a related list and `FUN_00587860` 0x1E0.

The exact on-disk TLV layout of `TAttachPointList` (the `socket_offsets` payload)
was not recovered in this pass: the remaining class-ID hits are only name/IsKindOf
getters, and the archive read/write path is inherited through the generic vtable
(`0x9752A4`), not a dedicated per-class function at those addresses.

### 6.11 Native bone tracks and generated mappings

The mappings are embedded in
`crates/treovl-facefx/src/facefx_mapping.rs`
(`FACEFX_RIG_MAPPINGS`):

| Rig | Source | Content |
|---|---|---|
| `minionmaster` (R0) | `python/out/minionmaster.json` | 25 curve names → bone changes; 28 rest bones |
| `scarecrow` (R1) | `python/out/scarecrow.json` | generated linear mapping (README) |
| `expansion` (R2) | `python/out/expansion.json` | 25 curves, 28 rest bones, 10 curves with bones; generated against `chunk_0105_id0x0_face.fxe` |

All three JSON files in `python/out/` are the inputs to `gen_facefx_mapping_all.py`;
regenerate with all of them to avoid dropping a rig:
`python python\gen_facefx_mapping_all.py python\out\*.json --out src\engine\assets\media\facefx_mapping.rs`.

After generation the editor produces bone tracks entirely in Rust and does **not**
load `FaceFXDLL.dll`. Other characters need their own one-time runtime probe.

### 6.12 Mapping workflow

```bat
python python\facefx_mapping_probe.py ^
  --actor "<path>\chunk_XXXX_id0x0_face.fxe" ^
  --set   "<path>\<actor>.fxe" ^
  --rig   "<rig_name>" ^
  --helper "F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\release\facefx_dump.exe" ^
  --dll    "F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll" ^
  --out    "python\out\<rig_name>.json"

python python\gen_facefx_mapping_all.py python\out\*.json --out src\engine\assets\media\facefx_mapping.rs
cargo build
```

The rig name matches the first name in the `.fxe` name table (`--rig minionmaster`,
`--rig scarecrow`, …). `facefx_dump.exe` + `FaceFXDLL.dll` are needed **once** per
rig. Obsolete one-off probes/generators were removed; only the two universal
scripts remain.

### 6.13 Overlord 1 face bones

Unpacking `Resources\Character Minion Master.prp` originally printed
`try_parse_bones: 43/50 invalid bone records; rejecting container`. The 7200-byte
blob (= 50 × 144) is a face-rig/master-bone blob, not a mesh skeleton: valid
records carry FaceFX face-bone names (`Back_High_Attach`, `Head`,
`Lips_Lower_Inner_R`, `Wink_R`, `Squint_L`, `shield_itemem`) interleaved with
garbage at the 144-byte stride. The strict validator correctly refused to build a
`rig.glb`; no asset data was lost.

`parse_facefx_master_bones()` extracts **29 face bones** from the blob at offset
`0x3ca9`, with correct hierarchy:

| Bone(s) | bone_id |
|---|---|
| `Back_High_Attach` (parent 20) | 87 |
| `Jaw` | 89 |
| `Lips_*` | 88, 90..97 |
| `Eyebrow_*` | 98, 99, 102, 105 |
| `Wink_R`, `Wink_L` | 101, 106 |
| `Squint_R`, `Squint_L` | 103, 107 |
| `Eye_R`, `Eye_L` | 108, 109 |
| sideburns | 110, 111 |
| ears | 112..115 |

Use `TREOVL dump-face-bones <prp> 0x3ca9` for JSON output. Project rig discovery
also exposes these as `FaceFX Master Rig [...]` (§5.4).

### 6.14 Overlord 1 attribute table

Ghidra (FaceFX project, program `Overlord.exe.unpacked.exe`) recovered a
string-named attribute schema mapping field names to struct offsets:

- `FUN_006590d0` — field builder. Mode 2 (enumerate) writes e.g.
  `*(char **)(entries + i*0xc) = "Strike Range(m)"`, tooltip `&DAT_0095b304`,
  metadata `0x400201`; mode 0 reads `param_1[0x3d]` → float; mode 1 writes it.
  `"Touch Range(m)" → param_1[0x3c]`; `"Default Weapon Range(m)" → param_1[0x3e]`.
- `FUN_005d45a0` — builds the `"Combat"` group with defaults from `DAT_009d2a58`,
  `DAT_009d2a84`, `DAT_009d2a2c`, `DAT_00959144`, `DAT_009d2a48`, `DAT_0093bc18`
  (struct indices 4..0x13).
- `F:\zzz.txt` (operator-supplied strings export, ~`0x0097d000..0x0098b000`):
  `MaxHealth Description`, `MinionCap Description`, `PhysicalDamage Description`,
  `"A scaling value that is applied to the maximum health of the character..."`
  (`0x0098aab0`, xref → `FUN_006590d0`), `Cast Shadow`,
  `Specular Power (1.0-64.0)`.
- Contiguous field-name strings `0x00989d88..0x0098a2c0` — `Strike Range(m)`,
  `Walk Speed`, `Run Speed`, `Sprint Speed`, `Step Speed`, `Base Damage`,
  `ManaRR (pcnt/sec)`, `Reaction Speed [0..10]`, `Turn Speed (rad/sec)`,
  `Move Acceleration (m/sec2)`, `Contact Radius`, `FaceFX File`,
  `Brightness Multiplier`, `Gib Threshold [0-1]`, … — all xref to the single master
  builder `FUN_006590d0`. Decompiling yields **49 scalar name→struct-word pairs**,
  encoded as `OVERLORD1_COMBAT_FIELDS` with `overlord1_combat_field_index()`.
  Boolean/object fields have no direct scalar offset and are omitted.
- Material builders: xrefs from `Diffuse Texture` (`0x00964084`) and
  `Reflection Mask` (`0x00964188`) lead to `FUN_0048f990`, `FUN_00487fe0`,
  `FUN_00486330`. They yield **6 name→byte-offset pairs**:
  `Diffuse Texture → 0x54`, `Blend Mode → 0x90`, `Blend Value → 0x94`,
  `Reflection Mask → 0xd0`, `Reflection Map` / `Pulse Curve Power → 0x98`
  (different classes) — encoded as `OVERLORD1_MATERIAL_FIELDS`.
- ~~Shader-side strings have no xrefs~~ — corrected by the 2026-11-21 REA pass (see
  §6.9 addendum). They **do** have xrefs, e.g. `Specular Power (1.0-64.0)` @
  `0x9646c0` → `0x494d8f…`, and the property descriptor can be decoded by hand.

#### 6.14.1 Editor descriptors, O2 validation and C++ loops

**2026-11-21 field-descriptor decode** (manual x86 instruction walk; Ghidra P0 on
Windows does not create procedures at these addresses, so no decompiler output):

- Property descriptors are 3 dwords: `[name_ptr][help_ptr][property_type]`, written
  as `MOV [array + index*12 + 0/4/8], ...`.
- Type codes recovered: **`0x400201` = float**, **`0x400206` = bool**,
  **`0x400207` = color**, **`0x466027` = composite/enum property**.
- Concrete pairs with their storage offsets in the owning struct:
  - `Specular Power (1.0-64.0)` → float (`0x400201`), struct offset **`0xd4`** in
    the class using the accessor at `0x494DC2`. Offsets are **class-dependent**:
    the accessor at `0x489DEC` uses the same `+0xD4` for `Height (RND)`, exactly like
    the already-known `0x98` collision between `Reflection Map` and
    `Pulse Curve Power`.
  - `Specular Color` → color (`0x400207`), help text at `0x95b304`.
  - `Wave A/B Scale`, `Wave B Speed` → float (`0x400201`).
  - `Is Big Bad Boss!` → bool (`0x400206`), byte offset **`0x8`**, help text
    `Let's see if you dare to set this variable to true! …`.
  - `Path-Finder Search-Space` → composite (`0x466027`), help text
    `The area that the path-finder searches through in order to reach a target.`.
  - `Combat Idle Range (>=0.0m)` → float (`0x400201`), struct offset **`0x24`**.
- These offsets/types are editor-side facts; the **serialization tag IDs** for the
  shader parameters and the exact bit of `Is Big Bad Boss!` inside `actor_flags`
  were not established by this pass.

**2026-11-21 — bulk property-descriptor extraction.** The descriptor store pattern
in `Overlord.exe.unpacked.exe` is compiled code, so all 507 entries can be recovered
mechanically:

```text
C7 04 88 <name_ptr>      ; descriptor[+0]
C7 44 88 04 <help_ptr>   ; descriptor[+4]
C7 44 88 08 <type>       ; descriptor[+8]
```

Scanning `.text` for `C7 44 88 08`, reading the type immediate at `+4` and the name
pointer at `-28` yields **507 (name, type, address) triples**. Type codes observed:

| Code | Meaning |
|---|---|
| `0x400200` | u32 / integer |
| `0x400201` | float |
| `0x400202` | string |
| `0x400203` | enum / nested value |
| `0x400206` | bool |
| `0x400207` | color |
| `0x400210` | 3-vector |
| `0x40xxxx` | resource link (e.g. `0x410801` animation/texture, `0x460753` multimedia) |
| `0x46xxxx` | class/enum reference |

Selected ground truth from the dump:

- **Material**: `GlowColorR/G/B` @ `0x48B27B/0x48B315/0x48B3AF`,
  `FresnelMin` @ `0x4894F9`, `FresnelMax` @ `0x489593`,
  `Specular Size` @ `0x48D97C`, `Relief Strength` @ `0x48DA16`,
  `Bump Weight` @ `0x4913D9`, `Cull Faces` / `Cast Shadow` / `Receive Shadow`
  @ `0x49CEB6/0x4AC514/0x4AC5A7`.
- **Actor/boss flags** (struct byte offsets recovered from the `MOVZX reg, byte ptr
  [reg+XX]` compare code next to each descriptor):
  `Confusion = 0x08`, `Betrayal = 0x09`, `Slow = 0x0A`, `Submission = 0x0B`,
  `Legion of Terror = 0x0C`, `Legion of Honor = 0x0D`, `Is Big Bad Boss! = 0x08`
  (different class). `CanTarget` is a bool at `0x4C`. These are far more flags than
  the four currently modelled in `ActorFlagsJson` (`casts_dynamic_shadows`,
  `can_be_targeted`, `ragdoll_on_death`, `is_civilian`), so the Rust actor-flags
  model is **incomplete**.
- **Combat/AI**: `Combat Idle Range (>=0.0m)` @ `0x97B9B8` (float, offset `0x24`),
  `Attack Immune Targets` (bool), `Target Priorities` (enum), `Damage values`,
  `Drive-Back Value [0.0..1.0]`, `MaxHealth Description` — present as editor
  labels but not yet mapped to the `80..93` / `250..254` TLV tags.

The extraction recipe above is reproducible; a future pass can dump all 507 into a
machine-readable table and correlate each name with the TLV tag by tracing the
comparison/store code that follows the descriptor.

**Machine-readable dump (2026-11-21):** `python/dump_editor_properties.py <exe> <out.json>`
reads the PE directly (no REA) and produced
`docs/research/editor_properties_o1.json` — **521 entries**, 276 with help text,
**222 with a recovered byte offset**. It handles both `C7 04 88 imm32` and
`C7 44 88 04 imm32` name-store encodings and recognizes `MOVZX`, `MOV` and `FLD`
displacements in the get/set arms following each descriptor. Spot checks:
`CanTarget → 0x4C`, `Confusion → 0x08`, `Betrayal → 0x09`, `Is Big Bad Boss! → 0x08`.
The confirmed offsets are now mirrored in Rust as
`OVERLORD1_ACTOR_FLAG_OFFSETS` / `OVERLORD1_COMBAT_BYTE_FIELDS` in
`field_schema.rs` (with lookup functions and tests), kept separate from the
word-index-based `OVERLORD1_COMBAT_FIELDS` because they belong to different
C++ classes.

**Overlord II validation (2026-11-21).** Unpacked `Char Empire - Regular.prp`
(128 chunks) into a scratch project and ran the same checks:

- `validate`: **103/103** typed chunks roundtrip OK, 0 trailing bytes, 83 unknown-tag
  warnings (mostly material/actor tags outside the O1 whitelist).
- `coverage`: **47 chunks**, 0 lost / 0 shrunk / 0 import errors after extending the
  example's schema enrichment to `AssetKind::Object` (without it, uniform 4-byte
  object scale was rebuilt as a 12-byte vector and showed up as bogus GROWN).
- `cross-validate`: 1 signature conflict — `type=0x00410624 tag=0x2B` is a nested
  container when a reflection map exists (`[REFLECTIONMAP]TX\6`, 27 bytes) and a
  single `0x00` byte otherwise. This is a **legitimate content variant**, not a
  parser mismatch.

**C++ loops for character chunks confirmed in the same pass:**

- tag **117** (effect receptors): `FUN_00728090` iterates objects with class ID
  `0x460754`, calls virtual `+0x84` to read the name, and checks `0x460764` through
  virtual `+0x28`. This matches the Rust `parse_all_effect_receptors` arm.
- tag **128/86** (sockets): `TAttachPointList` / `0x0046105A` (§7.8), verified on
  real PRPs.
- tag **88** (AI actions): dispatch `FUN_00582350` registers 43 type IDs through
  `FUN_00443AF0`; the per-action TLV field layout is still unresolved.

Not resolved by this pass: the editor-name → numeric-TLV-tag map, `raw_flags` bit
meanings beyond the four already in Rust, the detached tags `0x3481` /
`0x5B8D44` / `0x377BA927`, and material-class tags `0x00410624/26/36`.

#### 6.14.2 TLV tag bridge (serializers)

**2026-11-21 — name → TLV tag BRIDGE FOUND.** The missing link is a set of
**serializer functions** that call `FUN_0044CAD0` and then write each field with a
virtual method taking `(object + byte_offset, default, type_flags, TAG)`:

```c
// FUN_00486500 (simple material class)
FUN_0044CAD0(param_1);
vtable+0x10 (in_ECX + 0x54, 0,        0x1e);   // offset 0x54 -> tag 30
vtable+0x18 (in_ECX + 0x8c, 4, 0,     0x1f);   // offset 0x8c -> tag 31
vtable+0x58 (in_ECX + 0x90, 1, 0x28,  0);      // offset 0x90 -> tag 40
vtable+0x48 (in_ECX + 0x94, 0x3f800000, 0x29); // offset 0x94 -> tag 41
```

19 such serializers were found (callers of `FUN_0044CAD0`), e.g. `FUN_00486500`,
`FUN_00488290`, `FUN_00489E70`, `FUN_0048D650`, `FUN_0048E970`, `FUN_0048FC00`,
`FUN_00492830`, `FUN_005214C0` (32 fields). Their `(byte offset → tag)` pairs are
dumped into `docs/research/offset_to_tag_o1.json` — **122 links**.

Combined with the editor descriptors (§ above) this gives concrete class-specific
mappings, for example:

| Editor field | Byte offset | TLV tag | Serializer |
|---|---|---|---|
| Diffuse Texture | `0x54` | **30** (`0x1E`) | all material classes |
| Blend Mode | `0x90` | **40** (`0x28`) | `FUN_00486500` |
| Blend Value | `0x94` | **41** (`0x29`) | `FUN_00486500` |
| Reflection Mask | `0xD0` | **43** (`0x2B`) | `FUN_00488290` |
| (weapon_full) Blend Mode | `0x170` | 40 | `FUN_0048D650` |
| (weapon_full) Blend Value | `0x174` | 41 | `FUN_0048D650` |

These match the material JSONs in the projects (tags 30/40/42/43/44/45/46/47/49).
Offsets are **class-specific**, so the join must be done inside one vtable — the
serializer and its accessor functions share the same vtable (e.g. material class
vtable at `0x964760` contains both `FUN_00486500` and `FUN_00486330`).

**Auto-join by vtable (2026-11-21, partial).** Serializers and their accessors do
share vtables — scanning ±0x80 bytes around each serializer slot found 4 vtables
with both: `0x964784` (FUN_00486500 + FUN_00486330),
`0x9648F4` (FUN_00488290 + FUN_00487FE0), `0x964F54` (FUN_0048FC00 + FUN_0048F990),
`0x9BEDE4` (FUN_00477B490 + FUN_00477B4F0). The naive join is **ambiguous**, because
each accessor repeats every name twice (register + get arms) and every offset twice
(get + set arms); a correct automatic join must parse the arm structure in order
rather than dedupe sets. The manually confirmed pairs in the table above are
unambiguous. `FUN_0048FC00` / `FUN_0048F990` also confirm
`Pulse Curve Power (1.0-32.0)` as a material field.

**Accessor bridge (2026-11-28).** The vtable layout is now confirmed: the
serializer occupies slot N, slot N+4 is the common base method, and the editor
accessor is at slot N+8 (`FUN_00486500` at `0x964784` → `FUN_00486330` at
`0x96478C`; `FUN_00488290` at `0x9648F4` → `FUN_00487FE0` at `0x9648FC`).
`python/dump_material_tag_names.py` follows that slot, then parses the
accessor's raw x86 in source order: each `C7 44 88 08 <type>` descriptor
identifies a name pointer, and the first following `ADD reg, imm32` /
`MOVZX reg, byte [reg + imm]` get-arm gives the byte offset. Joining with the
serializer links produced **63 named tag pairs**, dumped to
`docs/research/material_tag_names_o1.json`; **54** unambiguous ones are mirrored
in `field_schema.json`, including the whole terrain mapping
(`FUN_005214C0`: Terrain Texture Scale 70, Cliff Texture Scale 71, Terrain
Diffuse 41, four cliff diffuse/normal/specular triples 42..47 and 49..53,
Water Waves 1 = 64).
Notable corrections: the `0x8C` field previously called `Resource` is actually
**Depth write mode**; on the weapon_full serializer `0x90` is **NormalMap**,
`0x100` is **Mask (Alpha/Spec/Relief)** and `0x138` is **Specular Color**.
The remaining 68 links stay unresolved: duplicate fields at the same offset
(e.g. FillColorR/GlowColorR at `0x98` on `FUN_0048AB30`) make the join
ambiguous, and some serializers have no recoverable accessor descriptor.

**Actor serializer found (2026-11-21).** `FUN_0065BCC0` (same vtable as the combat
accessor `FUN_006590D0`, at `0x98C1B4` / `0x993B74`) writes tags with the same
bridge pattern:

```c
vtable+0x10 (in_ECX + 0x798, 0,      0x99);  // tag 153
vtable+0x38 (in_ECX + 0x664, &stack, 0x9a);  // tag 154
vtable+0x48 (in_ECX + 0x948, -1.0f,  0x9b);  // tag 155
... up to 0xa7 (167)
```

These tags (153, 159, 161, 166, 167) are present in the real character JSON
`Minion Master_chunk_0063_id0x0.json`, so this is the actor serialization path.
It uses byte offsets around `0x664..0x99C`, while the combat accessor
`FUN_006590D0` uses **word indices** (`in_ECX[0x3d]` etc.) — the two need a
`word_index × 4 → byte_offset` conversion before the join. Tags `80..93` and
`250..254` are not emitted by `FUN_0065BCC0`; they come from another actor class
or a different serializer not located yet.

**Rust mirror (2026-11-21):** `field_schema.rs` now carries two tables with tests:

- `OVERLORD1_MATERIAL_SERIALIZER_TAGS` + `overlord1_material_tag()` — **54** of the
  122 dumped material pairs after joining each serializer to the accessor at
  vtable slot `+8` (§6.14.2). The other 68 remain only in `offset_to_tag_o1.json`:
  a few serializers have accessors whose field offsets cannot be recovered
  unambiguously (duplicate names at the same offset), or no accessor at all.
- `OVERLORD1_ACTOR_SERIALIZER_TAGS` + `overlord1_actor_tag()` — the 13 confirmed
  `FUN_0065BCC0` pairs.

**Search for tags 80..93 (0x50..0x5D):** scanned all **374** procedures in the
actor class region `0x640000..0x660000` for vtable calls ending in those tag
immediates — **zero hits**. `FUN_0065BCC0` writes only `0x99..0xA7`. Combined
with `scalar_preference_for_property()` (TREOVL's own heuristic, ranges
`80..=93 | 250..=254`), this suggests those ranges came from **empirical value
shapes in asset JSONs**, not from a located game serializer. They are not yet
bound to editor names.

#### 6.14.3 Actor flags and raw_flags

**`raw_flags` attempt:** none of the 19 serializers contains the mask constants
`0x20000000` / `0x01000000` / `0x00400000`; the u32 mask is evidently assembled
elsewhere. The boss-flag accessors (`0x656DE4` etc.) are not present in any vtable
as direct addresses — they are registered through a different structure. Further
progress needs a dedicated pass over the actor serialization path.

#### 6.14.4 Accessor architecture

**Accessor architecture (2026-11-21, material example).** Register functions such
as `FUN_00486330`, `FUN_00487FE0`, `FUN_0048F990` all follow the same three-mode
protocol on their first argument:

- `*param_1 == 2` → append descriptor `[name][help][type]` to the property array;
- `*param_1 == 0` → **get** the field value from the object (e.g. `Diffuse Texture`
  returns `this + 0x54`, `Blend Mode` reads a byte at `+0x90`);
- `*param_1 == 1` → **set** the field value at that byte offset.

This gives a reliable editor-name → **byte-offset** map (which is what
`OVERLORD1_MATERIAL_FIELDS` already records), but the functions contain **no TLV
tag**. The tag is introduced by a separate serialization path that was not located
in this pass; the accessor alone cannot answer the tag question. Material class
IDs `0x00410624` / `0x00410626` / `0x00410636` register RTTI/constructors
(`FUN_0048D3D0` etc. call `FUN_00443AF0`), so a class-ID → serializer dispatch
exists, but its tag-writing body is still unidentified.

### 6.15 Static FaceFX SDK clone (2026-11-22)

`crates/treovl-facefx/` is a self-contained FaceFX SDK reimplementation in
Rust — no FaceFXDLL, no editable editor data, no modern SDK. It lives in its
own workspace crate (depending only on `treovl-base`); `treovl-core` re-exports
its modules under the old `engine::assets::media::facefx*` paths. It closes the
four remaining SDK gaps:

- **`editable.rs`** — `EditableFaceGraph` / `EditableNode` / `EditableLink` /
  `EditableProperty` (JSON-serializable property-editor document), plus a
  faithful port of the editor-side `FxCompiledFaceGraph::Compile`
  (`FUN_00A5B800` in Overlord2.exe): terminal collection, post-order source
  walk, name→index resolution, `LFT_` link emission and the `[min,1/min,max,1/max]`
  reciprocal invariant. `decompile()` is the inverse. Kind table (0xBCB458):
  0=combiner, 1=delta, 2=current-time, 3=generic-target, 4=bone-pose,
  5=morph-target, 6=material-param, 7=morph.
- **`runtime.rs`** — `FxAnimSet`, `AnimState`, `Transition` and
  `FxActorInstance` with `play()` / `update(dt)` / `evaluate()` and smoothstep
  crossfade blending between states. `sample_curve()` does cubic Hermite
  interpolation with the on-disk tangents. `bone_poses()` applies the RE'd
  FaceFX quaternion math (sign selection, lerp/slerp, `(r⊗C)⊗acc`).
- **`objects.rs`** — generic tagged `FxObject` model (`FxValue`, `FxObject`),
  class-registry reader and object writer. Shipped files use 7 classes; the
  format has no absolute offsets.
- **`lipsync.rs`** — phoneme-event (`label`,`time`,`duration`) → `Visime_*`
  curve generation with trapezoid attack/hold/release. Raw-audio→phoneme is
  ASR and out of scope; timing comes from an aligner/manual authoring.

**End-to-end proofs** (all on shipped O2 files):
- `borius.fxa` → `decompile` → JSON → `compile` → patch into original FXE:
  **byte-identical** (30,130 bytes, 0 differing bytes) — proves the Compile
  port and serializer are faithful.
- `facefx_play minionmaster.fxe minionmaster.fxa idle_minionmaster` plays 25
  curves / 509 modifiers → 55 weighted bone poses with changing values over
  time.
- `lipsync_build` produced 2 viseme curves from 2 phoneme events.

CLIs: `fxgraph_author {decompile,compile,list,set-link,add-node,remove-node,validate}`,
`facefx_play`, `lipsync_build`. 10 new unit tests (tables, compile ordering,
compile/decompile roundtrip, JSON roundtrip, Hermite, state-machine blending,
registry read, object write, phoneme mapping, trapezoid curves) pass under
`cargo test --workspace`; `cargo clippy --workspace --all-targets -- -D warnings`
is clean.

Honest limit: this is a **format/data SDK** (parse, evaluate, author, write).
It is not a drop-in binary replacement for the proprietary C++ FaceFX SDK.

**2026-11-22 mass validation + renderer-wiring resolution.** `facefx_validate`
checked every shipped O2 file: **22/22 face graphs** decompile→compile→serialize
byte-identical and **22/22 animation sets** structured-parse→reserialize
byte-identical, 0 failures. Semantic census across all graphs: **350 morph
targets, 160 phonemes, 0 material params**. The last number settles the
renderer question: there are no kind-6 nodes in shipped data, so there is
nothing to wire to shader params. A very thorough renderer exploration
(background agent) established:
- renderer is wgpu 31 + Dear ImGui, offscreen render-to-texture (`treovl-render`);
- `ParsedMeshData`, `RenderSubmesh`, `SubmeshDrawData`, `Vertex` and WGSL
  `VertexInput` have **no morph/blend-shape fields** — the shipped meshes carry
  no morph deltas, so a GPU morph path would have zero visible effect;
- `parse_morph_parameters()` (character PRP chunk 149) is only a heuristic
  scan for the constants 5.0/1.0, exported as metadata, never used at runtime;
- FaceFX already reaches the renderer through the **bone/skinning path**:
  `facefx_animation_set_to_clips()` → `merge_clips()` (worker/render.rs:92) →
  `compute_skinning_matrices()` (kinematics.rs:72) → `BonesUniform` →
  `bones.matrices[]` in `shader.wgsl:48-66`. All shipped facial animation is
  `BonePoseNode` (kind 4) driven.

Therefore the concrete "wiring" added is
`runtime::bake_to_facefx_clip()`: it samples `FxActorInstance` over time, turns
`bone_poses()` into the existing `FaceFxClip`/`FaceFxTrack`/`FaceFxKey` dump
format, and feeds the already-working skinning path — **no shader changes**.
Verified: baking `idle_minionmaster` produces 3 samples × N bone tracks at
5 Hz. Building a separate morph-target/shader system would require inventing
geometry the game never shipped and is explicitly not feasible with the
available data.

**2026-11-22 legacy audit + shared quaternion math.** A code audit found one
genuine correctness bug: `runtime::bone_poses()` (the SDK's own implementation)
used `Q::identity()` for both the base and `C` and omitted the DLL's output
convention `(-x, y, z, -w, -tx, ty, tz)`. The verified `clips.rs` path uses
base `(-1,0,0,0)` (FaceFX internal identity), `C = (1,0,0,0)`, accumulator
`(-1,0,0,0)` and the flip at output. Fixed and covered by a regression test
`bone_poses_use_dll_output_convention` (translation-only modifier at weight 1
must give `w = -1`). The ~85-line quaternion implementation existed twice
(`clips.rs::apply_facefx_modifier` and `runtime.rs::apply_modifier`); both now
use the single shared `treovl_base::math::FfxQuat` / `apply_facefx_modifier`
with `to_output()` for the flip, so they cannot drift again. Byte helpers
`find_subslice` (2 copies) and `u32_le`/`f32_le` (duplicated in `graph_eval`)
were consolidated into `treovl-facefx::util`.

**2026-11-22 flying-head root cause found and fixed.** The FaceFX clip
`d1_main@100@20` (and other `d1_main@*` clips) contains a `Back_High_Attach`
bone track whose rig-space translation swings up to **±2.9 units** (samples:
`y=1.09, -2.49, 1.05, 0.0`), an order of magnitude above every facial channel
(Jaw 0.19, mouth corners 0.14). `Back_High_Attach` is a FaceFX attach point that
also lives in the body skeleton; with `Together: OFF` the FaceFX clip is used
verbatim (no `merge_clips`), so that offset detaches the head in the viewport.
Added `render.rs::sanitize_facefx_clip()` — applied to every selected FaceFX
clip before merge/direct use — which zeroes translations on all non-facial
bones (`is_face_feature_bone()` is the source of truth) while preserving
expression channels. Regression test
`sanitize_drops_body_chain_translations_but_keeps_expressions` verifies
`Back_High_Attach.y → 0` and `Jaw.x` unchanged. A follow-up screenshot showed
the head still twisting; rotation analysis (modulo `q`/`-q`) found
`Back_High_Attach` also flips up to 180° (`q=(0,0,−1,0)` at t=3.35), while
other body-rig bones with real rotation are facial (Jaw, Lips). The sanitizer
now also resets rotations to identity `(0,0,0,1)` for a small explicit
`BODY_CHAIN_BONES` list (`Back_High_Attach`, `Back_High`, `Head25`, `Neck`);
facial rotations are preserved. Cross-check: only `Back_High_Attach` among the
109 body-rig bones has an out-of-range FaceFX value (rotDev 1.414, maxT 2.895).

**2026-11-22 mouth amplitude damping.** Next screenshot showed the mouth gaping
too wide. Analysis of `d1_main@100@20`: lip rotations are 43–81° (`Lips_Lower_C1`
43°, `Lips_Lower_Inner_R` 81°, Jaw ~60°) and mouth-corner translations ~0.14 per
side — on a head ~0.4 units that is a 70% width increase. These deltas are in
the face rig's local space but `compute_skinning_matrices()` applies them as
`rest_q * facefx_q` / `rest_translation + offset` on body bones with different
rest transforms, so the raw values distort the mesh. `sanitize_facefx_clip()`
now damps **facial** channels: translations clamped to 0.06 units and rotation
angles clamped to 25° (axis and expression direction preserved) via
`clamp_quaternion_angle()`. Constants are named in `render.rs` so they can be
tuned. Tests: `clamp_quaternion_angle_preserves_axis_and_sign`,
`sanitize_damps_facial_amplitude`. This is a viewer-side compensation for the
rig-space mismatch; a full fix would require the face rig's per-bone rest
transforms from the FACE archive's master bone list.

**2026-11-22 face-rig rest transforms implemented (and honest result).** Added
`treovl-facefx::face_rest` with the 144-byte master-bone-record parser
(`parse_face_rig_bones`), a name index, and `rebase_translation()` /
`rebase_rotation()` implementing `body_delta = body_rest⁻¹ ∘ face_rest ∘ delta`.
During dump generation `build_static_facefx_animation_set()` now loads rest
transforms from `<rig>.facebones.json` (written from the character PRP) or,
as fallback, from `edit/objects/<rig>*.json` in the project, stores them in
`FaceFxAnimationSet.bones`, and writes **absolute** face-rig key positions
(`rest + delta`) so `offset_of()` recovers the true delta. Verified on the O1
`minionmaster` project: 187 bones with real rest (Jaw `(0, 0.324591, 0.156977)`,
Mouth_Corner_L `(0.097286, 0.235962, 0.089706)`) and 389 clips rebuilt.

**Honest outcome:** the face-rig master bone list (`Character Minion Master.prp`)
and the body rig (`Minion master_chunk_0010_id0x0.json`) have **identical** rest
transforms for every facial bone, so the conversion is mathematically the
identity for all shipped rigs. The data fidelity is now correct and future rigs
with different rest frames will be handled, but the viewer-side damping remains
the practical fix for the too-wide mouth — the raw FaceFX deltas themselves are
large (Jaw 0.195, lip rotations 43–81°) in the shipped clips. Follow-up
screenshots (side + front views) still showed an over-wide jaw, so the
damping was tightened from `0.06 / 25°` to `0.035 / 12°`; constants are at the
top of `sanitize_facefx_clip()` and can be tuned further.

**2026-11-22 native-vs-DLL differential (`minionmaster__028_d1_main_206_40`).**
A direct comparison of `edit/facefx/native/` vs `edit/facefx/dll/` found:
- **Rotations match almost exactly**: max deviation 0.0004 (modulo `q`/`-q`)
  across all 28 common tracks — the quaternion pipeline is correct.
- **Translations use a different axis convention**: DLL is Z-up, native is
  Y-up; `native = (dll.x, dll.z, −dll.y)`. After this conversion 24/28 tracks
  agree within 0.02 units.
- **4 tracks differ radically**: `Back_High_Attach` (1.21), `Head25` (0.31),
  `Lips_Lower_C3` (0.13), `_K_Eye_L_END1` (0.11) — native has `(0,0,0)` while
  DLL carries a real rest position. These bones are absent from both the
  body-rig objects JSON and the PRP's 115-bone master list; the DLL obtained
  their initial pose from the live `FxActorInstance`, not from a static file.
- Coverage differs: native 187 bones / 55 tracks / 19 keys, DLL 29 bones /
  29 tracks / 3 keys (sampled coarser).

Face-rig rest sidecars are now written from the source PRP at unpack time
(`Character Minion Master.facebones.json`, 115 bones) and merged by the dump
generator, which fixes the bones present in the master list. The four
face-only bones above remain a known static-data gap; the viewer damping is
the practical mitigation.

**2026-11-22 one-time calibration closes the gap.** Added
`face_rest::calibrate_from_dll_dumps()` (Z-up→Y-up via `(x,z,−y)` and quaternion
conjugation by the −90° X rotation) and CLI `facefx_calibrate <dll_dir>
<facefx_dir>`. Running it on the shipped `edit/facefx/dll/` produced
`dll_calibration.facebones.json` (29 bones) with the previously missing rest
positions: `Back_High_Attach (0, 0.135, −1.198)`, `Head25 (0, 0.310, −0.027)`,
`Lips_Lower_C3 (0, 0.013, 0.129)`, `_K_Eye_L_END1 (0.003, 0.114, 0)`. The dump
generator merges all `*.facebones.json` sidecars, so regenerated native dumps
now carry complete rest data. Re-running the differential after regeneration:
position mismatches > 0.005 dropped from **11/28 to 7/28**, and the remaining
seven are ≤0.0235 (different key sampling times: native 19 keys vs DLL 3) —
the four radical discrepancies are gone. No DLL is loaded at runtime; this is
ground truth captured once into a JSON sidecar. Re-run `facefx_calibrate` once
for any project that has a `dll/` dump folder.

To A/B-test whether the complete rest data makes damping unnecessary, the
viewer reads `TREOVL_FACEFX_DAMP` at runtime: `0` disables damping (raw
FaceFX deltas), `0.5`/`2` scale the default `0.035 / 12°`. No rebuild needed.
A/B testing showed no visible change, pointing upstream of the damping: the
screenshots revealed the **wrong rig selected** — `Embedded Mesh Rig (45
bones)` instead of `Minion master (116 bones)`. `select_facefx_animation()`
now auto-selects the rig with the largest bone-name overlap with the clip's
tracks (ties → larger rig) and updates the UI combo. The body rig has the
facial bones (Jaw rest `(0, 0.324591, 0.156977)`); the 45-bone mesh rig does
not, so FaceFX tracks were largely unmapped.

**2026-11-22 two new viewport visualization modes.**
- **SkinW** (`Skin Weights`) — colors every vertex by its dominant joint and
  shades by the dominant weight. Implemented entirely in the shader: `joints`
  and `weights` are forwarded from `VertexInput` to `VertexOutput` (integer
  varying uses `@interpolate(flat)`), and `fs_main` early-returns a hashed
  per-bone color when `SceneUniform.params.w` (formerly padding) is set. This
  makes vertex→bone binding directly visible — useful for debugging the FaceFX
  rig mismatch above.
- **WireGrid** — replaces the hollow `Wire: ON` shell with a translucent wire
  grid drawn **on the solid surface**. New `surface_wire_pipeline` (LineList,
  alpha blending, `depth_write=false`, `CompareFunction::Always` — depth bias
  is illegal for line topology). `pass.rs` now always draws the solid mesh
  first (unless the classic hollow mode is active) and overlays the wire.
  A **Wire α** slider (0–100%) controls the overlay alpha end-to-end
  (`RenderOptions.wire_opacity` → `upload_submeshes` → `wire_color()`).

**2026-11-25 SSSR temporal disocclusion fix.** Screen-space reflection history
is stored in screen coordinates of the previous frame, so reprojected samples
can belong to a different surface when the camera moves. The resolve pass now
writes a separate history target whose alpha carries the *surface depth* rather
than the hit confidence. Before blending, the current and reprojected depths
are compared (`max(0.0004, z * 0.01)` tolerance) and the history color is
variance-clipped against the current pixel's four-neighbourhood. Temporal
blend weight was reduced from 0.75 to 0.5, history is reset on render-mode and
SSR-strength changes, and zero strength skips the SSR compute passes entirely.
This removes the banding that appeared only after leaving Wire and rotating
the camera. A mesh-only color attachment (`ssr_color`) keeps grid, skeleton and
wire overlays out of the reflection source. The mesh-only source color excludes
the SSR contribution itself: `mesh_out_src()` writes the reflection-free
lighting to `ssr_color`, while the visible color additionally contains
`env_light - env_base`. Without this separation SSR feeds its own output and
the image blows out to white at high strength.

**2026-11-25 shadow depth range fix.** Both light frusta used an OpenGL-style
`[-1, 1]` projection (`sz = -2/(far-near)`, `tz = -(far+near)/(far-near)`).
WebGPU depth is `[0, 1]`, so half the values were clamped and self-shadowing
produced large polygonal dark patches. Both cascades now use
`sz = -1/(far-near)`, `tz = -near/(far-near)` and the fragment shader compares
`lp.z` directly instead of `lp.z * 0.5 + 0.5`.

**2026-11-25 buffer inspection mode.** The `LIGHT` toolbar now has a `Buf`
combo selecting `Off / WorldNormal / MappedNormal / Tangent / Depth / AO /
Shadow / SSR Hit / SSR Color / Gloss / Source`. The index travels as
`SceneUniform.cascade.w` into `fs_main`, which early-returns the requested
intermediate value from the very variables used by the final shading. A debug
view forces `params.x` to the lit path so the Flat preset cannot bypass it, and
the renderer cache key includes the view id. This isolates shading artifacts
without changing the underlying effect state.

**2026-11-27 flat-pipeline buffer views.** The untextured mesh pipeline used
by most level parts had its own tiny shader that ignored `Buf`, so selecting
`MappedNormal` changed nothing for those parts. `mesh_flat.wgsl` now implements
the same 12 debug ids, passes world tangent into the fragment stage, and writes
all three render targets so CORTAO/SSR see untextured geometry too. The `Depth`
view uses the real camera planes: `point_meta.zw` carries near/far and both
mesh shaders linearise with `near*far/(far - d*(far-near))` instead of a fixed
0.1/2000 pair. Both shaders are parsed and validated by a unit test in
`pipelines.rs`. The `Shade -> Scene` preset is now a distinct environment-driven
mode (id 3), `HDRI -> X` restores the neutral environment instead of only
renaming the label, and `lightset` no longer offers an unreachable `Custom`
entry.

**2026-11-27 dark textured meshes.** Normal maps were uploaded as
`Rgba8UnormSrgb`, so sampling the neutral `[128,128,255]` produced roughly
`[0.216,0.216,1.0]`. Unpacking that with `raw*2-1` tilted every normal towards
-X/-Y and left the key/fill lights with almost no diffuse response: placed
objects rendered black. Normal maps and the flat-normal fallback are now
`Rgba8Unorm` (linear data, not color). Default brightness was 0.7; it is 1.0,
and the studio ambient/key/fill terms were raised slightly so dark Overlord
albedos remain readable.

**2026-11-27 terrain ground texture.** The heightfield used to be drawn with
the flat pipeline because it had no UVs. The map's terrain palette
(`Terrain Textures Dwarf`) resolves through the library to a
`terrain_palettes/*.json` whose `textures` array contains a `Base Diffuse`
entry — `terrain_dwarf.dds`, a full-map 2048x2048 ground image. The earlier
attempt used `environment.soil_objects_texture` instead: that 512x512 image is
a decal atlas of transparent soil objects (its first pixels are white with
alpha 0), so tiling it produced the white holes seen in the viewport. Terrain
UVs now select one of the 16 tiles in that image using the vertex's 4-bit
material index and repeat the tile every 64 world units. The source tiles are
not seamless, so the in-tile coordinate uses a mirrored triangle wave instead
of `fract()` — adjacent cells meet at 1 -> 1 rather than 1 -> 0. A small inset
keeps linear filtering from bleeding into the neighbouring atlas tile. Mapping the
whole image once produced large rectangular patches instead of blended
terrain. The palette asset is named after
its BMP, not after `palette_name`, so the lookup scans every terrain-palette
project and matches the JSON's `palette_name`; file matching is by normalized
substring because the on-disk name gains a second `.dds`. The `Terrain` part
now selects a dedicated `terrain.wgsl` splat pipeline: vertex colours carry the
main tile (R), foliage cliff-blend flag (G) and cliff tile (B). Tile indices
are flat per triangle and the atlas UV is derived from world position in the
fragment shader, so a triangle crossing two materials no longer smears one
atlas tile into the other. The level log writes
`TERRAIN_GROUND_FILE` plus `UNTEXTURED_DETAILS` (first 40 meshes) to separate
missing material bindings from intentionally untextured locators.

**2026-11-28 shipped terrain shaders (static RE).** `System.psp` contains
`0139_vs_Soil.hlsl` and `0110_ps_PrimarySoil.hlsl`: the game samples one base
diffuse (`Texels0`) at the vertex `TEXCOORD`, one projected lightmap
(`tex2Dproj(Texels1, i.texcoord1)`) and a normal map (`Texels2`), then
multiplies by `4 * i.color.w` and two directional lights. `ps_SecondarySoil`
and `ps_CliffSoil` are separate passes with their own textures; there is no
per-vertex tile selection inside `ps_PrimarySoil`. Overlord.exe string
inventory contains `Terrain Texture Scale`, `Terrain Diffuse`,
`Terrain NormalMap`, `TGCTerrain`, `TGCTerrainScene` and `TGCSoilCover`. This
explains why the authored `terrain_dwarf.dds` carries region patches directly.
Our `terrain.wgsl` remains an approximation: it derives UVs from world
position because the terrain chunk does not contain the game's vertex
`TEXCOORD`/`TEXCOORD1` streams, and it cannot reproduce the lightmap pass.

**2026-11-28 Workbench Class Browser.** A static REA pass over
`Overlord.exe.unpacked.exe` (SHA-256 `f73684ae...`) recovered 207 `TGC*`
engine type names with their string addresses into
`crates/treovl-imgui/assets/engine_classes.json` (overridable through
`TREOVL_DATA_DIR`). The Workbench `Class Browser` tab shows them grouped by
family with a filter and an address toggle. Inheritance is **not** fully
recovered — the panel is a type registry plus the vtable facts below, not the
complete CodeBrowser inheritance graph.

**2026-11-28 vtable links for terrain classes (static RE).** Following the
name-string xrefs to the tiny `mov eax,<string>; ret` getters gave the vtable
slots: `TGCEntity` 0x96c264, `TGCTerrain` 0x96e528, `TGCTerrainScene` 0x96e5e8,
`TGCSoilCover` 0x96e658, `TGCTerrainSet` 0x96e564, `TGCResource` 0x968ecc.
Their constructors (`FUN_004f6b70`, `FUN_005255d0`, `FUN_005184f0`,
`FUN_0051e1b0`) first assign the common base vtable `0x95a4ec` and then the
derived vtable, so that base is shared by Entity, Terrain, TerrainScene and
SoilCover; its class name was not recovered. `TGCTerrain` and
`TGCTerrainScene` share 7 of 13 vtable slots at identical indices, and
`TGCSoilCover` shares 5 of 13 with them. `TGCTerrainSet` shares 21 of 32 slots
at identical indices with `TGCResource`, strong evidence it derives from it.
These facts are stored in `engine_classes.json` and shown in the Class Browser;
they are static observations, not runtime-verified inheritance. A second pass
added `TGCSoilCoverManager` (0x96e690), `TGCTerrainTypeList` (0x96e814) and
`TGCTerrainData` (0x96e4b4), all with the same base `0x95a4ec`;
`TGCFlatBottomPlacerResource` (0x96de48) points at base `0x9ac3ec`, whose
region contains the name `TPushableOR` (candidate, not confirmed).

**2026-11-28 verification of the docs-fed facts (fresh Ghidra pass).** The
four RTTI strings were confirmed at their exact addresses: `TAttachPointList`
0x974C98, `TAttachPoint` 0x9B2364, `.?AVTAttachPointList@@` 0xA6D2A8,
`.?AVTAttachPoint@@` 0xA73EF0. `FUN_00582350` disassembly contains
`MOV ESI,0x46105A` at 0x582946 and `MOV ESI,0x46105B` at 0x58295A, each
followed by a call to dispatcher `FUN_00443AF0`; the immediate bytes
`5A 10 46 00` start at 0x582947, one byte later than the old note claimed.
`FUN_00587710` is `mov eax,0x46105B; ret`, confirmed. `FUN_00587720` compares
`TAttachPointList` **and also** `TEObjectList`/`TEObject`, so the IsKindOf set
is wider than the earlier note. The three material vtable pairs were confirmed
byte-for-byte: 0x964784 (0x486500 + 0x486330), 0x9648F4 (0x488290 + 0x487FE0),
0x964F54 (0x48FC00 + 0x48F990). For the actor pair both functions occur in
both vtable regions, but at 0x98C1AC/0x98C1B4 and 0x993B74/0x993B7C — the old
note gave one slot address from each region. `TAttachPointList`'s constructor
`FUN_00587640` assigns base 0x95a4ec then 0x9752a4, confirming the generic
vtable claim.

**2026-11-28 terrain tile baking.** Flat per-triangle tile indices left
triangular staircases at material borders (visible as dark triangular trails).
The loader now bakes one diffuse texel per terrain grid cell: for each vertex
it samples the main/cliff atlas tiles at that world position, blends them by
the vertex's foliage flag and writes the result to a `width x height`
diffuse image. `terrain.wgsl` then uses ordinary bilinear UVs, so the border
between materials is filtered by the sampler instead of following triangle
edges. The bake supersamples 4x per grid cell and bilinearly interpolates the
vertex tile indices, because a single texel per cell looked soapy after
filtering.

**2026-11-28 expanded vtable graph.** A second static pass resolved name
getters and base vtable assignments for 24 more engine types. The graph now
contains 20 vtable records, including `TGCResource` 0x968ecc,
`TGCResourcePackList` 0x968f54, `TGCEntityList` 0x968d54,
`TGCEnvironmentSetResource` 0x969194, `TGCLayer` 0x9690ac,
`TGCLayerIDList` 0x969688, `TGCMapStateList` 0x96970c,
`TGCResourcePackRPL` 0x9698d0 and `TGCResourcePackListRPL` 0x96990c — all with
base `0x95a4ec`. `TGCResourcePackSelection` 0x968fdc has base vtable 0x96b69c,
identified as `TGCResourceManager` by its name getter at 0x96b6c8.

**2026-11-28 terrain tile bake moved to GPU.** The CPU supersampling pass is
gone. `terrain_bake.wgsl` is a compute shader that takes packed vertex tile
indices (`main | blend<<8 | cliff<<16`) plus the atlas texture and writes the
`grid*4` diffuse image into a storage texture; `terrain.wgsl` samples that
GPU-owned texture through a dedicated bind group. `WgpuRenderer::bake_terrain`
uploads the small index/atlas inputs and dispatches the pass once per level
load. `TerrainSource` carries the data from the level loader to the render
thread, and the render cache key includes a terrain epoch so rebakes invalidate
the frame.

**2026-11-28 `FxFaceGraphNodeUserProperty` in-memory layout.** A static pass on
`bin/FaceFXDLL.dll` (SHA-256 `9ea22145…9bb726`) confirmed the class is
registered with object size `0x20` (`FUN_10010540`) and constructed by
`FUN_100104d0` → `FUN_100105d0`. Its 32-byte in-memory layout is:
`+0x00` vtable (FxNamedObject, then FxFaceGraphNodeUserProperty), `+0x04`
FxNamedObject reference, `+0x08` FxName data pointer, `+0x0c` FxName
length/flags, `+0x10` f32 zeroed by `FLDZ`, `+0x14` f32 value written by
`FUN_10010d20`, `+0x18`/`+0x1c` two zeroed ints. The archive reader is vtable
slot `+0x0c` = `FUN_100107d0`: it reads two u32 through `FUN_10008020` (the
on-disk `FxName` is `u32 count` + `count × u32`, per `FUN_10006150`) and one
f32 through `FUN_10008080`, then writes it to `+0x14`. The array reader `FUN_1000D480` shows that `0x20` is the **in-memory** object
stride (`uVar1 << 5` allocation, `+0x20` loop step), not an on-disk record size:
each object is deserialized by the virtual `FUN_100107d0` call, which consumes
only `FxName` (u32 count + count×u32) plus one f32. For the observed one-hash
names that is 4 + 4 + 4 = **12 bytes on disk**. There are no tail bytes to
classify; the previously reported "unknown tail" was a misreading of the
0x20 in-memory stride as a disk record width.

**2026-11-28 cleanup of false-positive parents.** Addresses
0x9d2a28, 0x9d2b14, 0x9d2c48, 0x9d2d98 and 0x9d2a64 were checked by reading
their first eight words: none contains code pointers, so they are not vtables
but data fields captured by the earlier constructor-byte scan. Their owners
(`TGCEnvironmentSet`, `TGCLocalImage`, `TGCTerrainSet`, `TGCTerrainTypeList`,
`TGCEntityViewRegion`, `TGCActivateMapTCD`, `TGCPoint`) now point at TEObject,
whose vtable is written in their constructors. `TGCRegistry`'s helper
`FUN_0040ae90` writes TEObject then 0x95b3e8 at object offset 0, so its real
parent is `TGCPropertyList` (0x9600d4 was a subobject vtable, not the parent).
`TGCHeightRegion`, `TGCMoveRegion` and `TGCMoveFieldList` constructors write
TEObject before their own vtable; all three now resolve to TEObject.

**2026-11-28 more base names and null parents.** Full slot scans named
`0x967384` = `TRECamera`, `0x9668c4` = `TRELibrary`, `0x99e0c4` = `TCustomBE`,
`0x9930f4` = `TCTouchSkillAE`, `0x98bee4` = `TCharacterE`, `0x9bee84` =
`TLocalView`, `0x960ed4` = `TECriticalSection`, `0x962284` = `TRERenderer` and
`0x968ccc` = `TSFXResource`. For classes whose constructor delegates to a
helper, reading the *last* vtable pointer written by that helper gave their
real parents: `TGCCamera`→`TRECamera`, `TGCDictionaryManager`→
`TECriticalSection`, `TGCEntityManagerRoot`/`TGCLocalEntity`/
`TGCSceneDispatcherE`/`TGCTimer`→`TGCEntity`, `TGCRenderer`→`TRERenderer`,
`TGCSFXSettings`→`TSFXResource`, `TGCSceneDispatcherV`→`TGCView`.
`TGCRegistry` points at unnamed `0x9600d4`; `TGCHeightRegion`,
`TGCMoveFieldList` and `TGCMoveRegion` remain unresolved.

**2026-11-28 base vtable named: TEObject.** The full slot run of vtable
`0x95a4ec` was scanned; slot `0x95a518` points to getter `0x406e90`, which
returns the string `TEObject`. The shared base of most engine classes is
therefore `TEObject`, not an unnamed root. The remaining orphan base addresses
produced no readable class name from their vtable slots and stay unresolved.

**2026-11-28 parent edges for all 200 classes.** A static pass read the first
128 bytes of each class constructor (found via xrefs to its vtable start) and
collected vtable-region pointers written before the derived vtable. The result
is stored in `engine_classes.json` under `parent_index` for all 200 classes and
is used by the Class Browser tree. Most classes point at the unnamed base
`0x95a4ec`; a few named parents were resolved (`TGCResourceManager`,
`TGCScript`); several entries remain `null` where no constructor/xref was
found, and some addresses have no recovered class name. These are static
observations from constructor prologues, not runtime-verified inheritance.

**2026-11-28 Class Browser inheritance view.** The `Class Browser` tab now
has a `Tree` toggle: it renders a parent/child tree built only from
`engine_classes.json` (`vtables` base links), with an explicit
`base 0x95a4ec (unnamed)` root for the shared unnamed base. The flat family
grouping remains available. All graph data is file-backed and
`TREOVL_DATA_DIR`-overridable, so later sessions do not need Ghidra to browse
the recovered vtables; only new research questions require a fresh binary pass.

**2026-11-28 terrain vertex streams (static RE, partial).** `vs_Soil` consumes
`POSITION/NORMAL/COLOR/TEXCOORD/TEXCOORD1`; `ps_PrimarySoil` samples the base
diffuse at `TEXCOORD`, a projected lightmap via
`tex2Dproj(Texels1, i.texcoord1)` and a normal map from `Texels2`, multiplying
by `4 * COLOR.w`. `FUN_0051cff0` registers the `TerrainLightMap` and
`TerrainShadow` shader constants, so the lightmap is a runtime render target,
not an unpacked asset — there is no lightmap file in `Extract`. The terrain
palette JSON contains no authored `Terrain Texture Scale` value, so the UV
scale is a runtime constant. The terrain class vtable (0x96e528) exposes only
name getters/destructors; the code that writes the vertex streams was not located in this bounded pass:
`FUN_0051cff0` only registers shader constants, `FUN_005255d0` is the terrain
constructor, and the terrain vtable exposes only name getters/destructors.
`d3d9.dll` has a single import, so `CreateVertexBuffer` is reached through a COM
vtable rather than an import, which makes a string/xref-only search insufficient. Our CPU-baked atlas remains a practical
approximation, not the original game pipeline. These facts are also in the
Class Browser `doc_facts` entry "Terrain shader streams".

**2026-11-28 exact shipped terrain shader semantics.** The decompiled
`System.psp` shaders settle how the game's two texture-coordinate streams are
used, even though the code that fills the vertex buffer is still not located:

- `vs_CliffSoil` (`0105`) passes `TEXCOORD.xy` straight through to `TEXCOORD`
  and computes `TEXCOORD1 = mul(float4(position, 1), TM)`, where `TM` is the
  texture matrix for the projected lightmap. It also derives
  `TEXCOORD5 = clamp(0.5 - TEXCOORD1.xy, -0.5, 0.5)` for cliff blending, so the
  input `TEXCOORD1` already holds normalized map-space coordinates.
- `ps_PrimarySoil` (`0110`) samples base diffuse `Texels0` at `TEXCOORD`,
  reconstructs a tangent-space normal from the normal map `Texels2`, and
  returns `4 * i.color.w * (DL0 + DL1 + tex2Dproj(Texels1, TEXCOORD1) + spec)
  * diffuse`. The projected lightmap is one additive term, not a multiply.
- `vs_SoilShadow` / `ps_SecondarySoil` / `ps_CliffSoil` are separate passes with
  their own textures, so there is no per-vertex tile selection in the pixel
  shader.

Consequences: the authored `terrain_dwarf.dds` is a full-map image whose UVs
are generated at load time from the grid; our GPU bake substitutes for those
missing `TEXCOORD` streams. `Terrain Texture Scale` (editor field at terrain
class offset `0x4C`, TLV tag **70**) is the scale factor for that generation,
and its accessor at `0x521750` reads/writes exactly that offset. The lightmap
is a runtime render target (`TerrainLightMap` / `TerrainShadow` constants
registered by `FUN_0051CFF0`), so no on-disk asset can make it byte-exact;
our two-light Lambert term in `terrain.wgsl` is a deliberate approximation.

**2026-11-28 data-driven locator models.** `assets/locator_models.json`
(TREOVL_DATA_DIR-overridable, embedded fallback) now maps OMP marker
categories to real library meshes: `ZoneMarker` → `Charm_Walknode_COLL`,
`Entity` → `pSphere21`, `PlacementObject` → `pSphere11`, `PropObject` →
`TestSphere`, `Mechanism` → `FireCharm_COLL`. `editor_categories` lists the categories offered as checkboxes in the viewport
toolbar (`MARK` row at the bottom, with short labels from `short_labels`). **Nothing is hidden by default**: the checkboxes are
the only way to hide a category. Filtering happens at render time in
`SceneRenderer::level_part_visible`, so toggling is live without reloading the
level and does not affect marker assets that resolve normally. Unresolved
markers without a configured mesh keep their shape/size cube from
`marker_visuals.json`. All five model names were verified
against the indexed `named_map.json` of the unpacked projects. Level loading
tries these models after name/template resolution and before the actor
fallback, so markers with real references are unaffected. The DONE log now
reports `locator_models=N`. This is a deliberate editor interpretation, not
shipped game data.

**2026-11-28 OMP master fields 0x25 / 0x27 (raw chunks).** A standalone OMP
unpack exposes the map container's raw fields under `data/0/20/*`. Field `0x21`
is the expected 512x512 u32 terrain grid. Two fields are currently ignored by
our OMP parser:

- `0x25` (`131072` bytes = 512x512 x 4 bits, or 256x256 x 16 bits). Decoded as
  4-bit values it forms a structured two-copy mask aligned with the terrain
  grid; the nibbles correlate with terrain material indices but are not a copy
  of them (e.g. `main_texture_idx=0` averages 1.36, `=1` averages 5.77). This is a
  strong candidate for the per-vertex lighting/occlusion data that the shipped
  `ps_PrimarySoil` samples from `Texels1` — the earlier conclusion that the
  lightmap exists only as a runtime render target needs revising. A later
  statistical pass argues against the lightmap reading: field `0x25` values
  0 and 15 dominate (219k / 34k of 262k), intermediate values 3/7/8/12/14
  are ~1.3k each; average terrain slope rises 56.9 (mask 0) → 88.7 (mask 15),
  and mean distance from map centre falls 201 → 164. This is a per-vertex
  **soil/cliff blend mask**, not a distance-based LOD and not a lightmap. The loader
  now unpacks field `0x25` to one byte per vertex, uploads it as an Rgba8Unorm
  texture (group 3 of the terrain pipeline), and `terrain.wgsl` samples it at
  the baked terrain UV as the additive `t13` term. Levels without the field
  bind a neutral white map. A missing base diffuse no longer removes the
  heightfield — `terrain_part` binds a neutral 1x1 atlas instead, so the
  authored shape and lightmap stay visible (`TERRAIN_GROUND_MISS` still logged).
  The app now keeps `game_root` separately from `library_root`: scanning a
  single unpacked folder for inspection no longer loses the game's terrain
  palettes. Lookup also walks `<game_root>/Extract` project folders directly,
  and a game root is auto-detected from a level path with `Extract` +
  `Maps`/`Resources` among its ancestors. Lightmap UV is now editor-controlled
  instead of hardcoding a half: the `LM` toolbar row exposes scale U/V, offset
  U/V, rotation, intensity, ambient and flip V, uploaded through
  `SceneUniform::lightmap_uv` / `lightmap_extra`. Following the soil/cliff-mask
  finding, field `0x25` native nibbles now feed `pack_terrain_tiles` as the
  main/cliff blend weight (fallback: foliage value for older maps), and the
  additive lighting term defaults to Int 0 / Amb 0.55 — the texture can still
  be sampled via the LM controls for experiments. The `Buf` combo gained a
  `SoilMask` debug view (index 13) that renders field `0x25` in grayscale.
  `MaskBlend` (Buf 16) colours the same transformed mask semantically:
  green = base soil, red = cliff, mixed = actual blend weight. The LM/MSK
  toolbar row controls it. Terrain also honours the other `Buf` modes 1–12
  with mesh-like semantics (normal, tangent, linear depth, AO/shadow/SSR
  placeholders, gloss, source), 17 Albedo (baked diffuse only), 18 LightingOnly
  (light term only), 19 TileIndex (packed main/cliff/blend values via a storage
  buffer and the flat vertex index). A dedicated `MSK` row controls
  SoilMask/MaskBlend independently of LM (scale/offset/rotation/flip/invert),
  and a `TIDX` row remaps TileIndex per channel: R/G/B each get a scale and
  offset, both slider and exact numeric input. The Studio Workspace
  window now forces a 460px height (`Condition::Always`) because `imgui.ini`
  persisted a shorter size and hid the new rows. TileIndex revealed that the bake decoded
  `cliff` as a single bit, forcing mask=1 regions onto empty atlas tile 15;
  it now reads the full 4-bit index, matching the debug view. VFX particles
  discard themselves in any debug
  mode so their specks do not survive SolidWhite/SolidBlack. `Blk`/`Wht` checkboxes (Buf modes 14/15) paint the
  whole scene solid black or
  white in all vertex pipelines, to isolate geometry from texture/lighting. It
  uses the same transformed UV and invert flag as the lighting term, so LM
  scale/offset/rotation can be tuned while watching the raw mask. Default
  lightmap UV is `scale=(0.5, 1.0)`, `offset=(0.25, 0.0)` to centre the useful
  half of the 512-wide map. The same transform now runs inside
  `terrain_bake.wgsl`: the soil mask is bound at compute bindings 4/5 and its
  sampled value becomes the main/cliff blend, so LM sliders change the visible
  material blend live (the bake re-runs on parameter changes). Its uniform
  buffer is 80 bytes (8 u32 + 2 vec4 + u32, padded to 16); a 64-byte buffer
  caused a GPU validation crash on level open. The shipped `TexC_NEW` 4x4
  diffuse atlas has one truly empty cell (tile 15); by user request there is
  no fallback — empty atlas cells render black, as authored.
  The terrain
  WGSL struct must
  declare `inv_view_proj` between `point_colors` and these controls or the
  slider bytes land in the wrong uniform slots (regression test
  `scene_uniform_lightmap_layout`). The Studio Workspace window no longer has
  a fixed 118px height that hid the MARK/LM rows. Terrain diffuse bake emits
  8 pixels per grid cell (4096x4096 for 512x512); the on-disk lightmap is
  bilinearly upsampled 4x to 2048x2048. Each LM slider has an adjacent
  `input_float` field for exact numeric entry. The `Amb` value is a scene-wide
  ambient term: terrain adds it to the baked map, `mesh.wgsl` and
  `mesh_flat.wgsl` add it to object lighting too. `lightmap_extra.w` is a bit
  field: bit 0 flips V, bit 1 inverts the sampled luminance (`Inv` checkbox). Defaults sample the whole map
  once (scale 1, no rotation), so both halves remain available to experiment.
  The 3D axis gizmo now draws X/Y/Z letters from line-segment glyphs. The old auto-scan of `parent.parent`
  (which picked `Maps` and overwrote `game_root` with 36 assets) was removed:
  auto-scan now uses the detected game root.
  Other Spawning Pit fields: `0x24` = f32 `36.0`,
  `0x26` = `1`, `0x28` = `1`; their semantics are still unknown.
- `0x27` (`256` bytes) is a 16x16 grid of small region ids (0..3). Present in
  all three `Maps/Tower/*.omp` maps, absent from `PlayerMap.omp`; the Spawning
  Pit has regions 0..3, Tower is all zero, Tower_Dungeon has one small region.
  Likely a multiplayer spawn/territory zone map, but the exact engine semantics
  are not confirmed.

`export-assets` emits these under `edit/raw_chunks` only when they are not
claimed by another processor; the folder is generated, not part of the raw
unpack. The diagnostic decoders used for this pass were temporary.

**2026-11-28 full OMP field audit (`SlaveCamp.omp`).** Field 11 is the
dependency **index** for actor markers (values like 61, 41, 5 match the parsed
dependency records), not a table position — template builders now index both
spellings, and the template index now also seeds direct `MESH\N` entries
(field 11 sometimes addresses a mesh, not an OBJ). Mesh resolution rose from
**0 to 780 of 1285** marked spawners (Entity 351, PlacementObject 206,
LightMarker 59, Player 1 48, b_thrower1 42, Mechanism 49, Halflings 25).
The remaining 421 Entity misses all point at dep 0/1 with object 45/52/59 —
not addressable in those dependency archives; likely a shared character-table
index rather than an OMP dependency. That hypothesis was checked against the
782-entry library character index: entries 45/52/59 are unrelated actors
(`Rose`, `Virgin_TowerObject_Dummy`, `Dead Dwarf 1`), so the library's scan
order is not the game's table either. Resolving these 421 refs needs the
engine's own character registry, not the unpacked archives.
Field 60 triples are not mesh ids either: they are `(small id, ASCII4, ASCII4)`
name chunks, e.g. `[8, 0x79616C50, 0x31207265]` = `"Play" + "er 1"`,
`[9, "Half", "ling"]`, `[8, "b_sl", "aves"]`. Tags 22/23 are fixed-point X/Z
(x2 rounded), so these markers genuinely carry no mesh link. Master field
`0x24` is 36.0 on Spawning Pit and 16.0 on SlaveCamp, `0x26` is 1 on all five
maps checked, `0x28` is 1 on all but PlayerMap; semantics remain unknown.
Environment day/night presets are parsed (`Env Wizard Fight` /
`Env Wizard Fight red dark`) but lighting presets are still set manually.

**2026-11-28 OMP template reference audit (`SlaveCamp.omp`).** The map has
1325 spawners, 1285 carrying a field-11 reference, but none resolve to a mesh:
e.g. `Entity_13` yields `(dep=0, object=58)` while dependency 0
(`Character Peasant.rpk`) only has OBJ indices `0,1,2,5,8,10..13,30..35,90,
96,99,102,103` in the unpacked library. Template builders now map dependency
*position* (not the stored `index` field) to library projects, which aligns
with those references, but the referenced object numbers are still absent —
either the RPK dependency is not fully unpacked or field 11 is not a template
reference for these marker categories. A fresh per-dependency unpack of all
nine archives confirmed the source data is complete and still has no `OBJ\58`;
moreover `Entity_13`..`Entity_20` all carry the *same* field-11 value, which
points to a category/type constant rather than a unique object link. Tags 22
and 23 were checked too: for `Entity_13` position `(326.217, 29.334, 150.311)`
they are `652` and `300` — i.e. **fixed-point X/Z coordinates (x2 rounded)**,
not mesh ids (verified on five consecutive markers). These markers carry no
mesh reference at all; our substitutes remain the only visible geometry. The 944 "objects" shown in the viewport
are our `locator_models.json` substitutes, not shipped meshes.

**2026-11-28 bone-sniffer false-positive warnings.** Repeated
`try_parse_bones: 451/456 invalid bone records (first at +0x0)` messages came
from arbitrary chunks whose byte length happened to be a multiple of the 144
bone stride (e.g. `Structures Palisade/chunk_0253_id0xF6.bin`, 65,664 bytes =
456 records of noise). `try_parse_bones` now pre-checks the first record for a
printable ASCII bone name and a finite quaternion; obvious non-skeletons are
rejected before the full validator, with a regression test.

**2026-11-28 OMP object sniffer false positives fixed.** A full `export-assets`
pass over a standalone OMP unpack (`F:\zzzzzzzzzzzz`, 661 chunks) initially
reported 25 processor errors: `TREMechanism` / `TRELightMarker` chunks failed
with "Failed to locate inner Object typed container payload". Root cause was the
sniffer's byte-pattern detection: an object type id appearing anywhere in the
first 512 bytes of an OMP spawner record classified the whole chunk as
`AssetKind::Object`. `find_object_payload()` in `object/export.rs` is now shared
with `probe_object`, so a chunk is only an Object when a real typed container
sits at a chunk boundary. `ActorPlacement` (`hi=0x004640`) was also added to the
sniffer's direct-object family — it is a genuine object and a regression test
still requires it to sniff as Object. The same export now completes with zero
errors: 618 typed chunks validate with 0 trailing bytes and 0 roundtrip
failures (595 unknown-tag warnings are expected OMP tags); 43 raw scalar/string
chunks are intentionally not typed containers; `edit/raw_chunks` appears after
`export-assets` (it is generated, not part of the raw unpack).

**2026-11-28 locator model search (negative).** The white cubes in
`PlayerMap.omp` were checked against all 176 unpacked projects: neither
`named_map.json` mesh/model entries nor `edit/meshes` contain assets named
`ZoneMarker`, `PlacementObject`, `Entity_*`, `Sheep` or `Enemy`. The raw
markers themselves carry `mesh_ref_ids=None`, `tag22=None`, `tag23=None`,
`template=None` — there is no mesh reference in the data to resolve.
`System Content1`/`System Content2` are unpacked and indexed (75/440 meshes:
weapons, blockers, charms) but have no marker visuals. Unlike actor markers,
which carry resource ids in tags 22/23, zone markers are pure editor anchors.
A data-driven category→mesh override would be needed to show a model there.

**2026-11-28 zero-origin marker cleanup.** `PlayerMap.omp` starts with two
`Player 1` markers at `(0, 0, 0)` with no template reference. The character
fallback turned them into a stray white character at the corner of the terrain.
Actor assembly and placeholder creation now skip zero-origin, template-less
markers. The remaining white cubes are genuine locators: the shipped map has
228 markers (`ZoneMarker`, `PlacementObject`, `Entity_*`, ...) with no mesh
reference at all, so no mesh can be resolved for them from the library.

**2026-11-28 OMP mesh resolution audit (wrong objects fixed).** A library-wide
audit of `Tower_Spawnpit.omp` showed why many placed meshes were wrong: the
loader resolved `inst.mesh_ref_ids` through a **global** `by_chunk` map first.
For example `PLAYERSIDE` with ids `[8, 2036427856, 824210021]` resolved to
`Breakables_Sewers/.../chunk_0008_id0x1.bin`, and `Player 1_3` with
`[103, 73, 15]` to `Breakables_Sewers/.../chunk_0103_id0x60.bin` — arbitrary
first-alphabetical matches, not the referenced archive. The OMP template
reference `(dependency, object)` is dependency-scoped and maps to the correct
mesh through `build_object_template_index`, but it was reached only after the
bogus global hit. Level loading now tries the template reference first, then
the named asset, and only then raw ids; `AssetLibrary::resolve` also prefers a
named match over global chunk ids. The audit is kept as the ignored test
`omp_resolution_audit` in `library.rs`.

**2026-11-28 infinite viewport-filling ground grid.** The old grid was a
finite line buffer whose radius came from the Far slider, so at wide zoom it
ended in the middle of the viewport. `fs_infinite_grid` in `mesh.wgsl` replaces
it with a fullscreen triangle: a world ray is rebuilt per pixel from
`inv_view_proj`, intersected with `y = 0`, and minor (1 unit) / major (10 units)
lines are drawn with `fwidth` antialiasing and distance-based fading. The axis
lines keep their red/blue tint. `SceneUniform` gained `inv_view_proj`, filled
from the frame's `view_proj.inverse()`. Depth comes from `@builtin(frag_depth)`
with `LessEqual` and no depth write, so solid geometry still occludes the grid.
The former `build_gpu_grid_vertices` path remains only as a public helper; the
line buffer now carries skeleton/debug overlays alone.

**2026-11-28 OMP basis check (-90 X belongs in the loader).** The
`Tower_Spawnpit.omp` screenshots and a data probe settled the full chain:
spawn is `(194.1, 51.9, 328.2)`, spawners `(244.5, 42.6, 326.3)` and
`(414, 45, 294)` — X/Z span hundreds, Y is the small elevation, so authored
data is Y-up. But every renderer vertex shader starts with the DX9 conversion
`base_world_pos = (x, -z, y)`, i.e. it **expects Z-up buffer data**. Removing
the loader's -90 X made the map stand vertically (confirmed by screenshot), so
the correction is restored in both `bake_level_transform` and `terrain_part`:
authored Y-up → -90 X → Z-up buffer → shader DX9 → Y-up world. The terrain
heightfield stays authored as `(x*2, height, y*2)` and glTF/OBJ exporters are
unchanged. `terrain_basis_is_y_up` in `terrain.rs` checks the shipped map with
height on Y (max 127.94) and grid on X/Z (extent 1022) before the correction.

**2026-11-28 `ps_PrimarySoil` formula ported to `terrain.wgsl`.** The terrain
fragment now follows the shipped shader's structure: baked diffuse `t0` is
multiplied by `4 * COLOR.w * (DL0 + DL1 + lightmap + spec)`, with the
BC5-style normal reconstruction (`t2 = 2*(t1-0.5)`, `t3 = sqrt(1-dot(t2,t2))`,
`t4 = -2*(t1.yx-0.5) + t3*n.xz`) preserved verbatim. Because the OMP chunk
stores splat indices where the game stores per-vertex light attenuation,
`COLOR.w` is substituted by a constant `0.14` (4*0.14 keeps the former
exposure). The additive lightmap slot projects the scene shadow map through
`light_view_proj` — the same `mul(position, TM)` + `tex2Dproj` shape as the
shipped shader — with an ambient floor of `0.35` for shadowed areas; when
shadows are disabled the slot is a flat `0.55`. The terrain draw bind group now
binds the neutral 1x1 normal map to group 1 binding 2 so the reconstruction
reduces to the vertex normal until a terrain normal atlas is authored. This is
closer to the shipped pipeline than the old two-light Lambert term, but the
lightmap term is still a substitute for the runtime render target.

**2026-11-28 full vtable index persisted.** A single static pass scanned the
executable's `.text` for `mov eax,<class-name>; ret` getters (200 found) and
the vtable region for pointers to those getters, recovering exact vtable starts
for all 200 classes. The result is stored in `engine_classes.json` under
`vtable_index`, so later work can look up any class vtable without reopening
Ghidra. The detailed `vtables` section keeps base-vtable assignments and shared
slot counts for the classes where constructors were decompiled. Remaining
unknowns: the class name of base vtable `0x95a4ec`, and full parent edges for
types whose constructors were not inspected.

**2026-11-28 docs-fed graph facts.** The Class Browser also carries a
`doc_facts` section in `engine_classes.json`, transcribed from the RE sections
above: `TAttachPointList`/`TAttachPoint` type ids 0x0046105A/0x0046105B and
their generic vtable 0x9752A4, plus the material serializer/accessor vtable
pairs 0x964784, 0x9648F4, 0x964F54 and the actor pair 0x98C1B4/0x993B74. These
are documentation-derived observations, not a fresh binary pass in this turn.

**2026-11-27 level mesh textures.** Level meshes were passing the chunk file
name (`chunk_0134_id0x7F.bin`) into `resolve_smart_textures_for_mesh`, but
`edit/objects/*.json` binds a mesh to its material by the engine key
(`[PROPS_SEWERS]MESH\0`). No key matched, so every placed object fell back to
the flat untextured pipeline. `AssetLibrary` now indexes `chunk_path -> asset`,
and level loading recovers the engine key for meshes resolved by name, chunk id
or template reference. `resolve_smart_textures_for_mesh` additionally matches a
chunk stem against the owning project's `named_map.json`, cached per project,
which also covers dependencies unpacked into `level_deps`. The same key is used
for actor parts (`mesh_bindings.mesh_path`). A regression test checks that a
chunk stem resolves the same diffuse texture as its engine key.

**2026-11-25 AO binding and SSR hit validation.** `cortao.ao_view()` is `None`
until the first dispatch allocates the filtered texture, so binding it only in
`WgpuRenderer::new()` left the mesh sampling the black placeholder permanently.
`dispatch_cortao()` now rebinds the real view after every dispatch. SSR
`validate_hit()` was checking hits against mip 1 of the depth pyramid, whose
min-filter spans a 2x2 tile; a coarse hit could therefore validate over a whole
tile and appear as a rectangular reflection patch. It now checks mip 0 at the
exact hit texel. Rays that never descend past the coarse levels are rejected
and hits are snapped to full-resolution pixel centres. Every pyramid level
snaps the hit to its tile boundary (32x32 at mip 5, 4x4 at mip 2, 1x1 at mip 0),
which appeared as a regular square grid in the `SSR Hit` debug view. SSR now
marches at mip 0 only — the depth pyramid is still built for CORTAO, but SSR
uses a plain per-pixel march so no tile quantisation remains. `validate_hit()`
also rejects self-hits: confidence was highest for the closest hit, so a ray
landing back on its own surface produced bright specks along silhouettes. Hits
whose normal is nearly parallel to the source normal (`dot > 0.94`) and closer
than half the thickness are discarded. UV seams duplicate vertices with
different normals/tangents; `upload_submeshes` now averages normal and tangent
across coincident positions so the seam has no hard shading cut.

**2026-11-25 CORTAO temporal filter.** `F:\CORTAO\README` specifies
`Prefilter + Temporal Filter`; the bilateral prefilter alone cannot denoise the
16-ray main pass. A new `ao_temporal.wgsl` compute pass reprojects the previous
frame's AO using the view matrices, rejects disoccluded history by comparing
surface depth (`max(0.0004, z * 0.01)`), variance-clips history against the
current pixel's four-neighbourhood, and blends at 0.4. The filtered result
is rebound as the mesh shader's AO view after every dispatch; temporal history
is reset together with SSR history on render-mode changes.

The `Buf` list also gained `SSR Source` (index 11), which displays the raw
mesh-only color texture that SSR resolves from. Comparing it with `SSR Hit`
separates a contaminated source from a raymarch/validation problem. The debug
binding points at a copy, not the live texture: binding it as a resource while
it is a color target in the same render pass is a wgpu usage conflict and
crashed on opening a mesh. Each buffer-inspection early return writes the real
reflection-free source color into `ssr_color`, not the debug color; otherwise
activating a debug view replaced SSR's own source with the visualization
(`SSR Source` appeared fully black). Temporal histories are also invalidated
when the loaded mesh or part stack changes, because the camera target follows
mesh bounds and stale reprojection duplicated the old geometry. Reference
`F:\FidelityFX-SSSR\sample\src\Shaders\Intersect.hlsl` confirms the ray direction
is built in view space with `g_view`/`g_proj` and the most-detailed mip is
configurable; the WGSL port uses the equivalent world-space formulation.

**2026-11-25 Docks and character assembly fixes.** The Docks toggle only
hosts a dockspace now; applying a declarative `DockLayout` while the hosted
windows were already submitted aborted inside Dear ImGui. Panels remain
manually dockable by dragging their tabs. A separate batching bug broke
only the solid path of multi-part characters: `upload_submeshes` bakes the
batch vertex offset into every index, and `draw_indexed` passed the same value
again as `baseVertex`, so every part after the first sampled vertices from the
wrong buffer range. Wire draws use their own buffers with no base offset,
which is why Wire looked correct and Solid did not. `draw_indexed` now passes
`baseVertex = 0`. Clips stay evaluated in the active character rig's bind
space, which is what FaceFX animation was authored for; evaluating a
116-bone clip directly in a 45/56-bone part rig makes attach bones such as
`Back_High_Attach` swing the head away.

**2026-11-26 full-game extraction.** All 174 `.prp` archives from the game's
`Resources` directory were unpacked into
`<game>/Extract/<archive stem>/` as independent projects (11.83 GB,
0 failures). Separate folders are required because `unpack` overwrites
`baseline.prp` and `named_map.json` in its output directory.

**2026-11-26 missing-mesh diagnostics.** Instances whose mesh cannot be
resolved are reported by name, `mesh_ref` and raw resource ids (first 12), and
`Load Level...` now auto-unpacks the OMP's referenced RPKs into
`<project>/level_deps/<map_stem>/` when no chunks are indexed yet, builds the
id→chunk lookup and resolves meshes from it, so `Unpack Deps...` is no longer a
required manual step. The log hints at it only when auto-unpack found nothing.
The
workspace has no terrain chunks and `edit/parameters` holds asset slot
descriptors rather than shader parameters, so those two items have no data to
import here.

**2026-11-26 OMP waypoints.** `Load Level...` also runs `parse_omp_map()` and
stores the map's waypoints in the scene. They render as cyan debug crosses via
`level_overlay_lines()` alongside collision boxes; `Clear Level` removes them.
`LightMarker` spawners are also collected and shown as larger amber debug
crosses. The log reports waypoint and light counts. AI, terrain and shader
parameters from OMP are still not imported. The `Load Level...` also runs `extract_all_cutscenes()` and
`extract_quest_logic()` and stores the result in `LevelLogic`. A new `Logic`
tab in Workbench lists cutscene sequences (with events, tracks and embedded Lua
source) and quest conditions (context, event tag, Lua condition). `Clear Level`
drops the logic data. AI behaviour itself is not executed. `LightMarker`
positions are
also uploaded as up to eight real point lights: `PointLight` in `RenderOptions`
→ `SceneUniform.point_positions/point_colors` → an inverse-square diffuse term
in `fs_main`. The first light gets a 512px cube depth map: `point_shadow.rs`
renders six faces with the existing shadow pipeline into a 6-layer
`Depth32Float` texture, bound as `texture_depth_cube` in group 2. `fs_main`
comparison-samples it with inverse-distance scaling and softens unshadowed
contribution to 25%.

**2026-11-26 asset library and quest archive.** `AssetLibrary::scan()` in
`engine/project/library.rs` indexes every unpacked project under
`<game>/Extract/*` (identity, chunk, kind, chunk id/index) plus
`Fonts/*.clb`, `MinionVoiceData_*.pvp`, `System_Quests.spf`, `System.psp` and
`*.omp` maps next to `Resources`. `Load Level...` resolves instances through
that index first, then falls back to the open project's resources and the
auto-unpacked `level_deps` chunks; the scan also runs automatically when a
level next to `Resources` is loaded and the index is still empty.
`Tools -> 3D & Maps -> Scan Library...`
(or the Library tab button) runs the scan; `inspect-library <Resources>`
prints the resulting kind histogram. The Workbench gains a `Library` tab:
kind chips, filter, selectable asset list with a font JSON preview, quest list
and editable quest fields with an `Apply Quest` + `Save SPF` pair.

`engine/assets/logic/spf.rs` parses `.spf` into 82 quest containers
(type id `0x0046005C`): name, category, stage, localization keys and embedded
Lua 5.0 scripts (element 21 source lines, 22 length, 23 bytecode).
`inspect-spf` / `export-spf` report and dump the archive;
`import-spf <json> <baseline> <out>` rebuilds it byte-exactly for unchanged
records and structurally for edited ones. `SpfArchive::rebuild()` and
`rebuild_spf_with_quests()` both preserve the original index and preamble.

**2026-11-26 localization and voice.** `AssetLibrary::scan()` also reads all
ten voice packages (`MinionVoiceData_<LANG>.pvp` plus the small `.debug-vpk`
metadata twins) via `vpk::parse_voice_package()`, and every unpacked
`edit/xml/*Language*.xml` workbook via `localization::parse_localization_workbook()`
(1 710 rows with EN/FR/DE/ES/IT columns). The Library tab lists voice packages
with language, bank id, cue count and base CLB, and offers a searchable locale
line view. `extract_voice_samples()` finds complete RIFF/WAVE samples inside a
`.pvp` (163 in the English pack) and writes them as `voice_NNN.wav`; the same
`Extract WAVs` button is available in the Library tab. Element 26 of a
`.pvp` is a 163-slot container; each slot carries a bank tag, cue name and
source wav name, so samples are now extracted under their engine cue names
(`Attack01.wav`, ...). `map_cues_to_samples()` links the 14 cue elements to
slots via their consecutive numeric ids (`18061..18074` -> `Attack01..03`,
`Attack04..06`, `Charge01..05`, `ComingBack01..03`); this is an inference
because the authoritative `MinionVoice_Basic_<LANG>.clb` is not shipped. CLI: `inspect-voice`,
`export-voice`, `extract-voice-samples`, `export-localization`.

**2026-11-26 actor/mechanism objects.** Type id `0x00464003` (actor
placement, e.g. `Fallen Knight`, `Female_01`) is now recognised as an Object
typed container instead of being treated as a wrapper. A one-byte placement
offset placeholder (tag 300) is preserved as a raw fallback rather than
failing export. `import_object_from_json_with_baseline()` returns the original
bytes unchanged when the editable JSON matches a fresh export, and keeps the
baseline element order, so object roundtrips stay byte exact. `export-assets`
now deletes stale `edit/raw_chunks/*.bin` for chunks that gained a smart
asset; the three previously unparsed projects export cleanly (0 raw chunks).

**2026-11-26 automatic actor assembly.** `AssetLibrary` now indexes 808
authored characters (entity name + `mesh_bindings`) across all character
projects, built in parallel during the scan. `Load Level...` resolves actor
markers (`DwarfActor`, `EnemyActor`, `EnemyGroup`, group names) through
`AssetLibrary::resolve_character()` and assembles their mesh parts at the
marker transform, in addition to the direct mesh instances. The log reports
`actors / parts` separately from plain instances and missing meshes. A related
path bug was fixed: chunk paths are now built from `named_map.json`'s
`leaf_path` (`data/0/26/71/chunk_....bin`) rather than flat `data/chunk`.

**2026-11-26 actor markers, continued.** `OmpSpawner`/`MapInstance` now carry
`group_name` from the OMP spawner groups. `resolve_character()` uses it and
maps `Player 1` and anonymous `ActorNode` markers to `Minion master` (the
Overlord player character) as a documented default; 85 of 90 actor markers in
`PlayerMap.omp` now resolve. Assembled parts get a **static pose** baked from
the first authored body animation found in the library (mesh-space skinning at
`t=0`, then world transform); the renderer cannot animate individual level
instances, so this is a pose rather than playback. The log reports the number
of posed parts. FaceFX clips are still global to the editor viewport, not
per-level-instance.

**2026-11-26 dynamic level actors.** `LevelPart` now stores an authored body
clip, an optional FaceFX clip, the instance transform and a per-frame
world-space skin matrix buffer. Level vertices stay baked in world space, so
the local pose is conjugated by the instance transform (`T*M*T^-1`) and fed
through the existing `joint_remap` path — no renderer vertex-layout change was
needed. `SceneRenderer::render()` samples every animated level actor at the
master NLA time, blends FaceFX tracks over matching bone names and extends the
shared palette with each actor's matrix range. `Load Level...` starts playback
when at least one animated part exists. FaceFX dumps (`*.facefx.json`) are read
as animation sets and their first clip is converted to `AnimationClip`.

**2026-11-26 named clip binding from OMP.** Cutscene `ActorAnimation` and
`FaceExpression` tracks are collected by `collect_actor_clip_bindings()` into
per-actor clip names. The `ActorAnimation` label is an engine identity such as
`[MINION_MASTER]ANIM\1`, resolved through `AssetLibrary::resolve_identity()`
(the `animation` field often names the FaceFX cue instead). `FaceExpression`
tracks provide the FaceFX clip name (`d1_main@100@10`), which is selected
inside the matching `*.facefx.json` dump. `Load Level...` passes these bindings
to assembled actors; unnamed actors keep the previous heuristic. Base-game
`PlayerMap.omp` has no cutscene tracks, so it still uses the default clips.

**2026-11-26 menu entry points.** `File → Open Level...` and
`Project → Scan Asset Library...` are now available directly from the main
menu (the same commands also live in the Tools dock and Workbench tabs).
The `Layout` menu and the non-docked Studio Workspace style were removed:
the CE dock layout is now the only workspace style. Its toolbar carries all
former style options (View/OBJ/SKIN/LIGHT toggles, camera presets, object add/
duplicate/delete/reset, load animation/texture) plus the background-progress
bar. Main-menu items are grouped and alphabetically sorted inside each group
(`File`: New/Open then Clean Rebuild/Pack; `Project`: unpack/index then authoring;
`Mods`: patch workflow, installed mods, distribution; `Tools`: inspection,
FaceFX generation, reset, validation).

**2026-11-26 inspector split.** `ui/inspector.rs` became a module directory:
`inspector/mod.rs` dispatches, `inspector/texture.rs` owns the texture/mip
preview and `inspector/entity.rs` owns the Object Entity editor.

**2026-11-26 scene split.** `scene.rs` is down from 1384 to ~995 lines:
level instances and actor matrices live in `scene/level.rs`, NLA/FaceFX clip
handling in `scene/animation.rs`, and the GPU render path in `scene/render.rs`.

**2026-11-26 CLI refactor.** The three largest command bodies
(`unpack`, `coverage`, `cross-validate`) moved out of `handle_cli` into
`treovl-cli/src/commands.rs`, which reduces stack use, though `main.rs` still runs CLI commands on a 16 MiB
thread because `mass-unpack`'s progress/catch_unwind path needs it in debug.

**2026-11-26 structural refactor.** `App::perform_action` now delegates level
commands to `actions/level_ops.rs` and library/quest/voice commands to
`actions/library_ops.rs`. `UiContext` is split into `ShellUi`, `AssetUi`,
`SceneUi` and `LibraryUi`, so `draw_ui` works with four focused groups instead
of ~80 flat fields. Chunk paths from `named_map.json` are resolved in one place,
`engine::container::baseline::chunk_path()`, used by both the library scan and
OMP dependency unpacking.

**2026-11-26 FaceFX data, no embedded hardcode.** The 4,782-line Rust literal
table in `facefx_mapping.rs` is now JSON at
`crates/treovl-facefx/assets/facefx_rig_mappings.json`, loaded once through
`include_str!` + serde into `LazyLock<Vec<FaceFxRigMapping>>`. The generator
`python/gen_facefx_mapping_all.py` writes that JSON directly. The embedded
`type → curve` fallback tables and `generate_embedded_type_maps()` were removed
from `facefx_type_map.rs`; `curve_for_type()` now reads only discovered
`<rig>.types.json` files, and shipped rigs are resolved by static FXE
reconstruction against the JSON bone mappings. FaceFX 22/22 graph roundtrips
remain byte identical.

**2026-11-26 schema and type-ID data.** `field_schema.rs` no longer holds
match arms: its recovered decision table lives in
`crates/treovl-core/assets/field_schema.json` (134 KB) and is loaded once into
a leaked `LazyLock` so all existing `&'static str` / `&'static [u32]` APIs stay
unchanged. Object type-ID labels/icons moved to
`crates/treovl-core/assets/object_kinds.json`; `sniffer::probes` resolves exact
IDs and `type_id >> 8` prefixes from that file.

**2026-11-26 data overrides and validation.** All three JSON tables
(`facefx_rig_mappings.json`, `field_schema.json`, `object_kinds.json`) are read
through `treovl_base::data::load_data()`, which prefers `TREOVL_DATA_DIR/<name>`
and falls back to the embedded `include_str!` copy — no rebuild needed to
override. `tests/data_files.rs` validates rig counts, field-schema confidence
and type-ID labels; shipped-game checks live in `tests/shipped_data.rs` and are
opt-in via `--features shipped-tests`. Optional game-data tests use
`TREOVL_TEST_GAME` via `test_game_root()` instead of baked-in absolute paths.

**2026-11-26 mass unpack hardening.** `engine/project/mass_unpack.rs` is the
single implementation used by both `TREOVL.exe mass-unpack <src> <dst> [--log]` and
the GUI button. It preflights the destination (writable probe), skips projects
with `state.json`, isolates each archive with `catch_unwind`, and appends a
timestamped text log (`treovl_mass_unpack.log` next to `TREOVL-ImGui.exe`). Failures
are reported through `WorkerMsg::Error` instead of silently aborting the worker.

**2026-11-26 level-load diagnostics.** winit requires the event loop on the
main thread on Windows, so the GUI stack is widened via `/STACK:16777216` in
`treovl-imgui/build.rs` (verified in the PE header). `handle_level_action` is
wrapped in `catch_unwind`; load stages are appended to
`treovl_level_load.log next to TREOVL-ImGui.exe` (START, PARSED, LIBRARY, BUILD, PROGRESS every
50 instances, DONE or PANIC).

**2026-11-26 dependency package resolution.** OMP dependencies are named
`*.rpk`, but shipped archives are `*.prp`; `unpack_deps_into` now searches all
three extensions in the map folder, game root, `Resources`, `Extract`
and the open project, reuses already unpacked projects, and indexes their chunks.
`treovl_level_load.log next to TREOVL-ImGui.exe` now records `DEPS`, `DEP_INDEX` and the first
missing mesh references.

**2026-11-26 character hint data.** `AssetLibrary::resolve_character` no longer
contains a hardcoded marker/category chain. The rules live in
`crates/treovl-core/assets/character_hints.json` (overridable through
`TREOVL_DATA_DIR`) and are matched by normalized name/group and category in
order. The `fallen` hint now resolves the shipped `Fallen_kinight` spelling, so
`EnemyActor`, `EnemyGroup`, `Melee*` and `Ranged*` markers get a body.

**2026-11-26 OMP marker analysis.** Direct inspection of `PlayerMap.omp`
shows 642 markers: 40 resolve by asset name/id, 59 by character hint, 543 carry
no mesh reference (their names are generated from category + index). Level
resolution now ignores id `0` in OMP resource triples: it collides with
`chunk_0000` in unrelated packages and produced false mesh matches.

**2026-11-26 every OMP marker is rendered.** Markers without a mesh reference
(no `mesh_ref_ids`, generated names such as `Entity_60`) no longer disappear:
the GUI builds a small cube locator at each original position/rotation, sized
per category from `crates/treovl-imgui/assets/marker_visuals.json` (overridable
through `TREOVL_DATA_DIR`). Real meshes and actor assemblies are still preferred;
`DONE ... locators=N` in `treovl_level_load.log next to TREOVL-ImGui.exe` reports the fallback
count, and the ImGui log shows unresolved meshes plus shown locators.

**2026-11-26 OMP object template resolution.** Marker field 11 encodes a
dependency index (`field11 >> 22`) and an object index (`field11 & 0xFFFF`).
`AssetLibrary::build_object_template_index()` follows that object index to an
`OBJ` asset in the matching dependency project, reads its embedded
`[CATEGORY]MESH\N` identity keys and resolves them to real mesh chunks. The GUI
uses this before falling back to locators; on the shipped `PlayerMap.omp` it
resolves 379 markers to original meshes. `MapInstance::template_ref` carries the
decoded pair. `tests/data_files.rs` asserts the shipped map resolves >100
markers.

**2026-11-26 terrain in the viewport.** The GUI level loader now decodes OMP
master element 20 with `parse_terrain_geometry` and adds it as the first level
part, with accumulated vertex normals and the parsed AABB. Previously terrain
was only used by the CLI GLB exporter. `treovl_level_load.log next to TREOVL-ImGui.exe` records
`TERRAIN true/false`. Still not structurally decoded: master elements 25-28,
30-33, 35, 36 and 100-102, and several marker fields (22-24, 40-42, 61);
cutscene/quest scripts are found by byte-marker scanning rather than by table.

**2026-11-26 OMP environment tables.** Master elements 26/27/28/31 are now
decoded into `OmpEnvironment`: terrain texture set, day/night lighting presets
and the global preset. Element 32 is parsed structurally as a second dependency
table (index in field `0x17`, display name `0x1F`, RPK name `0x20`). Elements
25/30/35/100-102 are constant `01 01 00 00` flags and 33/36 are single zero
bytes. `tests/data_files.rs` validates the shipped map's presets and 11 records.

**2026-11-26 OMP write-back and template labels.** `omp_pack.rs` patches only
the 12 position bytes of selected entity records in place; with no edits the
output is byte-identical (`TREOVL.exe pack-omp <in> <out> [--positions file.json]`,
verified byte-exact on `PlayerMap.omp`). `build_object_template_labels()` resolves
template assets of any kind, and locators now carry the resolved asset name.
Marker fields 22-24 remain unproven: field 24 is always 127, and 22/23 do not
match the field-60 resource triple or entity indices, so no behavior was added.

**2026-11-26 template gizmos.** `build_object_template_kinds()` reports the
resolved template asset kind (Vfx, Light, Other, ...). `marker_visuals.json`
maps kinds to `box`/`octa`/`tetra` shapes and sizes, so non-mesh markers are
distinguishable gizmos instead of identical cubes. Fields 22/23 remain
unproven: their high bytes only take values 0-3 (f22) and 1-2 (f23), suggesting
a pool/index encoding, but no table in the available data confirms it.

**2026-11-26 real lights and VFX quads.** `level_lights` already fed the
renderer's 8 point-light slots; template-resolved `Light` markers now extend
that list. `vfx_parts()` parses the real VFX graph and emits one coloured quad
per emitter (size and RGBA from emitter data) for `Vfx`-kind markers. This is a
static stand-in, not an animated particle simulation. Field 22/23 pool-byte
hypothesis was checked on five shipped maps: high bytes stay in 0-3 (f22) and
0-3 (f23), consistent with a pool tag, but no pool table exists in the data.

**2026-11-26 GPU particle pass.** `treovl-render` now has a dedicated additive
billboard pipeline (`shaders/particles.wgsl`, `ParticleData`, `set_particles`).
GUI feeds it six animated particles per real VFX emitter, using the emitter's
size, RGBA, speed and lifetime; `DONE ... vfx=N` counts the quads from graph
data. `LevelPart::vfx` carries those emitter parameters. Raw fields 22/23 are
exposed as `tag22`/`tag23`; a test checks across four shipped maps that their
high bytes stay in 0..=3 (pool-tag encoding pattern, pool table still unknown).

**2026-11-26 tag fallback.** Empirical check across five maps showed fields
22/23 are not a global pool table: the same tag maps to different assets
between maps and is ambiguous within a map in ~40% of cases. The GUI therefore
builds a *per-map* tag lookup from unanimous template resolutions only and uses
it as a fallback for unresolved markers (`DONE ... tag_fallback=N`). No global
pool->asset table is fabricated.

**2026-11-26 OMP link fields (static RE).** `Overlord.exe.unpacked.exe` has a
much fuller Ghidra inventory (~21k procedures). The base entity field
registration chain (`FUN_004f8f40`) registers field IDs `0x16`, `0x17`, `0x18`
as three links of the same type through one vtable slot, default `0xffffffff`,
stored at object offsets `0xa4/0xa8/0xac`. Nearby editor metadata contains
`Mesh Link`, `Walkplane Mesh Link`, `TCharacterSetLink`, `TItemSetLink`,
`TGCTerrainSetResourceLink` and `TGCEnvironmentSetResourceLink`. Conclusion:
fields 22-24 are typed **link IDs**, not a global pool->asset table; the local
unanimous fallback remains the safe interpretation.

**2026-11-26 entity-link inheritance.** OMP fields 22/23/24 are typed link IDs
(static RE: `TLink::resolve` -> `FUN_00513450`, entity id at `ESI+0xC`, `-1`
empty). In our own renderer, a marker without a mesh inherits one from a linked
entity that has one, keyed by entity id (`tag22`/`tag23`, `id_to_mesh`). First
the tag-unanimous fallback applies; entity-link inheritance is checked next.
`DONE ... entity_links=N` logs it. Runtime confirmation against the original
game is not possible when that game does not render/load a level, but we do not
need it: we control the renderer.

**2026-11-26 logs next to the executable.** `treovl-imgui/src/logs.rs` writes
to `current_exe()/..`. GUI logs: `treovl_level_load.log` (OMP open; full stage
trace + `OMP_FULL` + `ENV` + `DEPENDENCY` + complete `MISSING_DETAILS`),
`treovl_mass_unpack.log`, `treovl_app.log`. Nothing is written to `%TEMP%`.

**2026-11-27 Extract root.** Unpacked projects now live in `<game>\Extract`,
next to `Resources`. `AssetLibrary::scan(game_root)` walks that folder directly;
there is no fallback to `Resources\zzzzzzzz\game` anywhere. The 174 PRPs + 2 PSP
were unpacked there (176 projects, 71163 chunks).

**2026-11-27 no marker heuristics.** The tag-unanimous fallback and entity-link
mesh inheritance were removed. Unresolved markers are plain locators again;
`DONE ... locators=N` is authoritative. Infrastructure fallbacks (GPU textures,
`TREOVL_DATA_DIR`, i18n keys) are intentional and kept.

**2026-11-25 UI refactor.** All 29 `small_button` call sites now go through
`wide_button`, which enforces a 64px minimum width so `Load`, `|<<`, etc. stay
readable. `GuiAction` moved out of the monolithic `state.rs` into
`state/actions.rs` and is re-exported from `state`. The inspector's bone
palette is now a selectable list: clicking a bone sets `skin_debug_bone` and
enables `SkinDbg`, so the bone is highlighted by the weight heatmap in the
viewport. Each NLA track now has its
own `Loop` toggle (green `L` button next to M/S): `NlaToggleLoop` wraps the
clip sample with `sample % duration` instead of stopping at the end, so body
and FaceFX strips can loop independently.

**2026-11-25 CE-style modular UI.** The main menu gained `Layout` with panel
toggles and a single `CE` preset. The toolbar gained a dense `CMD`
row (`Assets / Rebuild / Unpack`, grid/axis/wire/xray/shadow/AO toggles, `CE`
and `Min` shortcuts), all wired to real actions. When Docks is enabled, a
`Workbench` window hosts the CE-style tabs `Create Object / Properties /
Asset Browser / Level Explorer / Console`, each rendering the existing real
panels rather than placeholders. The 2026-11-27 `Level Explorer` rewrite turns
it into a live list of the objects actually loaded in the scene: the loaded map
name, total object count, a name/source/kind filter, grouped trees
(`Terrain / Objects / Actors / Effects / Locators / Scene entities`) and a
`Clear Scene` button that empties the level parts. Selecting a row inspects its
source, original instance position, vertex/triangle counts, material id and
texture state, and draws a gold wire AABB around that object in the 3D view
(`SceneRenderer::set_selected_level_part` -> `level_overlay_lines`). The `Material Editor` tab is a CE-style JSON-only inspector:
it discovers `edit/materials/*.json` in the open project and in the whole-game
library, shows the Diffuse/Normal/Mask slots with decoded texture previews, lets
the operator replace a slot with a DDS from that project's `edit/textures`,
clear it, save the JSON back (updating `state.json` through `mark_leaf_custom`)
and reload the level. A 192x192 shaded sphere is rendered offscreen through the
same `treovl-render` mesh pipeline (with the material's diffuse, normal and
mask rebound) and shown next to the slots; editable scalar properties are the
real Overlord blocks 45 (mask opacity), 46 (normal strength) and 47 (specular
power). Binary chunks are never written. The mask texture is block 44, not 41;
the texture resolver was corrected to match. `CVars` exposes real render variables
(shadows, AO, wire, xray, brightness, SSR strength, light set, shading preset)
bound to `ViewportSettings`. Window positions and dock splits persist through
`imgui.ini` (`set_ini_filename`/`load_ini_settings_from_disk` on startup,
`save_ini_settings_to_disk` on close). The old `CMD` row was removed because it duplicated File/Project menu
commands and the VIEW/LIGHT toggles; `Assets`, `Rebuild` and `Unpack` live only
in `File` / `Project`, and `Layout` keeps only panel/preset commands. The
Workbench no longer duplicates Properties/Asset Browser/CVars, leaving
`Create Object / Level Explorer` (the duplicate Console tab was removed; logs
live only in the `Terminal Log` dock). The separate `ToolBox` row and its text label are gone. Conversion settings
live in their own dockable `Tools` panel where all five sorted categories are
shown at once; each gold section header sits on the same row as its buttons so
the panel stays compact, with no extra tabs to open. Labels use a fixed
column width and conversion buttons use a uniform 152px width so every row is
evenly aligned; the Tools window has no fixed height, so ImGui fits it to its
content. Studio Workspace and Workbench get compact FirstUseEver defaults. Viewport hints (object name, `LMB orbit | Wheel zoom`, rig name, bone
labels), splitters and NLA rulers use the window draw list instead of the
foreground list so they no longer paint over dock tabs and other panels. The
two `Clear` buttons in Inspector got distinct `##assembly` / `##collision` IDs. Alongside `Studio Workspace`, `Native Editor`,
`3D Viewer` and `Workbench`. The dockspace is submitted
at frame start over the main viewport (after the menu bar) rather than inside
a tab item, so panels can actually be dragged and docked left/right/center/
bottom, with a default CE-like layout (Asset Browser left, Viewport/Workbench
center (Studio Workspace / Native Editor / 3D Viewer / Workbench as detachable
tabs), Properties right, Timeline/Log bottom). In dock mode the root window is
skipped entirely: even the two workspace tabs live in the dockspace. A zero-size
dummy after the tool shelf satisfies the patched ImGui
cursor-boundary assertion. CORTAO's packed texture is padded to at least
128px so its fixed eight mip levels remain valid in a small viewport. A part whose bones are not
named by any active clip copies its bone matrices from the same-named bones
of the body part, so a face mesh follows the body during body-only animation.
A single rigid attach was insufficient: it grabbed the first matching bone
(often `Back_High_Attach` rather than `Head`) and parked the face away. CORTAO's bent normal,
stored in GBA of
the filtered AO texture, is preserved through the temporal AO pass and can be
inspected with `Buf → BentNormal`.

**2026-11-25 Radiance HDR header fix.** Files such as
`killesberg_park_1k.hdr` place the blank line *before* the `-Y ... +X ...`
resolution line. The decoder required the resolution first and then kept
scanning lines for the blank terminator, so it walked into binary scanline
data and started RLE from the wrong offset (`bad RLE run`). It now stops at
the resolution line and skips only the empty lines immediately after it,
which also keeps the original header order working.

**2026-11-25 cubemap environment support.** `Cube...` in the `LIGHT` toolbar
loads either a Radiance HDR cube cross (6:1 strip, 1:6 strip or 4:3 cross) or
an uncompressed DDS cubemap (legacy RGB masks, DX10 RGBA8/BGRA8/RGBA16F/
RGBA32F). Faces are decoded in D3D order `+X -X +Y -Y +Z -Z` and uploaded as a
six-layer `Rgba16Float` 2D-array; equirectangular HDRIs use the same texture
with one layer. `scene.camera_pos.w` selects the sampling path in `fs_main`:
atan/acos lookup for layer 0, or direction→major-axis face selection for the
cube. Block-compressed DDS cubemaps are rejected explicitly rather than
misparsed.

**2026-11-25 NLA selective blending fix.** `sample_tracks` started with an
empty matrix list, so `selective = !matrices.is_empty()` was false for the
first active clip and that clip was blended into every bone. A FaceFX clip
only owns a few face bones but its root transform still moved the whole head
part off the body. Later investigation showed the opposite error was worse:
a body clip leaves bones without explicit tracks at identity, discarding the
parent motion propagated through the hierarchy, so the head/face froze during
`Run`/`Idle_Count`. The first active clip now supplies the full pose and only
subsequent overlays are selective. With no active clip `sample_tracks` must
still return a full-length identity bind pose: an empty matrix list made the
batched palette shorter than the bone count and panicked on Character
Assembly. FaceFX tracks are a CE-style separate layer: they are evaluated in
the mesh's own rig and composed over the body pose only for bones named in the
face clip, weighted by the strip's influence, instead of being blended through
the shared body palette. The layer composes only each bone's local rotation
delta (`rest_q⁻¹ * sampled_q`), conjugated through its bind-global matrix;
multiplying two full skin matrices double-transformed the bind mapping and
stretched the head mesh. Even when FaceFX is the only active track it starts
from bind pose rather than `face.matrices`, so clip translation offsets never
move root/attach bones and stretch the character. The face layer's resulting
matrix is composed from the body pose via the conjugated local rotation;
clamping its `w_axis` scattered the face bones and was reverted. FaceFX clips
also contain helper tracks (`Back_High_Attach`, `Head25`, `Root`, `Neck`,
`Shoulder`); those are excluded from the face layer because rotating an attach
bone swung the whole face part away. A temporary one-shot diagnostic appends
`facefx_debug.txt` on the first FaceFX layer evaluation: unmatched clip track
names plus `rest_q`, `sampled_q`, `delta_q` and translation length for three
matched bones. The built-in FaceFX evaluator is byte-exact against
the original graphs, so loading the native DLL would produce the same curves
and would not fix this transform-space problem.

In the historical Slint frontend both flowed through
`app.slint` property/callback/button → `assets.rs` → `ViewportCmd` →
`viewport.rs` → `ViewportState` → `render.rs` → `RenderOptions`. In the current
Dear ImGui frontend the equivalent path is an action in
`treovl-imgui/src/actions/` → `state`/`scene` → `RenderOptions`, with the frame
cache driven by the ImGui redraw loop. `wire_color()` has a unit test; the existing
`test_wgpu_renderer_creation_safe` verifies both new pipelines build (caught
and fixed the WGSL integer-interpolation and depth-bias validation errors).

**2026-11-22 UI layout redesign.** Replacing the 14-button quick-action row:
- A **menu bar** `File / Project / Mods / Tools` with `PopupWindow` menus;
  every item calls the same existing root callbacks (no logic changes). The
  dense first toolbar row is gone; the category chips and filtered tool row
  remain.
- A **third inspector column** on the right (TowerHeart-style), between an
  invertible `SplitterBar` and the center work area. It shows selected asset
  name/kind/size/modified flag, full path, linked assets and FaceFX clip count.
  `SplitterBar` gained an `invert` property so a right-side splitter grows when
  dragged left. `inspector_width` defaults to 300px (220–480px range).

**2026-11-22 ROOT CAUSE of the distorted facial animation found via SkinW.**
The skin-weight view showed the face split into many sharply bounded color
patches (different palette slots) with giant triangular shards on the lip/eye
regions. Tracing it: `map_rigs_by_name(palette_bones, sm.bones)` returns
`u16::MAX` for mesh joints with no name match in the animation rig, but
`upload.rs::palette_slot` interpreted that sentinel as `local as usize` —
binding those vertices to an **unrelated bone's matrix** (e.g. a coat/chain
bone). That produced the spikes and the random colors. Fixed: unmatched joints
now map to reserved palette slot `MAX_SKIN_BONES-1` (255), which `prepare_frame`
keeps as `Mat4::IDENTITY` (it now uploads at most 255 matrices). New pure helper
`map_palette_slot()` with tests for the sentinel/out-of-range cases. Expected
visual confirmation: SkinW should now show the unmatched face region in one
uniform color (slot 255) and the shards should disappear.

**2026-11-22 SkinW now weight-paint smooth.** The first SkinW implementation
colored by the *dominant* joint, producing hard edges unlike Maya/Blender.
Reworked: all four `(joint, weight)` pairs are forwarded as varyings and
`fs_main` blends the four hashed bone colors by the interpolated weights —
per-pixel gradients across triangles. Additionally a **ComboBox in the third
inspector column** (visible when SkinW is on) lists the palette bones; choosing
one switches to a blue→cyan→green→yellow→red **weight heatmap** for that bone.
Encoded in `SceneUniform.params.w`: 0 off, 1 smooth blend, ≥2 heatmap for slot
`w−2`. `skin_debug_bone` flows through `ViewportCmd::SetSkinDebugBone`.
For an all-at-once analytical view the inspector lists **every palette bone
with a normalized influence bar** (sum of vertex weights mapped through
`map_palette_slot`, exposed as `skin_bone_weights`); clicking a row selects its
heatmap, clicking again returns to the smooth all-bone blend. Bone order is the
rig's own tree order (not sorted by influence).

**2026-11-22 the "spiky" weight gradient is original data, not a parser bug.**
Numerical check of `chunk_0019_id0x9.bin` (`Master_Minion_Body1`, 1410 verts):
all vertex weight sums are exactly 1.0000, nonzero-influence distribution
`[0, 285, 78, 1047, 0]` (max 3 bones per vertex, normal for a game mesh), joint
indices 0..42. But on the *center column* of the waist, vertices at the same
height carry radically different Root weights — e.g. `y=0.003 → 0.498` and
`y=0.008 → 1.000`. Those abrupt per-vertex jumps, interpolated across long thin
low-poly triangles, are exactly the needle-shaped gradients seen in the
heatmap. So the shipped skin weights are crude/old-school; SkinW renders them
faithfully.

**Binary search for a weight-smoothing filter (2026-11-22).** RE'd
`Overlord.exe.unpacked.exe` (SHA `f73684ae…c28cbfc7`, 20,998 procedures) for
any runtime blur/smoothing pass over vertex weights. Result: **no evidence**.
- No strings for `blur`, `smooth weight`, `normalize`, `adjacent`, `neighbor`,
  `weld`, `laplacian`, `merge vert`, `smoothing group`. All `smooth*` strings
  belong to terrain sync and fade-in/out speeds (`0x9be498`…`0x9be578`).
- Weight-related strings are validation/type registration only:
  `TREWeightList` (`0x9621cc`), `WeightVector` (`0x92b260`),
  `Invalid number of weights (` (`0x96635c`), `Too many influences`
  (`0x93337c`), `Skinning not supported` (`0x933364`).
- Decompiled containing functions: `FUN_0045dbe0` is just an RTTI type-check
  for `TREWeightList`; `FUN_0049d970` is mesh post-load validation plus
  construction of vertex/weight resources via `FUN_0049d700`, `FUN_0049d7a0`,
  `FUN_0049d830` — none of them contains a neighbor-averaging loop.
- Snapshot with 67 evidence records saved.

Conclusion: the engine skins with the on-disk weights as-is. The spiky
gradients are authored data, not a filter we failed to replicate.

**2026-11-22 what the mesh parser skips (and what it does not).** Dumped the
raw structure of `chunk_0019_id0x9.bin`: mesh type `0x00410035`, 6 top-level
elements; element 1 has 9 sub-elements. We read only **10** (indices) and **11**
(vertex buffer); skipped: 13 (bone palette, 48 names), 14/16 (60-byte float
blocks), 15 (26944 B = 421×64 matrices), 17/18/19 (1-byte flags). The vertex
buffer holds 1410 verts × **53 bytes**. We parse 37 bytes: pos(0..12),
normal(12..24), UV(24..32), joints(32..35), weights(35..37, third derived as
`1-w0-w1`). The remaining **16 bytes (37..53)** are three f32 plus a final f32
of exactly `+1.0/-1.0` — a tangent-frame quaternion, **not** extra weights.
So the skipped fields do not hide a smoothing/weight stream; the shipped skin
weights really are only the 3 influences we read.

**2026-11-22 the skipped fields are now parsed anyway.** `ParsedMeshData` gained
`tangents: Vec<Vector4>` (last 16 bytes of each 53/54-byte vertex),
`aux_blocks: Vec<MeshAuxBlock>` (sub-elements 13..19 with id/size/head),
`palette_names: Vec<String>` (48 bone names from sub 13's nested name table) and
`auxiliary_matrices: Vec<[f32;16]>` (421 4x4 matrices from sub 15's nested
matrix block). Verified by test `parses_aux_fields_of_shipped_character_mesh`
on `chunk_0019_id0x9.bin`: 1410 tangents, aux ids `[13..19]`, first palette name
`Back_High`, 421 matrices, all tangent `w == ±1.0`. Nothing is silently skipped
anymore.

**2026-11-22 the parsed fields are now used.** `load_mesh_with_smart_texture()`
prefers the authored tangent quaternion over `generate_tangents()` when every
vertex has one with `|w| > 0.5` — this should make normal mapping match the
original. The palette/matrix counts and aux IDs are carried on `RenderSubmesh`
and printed in the Geometry Stats panel. Full chunk audit of the `zzzzzzzz`
project (82 chunks) found every chunk recognized: Animation 25, Audio 17,
Character 2, Event 5, FaceFx 1, Material 1, Mesh 3, Object 1, Parameter 21,
Texture 3, Vfx 2, Xml 1 — zero `Unknown`. The 21 Parameter chunks are 4–33 byte
resource-reference scalars; they were already exported as JSON. Animation
element 30 (frame rate) and 31 (duration) are parsed by `parse_animation_clip`.
No unparsed chunk category remains.

**2026-11-22 what sub-element 15's 421 matrices are.** Data analysis of
`chunk_0019_id0x9.bin`: the 421×64-byte blob has **421 unique translations**, all
inside the mesh's own bounds (`[-1.257,-0.220,-1.211]..[1.265,0.121,-0.010]`
vs mesh `[-1.275,-0.250,-1.241]..[1.275,0.155,0.002]`). They do **not** coincide
with mesh vertices (0/421 within 0.002) and only 89/421 are near a mesh bone.
Count scales with the mesh: 421 matrices/1135 tris, 659/1470, 413/1001.
Nested element 22 holds ~4 bytes per index with a run of consecutive u16
values — a remap/index table. The 3×3 part is not orthonormal, so these are
not conventional bone rotations. Combined with the executable's
`Deform VL` / `TREDeformVLM` / `Deform Vertex Lighting` strings, the evidence
points to **spatial vertex-lighting / deformation clusters with a per-triangle
index remap**, one cluster per roughly three vertices — not skinning data.
Exact semantic confirmation would need RE of the engine's deform-VL code;
the parsed values are available as `ParsedMeshData::auxiliary_matrices`.

**RE attempt at the deform-VL formula (2026-11-22, snapshot 97 evidence).**
Found the RTTI families `TREDeformVLM`, `TREDeformVLMR`, `TREDeformVLS`
(strings `0x965508`/`0x965518`/`0xa689d8`), their type-check functions
`FUN_004992c0` / `FUN_00499130`, the `TREDeformVLMR` constructor `FUN_00489860`
(vtable `PTR_FUN_00964a24` @ `0x964a24`, object size `0xec`) and the property
setup `FUN_00489e70`. Decompiled the reachable vtable methods: they are
serialization/property registration and refcounting, **not** a per-vertex
deformation routine. No CPU-side loop applying the 64-byte blocks to positions
was found. Combined with the failure to locate valid DXBC shader blobs earlier,
the formula is most likely **in the original vertex shader**, which would
receive the matrix block as a GPU resource — so no portable CPU formula can be
recovered from these artifacts without a working shader disassembly.

**2026-11-22 FOUND: the shaders are in `Resources\System.psp`.** That file is
an RPK container (magic `RPK\0`, version 6.70) despite the `.psp` extension;
our earlier scans filtered by `.prp` and missed it. It contains **149 compiled
shaders**, among them the vertex-lighting family:
`VS\DefaultVL.fva`, `VS\DefaultVL_PL4.fva`, `VS\DefaultVL_W2.fva`,
`VS\ReflectiveVL.fva`, etc. `export_shader()` was fixed to pull sub-element 61
(the real bytecode, ~1–3 KB with a D3D9 version token `0xFFFE0200` = `vs_2_0`
and a `CTAB` constant table) instead of sub-element 66 (a 2.7 MB shared shader
library). New CLI `extract_shaders <archive.psp> <out_dir>` writes all 149.

**2026-11-22 HLSL decompilation built into unpack.** The user supplied a built
`HlslDecompiler` (C#, `AndresTraks` upstream) in `bin/HlslDecompiler/`.
`find_decompiler()` resolves it via `TREOVL_HLSL_DECOMPILER` env override, then
`<exe_dir>/HlslDecompiler/`, then `<workspace>/bin/HlslDecompiler/`. When
unpacking a `.psp`, after writing the 149 `.bin` bytecode files the unpacker
now runs the helper on each: `vs`/`ps` files become readable `.hlsl`,
`InternalHLSL` entries are copied as-is. Those sources live in element 50 as a
u32 length prefix followed by the exact text; the old raw-byte scan used the
container TOC (`0x83 0x02` = 643) as a fake length and produced a binary-laden,
truncated file. `export_shader()` now reads element 50 directly, and names come
only from tags 20/21 (tag 50 is also length-prefixed and used to overwrite the
name with the first lines of HLSL, causing two of the four helper files to
collide). Verified end-to-end: unpack of `System.psp` → 149 `.hlsl` + 149
`.bin`, **0 failures**; e.g.
`0005_vs_VS_DefaultVL.fva.hlsl` (1227 B) starts with the recovered `struct1
{ float3 Dir; float4 Color; }`, `DL[4] : register(c2)`, `VPM`, `WM`.
If the helper is missing, unpack still succeeds and logs a warning — only
`.bin` is written. The runtime executable, its `.deps.json`/`.runtimeconfig.json`
and the main `.dll` are committed; `.pdb` and nunit test DLLs are gitignored.
`HlslDecompiler` cannot recompile HLSL back to SM2 bytecode, so a separate
compiler is needed for an authoring roundtrip (below).
CTAB constant names include `BoneMatrices`, `CameraPos`, `FogValues`,
`Material.PL.Color.Pos.Att`, `VPM`, `WM`. The recovered HLSL for
`VS\DefaultVL.fva` is plain world/view-projection transform plus lighting:
`row_major float3x4 WM : register(c16)`, `VPM : register(c9)`,
`struct1 DL[4] : register(c2)`, `normalize`, `max`, `mad`. There is **no
deformation math** in it, so the 421 mesh matrices are not VL deform matrices;
they are almost certainly `BoneMatrices` for skinning.

**2026-11-22 the actual deform formula IS in the shaders — in the InternalHLSL
helpers.** `edit/shaders/0003_hlsl_VSProc.hlsl` (tag 50 of `0x004100BB`)
contains `GetDeformOffset(float4 pPos, float pTime, float pStrength,
float pAmplitude, float2 pWindVector, float pFactor)`:

```
Dot       = pTime + dot(pPos.xyz, 1.0)
Swirling  = pStrength * float3(cos(3.0*Dot), cos(2.5*Dot), cos(3.5*Dot))
Gush      = 70.0*pStrength + 0.87*pAmplitude
DirVector = Gush * float3(pWindVector.x + 3.75*Swirling.x,
                          3.75*Swirling.y,
                          pWindVector.y + 3.75*Swirling.z)
Offset    = pFactor * (DirVector + Swirling)
```

This is inlined in `0021_vs_Tree.hlsl` (`DeformSettings1 : c26`,
`DeformSettings2 : c27`) and in `0023_vs_DeformVL.hlsl`
(`DeformSettings1 : c90`, `DeformSettings2 : c91`, `DeformTime : c95`).
So the wind/vegetation deformation is fully known and CPU-reproducible.
**It does not use the 421-matrix block** — that data still has no shader
constant and remains unresolved (see §sub-element-15 note above). The two
systems are distinct: the helpers sway geometry, the matrix blob is likely
vertex-lighting/cluster data.

**2026-11-22 verified HLSL → SM2 → PRP authoring roundtrip.** `find_shader_compiler()`
prefers `TREOVL_FXC`, then the bundled `bin/Fxc/fxc.exe`, then the newest SDK
kit. The modern compiler (10.1) is fine: its CTAB drops struct-member names
(`Dir`/`Color`) compared to the original D3DX9 9.08 table, but the game accepts
it. That CTAB difference was a red herring.

**The actual cause of the CRT abort was a duplicated size field.** A shader
container stores the bytecode length twice: top-level element 61 **and**
sub-element 60 inside element 1. Editing only 61 left 60 at the old value, so
the game read a truncated instruction stream and aborted. `import_shader_bytecode()`
now updates both; verified in-game with `TREOVL_NO_CTAB_SPLICE=1` and compiler
10.1 (`sub60 = sub61 = top61 = 920`). No CTAB splicing or legacy compiler is
needed.

`sanitize_hlsl_for_fxc()` (which collapses single-member struct arrays to fix
`X4500`) is a fallback only: `compile_hlsl()` compiles the original HLSL first
and sanitizes only if that fails. New CLI `compile_shader <in.hlsl> <out.bin> [profile]`
wraps it. Initially only **125 of 147** recompiled: the VL family hit
`X4500: overlapping register semantics ... 'c8'`. The decompiler invents struct
members for unused constant registers (`struct1 { float3 Dir; float4 Color; };
struct1 DL[4]`), giving the array an 8-register stride that overlaps
`FogValues : register(c8)` although only `.Dir` is ever read.
`sanitize_hlsl_for_fxc()` now collapses such single-member struct arrays to
`float3 DL[4] : register(c2)` in a temporary copy (the source file is untouched);
structs with several used members, e.g. `struct2 PL[5]`, are left alone. Result:
**145 of 149** compile with `vs_2_0`/`ps_2_0`. The four remaining files are
`InternalHLSL` helper snippets (`VSTypes`, `VSProc`, `PSTypes`, `PSProc`), not
full shaders. Verified that the sanitized `DefaultVL` recompile addresses the
same constant registers as the original (`DL[0]`=c2, `DL[2]`=c4, `FogValues`=c8).

New CLI `import_shader <edited.hlsl|bytecode.bin> <project_dir> [--name ...]`
completes the loop. It infers the shader name from the extracted filename
(`0005_vs_VS_Metal.fva.hlsl` → `VS\DefaultVL`-style path), picks `vs_2_0` or
`ps_2_0` from the container type id (`0x00410002`/`0x00410003`), compiles when
given HLSL, locates the shader container chunk by its length-prefixed name,
replaces sub-element 61 (version token + CTAB + instructions), and updates
top-level element 61 (declared bytecode size). Packed chunk containers
round-trip byte-for-byte through `parse_typed_container` /
`build_typed_container`, so only the bytecode changes.

Important: `pack` normally re-encodes every cached asset whose JSON CRC differs
from its `source_crc32`. Shader chunks are exported as generic
`edit/typed_containers/*.json` projections, which would silently rebuild the
original chunk from `baseline.prp` and discard the patch.
`import_shader_bytecode()` therefore rewrites the owning `state.json` entry to
"unchanged" with its current CRC. Verified end-to-end on `System.psp`: edited
`o.color = float4(0.25 * ...)` → `0.75`, imported (1736 → 1776 B), packed,
re-unpacked and re-decompiled — the edited constant is present in the output
HLSL. An unedited `System.psp` unpack→pack stays byte-identical (hash match).

Shader container layout (chunk type `0x00410002` VS / `0x00410003` PS):
top-level elements 20 `[SHADERS]`, 21 short name, 61 bytecode size (u32),
66 CTAB size (u32), 62/67 full path, 19 `0xFFFFFFFF`, 1 nested container with
subs 60, **61 = bytecode**, 65, 66 = CTAB/library. `InternalHLSL` uses type
`0x004100BB`.

**2026-11-22 verified edit→repack through the editable projection and fixed a
real bug.** (At the time the folder was `assets/`; Phase 2 renamed it to `edit/`.)
End-to-end test on `TutorialMessages.prp`: unpack → pack with no edits gives a
byte-identical PRP (hash match). Editing `edit/materials/<name>.json`
(`blocks[id=21].value`: "Back menu" → "Back menu EDITED") originally had **no
effect** because v2 JSON contains both `schema.children[].raw` (hex snapshot)
and semantic `blocks`, and `import_material_from_json_with_endian()` rebuilt
from the raw snapshot only. Fixed: semantic `string`/`float`/`uint`/`raw`
blocks now overwrite the corresponding schema element before serialization.
Retest: chunk `chunk_0065_id0x2D.bin` contains "Back menu EDITED", packed PRP
re-unpacks with the edit, and the unmodified roundtrip stays byte-identical.

Since the deformation formula is unknown, the only actionable use is a
diagnostic overlay: `deform_centers` are carried on `RenderSubmesh` and the
**VL: ON/OFF** viewport button draws each cluster's translation as a small
three-axis cross. This shows the spatial distribution directly; applying the
matrices to geometry would be guesswork without the engine's deform-VL code.

**2026-11-22 experimental SmoothW toggle.** To test how the crude shipped
weights would behave if smoothed at authoring time, added a `SmoothW: ON/OFF`
viewport button. When on, `smooth_weights_laplacian()` averages each vertex's
`(joint, weight)` entries with its edge-neighbors (strength 0.6), keeps the
four strongest joints and renormalizes to 1; the resulting slices feed
`SubmeshDrawData` instead of the raw weights. Pure helper with tests for
normalization, neighbor leakage and strength=0 no-op. This changes the actual
skinning result (not just the debug view) and is intentionally opt-in.

Remaining deliberate legacy (NOT removed): the DLL-linked helpers in root
the four DLL-linked helpers in root `src/bin/` (`facefx_dump`, `graph_probe`,
`curve_dump`, `fx_hook`) and the Python probe scripts are kept as ground-truth
helpers. All of them are documented as optional. No unused Cargo dependencies
were found in any crate.")}

---

## 7. Ghidra findings

### 7.1 Project and programs

- Ghidra project **"FaceFX"** contains `FaceFXDLL.dll` and the unpacked game
  programs `Overlord.exe.unpacked.exe` / `Overlord2.exe.unpacked.exe`.
- Main binary analyzed:
  ```text
  E:\Games\SteamLibrary\steamapps\common\Overlord\Overlord.exe.unpacked.exe
  PE32 x86, image base 0x400000
  ```
  `testapp.exe` is essentially the same binary plus a `.bind` section and a
  different entry point; it was not analyzed separately.
- Headless command:
  ```bat
  analyzeHeadless "C:\Users\Zed\AppData\Local\Temp\opencode\ghidra_proj" "FaceFX" -process "FaceFXDLL.dll" -postScript ...
  ```

### 7.2 `type_id` is a C++ class id

Ghidra confirmed each asset class has a virtual getter returning a constant type id.

Virtual getters:

```text
0x70FE20 → return 0x46304A   Projectile
0x670440 → return 0x464003   Actor
0x465A90 → return 0x41004B   Object
0x496F00 → return 0x410624   Material
0x7781B0 → return 0x46BA00   FaceFX
0x4C7190 → return 0x40000B0  Event
```

Main ids also observed as raw constants: `0x0046304A` Projectile,
`0x00464003` Actor, `0x0041004B` Object.

Vtable slots (getters referenced from data, not code):

```text
Projectile getter 0x70FE20 → slot 0x9AC404
Actor      getter 0x670440 → slot 0x993B84
Object     getter 0x465A90 → slots 0x962F9C, 0x967524
Material   getter 0x496F00 → slot 0x964D3C
FaceFX     getter 0x7781B0 → slots 0x980D74, 0x9BE0D4
Event      getter 0x4C7190 → slots 0x96903C, 0x96B8E4
```

Vtable bases from constructors:

```text
Projectile constructor @ 0x6EA93A:  *obj = &PTR_FUN_009AC324
Actor      constructor @ 0x6703E3:  *obj = &PTR_FUN_00993B6C
Object     constructor @ 0x4ADCE9:  *obj = &PTR_FUN_0096750C
Material   constructor @ 0x48B9CC:  *obj = &PTR_FUN_00964C48
Event      constructor @ 0x4C2C5D:  *obj = &PTR_FUN_00968FA0
FaceFX     constructor @ 0x777170:  *obj = &PTR_FUN_009BDFC4
```

Slot offsets from base: Projectile `0xE0`, Actor `0x18`, Object `0x18`, Material
`0xF4`, Event `0x9C`, FaceFX `0x110`. A common pointer `0x95A4EC` appears in many
constructors (shared destructor/base). `FUN_00776C00` uses `"Resources\\FaceFX\\"`
— where the editor should look for `.fxa/.fxe` files.

These variants were added to `type_id_name()`, `projectile_template()` and
`material_template()`.

### 7.3 Strings observed in the binary

```text
0x530B20  "The file does not contain a valid container object."
0x55A1E0  "SYSTEM_RPK@MULTIPLAYER_STATUS_INFO@CONNECTION_LOST_PC"
0x55C454  "System Content1.rpk"
0x55C468  "System Content2.rpk"
0x55C47C  "Interface Patch.rpk"
0x55C490  "Interface.rpk"
```

The container error string is referenced from `FUN_008757EB`, a large
HRESULT/error-message table; it did not directly expose the container parser.

### 7.4 Dispatchers

**`FUN_00665780` @ `0x665780`** — the static type-id → parser table. It issues
`FUN_00443af0(type_id, parser)` calls; `FUN_00443af0` @ `0x443af0` is the
registration entry point (the map insert is likely inside `FUN_00450750`). Full
registration table (60 records). Repeated type IDs are **intentional multi-parser
registrations** (e.g. `0x464016` has four distinct handler functions). The map is
keyed by the full registration descriptor `(type_id: u32, parser_ptr: void*)`
rather than by type ID alone — `FUN_00443AF0` receives both, and its caller passes
a fresh parser pointer for each row, so four rows with `0x464016` produce four
distinct entries:

```text
0x463033 → FUN_006712f0      0x464016 → FUN_00670f80      0x464016 → FUN_00670070
0x463034 → FUN_00670cb0      0x464017 → FUN_00602b0       0x464017 → FUN_0066ffa0
0x463036 → FUN_00670bf0      0x464018 → FUN_006701f0      0x464018 → FUN_0066fed0
0x463035 → FUN_00670b30      0x464019 → FUN_00670130      0x464019 → FUN_0066fcb0
0x4000098 → FUN_00670a80     0x400009 → FUN_0066fbf0      0x400009 → FUN_0066fb20
0x464016 → FUN_00670860      0x40000a → FUN_0066fa50      0x46b002 → FUN_0066f980
0x464017 → FUN_00670660      0x46b002 → FUN_0066f800      0x46b002 → FUN_0066f680
0x464018 → FUN_006704e0      0x46b002 → FUN_0066f500      0x46b002 → FUN_0066f380
0x464019 → FUN_00670370      0x46b002 → FUN_0066f1e0      0x46b002 → FUN_0066f060
0x46b002 → FUN_0066eec0      0x46b002 → FUN_0066ecf0      0x46b002 → FUN_0066eb70
0x46b002 → FUN_0066eaa0      0x46b039 → FUN_0066e930      0x46b039 → FUN_0066e720
0x400009 → FUN_0066e4e0      0x46b002 → FUN_0066e360      0x46b015 → FUN_0066e140
0x46b002 → FUN_0066dfc0      0x46b002 → FUN_0066ddd0      0x400009 → FUN_0066dd20
0x400009 → FUN_0066dc50      0x400009 → FUN_0066db80      0x400009 → FUN_0066dac0
0x400009 → FUN_0066da00      0x40000a → FUN_0066d930      0x400009 → FUN_0066d870
0x400009 → FUN_0066d7b0      0x400009 → FUN_0066d6f0      0x400009 → FUN_0066d630
0x400009 → FUN_0066d550      0x400009 → FUN_0066d490      0x400009 → FUN_0066d3e0
0x400009 → FUN_0066d310      0x46b01a → FUN_0066d160      0x46b01a → FUN_0067ed70
0x46b01a → FUN_0066cfc0      0x46b01a → FUN_0066cdb0      0x410604 → FUN_00498da0
0x400009 → FUN_004a2910      &DAT_00923434 → FUN_004a2860  &LAB_00904954 → FUN_004a2790
0x405947 → FUN_004a26b0      0x405945 → FUN_004a24a0      &LAB_00909544 → FUN_004a23e0
0x41010b → FUN_004a21f0      0x400009 → FUN_004a1f50      0x40000a → FUN_004a1de0
0x41062f → FUN_004a1b90      0x41062f → FUN_004a1970      0x410025 → FUN_004a18b0
0x400009 → FUN_004a17f0      0x410025 → FUN_004a14f0      0x400009 → FUN_004a1420
0x41003d → FUN_004a1230      0x410025 → FUN_004a1180      0x410012 → FUN_004a10a0
0x410025 → FUN_004a0fe0      0x400009 → FUN_004a0f20      0x410041 → FUN_004a0cc0
0x410041 → FUN_004a0be0      0x410041 → FUN_004a0a20      0x410025 → FUN_004a0970
0x410072 → FUN_004a08b0      0x410072 → FUN_004a07f0      0x410072 → FUN_004a0720
0x410072 → FUN_004a0650      0x410025 → FUN_004a05a0      0x400009 → FUN_004a04e0
0x40000d → FUN_004a0370      0x410025 → FUN_004a02c0      0x41004e → FUN_004a0200
0x41004e → FUN_004a0150      0x410025 → FUN_004a00a0      0x4000072 → FUN_00719910
0x4000075 → FUN_00719850      0x400a00b → FUN_006c2dd0     0x4000074 → FUN_00719790
0x400005d → FUN_007196c0      0x4000073 → FUN_007195f0      0x400009 → FUN_00719540
0x463033 → FUN_00719480
```

Groups: projectiles `0x463033-36`, actor variants `0x464016-19`, faces
`0x46b002 / 0x46b039 / 0x46b015 / 0x46b01a`, characters
`0x410025 / 0x41004e / 0x410072 / 0x41062f / 0x41010b / 0x405947 / 0x405945`,
objects `0x400009 / 0x40000a / 0x4000003 / 0x4000098`.

`FUN_00443af0` decompilation (the decompiler names it `(void)` while callers pass
`(type_id, parser)`):

```c
undefined4 FUN_00443af0(void) {
  int iVar1;
  undefined *in_stack_ffffffe4;
  undefined4 local_18;
  undefined1 local_10[16];

  FUN_00450750(local_10 + -0xc, local_10 + -0x10);
  iVar1 = DAT_00a7c774;
  if ((in_stack_ffffffe4 == 0) || (in_stack_ffffffe4 != &DAT_00a7c770)) {
    FUN_008787df();
  }
  if (local_18 == iVar1) {
    FUN_00450080(local_10, local_10 + -0xc);
    return 0;
  }
  return 0x80004005;
}
```

**`FUN_00582350` @ `0x582350`** — second dispatcher (registered lazily via
`DAT_00a7c664`), for AI actions:

```text
0x00460755 → FUN_00586fe0   0x00460754 → FUN_00586f20   0x00460754 → FUN_00586e60
0x00460754 → FUN_00586da0   0x00460756 → FUN_00586ce0   0x00460754 → FUN_00586c00
0x00460750 → FUN_005868b0   0x460730   → FUN_00584d60   0x460736   → FUN_00584b30
0x46073a   → FUN_00585040 / FUN_005849c0   0x460730 → FUN_00584600
(plus 0x400001a/18/1b/1c/6a/03/a7/13/09/93/0e/15/55/5f/98/0a/14/65 → FUN_0058xxxx parsers)
```

All those "parsers" are object constructors (vtable init + malloc); the actual TLV
walk is done by the engine container parser and the Rust-side scanners.

**`FUN_0056a5d0` @ `0x56a5d0`** — UI screen dispatcher. Registers `0x710000`,
`0x710002`, `0x71000e`, `0x71000c`, `0x710010`, `0x710014`, `0x710016`,
`0x410025`, `0x410027`, `0x410041`, … → parsers `LAB_0056cbe0`, `LAB_0056cb70`,
`LAB_0056cb00`, `LAB_0056ca80`, `LAB_0056c7c0`, `LAB_0056c750`, `LAB_0056c6d0`,
`LAB_0056c4f0`, `LAB_0056c290`, `LAB_0056c220`, `LAB_0056c1a0`, `LAB_0056c100`,
`LAB_0056c080`, `LAB_0056bff0`, `LAB_0056bf40`, `LAB_0056bed0`, `LAB_0056bc50`,
`LAB_0056b530`, `LAB_0056b4b0`, `LAB_0056b330`, `LAB_0056b160`, `LAB_0056b0f0`,
`LAB_0056b070`, `LAB_0056af10`, `LAB_0056aea0`, `LAB_0056ada0`, `LAB_0056ad20`,
`LAB_0056a870` — all constructors, no TLV parse.

### 7.5 GetType + family predicates

```text
0x70FDB0  Projectile: 0x46304A | 0x46461D | 0x461043
0x6704A4  Actor:      0x464003 | 0x464019
0x4B0D44  Object:     0x41004B | 0x410025 | 0x1        (vtable-ptr compares)
0x496E84  Material:   0x410624 | 0x410604 | 0x410602 | 0x410025 | 0x1
0x778224  FaceFX:     0x46BA00 | 0x400005F | 0x410025 | 0x1
0x4C7204  Event:      0x40000B0 | 0x73003F | 0x410025 | 0x1
```

`0x1`, `0x410025`, `0x923434` appear as generic/base-like ids. Fallback
`FUN_0066a6c0` (generic Actor-family):

```c
bool FUN_0066a6c0(code *param_1) {
  if (((param_1 == (code *)0x463035) || (param_1 == (code *)0x4000074)
       || (param_1 == (code *)0x400000b))
      || ((param_1 == (code *)0x400005f) || (param_1 == FUN_00410020 + 5)
          || (param_1 == (code *)&DAT_00923434))) {
    return true;
  }
  return param_1 == (code *)((int)&IMAGE_DOS_HEADER_00400000.e_cparhdr + 1);
}
```

Actor gap: the reference to `0x464003` @ `0x66582f` inside `FUN_00665780` has no
visible `FUN_00443af0(0x464003, ...)` entry in the decompiled table — dump
disassembly at `0x66582a–0x6658cd` to see how the Actor main id is dispatched.

### 7.6 TREActor tag semantics

TREActor vtable base: `0x993B6C` (Actor constructor:
`*obj = &PTR_FUN_00993B6C`).

Tags for class `TREActor | TREPlayerActor | TRECaptiveObject` (values from
`field_schema.rs`, with confidence):

```text
21  character_name        22  entity_handle        23  is_enabled
30/31 model_binding        44  impact_vfx           45  secondary_vfx
50/70 animation_states    86  socket_offsets (also 128)
88  ai_actions            95  behavior_state_flags
100 threat_level          101 is_elite_or_boss
112 ai_behaviors          114 alert_distance        117 effect_receptors
146 transformations
```

Roadmap tags `0x3481`, `0x5B8D44`, `0x377BA927` were not found as LE u32 sequences
anywhere in the binary (whole-file Python scan): either they appear in
runtime-decompressed data or this binary predates them.

### 7.7 AI actions

- AI actions are nested typed containers with action type_ids `0x00460750`–
  `0x00460756` (table at `0x5829bf` in `FUN_00582350`; code hits at `0x586a85`,
  `0x586b61`, `0x586bd1`).
- Rust parser `parse_ai_actions_detailed`
  (`character/actor/ai.rs`): scans nested containers; actions have
  `hi == 0x0046 && mid == 0x07 or 0x47`; name = tag **20 or 21**
  (length-prefixed string); f32 fields at tags **26/28/30** (range/duration/speed).
- `is_plausible_action_name` filters out bone/camera names (`wrist`, `finger`,
  `head`, `_l`/`_r`, …) and image extensions (`.tif`/`.dds`/`.png`) into
  `ai_actions_discarded` with reason `image_name` / `bone_or_non_action_name`.

**2026-11-28 AI action field layout from shipped data.** Static RE of the
dispatcher `FUN_00582350` confirms action type ids `0x00460750..0x00460756`,
but action serializers write tags through computed values, so a direct
tag-name search was not productive. Instead, a corpus scan of all 176
`baseline.prp` files found 14214 nested action containers and produced a field
histogram: tag **22** carries the authored action name (variable-length
string, 5973 hits; 20/21 also hold names in older archives but are f32 in
1117/10926 cases), f32 fields at **26, 28, 29, 30, 32, 33**, u32 fields
present in every action at **25** and **41**, a one-byte bool at **42**, and
variable-length strings at **40** and **43**. Tags 44/45/47 showed payloads
of thousands of bytes and are discarded as adjacent-data false positives.
The Rust exporter now reads tag 22 as the action name. Exact engine-side field
names are not recoverable from this binary: a bounded string/descriptor search
found no action-specific label table (only generic `Behavior`/`Minion`/
`Activation` descriptors for other classes), so the field ids above are the
authoritative schema for shipped data.

### 7.8 Sockets and effect receptors

- **Sockets** — tags **86 / 128**. `character/import.rs:516`:
  `elements.push((128, build_actor_attachments(&parsed.socket_offsets, endian)))`
  — sockets appended as a typed container with tag 128. Overlord II socket type
  magic `0x0046105A` has structure tag 30 translation, 34 quat, 35 name.
- **effect_receptors** — tag **117**; C++ side `FUN_00728090` @ `0x728090`
  (references `0x00460754` @ `0x7280cb`).
- Status: effect_receptors / socket_offsets C++ parsers partially identified
  (constructor-style). Remaining: verify the C++ TLV loop dispatching tags
  88 / 128 / 117 for characters.

**2026-11-21 archive-writer trace (unpacked exe):**

- `FUN_004F2CA0` is the RPK/PRP packer: writes `"RPK\0"` + a 176-byte header, then
  the payload through a virtual method, then the 16-byte footer via
  `FUN_004481B0`.
- The writer object is built by `FUN_00443D50` → `FUN_00451100`, vtable
  **`0x961514`**; its `+8`/`+0xC` methods (`FUN_004520F0`, `FUN_004525C0`) are
  TOC/element table bookkeeping, not per-class serialization. The type ID of each
  object is obtained through the class vtable (`TAttachPointList::GetClassId`
  returns `0x46105A`), so there is no per-class byte writer to find by searching
  for that constant — only three byte hits exist and they are all
  registration/getter stubs.
- Empirical check on `Minion Master_chunk_0063_id0x0.json`: tag 128 exists but is
  only a 19-byte container (`04 0A 00 0C 04 0D 08 0E 09 01 01 00 00 01 01 00 00
  00 00`) with four small entries (tags 10/12/13/14); no `0x46105A` magic and no
  translation/quaternion/name records. The exporter therefore reports
  `socket_offsets: null` with `confidence: inferred` — this character simply has
  no attach points to parse.

**2026-11-21 — socket layout CONFIRMED on real files.** 173 PRPs in
`Resources/` were scanned for the bytes `5A 10 46 00`; **65 of 173** archives contain
them — all `Character *.prp` files plus many `Env *`, `Props *`, `Structures *`,
`FXlibrary.prp`, `CS Movies.prp`, and `Tower Objects - Interface - SP.prp`.
Decoded `TAttachPointList` record from `Character Beetle.prp` @ `0x627665`:

```text
5A 10 46 00          magic 0x0046105A
05                   control: 5 small TOC entries
1E 00  1F 0C  20 18  22 1C  23 2C   (tag, offset) pairs
--- data ---
tag 30 (0x1E) @ +0x00  12 bytes = translation (3× f32)
tag 31 (0x1F) @ +0x0C  12 bytes = euler rotation (3× f32)
tag 32 (0x20) @ +0x18   4 bytes = scalar index (e.g. 14)
tag 34 (0x22) @ +0x1C  16 bytes = quaternion (4× f32)
tag 35 (0x23) @ +0x2C  length-prefixed name ("Hookup00_01")
```

This is exactly what `character/actor/attachments.rs` already parses and rebuilds.
Running `parse_actor_attachments()` on the whole `Character Beetle.prp` returns
**5 sockets** with correct translation/quaternion values, e.g.
`Hookup00_01` = trans `(0.0526, 0.9906, -0.2275)`, quat
`(-0.1021, -0.0420, 0.0304, 0.9934)`. A roundtrip regression test was added.
Conclusion: **`socket_offsets` is solved** — the earlier blocker came from testing
a character that has no sockets, not from a missing parser.

### 7.9 Mini-TLV inside UI screens

UI screens are typed containers with `type_id 0x00710023`; the UI screen table
lives in element **tag 1** (`parse_with_schema` in `schema.rs`).

Rust side:

- `parse_ui_screen` (`schema.rs:132`): pattern `[04 00 71 00 81]` at the first
  occurrence (required at position ≤ 16); `count` (u32) at `base+5`; entries at
  `base+9`: `(id u16, flags u16, offset u32)` — for `i == 0` there are 2 extra
  bytes between `flags` and `offset`.
- Each entry points (`base + offset`) at the nearest printable ASCII run
  (`read_nearby_ascii`), e.g. `'Main_Window_Frame.TIF[0]'`.
- `parse_ui_screen_table` (`validator.rs:375`) uses the same structure and creates
  TagNodes with context `"ui_screen_entry"`.

So the "mini-TLV" is the per-entry triple `(tag id, flags, offset)` referencing
ASCII text elsewhere in the chunk.

Real dump — `Resources_Interface\chunks\chunk_0279_id0x0.bin` (pattern at 66):

```text
pattern idx 66, count 21
[0] id=0x14 flags=0x16 off=10962 text='Main_Window_Frame.TIF[0]'
[1] id=0x17 flags=0x0  off=10982 text='F[0].........[MAIN_TEXT]'
[2] id=0x19 flags=0x0  off=10986 text='.........[MAIN_TEXT]IMG\'
[8] id=0x28 flags=0x0  off=11001 text='TEXT]IMG\0....Text_Black'
[9] id=0x8c flags=0x0  off=11005 text=']IMG\0....Text_Black35%.'
hex at base: 04 00 71 00 81 15 00 00 00 14 00 16 00 00 00 d2 2a 00 00
             17 00 00 00 e6 2a 00 00 19 00 00 00 ea 2a 00 00 1a 00 00 00 ee 2a ...
```

Flags are `0x16` on the first entry, `0` elsewhere. `0x00710023` appears in 998
chunk locations (challenge packs). Status: mini-TLV structure documented; the C++
parse loop for the screen data itself is not fully mapped.

### 7.10 RTTI class names and Overlord 1 negative results

RTTI names in `Overlord.exe.unpacked.exe`: `TCharacterR` @ `0x00a71004`,
`TCharacterE`, `TBossCharacterResource`, `TREMaterial` @ `0x00a68a14`,
`TMinionGate*`, `TAttachPoint` @ `0x00a73ef0`. Earlier "no symbols" conclusions
applied to *symbols* only; RTTI strings do exist (e.g. `.?AVTMinionGateOR@@`).

**Overlord 1 socket magic** — negative results (2026-11-20), revised 2026-11-21:

- `0x0046105A` is absent from `Character Minion Master.prp` bytes — still true.
- ~~No RTTI class~~ — revised: the unpacked exe **does** contain
  `TAttachPoint` / `TAttachPointList` RTTI (§6.9 addendum); `0x0046105A` is their
  class ID, not a container magic. The earlier conclusion "no class" came from
  searching strings rather than bytes and from expecting a `TRE...Socket` name.
- The class-ID hits at `0x7234F4`/`0x723550` are `IsKindOf`/getter stubs; no
  dedicated archive serializer for `TAttachPointList` was found in this pass.
- The type-id dispatch chain around `0x265700–0x266800` has 43 distinct
  `0x00xxxxxx` constants, none appearing as a typed-container magic in the
  character prp (only `0x00c70000`, likely padding).
- A dedicated Overlord-1 asset-format pass is needed; not achievable with current
  TREOVL parsers.

`Overlord2.exe` Ghidra: 0 symbols containing "actor"/"character"/"OC3Ent";
770 minion-related strings, all UI/class names — no rig→model functions by name.
There is **no per-character runtime DLL**: Overlord I ships no FaceFX runtime at all,
and the editor borrows the only available one, `FaceFXDLL.dll`, from Overlord II.
The compiled graph objects themselves live in the `.fxe` chunks, not in a DLL.

### 7.11 Footer `hash2` (recap)

See §3.5 — formula unknown; values `0x10c`, `0x110`, `0x7c809b8b`; not recomputed
by the game packer.

### 7.12 Roundtrip results

- **248/248** archives byte-identical (`unpack → pack → SHA256`). Sweep directory
  `E:\Temp\TREOVL_rt_all` with `rt_all.out` and `rt_all_fails.txt`.
- Earlier fix: `Interface Patch.prp` initially failed because v2 JSON stores
  top-level `type_id`/`type_id_hex` for typed containers, but the generic v2 import
  path only looked under `_engine_metadata`; `sync → pack` then rebuilt containers
  without the 4-byte `type_id` header. Fixed; verified examples:

```text
Character Archie.prp   roundtrip=True  2915402 bytes
Interface Patch.prp    roundtrip=True   750032 bytes
TutorialMessages.prp   roundtrip=True     8803 bytes
System Content2.prp    roundtrip=True 63999888 bytes
System Content1.prp    roundtrip=True 64310378 bytes
```

- A broader 15-archive sample was 14/15; the sole failure `Exp - System.prp`
  (original 4228302, rebuilt 4228240, difference 62 bytes) came from three
  rewritten chunks:

```text
chunk_0370_id0x37  144 → 125  (-19)
chunk_0371_id0x38  139 → 120  (-19)
chunk_0372_id0x39  142 → 118  (-24)
```

Historical finding from the pre-`baseline.prp` layout: the pristine chunk
copies had valid 13-entry TOCs; after `sync` the working chunks still claimed 13
entries but only 8 slices were valid and ids were corrupted — a TOC re-encoding
bug in the importer, not parser loss. This was subsequently fixed (the 248/248
sweep now passes).

### 7.13 Open Ghidra questions

- Footer `hash2` calculation (§3.5).
- Container parser code validating the TOC and control byte.
- Tag semantics `0x3481`, `0x5B8D44`, `0x377BA927`.
- `ai_actions` TLV layout; exact meaning of `raw_flags` bits.
- Compression/endian variants for non-PC packages.
- C++ TLV loop dispatching character tags 88 / 128 / 117 and the UI-screen data.

### 7.14 REA/Ghidra cookbook — how the findings were obtained

All decompilation in this document came from **REA** (Reverse Engineering Agent) —
an MCP server (rea-agents 6.9.0) that wraps Ghidra and exposes read-only analysis
operations to the coding agent — driving **Ghidra 12.1.4** on the unpacked PE files
(`Overlord.exe.unpacked.exe`,
`Overlord2.exe.unpacked.exe`, `FaceFXDLL.dll`). Targets are analyzed read-only;
Ghidra P0 on Windows does not admit database mutation, so no function renaming or
bookmarks were used. Before leaving a target, `close_binary` persists the analysis
snapshot, e.g.
`close_binary({snapshot_path: "C:\\Users\\Zed\\AppData\\Local\\Temp\\opencode\\overlord1_rea_snapshot"})`
(Evidence records survive in the MCP session; the file is the caller's chosen path).

All tool names below are **REA MCP operations**, not Ghidra GUI menu items —
Ghidra is driven only through them. Their schemas are discoverable via REA's
`search`/`tools/list`; do not look for `search_bytes` in the Ghidra UI.

**Tool chain (in the order usually needed):**

1. `open_binary({path})` → bind target; `binary_session()` → check which operations
   the selected provider exposes and why any are unavailable.
2. `search_strings({pattern, mode:"literal"|"regex", detail:"complete"})` — find an
   editor label/magic/RTTI name. `detail:"complete"` returns actual addresses;
   `"summary"` only counts and is useless for navigation.
3. `xrefs({address})` → `resolve_containing_procedure({address})` →
   `procedure_pseudo_code({procedure, detail:"complete"})`. This is the main path
   from a string to the code that uses it (e.g. material shader properties §6.14.1).
4. `search_bytes({pattern:"AA BB CC DD", start, end, limit})` — for **binary magics
   and instruction encodings** that string search cannot see (e.g. `5A 10 46 00` =
   `0x0046105A` in §7.8, `C7 44 88 08` = the descriptor store in §6.14.1).
   `limit` defaults truncate at 100–400 hits — narrow with `start`/`end` when a
   pattern is common.
5. `inspect_native_instruction({address})` — decode one instruction. When Ghidra
   did not create a function, it returns `not-instruction-boundary` plus the
   containing instruction; walking address += length recovers a full instruction
   stream. This is how the property descriptors, the COM IID/capability tables in
   `.rdata` (recovered via `read_bytes`, not documented separately) and the
   link-function factories (§6.9) were decoded.
6. `list_procedures({detail:"complete"})` — enumerate functions when searching by
   region (e.g. the 374-procedure scan for TLV tags §6.14.3).
7. `procedure_callers({procedure})` — find all callers of a shared helper. This is
   how the **19 serializers** were found from `FUN_0044CAD0` (§6.14.2).
8. `read_bytes({address, length})` — raw `.rdata`/`.text` window; combine with
   PE section mapping (VA → file offset) to reproduce the same extraction in a
   standalone script (`python/dump_editor_properties.py`).
9. `inspect_pe_imports({path})` — DLL imports. Only `Direct3DCreate9` comes from
   `d3d9.dll`; all other D3D calls are COM vtable calls, which is why import
   tables cannot answer rendering questions — see the shader assessment in
   `docs/hlsl/README.md` (listed in §10; the file exists in the repo).
10. `inspect_pe_resources({path})` — verify that PE resources hold no shaders.

**Recipes that worked well:**

- **String → tag bridge:** search editor label → xrefs → procedure → look for
  `MOV [array + i*0xC + 0/4/8], …` (name/help/type) and the adjacent
  `in_ECX + 0xXX` get/set arms → byte offset. Then find the serializer via
  `procedure_callers(FUN_0044CAD0)` → parse `vtable(in_ECX + 0xXX, …, TAG)` →
  join by offset **inside one vtable** (§6.14.2).
- **Magic-as-class-ID:** a 4-byte value absent from strings is often present as an
  immediate. Byte search found `0x0046105A` in three places; the surrounding code
  showed it was a class ID passed to `FUN_00443AF0`, not a container magic (§7.8).

#### Negative-result hygiene and controls 🧪 CONTROL

- **Control experiments:** when a byte scan produced "662 shader hits", scanning a
  random control pattern (`02 00 42 00`) gave 625 — the hits were coincidental,
  which retracted an earlier claim about shader containers in PRPs. Always run a
  control before claiming a pattern is meaningful.
- **Bounded negative results:** when a search yields nothing, record the exact query
  and boundary (e.g. "374 procedures in `0x640000..0x660000`, zero hits"). An
  unresolved lookup is not proof of absence, but a bounded one is reusable.

**Our cross-check policy:** decompilation says *what code does*; a real PRP or FXE
says *what the game writes*. Major claims in §6–§7 were confirmed on files where
possible (65/173 PRPs with sockets, 5 sockets in Beetle.prp, 3 O1 + 24 O2 FXE
versions, 248/248 + 103/103 roundtrips) — this is the policy applied, not an audit
that every statement in those sections was independently reproduced.

**Pitfalls:**

- `detail:"summary"` hides addresses; always request `"complete"` when navigating.
- Ghidra often skips function boundaries in data-heavy regions — fall back to
  `inspect_native_instruction` walking instead of assuming no code exists.
- Repeated type IDs in a dispatch table are not duplicates; the map key is the
  full `(type_id, parser_ptr)` descriptor (§7.4).
- Editor names repeat in register/get arms, offsets repeat in get/set arms — a
  naive set-based join produces a cross-product; parse the arm structure.

---

## 8. Status and roadmap

### 8.1 Completed

| # | Item | Where / evidence |
|---|---|---|
| 1 | Archive-level roundtrip **248/248** byte-exact (`unpack → pack → SHA256`) | sweep `E:\Temp\TREOVL_rt_all` (`rt_all.out`, `rt_all_fails.txt`) |
| 2 | FaceFX graph auto-detection (`find_facefx_graph_start`, 0x44c7 / 24 records) + 0x48 grammar from Ghidra + link→bone mapping via runtime probe | §6.8–6.12 |
| 3 | v2 GUI character inspector reads `semantic_view`: `character_name`, `resource_tag`, `model_binding` | `codec.rs::entity_fields_from_v2`, `gui/worker/inspectors/entity.rs`, commit `d7bf0d7` |
| 4 | v2 GUI **save path** writes name/tag/model_binding into `semantic_view` via `entity_fields_to_v2()` | `save_character_from_form`; 2 unit tests |
| 5 | Socket migration: GUI reads `socket_offsets` from v2 (`entity_socket_offsets_from_v2`, v1 fallback); semantic edits write only `semantic_view` | `entity.rs`, `assets.rs::on_apply_semantic_edits` |
| 6 | GUI v1 duplicates removed from export (`CharacterExport` / `CharacterActorJson`) | `actor/types.rs`, `export/mod.rs`, `identity.rs`, `equipment.rs`, `character/import.rs`, `gui/worker/asset.rs` |
| 7 | `raw_decode` removed from the main path; raw handling is a dedicated normalized view | §5.6 |
| 8 | Overlord 1 schemas: `OVERLORD1_COMBAT_FIELDS` (49), `OVERLORD1_MATERIAL_FIELDS` (6), version tags | §1.4, §6.14 |
| 9 | Overlord 1 face-master bones (29) + `dump-face-bones` + sniffer skip | §5.5, §6.13 |
| 10 | Composite/root-motion regression fixed (face rigs last; marker heuristic only in rejection branch) | §8.4 |
| 11 | `cargo test` / `cargo clippy -D warnings` green | §2.1 |

### 8.2 Remaining / blocked

| Item | Reason it is blocked |
|---|---|
| Native rig mappings for new rigs + higher-confidence static `FxCompiledFaceGraph` parser | Shipped rigs are already covered: `type → curve` is embedded for 2 rigs and the static shape classifier recovers 13 more bindings (§6.10–6.11), link functions 1..12 and their formulas are known (§6.9), and an evaluator exists in `facefx_graph_eval.rs` / `facefx_sdk/runtime.rs`. What remains is a mapping for a *new* rig (one probe via the export pipeline; Overlord I has no FaceFX runtime) plus graph-start detection confidence — currently a longest-run heuristic with no FP-rate statistics (§6.8, tracker). |
| Per-field semantics of `0x20` user properties (`FxFaceGraphNodeUserProperty`) | Needs runtime introspection of a real graph through `FaceFXDLL.dll`; the on-disk `0x14`/`0x20` field meanings remain partly unknown. |
| ~~Overlord 1 `socket_offsets`~~ | **Resolved** (§7.8): `TAttachPointList` layout recovered from real PRPs; `parse_actor_attachments` verified on `Character Beetle.prp` (5 sockets). Was only "unknown" because the test character has no sockets. |
| `combat_attributes` / `actor_flags` v2 descriptors | Need Ghidra tag meanings: tags `80..93` / `250..254` are `f32` by `scalar_preference` but field values are unknown. |
| Shader parameter mapping | Partly advanced (§6.14): xrefs and type/storage offsets found for `Specular Power`, `Specular Color`, `GlowColor*`; the serialization tag IDs are still unknown, so they cannot yet be added to `OVERLORD1_MATERIAL_FIELDS`. |

### 8.3 Still-open research questions

Footer `hash2` semantics (§3.5: writer never assigns it, reader ignores it — so
there may be no formula to recover); container TOC/control-byte validation code; tag
semantics `0x3481` / `0x5B8D44` / `0x377BA927`; `ai_actions` TLV layout;
`raw_flags` bit meanings; non-PC compression/endian variants; C++ TLV loops for
character tags and UI screens (§7.13). Material float parameters: per-template
float lists exist (`WeaponFull → diffuse/normal/refmap/mask/spec`,
`Helmet → diffuse/normal/refmap/mask`, `Banner → diffuse/normal/mask/speccol`),
but Ghidra tags for material classes (`0x00410624 / 0x00410626 / 0x00410636`) are
not mapped to float parameters.

### 8.4 Open-question tracker

Single entry point for everything still unresolved. Status vocabulary matches the
evidence markers in the header. **Effort** is a rough size of the next RE pass:
`S` = hours, `M` = days, `L` = open-ended research. **Priority** follows from
`Blocks?` first, then practical value.

| Question | Status | Blocks? | Effort | Where to look / last result |
|---|---|---|---|---|
| FaceFX `type → curve name` table | ✅ **embedded for 2 rigs** (`facefx_type_map.rs`, 6 minionmaster + 4 scarecrow bindings); other rigs via automatic `<rig>.types.json` probe | No — shipped rigs parse statically; new rigs get a map from the export pipeline | — closed | §6.10; `facefx_type_map.rs`, `facefx_mapping_probe.py` |
| FXE graph start offset / tail bytes | ⚠ 24-byte longest-run detector ambiguous in 19/30 shipped FXE, but the compiled-graph parser+validator accepts 30/30 detected files (113 FXE scanned) | No — compile-level invariants disambiguate in practice | S | §6.8; `facefx_archive.rs::graph_detection_tests::shipped_graphs_parse_and_validate` |
| `0x20` user-property on-disk layout | ✅ **closed**: 0x20 is the *in-memory* object size; the on-disk record is `FxName` (`u32 count` + `count × u32`) followed by one f32 — 12 bytes for the usual one-hash name | No | — | §6.9 addendum; `FUN_1000D480`, `FUN_100107D0` |
| name → TLV tag, materials | ✅ **122 links** dumped; **54** mirrored into `field_schema.rs` (`OVERLORD1_MATERIAL_SERIALIZER_TAGS`) after joining serializers to their vtable-neighbour accessors; the remaining 68 are class-specific links whose accessor either has no recoverable byte offset or is ambiguous (duplicate fields at the same offset) | No — 54 cover the common fields | — | §6.14.2; `docs/research/material_tag_names_o1.json` |
| name → TLV tag, actor high tags | ✅ 13 pairs (`0x99..0xA7`) in Rust | No | S | §6.14.3; `FUN_0065BCC0` |
| name → TLV tag, `80..93` / `250..254` | ⚠ empirical heuristic only — bounded negative search: all 34 callers of the serializer base `FUN_0044CAD0` plus all 374 procedures in `0x640000..0x660000` were decompiled, none writes a tag in these ranges | No — value shape only | — closed as bounded negative | §6.14.3; no serializer exists in the searched corpus |
| `raw_flags` bits beyond four | ⚠ not found | No | M | §6.14.3; 19 serializers + `FUN_0065BCC0` contain no mask constants |
| Footer `hash2` semantics | 🔬 writer never assigns it, reader ignores it | No — pack preserves verbatim | — closed | §3.5; `FUN_004481B0` / `FUN_00448140` |
| FXE v1720 / three-name header | ⚠ no test file | No | S | §6.6; O1 files are all v1700 |
| Tags `0x3481` / `0x5B8D44` / `0x377BA927` | ⚠ not in EXE as immediates | No | M | §7.6, §7.13 |
| Material classes `0x00410624/26/36` → params | 🔬 constructors/vtables found, tag mapping partial | No | M | §6.14.2, §8.2 |
| `ai_actions` (tag 88) field layout | ⚠ empirical layout recovered from 14214 action containers in 176 baseline PRPs: name = tag 22 (20/21 in older files), f32 fields 20/21/26/28/29/30/32/33, u32 flags 25/41, bool 42, strings 40/43; tags 44/45/47 with huge payloads are false positives from adjacent data | No — exporter now reads tag 22 | — | §7.7; `ai.rs::ai_layout_tests::ai_action_tag_histogram` (run with `cargo test -p treovl-core -- --ignored --nocapture`) |
| O1/O2 for archives without FXE | ⚠ header fallback mislabels O2 | No — only affects the tag | S | §1.4, §3.6 |

**Feature gaps** (product work, not research — kept separate from the table above):

| Gap | Status | Effort | Where to look |
|---|---|---|---|
| Animation re-import | ✅ **works** — `import_animation_from_json()` rebuilds the ANIM_CLIP container from the edited `AnimationClip` JSON with the baseline as template; unknown elements/fields are preserved, translation keys use 16-byte records with explicit micros, rotations use 6-byte quantized keys + sign bitmask. Both `edit/animations/*.json` (precise keyframes) and `*.glb` (Blender roundtrip) are tracked in `state.json` against the same chunk; if both changed, JSON wins. `import_animation_from_glb()` reads GLB JSON+BIN chunks, accessors and animation channels, converts root-bone axis/quaternion basis back, and feeds the same writer. Verified on `Character Archie.prp`: edited translation x survived pack → unpack; untouched GLB reproduced every quaternion exactly (quantization ~1.5e-5) | — closed | `animation/import.rs`, `animation/gltf_import.rs`, `sync/mod.rs`, `codec.rs::reencode` |
| HLSL -> SM2 recompile of VL shaders | ✅ **closed** — `sanitize_hlsl_for_fxc()` collapses single-member struct arrays that decompiler invented; 145/149 files compile (the 4 failures are `InternalHLSL` helper snippets, not shaders) | — closed | `shader.rs::sanitize_hlsl_for_fxc`, §shader section |
| WAV -> PRP import | ✅ **works** — `replace_wav()` handles raw RIFF, `AUDIO_WAV` and typed-container wrappers; verified by editing `edit/audio/*.wav`, packing and re-unpacking the changed sample byte | — closed | `media/audio.rs`, `codec.rs::reencode` |
| FXE -> PRP import | ✅ **fixed** — importer now reads `fxe_filename` from the FaceFX metadata JSON instead of guessing the file name from the JSON stem, and preserves trailing bytes using `fxe_size`; verified byte change roundtrip | — closed | `codec.rs::reencode`, `logic.rs::FaceFxProcessor` |
| XML -> PRP import | ✅ **works** — `XmlProcessor` exports `edit/xml/*.xml`, `import_xml_payload()` splices it back at `<?xml`; verified in `Character Beetle.prp` | — closed | `xml.rs`, `codec.rs::reencode` |
| `export-shader` on a real chunk | ✅ verified end-to-end via the `.psp` shader workflow (149 shaders extracted, 149 `.hlsl` written, 145 recompilable) | — closed | shader section above |

### 8.6 Ignored-test sweep (2026-12-04)

Every `#[ignore]` test was run against the local installation, so the
verification debt is measured rather than assumed. All of them pass; the two
that take a path read it from `TREOVL_TEST_SAVE` / `TREOVL_TEST_CHUNK`, while
`TREOVL_TEST_WAV` has no shipped file (that test returns early).

| Test | Measured |
|---|---|
| `cutscene_edit::scan_shipped_cutscene_structure` | 57 maps, 431 bodies, 717 tracks, 11337 events; field 34 717/717, body 20 431/431, item 120 57/57 byte-exact; order `2*index` 8962/10714 |
| `cutscenes::scan_shipped_hooks_and_conditional` | 44 maps, 1142 body hooks, 61 track hooks, 4 conditional scripts |
| `cutscenes::scan_shipped_cutscene_sequences` | item 103 in 57 maps, 0 cut lists / rails / shots (shipped chunks empty, as recorded above) |
| `ai::ai_action_tag_histogram` | 176 PRPs, 14214 actions; the tag histogram matches §7.7 |
| `library::resolution_audit` | marker references resolve through `by_resolve`; the registry gap is unchanged |
| `terrain::player_map_actor_markers` | pass |
| `save::shipped_slot_is_parsed` | a real `slot1.osg.tzf` parses |
| `media::video` (3) | `Attract.bik`: binki 1280x720, 30 fps, 1178 frames, 1 audio track |
| `lua_decompile::decompiles_the_scripts_of_the_installation` | 6379 chunks, 6377 byte-exact, 2 refused by contract (opcodes the game never uses), 0 failures |
| `parser_robustness` + `treovl-cli` | pass |

`save::shipped_slot_is_parsed` panics when `TREOVL_TEST_SAVE` is unset while the
others return early, so run the sweep with the variables set.

### 8.5 Regression guard

- The face-master name-marker heuristic runs **only in the rejection branch**
  (after most records fail validation), never before it — so a real body skeleton
  containing face bones is still parsed.
- Project rig discovery appends face-master rigs **last**: GUI default
  `current_rig_index = 0` stays a body/mesh rig, required for Composite ON and
  root motion.
- Both cases have unit tests.

---

## 9. Tooling and paths

### 9.1 Repository tools — current and historical

| Path | Purpose |
|---|---|
| `src/bin/facefx_dump.rs` | 32-bit binary target that dumps runtime FaceFX curves (§2.3) |

**Removed one-off tools** (findings migrated here, no source kept):
`tools/ghidra/FXDump.java` (Ghidra post-script that decompiled the FFX API and
archive stream readers — signatures in §6.3, grammar in §6.5–6.6) and
`tools/analyze_prp_scan.ps1` (aggregated validation reports from sweeps — replaced
by CLI `validate` / `cross-validate` and `rt_all.ps1`, §9.5).

### 9.2 Python scripts

| Script | Purpose |
|---|---|
| `python/facefx_mapping_probe.py` | Universal one-rig differential probe (needs `facefx_dump.exe` + `FaceFXDLL.dll` once) |
| `python/gen_facefx_mapping_all.py` | Generates `facefx_mapping.rs` from probe JSON files |

Obsolete one-off probe/generator scripts were removed.

### 9.3 Examples

Remaining Cargo examples in `examples/`:

- `coverage.rs` — roundtrip/tag-coverage audit of a whole project.
- `fxrig.rs` — compare FXE rig names with a mesh bone palette (§6.2).

Run with `cargo run --example <name> -- <args>`.

### 9.3.1 GUI ↔ worker contract

`gui/commands.rs` defines `WorkerCommand` with six families: `ArchiveCmd`,
`AssetCmd`, `DirectToolCmd`, `ViewportCmd`, `ProjectCmd`, `AnimationCmd`.
`ArchiveCmd` includes `GenerateFaceFxDumps` and `UnpackAll`.
`DirectToolCmd` exposes ~25 one-shot conversions (8LD batch, VPK, DTA, ENV,
font, audio, …) beyond the CLI commands in §2.2. High-frequency viewport
commands (`RotateMesh`, `ZoomMesh`, `SetAnimationTime`,
`TickAnimationPlayback`) are **coalesced** by draining the channel and summing
deltas before handling — keep this in mind when adding a GUI action or
debugging input latency (`gui/worker/mod.rs:59-192`).

### 9.4 Key environment paths

```text
Game (Overlord I):   E:\Games\SteamLibrary\steamapps\common\Overlord
                     (Overlord.exe.unpacked.exe; find via glob:
                      glob.glob(r'E:\Games\SteamLibrary\**\Overlord.exe.unpacked.exe', recursive=True))
Game (Overlord II):  E:\Games\SteamLibrary\steamapps\common\Overlord II
FaceFX runtime DLL:  F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll  (147456 bytes)
                     E:\Games\SteamLibrary\steamapps\common\Overlord II\FaceFXDLL.dll
Roundtrip sweep:     E:\Temp\TREOVL_rt_all  (legacy layout: chunks/, chunks_vanilla/
                     per archive, rt_all.out, rt_all_fails.txt)
Ghidra project dir:  C:\Users\Zed\AppData\Local\Temp\opencode\ghidra_proj  (project "FaceFX")
Scripts dir:         C:\Users\Zed\AppData\Local\Temp\opencode\
                     (cmp_prp, prp_chunk_diff, find_uiscreens2, dump_char_json,
                      rt_all.ps1, ghidra_scripts\*.java)
Strings export:      F:\zzz.txt  (operator-supplied Ghidra strings, §6.14)
```

### 9.5 Verification commands

```bat
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
& "C:\Users\Zed\AppData\Local\Temp\opencode\rt_all.ps1"   :: roundtrip sweep in E:\Temp\TREOVL_rt_all
```

---

## 10. Appendices and machine-readable data

Heavy lookup tables are kept as data files beside this document so they can be
queried without reading the prose. Regenerate with the scripts in `python/`.

| File | Content | Producer |
|---|---|---|
| `docs/research/editor_properties_o1.json` | 521 editor property descriptors: name, type, help, byte offset (222 with offsets) | `python/dump_editor_properties.py` |
| `docs/research/material_tag_names_o1.json` | 39 serializer offset→tag pairs with editor field names | `python/dump_material_tag_names.py` |
| `docs/research/offset_to_tag_o1.json` | 122 serializer links: `byte offset → TLV tag` per serializer | REA dump of 19 serializers (§6.14) |
| `docs/hlsl/` | 4 Overlord I HLSL sources + 2 Overlord II material templates, with addresses | REA `.rdata` extraction |
| `python/out/{minionmaster,scarecrow,expansion}.json` | FaceFX probe ground truth (rig mappings) | `python/facefx_mapping_probe.py` |

Quick index of the most referenced identifiers (see §8.4 for open questions):

- **Containers:** `RPK\0`, `HEADER_SIZE=176`, `DEADBEEF`/`FEEDDEAF`, `FUN_00443AF0`
  (class registry), `FUN_00665780` (type→parser dispatch).
- **FaceFX:** `FACE`, versions `1700` (O1) / `1720` (O2), `0x44C7` / 24-byte records,
  `FxCompiledFaceGraph`, `0x0046105A` = `TAttachPointList` (sockets).
- **Game tag:** `project.json → game`; PRP header is `6.70` in both games, so O2 is
  detected from `.fxe` version after asset export (§1.4).
- **Known TLV tags:** material `30/40/41/43` (§6.14), actor `153..167` (§6.14),
  sockets `86/128`, AI actions `88`, effect receptors `117` (§7.8).

## 9. Terrain cell layout (cross-checked with TowerHeart, 2026-12)

TowerHeart (MIT, github.com/FloyDnt/TowerHeart) independently decoded the same
OMP terrain cells. Its findings were adopted here after checking them against
Maps/PlayerMap.omp: of 262144 cells, 259548 carry the ground bit.

- Each cell of item 33 is one u32: byte 0 and the low nibble of byte 1 are a
  12-bit height (units of 1/32); the high nibble of byte 1 holds flags, where
  bit 1 marks ground and a clear bit marks a cliff face.
- Byte 2: low nibble = palette tile (0..15), high nibble = vegetation cover
  variant. Byte 3: four 2-bit weights selecting side textures B1..B4.
- Item 37 is a 1-bit cover mask of 2x2 samples per cell (1024x1024 bits =
  131072 bytes), i.e. the same byte count as the old "4-bit soil/cliff mask"
  interpretation in this document. The layout is proven; the meaning is still
  a hypothesis. It is used only as a ground-blend control.
- Palette fields 42..53 are four side-texture sets (colour, normal, specular)
  for B1..B4: 42/43/44, 45/46/47, 48/49/50, 51/52/53. The GPU bake now uses
  the four colour maps through a 2x2 side atlas; normal/specular remain
  unwired.
## 10. Imported field-name tables

`assets/towerheart_fields.json` holds 752 named fields over 107 Overlord I
record classes, extracted from TowerHeart's MIT-licensed `src/lab/src/schema`
tables (see `docs/towerheart/`). They are separate from the native
`field_schema.json`: native rules win, and the imported names are only a
fallback for model/material type ids, marked `Inferred`. The public entry point
is `field_schema::towerheart_meaning`.
## 11. Lua compiler

`crates/treovl-lua` vendors the unmodified Lua 5.0.3 core (MIT, see
`vendor/lua50/COPYRIGHT`) plus a small C shim that dumps a compiled `Proto`
straight into the game's chunk layout: 32-bit ints/size_t/instructions,
8-byte doubles, an empty chunk name (one NUL byte) and the game's float
numeral rule (fractional literals are rounded to float, integral ids stay
exact). `Numerals::Double` reproduces the few shipped chunks built by a tool
that kept fractions as doubles.

CLI: `TREOVL.exe compile-lua script.lua out.luac [--double]`.

Cross-check: recompiling the source exported from `Character Beetle` reproduces
the first 649 bytes of the shipped 658-byte chunk exactly; the extra 9 bytes
are game-specific trailer data stored after the Lua dump in script records,
not part of the compiler output.
## 12. Whole-installation template index

Following TowerHeart, `AssetLibrary::build_global_template_index` scans every
unpacked resource chunk for template records (flag byte 2 == 70, global id in
field 22). The id is `(creator pack << 22) | 22-bit index`; the marker's field
11 already carries that value, so the previous 16-bit object mask was wrong.
`build_object_template_index` now matches both the dependency id and its table
position against the creator pack and uses the global id as a fallback.

Measured on `SlaveCamp.omp`: 1285 markers with a template reference, 782
resolved, 1148 global templates in the index. The remaining ~500 references
still need runtime character-registry data that is not in the unpacked archives.
## 13. Save slots

`assets::save::parse_save_slot` reads `slotN.osg.tzf`: the little-endian inflated
length, a zlib stream, big-endian version 1 and `OSG\0`, then the game record.
Field 20 -> field 20 holds the meta table (`GetMetaInt`/`SetMetaInt`). The
format note from TowerHeart says the values inside the lists are big endian;
the shipped slot in `Documents/Overlord` proved the names and values are
little endian instead, so the parser follows the data. 1680 meta values were
read from `slot1.osg.tzf`. CLI: `TREOVL.exe inspect-save <slot> [--limit N]`.
## 14. Interface layouts

`assets::ui::layout::parse_layout` reads window records of `Interface.prp`
(item 39, class bytes 35,0,113,0). Field 1 -> entry 30 holds a magic-prefixed
list of control records; each control is a typed container whose class byte
names the kind (Panel, Label, Button, ListBox, ...). Children live in fields
20, 61 (tab pages) and 68 (scroll bars). All 69 shipped layouts parse into
1734 controls. CLI: `TREOVL.exe inspect-ui-layout <chunk> [--limit N]`.
## 15. System tables

The imported `systemTables` field names are now reachable from the CLI:
`TREOVL.exe inspect-system-tables <unpacked System.psp project> [--item 60..91]`.
It walks `data/0/<item>/...`, parses each typed container and prints its raw
fields with the table name recovered from the imported schema (for example
item 60 = `minionSettings`). Editing individual table fields is not ported.
## 16. Editing System table fields

`TREOVL.exe edit-table-field <chunk> <field-id> <value> <output> [--float]`
replaces one scalar field of a typed container. The value is a decimal i32, an
f32 with `--float`, or explicit hex bytes with a `0x` prefix. It must have the
same byte length as the stored field: the container table is not rewritten, so
every other byte is preserved. Verified on an unpacked `System.psp` record: a
4-byte field changed, the rest of the 19-byte chunk stayed identical.
`add-table-field` and `remove-table-field` rebuild the container table after
changing the field list. Payloads of untouched fields are preserved, but the
table is re-encoded by the writer, so byte-for-byte equality of the table is
not promised; decoded fields are. Use `edit-table-field` when the size of a
scalar must stay byte-exact.
## 17. MCP server

`TREOVL.exe serve <game root> [--read <folder>]...` starts a stdio JSON-RPC
server (one message per line). It answers `initialize`, `ping`, `tools/list`
and `tools/call`. Five read-only tools are exposed: `inspect_map`,
`inspect_save`, `inspect_ui_layout`, `lua_api` and `list_commands`. A tool call
runs the corresponding TREOVL command as a child process and returns its
stdout as MCP text content. Path arguments are canonicalised and fenced to the
game root and the folders allowed by `--read`; `;` in a path is refused.
Logs go to stderr.
## 18. Mod recipes

`capture-mod-recipe <original> <edited> <relative-file> <mod-folder>` writes the
edited file into a mod folder and a `<file>.recipe.json` beside it. The recipe
holds version, relative path, original size, first/last 16 bytes and byte-range
patches. `apply-mod-recipe <recipe> <game-root> <out-folder>` checks the
baseline and replays the patches into the output folder, never into the game.
Both sides refuse overlapping game/output folders and paths escaping the root.
Verified on a real `System.psp` chunk: the reapplied file matched the edited
bytes exactly. Only same-size edits are supported; structural edits are written
by the add/remove commands instead.
## 19. Audio decoding

`assets::audio_decode::decode_wav_to_pcm` expands the game's 4-bit IMA ADPCM
waves (fmt tag 17) to 16-bit PCM, preserving the `smpl` loop chunk. PCM16
inputs are rewrapped into a normalised WAV. CLI:
`TREOVL.exe decode-audio <input.wav> <output.wav>`. All 51 shipped clips of
`Character Beetle` decoded. The first sample comes from the block header
predictor; the step index sits at byte 2 of a mono block (byte 4/5 for stereo).
MP3 streams are not decoded yet (the game also ships plain MP3 and Bink video).
MP3 streams are decoded through the public-domain minimp3 single headers
vendored in `crates/treovl-core/vendor/minimp3` (LICENSE included). A small C
shim exposes `mp3dec_load_buf` to Rust; `decode_audio` picks WAV or MP3 by the
first bytes. Verified on a shipped Raising Hell song: a 28 MB PCM16 WAV at
44.1 kHz stereo. Bink video still needs FFmpeg.
## 20. Bink headers

`assets::video::probe_bink` reads the 44-byte Bink container header: codec
signature, width, height, fps numerator/denominator, frame count and audio
track count. CLI: `TREOVL.exe inspect-video <file.bik>`. Verified on
`Video/Attract.bik`: `binki`, 1280x720, 30 fps, 1178 frames, 39.3 s, one audio
track. Frames are not decoded — that needs FFmpeg (LGPL) or a full Bink codec;
the streams are kept as `.bik`.
## 21. Effects, sound actions and string tables

`assets::logic::effect` reads particle effects `(52,0,115,0)`, their emitters
and events, sound actions `(176,0,0,4)`, item 71 target priorities and item 78
engine event slots. CLI: `TREOVL.exe inspect-effect [--json|--links|--slots]`.
On a pack, `--json` and `--links` walk the pack's namespaces
(`records_of_pack`: every top-level item except the string tables, editor
data and the raw data block) instead of a four-byte grid, so records stored
off the grid are found; `priority_links_of_pack` uses the same walk.
Top-level items 19/20/22/26/28 are skipped exactly as TowerHeart's
`kNamespaceSkip` does — item 26 is the pack's raw data block (32 MB of a
35 MB `FXlibrary.prp`), not a record list. Measured on the shipped
`Resources`: 3732 effect records and 2523 actions. The list is class-only,
like TowerHeart's `EffectLoader`: 224 effects carry `flag 1` with an empty
emitter list and one action has an empty event list, and both are still
listed. `inspect-effect` follows the counts with `Effects without emitters:
N (inactive M, unparsed K)` and `Actions without events: N (unparsed K)`;
`--json` carries the same numbers as `effect_stats` / `action_stats`.
Editing one record is safe because the record and the pack around it round-trip
byte for byte: 6255 shipped effect/action records in 176 packs rebuild
unchanged (`shipped_effect_records_rebuild_byte_exact`) and every pack rebuilds
unchanged too (`shipped_packs_rebuild_byte_exact`). `effect-edit <PACK>
<GLOBAL_ID> <OUTPUT> [--name NAME] [--flag N]` finds the record by field 22,
replaces field 21/23, rebuilds its namespace list and rewrites the pack header
payload size and footer CRC; putting the untouched record back reproduces the
source file (`effect_rename_roundtrip`). The rebuild covers effect and action
records only: other record families use container tables the generic parser
reads lossily, so they are left to their own readers.
Nested edits walk the same way: an effect keeps its particle types in field
1 under field 30 as a wrapped list `{10 next id, 1 -> records}`, and every
particle type keeps its events in field 50 the same way. `set_emitter_field`,
`set_event_field`, `remove_emitter`, `remove_event`, `duplicate_emitter`,
`duplicate_event` and `set_action_event_field` rebuild only the lists they
touch; an untouched effect is byte-identical after the walk (692 shipped
effects rebuilt through both nested lists, `shipped_effects_rebuild_nested_byte_exact`).
The empty event list is stored two ways in the shipped data (`01 01 00 00`
and a wrapper whose body is one zero byte); both are kept as they are.
CLI: `effect-set-field <PACK> <EFFECT> --emitter N [--event N] --field N
--int/--float/--text VALUE <OUT>`. Field 1 of a particle type or an event is
its identity in the list: editing it renames nothing and detaches every
reference, so editors should show it read-only.

The ImGui `Effects` tab lists the packs of `<game>/Resources`, loads the
selected one and edits the name (field 21) and flag (field 23) of an effect;
`Save effect` writes the pack in place with the same rebuild as `effect-edit`.
Actions are counted and listed alongside effects but are not edited yet.

The same tab now walks a selected effect: particle types, their events, and
the fields of whichever is selected. Fields are edited by kind (int, float,
vec3, text, byte); field 1 is shown read-only because it is the record id.
Particle types and events can be duplicated or removed. Sound actions have
their own list and an event name (field 2) can be renamed there. Before the
first write the untouched pack is kept next to it as
`<pack>.treovl.bak` (the checkbox turns this off); there is no undo.
`assets::logic::text_tables` reads the encrypted `Language/*.8ld` workbooks and
`Language.dat`, keys them as `TAG@SCENE ID@TEXT ID` in five languages, and can
write an edited string back. CLI: `inspect-l10n`, `set-l10n-string`. Both follow
TowerHeart's MIT modules.

## 22. Lua call sites, reach and structured decompiler

`lua-calls [--reach]` reports a function's callees with literal arguments,
`<JOIN>` for registers written on several paths and `?` for values it cannot
vouch for. `reach` decides which instructions can run without executing the
script. `decompile-lua` now reconstructs `if/end` blocks and nested calls
instead of linear `goto` pseudocode.

A full roundtrip over all 877 shipped `.luac` files in `Extract` found 126
byte-identical results and 751 whose decoded compiler dump matched every byte;
the rest of each shipped chunk is a trailer (4 to 1956 bytes) stored after the
Lua dump, not part of it. No chunk differed inside the dump and no call failed.

## 23. Bink video and MP4

`decode-video-frame <bik> <ppm> [--frame N]` and
`encode-video <bik> <mp4> [--start N] [--duration N] [--crf N]` use an external
`ffmpeg` found via `TREOVL_FFMPEG`, next to the app, in `bin/ffmpeg/` or on
`PATH`. Only Bink 1 (`BIKi`) is supported; Bink 2 is refused. The local
`bin/ffmpeg/` binaries are optional, gitignored, and carry their own LGPL
obligations — they are not shipped with the source.
`while`, `repeat`, `for i=a,b,c`, `if/elseif/else`, generic `for` (TFORPREP),
closures and upvalues, and `and`/`or` (including mixed and parenthesised forms)
roundtrip exactly. A vararg parameter list (`function f(a, ...)`) roundtrips;
Lua 5.0 has no `...` expression, the extra arguments are read through the
implicit `arg` table. The decompiler still refuses `SETTABLE`, `SELF`, `POW`,
`TAILCALL`, `CLOSE` and `SETLISTO`, which Overlord's shipped scripts do not
use. The 877-script result above is therefore not a claim of universal Lua
roundtrip.
## 24. Cutscene structure editing

OMP cutscene bodies `(83,6,70,0)`, tracks `(84,6,70,0)` and events
`(class,6,70,0)` can now be edited. `set-cutscene-event-time` is a same-size
4-byte patch. Structural operations keep raw event/track/body bytes, rebuild
`track 34`, `body 20`, `item 120`, and write back through `pack_omp_with_item120`.
CLI: `cutscene-add-event [--order N]`, `cutscene-remove-event`, `cutscene-add-track`,
`cutscene-remove-track`, `cutscene-add-body`, `cutscene-remove-body`,
`cutscene-rename-body`, `cutscene-set-camera`, `cutscene-set-event-order`,
`cutscene-set-script`.
`cutscene-set-script` (CLI) and `Set script` (ImGui) recompile Lua 5.0.3 source
to bytecode with the built-in compiler; a compile error fails the edit instead
of storing empty bytecode; `--source-file <file>` reads the source from a file
and overrides the inline argument. Core `set_cutscene_script` itself takes pre-compiled bytecode.
ImGui: `Logic -> Cutscene editor` with body/track/event indices, name, title,
camera, time, order, multiline script and buttons; `level_logic` refreshes after save.
`cutscene-add-event` adds an END event in the shipped shape: name `End Point`,
field 24 `[0]`, and field 22 `0x00FF_FFFF` (382 of 386 shipped END events
carry that marker; none carries `2 * index`). `--order` on the CLI and the
`order` field in the editor override it, and `with_order` replaces the field
in place so the shipped field order is kept. Other classes mostly use
`2 * index`, with ~16% of shipped events reordered.
Every `RawEvent::*` constructor writes field 24 `[0]` (no
`TScriptControlCSTI` payload) next to 20/21/22, and `RawEvent::with_order`
replaces field 22 on an existing event, so copied and rebuilt events keep
the shipped base fields. `cutscene-set-event-order` applies that helper to
an event already in a track, and the editor's `Set event order` button does
the same (a negative order field means `2 * index`).

No-op `rebuild_track_events` / `rebuild_body_tracks` / `rebuild_item120_preserving`
short-circuit and return the original bytes; `replace_master_item` no-op is
byte-exact; no-op equality holds for every original wrapper. Structural
rebuild of every wrapper is byte-exact on shipped data: `field 34`
717/717, body field 20 431/431, `item 120` 57/57; unknown raw event/track/body
fields are retained. Structural edits replace known fields where they sit
(`replace_field`) instead of moving them to the end, so the shipped field order
around unknown ids also survives add/remove edits; a unit test pins the order. `field 34` is `{30 -> events}` with no `{1 -> ...}`
wrapper in shipped OMPs. Unknown field ids are now typed by wire shape (`CutsceneField` /
`CutsceneValue`, see `docs/rea/cutscene-rea-findings.md`), with the original
payload kept in `raw`. Decoded semantics: SHAKE field 50 (iterations,
frequencies, amplitudes, relaxation, direction, duration), spawn field 31
(player group) and 36 (target), body field 41 (activated layer id, inferred);
other ids keep only a wire type, and constructors are not byte-identical for
every class (`RawEvent::*` constructable,
not necessarily byte-identical to shipped layouts).
A scan of every shipped OMP in the install (`Maps`, `Expansion`, rest of the
root; 58 OMP files, 57 with cutscene `item 120`) found 431 bodies, 717 tracks,
11337 events. No-op rebuild held for every body, track and `item 120`, and
`replace_master_item(120, ...)` reproduced every OMP byte-for-byte. Real field
sets are broader than the typed view. Base event fields are 20 (time),
21 (name), 22 (order); the typed view does not model, and raw rebuild
preserves: field 24 on every event (`conditional_script` flags a non-trivial
`TScriptControlCSTI` payload; raw-preserved); field 23 on CAMERA(96)/DIALOGUE(99);
fields 34/35 on ANIMATION(92)/FACE(93)/SPAWN_MINION(110); field 36 on
FACE(93)/SPAWN_MINION(110). Per-class observed field sets:
- 92 ANIMATION {20,21,22,24,30,33,34,35}
- 93 FACE {20,21,22,24,30,32,33,34,35,36}
- 94 SHAKE {20,21,22,24,50}
- 95 FADE_IN {20,21,22,24,30,31}
- 96 CAMERA {20,21,22,23,24,30,31,32,33}
- 97 SCRIPT {20,21,22,24,30,32}
- 99 DIALOGUE {20,21,22,23,24,40,43}
- 100 SOUND {20,21,22,24,30,32,33}
- 104 FADE_OUT {20,21,22,24,30,31}
- 106 END {20,21,22,24}
- 110 SPAWN_MINION {20,21,22,24,30,31,33,34,35,36}
- 113 CENTER {20,21,22,24,50}
- 116 VIDEO {20,21,22,24,31}
Field 31 (track) and field 40 (body) are script hooks `(156,0,0,4)`
`TScriptControlCSTI`, hook id field 10, exposed as `hooks`. Unmodeled but
preserved raw track fields: 30,32,33 (plus known 20/21/31/34).
**OMP item 103** cut lists (class 49) / camera rails (class 59) are parsed by
`parse_cutscene_sequences` into `CutsceneSequence`/`CutsceneShot` (field `10`
id, `12` name, `50` duration, `21` camera ref, `31` hooks, `20` steps `{50
from,51 to,52 duration}`; `kCutscenes=103`). Not present in shipped Overlord
item-103 chunks (empty); verified with a synthetic record. Unmodeled but
preserved raw body fields: 11,41,42,43,45,46,49,51 (plus known
10/12/20/40/47/48; field 51 seen in `Expansion`). Their meanings are not asserted;
raw retention is not full semantic modeling.