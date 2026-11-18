# Mod manager

A mod is a folder:

```
mods/<mod_id>/
  manifest.json
  overlay/
    chunks/chunk_XXXX_id0xY.bin
    assets/textures/...
```

`manifest.json`:

```json
{
  "id": "my_mod",
  "name": "My Mod",
  "version": "1.0",
  "author": "me",
  "description": "replaces a texture",
  "touched_files": ["assets/textures/foo.json"],
  "dependencies": []
}
```

`overlay/` mirrors the project root. Applying copies every overlay file into the
project. `touched_files` is used by revert.

## GUI

- **Apply Mod…** — select `mods` folder, project folder, then mod folder.
- **Revert Mod…** — same selection; restores `chunks_vanilla/` files or removes
  files created by the overlay.
- **Apply Mod Profile…** — applies `mods_profile.json` (ordered `mods` list).
- **Package Mod…** — zstd-compresses `manifest.json` + `overlay/` into one file.
- **Install Mod Package…** — unpacks a zstd package into the project.
- **Mass Unpack (folder)…** — unpacks all `.prp` files in a folder.

Applied mods are recorded in `<project>/.applied_mods.json`; profiles in
`<project>/mods_profile.json`.

## Limits

- No virtual filesystem: mods modify the unpacked project files directly.
- Revert is best-effort and relies on `touched_files` + `chunks_vanilla/`.
- Load order only exists through profiles; no conflict resolution.
