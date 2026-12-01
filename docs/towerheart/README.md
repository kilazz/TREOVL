# TowerHeart reference import

This directory is a verbatim copy of the `guide/` and `doc/` documentation of
**TowerHeart** (MIT, <https://github.com/FloyDnt/TowerHeart>) as of 2026-12-01,
kept as a knowledge base for Overlord I reverse engineering. The upstream
`LICENSE` is included next to this file.

These pages are **their research and their wording**, not TREOVL's own claims.
Where TREOVL adopted a finding (notably the OMP terrain cell layout, ground
flag, B1..B4 side-texture weights and palette fields 42..53), it was checked
against the installed game data first; see `docs/TREOVL.md` section 9.

## Index

- `guide/start.md`, `installation.md` — files of an Overlord I installation.
- `guide/maps.md`, `models.md`, `textures.md`, `sound-video.md`,
  `quests.md`, `texts.md`, `records.md`, `system-pack.md`, `saves.md`,
  `scripts.md`, `interface.md` — format notes per asset family.
- `guide/functions.md` and `guide/functions-*.md` — the engine script function
  catalogue: signatures, argument types, call counts and example sites.
- `guide/edits.md`, `edit-*.md`, `mods.md`, `server.md` — their edit model,
  mod-folder recipes and MCP server design.
- `doc/architecture.md`, `limits.md`, `application.md`, `command-line.md`,
  `exporting.md`, `getting-started.md`, `building.md` — tool design notes.

TREOVL remains a separate implementation: it targets Overlord I and II, keeps
byte-exact PRP/PSP/RPK/OMP roundtrips, and has its own FaceFX stack. No
TowerHeart source code was imported into the Rust crates.
