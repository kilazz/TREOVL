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
| dear-imgui-wgpu (local fork) | `vendor/dear-imgui-wgpu/` | `MIT OR Apache-2.0` | Patched fork adding a `wgpu-31` feature; upstream `dear-imgui-rs` by Mingzhen Zhuang, <https://github.com/Latias94/dear-imgui-rs>. The `Cargo.toml.orig` and upstream README are retained; the patch is TREOVL's. |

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
| `bin/HlslDecompiler/` | Third-party .NET HLSL decompiler | Optional shader decompilation. Check upstream terms before redistributing; only the executable and runtime config are tracked (`*.pdb` and `nunit*.dll` are gitignored). |
| `bin/FaceFXDLL.dll` | Proprietary DLL from Overlord II | Used **only** by the 32-bit research probes in `src/bin/`; the static FaceFX SDK does not load it at runtime. It is game data, not MIT-licensed code — do not redistribute it separately. |
| `bin/ffmpeg/` (`ffmpeg.exe`, `ffplay.exe`, `ffprobe.exe`) | FFmpeg, LGPL/GPL depending on build | Optional Bink 1 frame decode and MP4 encoding. **Not tracked** in this repository (`.gitignore`); users supply their own build and configure it via `TREOVL_FFMPEG`. |

Game archives, maps, scripts and shader bytecode analysed by the tools remain
the property of their respective rights holders. TREOVL parses and rewrites
files supplied by the user; it does not ship game assets.
