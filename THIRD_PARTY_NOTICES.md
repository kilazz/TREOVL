# Third-party notices

TREOVL is licensed under the MIT license (see `LICENSE`). This file records the
origin and license of third-party code, data and binaries that are vendored in
this repository or shipped next to the built executables.

The authoritative list of Rust dependencies, with exact versions and license
identifiers, is `Cargo.lock`. `cargo metadata --format-version 1` reports the
dependency set as predominantly `MIT OR Apache-2.0` (169 crates), plain MIT
(67), `Apache-2.0 OR MIT` (28), Zlib-inclusive tri-licenses (16), BSD-3-Clause
(5), plus a handful of ISC, 0BSD and Unlicense entries. Notable exceptions:
`bindgen` (BSD-3-Clause), `winit` (Apache-2.0), `zstd` (BSD-3-Clause),
`bytemuck` (`Zlib OR Apache-2.0 OR MIT`), `walkdir` (`Unlicense/MIT`).
Each crate keeps its own license headers in the registry source.

## Source code vendored in the repository

| Component | Location | License | Notes |
|---|---|---|---|
| TowerHeart knowledge base and format research | `docs/towerheart/` | MIT | Verbatim copy of the `guide/` and `doc/` documentation of [TowerHeart](https://github.com/FloyDnt/TowerHeart) as of 2026-12-01; upstream `LICENSE` included. Several parsers are ports of its MIT code. |
| Lua 5.0.3 | `crates/treovl-lua/vendor/lua50/` | MIT | Unmodified upstream release; see `COPYRIGHT` (Copyright (C) 2003-2006 Tecgraf, PUC-Rio). |
| Lua game-format dump shim | `crates/treovl-lua/vendor/compile_shim.c`, `lua_game_config.h` | MIT | Ported from TowerHeart's `src/formats/script/src/compile.cpp`. |
| minimp3 | `crates/treovl-core/vendor/minimp3/` | Public domain (Unlicense / CC0) | Two unmodified public-domain headers; see `LICENSE`. The `shim.c` wrapper is TREOVL code. |
| CORTAO v1.0.3 WGSL port and LUTs | `crates/treovl-render/shaders/cortao/` | MIT | By Daniel Isheden, <https://github.com/theagentd/CORTAO>. Provenance of the original C headers is kept next to the extracted `.bin` tables; see `shaders/README.md`. |
| dear-imgui-wgpu (local fork) | `vendor/dear-imgui-wgpu/` | `MIT OR Apache-2.0` | Based on crates.io `dear-imgui-wgpu` 0.23.0, upstream git commit `a16c69dee0588b42b1fc7ee0398209e0cf842441` (recorded in `.cargo_vcs_info.json`), from `dear-imgui-rs` by Mingzhen Zhuang, <https://github.com/Latias94/dear-imgui-rs>. TREOVL's patch adds the `wgpu-31` feature and drops obsolete wgpu 27–30 support; keep this fork in sync by diffing it against that upstream commit before bumping. The generated `vendor/dear-imgui-wgpu/Cargo.lock` is gitignored. |

## Fonts

Both fonts are embedded in `TREOVL-ImGui.exe`; their SPDX sidecars live next to
the font files in `crates/treovl-imgui/assets/fonts/`.

| Font | License |
|---|---|
| Inter Variable | OFL-1.1-RFN, Copyright 2020 The Inter Project Authors |
| Source Code Pro Medium | OFL-1.1-RFN, Copyright 2010, 2012 Adobe Systems Incorporated |

The SIL Open Font License requires that the fonts not be sold on their own and
that the license accompany any redistribution; it does not require GUI code to
be open source.

## Sidecar binaries in `bin/`

These are optional helpers, located at runtime by path search (exe directory,
`bin/`, Windows SDK paths or `PATH`). They are **not** linked into the Rust
binaries. TREOVL remains functional without most of them.

| Binary | Origin / license | Purpose |
|---|---|---|
| `bin/lua/lua50.exe`, `luac50.exe`, `bin2c50.exe`, `lua50.dll` | Built from the MIT-licensed Lua 5.0.3 sources vendored above | Legacy Lua helpers. The built-in compiler/decompiler is primary; external `luadec50.exe` is optional and is not bundled. |
| `bin/Fxc/fxc.exe`, `d3dcompiler_47.dll` | Microsoft Windows SDK components | HLSL compilation for shader tools. Redistribution is governed by the Windows SDK license, not by this project's MIT license. |
| `bin/HlslDecompiler/` | [AndresTraks/HlslDecompiler](https://github.com/AndresTraks/HlslDecompiler), MIT (Copyright (c) 2016 Andres Traks) | Optional shader decompilation. The tracked `HlslDecompiler.deps.json` identifies a .NET app `HlslDecompiler/1.0.0` with an NUnit 5.0 test dependency, matching that upstream project. Only the executable and runtime config are tracked (`*.pdb` and `nunit*.dll` are gitignored). The MIT license requires the copyright notice to accompany redistribution. |
| `bin/FaceFXDLL.dll` | Proprietary DLL from Overlord II | Used **only** by the 32-bit research probes in `src/bin/`; the static FaceFX SDK does not load it at runtime. It is game data, not MIT-licensed code — do not redistribute it separately. |
| `bin/ffmpeg/` (`ffmpeg.exe`, `ffplay.exe`, `ffprobe.exe`) | FFmpeg, LGPL/GPL depending on build | Optional Bink 1 frame decode and MP4 encoding. **Not tracked** in this repository (`.gitignore`); users supply their own build and configure it via `TREOVL_FFMPEG`. |

### Integrity record

SHA-256 prefixes of the tracked sidecar files (full hashes via
`git ls-files bin | xargs sha256sum`), useful for spotting accidental changes
or supply-chain drift:

| File | SHA-256 (first 16 hex) | Size |
|---|---|---|
| `bin/FaceFXDLL.dll` | `9ea22145d684ad27` | 147 456 |
| `bin/Fxc/d3dcompiler_47.dll` | `5c9b1848cf5bf5c9` | 4 753 904 |
| `bin/Fxc/fxc.exe` | `04edb987aa624569` | 182 768 |
| `bin/HlslDecompiler/HlslDecompiler.deps.json` | `904e8613e30d53b1` | 1 243 |
| `bin/HlslDecompiler/HlslDecompiler.dll` | `b842f718b05779e0` | 1 242 112 |
| `bin/HlslDecompiler/HlslDecompiler.exe` | `8827bb7fa3e10d7f` | 73 728 |
| `bin/HlslDecompiler/HlslDecompiler.runtimeconfig.json` | `7baaa10dc21f2a7c` | 342 |
| `bin/lua/bin2c50.exe` | `c29dbd0f2884e67a` | 36 864 |
| `bin/lua/lua50.dll` | `558d671e3501aec8` | 106 496 |
| `bin/lua/lua50.exe` | `f66201e387e5c0d8` | 20 480 |
| `bin/lua/luac50.exe` | `74a77a3df35c02a8` | 20 480 |

`bin/FaceFXDLL.dll` is a proprietary game DLL and remains unresolved: its
rights holder must be contacted before any redistribution outside research use.
The other sidecars are licensed as listed above.

Game archives, maps, scripts and shader bytecode analysed by the tools remain
the property of their respective rights holders. TREOVL parses and rewrites
files supplied by the user; it does not ship game assets.
