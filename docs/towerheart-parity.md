# TowerHeart format parity (honest gap analysis)

TowerHeart `F:\TowerHeart` (MIT) `src/formats/*` vs TREOVL. **Not 1:1.**
TowerHeart is a reference; TREOVL is a separate Rust reimplementation.
"covered" = parsed/roundtripped at least the shipped subset; not full semantic
modeling; not in-engine verified.

## formats/* inventory

- `audio` (9): TowerHeart `audio.hpp`, `codecs`, minimp3 shim.
  TREOVL: audio clips, Bink1/MP4 sidecar, minimp3 vendored; **not** full codec
  parity; Bink 2 container probed (no decode); FFmpeg optional (not tracked, LGPL).
- `effect` (3): `effect.hpp`. TREOVL reads effects and sound actions by walking
  the pack namespaces (`records_of_pack`, `priority_links_of_pack`), with
  typed emitters/events, target priorities and event slots, plus generic
  `add/remove/edit-table-field` edits; partial semantics (224 shipped effects
  have an empty emitter list; unknown fields stay raw).
- `geometry` (8): `model.hpp`, `loader`, `placement`, `material_class`.
  TREOVL mesh/`.PRP`, skeletons, FaceFX; not full geometry parity. The
  geometry loader now has the TowerHeart `Pack`/`PackSource` split (records
  read their bytes from an unpacked chunk path or memory, and a dangling
  reference resolves through the installation source), plus real
  `load_model` / `load_mesh` / `load_skeleton` / `load_material` /
  `load_animation` parsers over model references, bone maps, material slots,
  skeletons and animation tracks. `Pack::open_prp` indexes the main asset list
  (top item 26) of a shipped `.prp`/`.psp` by reading its byte ranges, and
  `GeometryLoader::from_installation` serves chunks from the other packs.
  Meshes fill BVH nodes and triangle order, local-node hierarchies, sprite
  anchors, vertex colours, inverse-bind matrices, bone boxes, bounds and the
  derived placement/space. Tests load real records from
  `Resources/Character Beetle.prp` (vertices, indices, BVH, local nodes and
  attached model meshes; `Env Halfling.prp` also verifies non-white vertex
  colours and sprite-anchor sheets). Mesh loading validates the vertex
  declaration (element sizes, usage/type pairs, declared stride, vertex and
  index counts, triangle-list primitive, index bounds). `bind`,
  `Skeleton::find_bone`/`find_skin_id`, `pose_skeleton` and `skin_vertices`
  are ported, including sparse position interpolation, quantised rotations,
  rigid single-bone palettes and inverse-bind weighting. Index validation
  accepts 16-bit (Overlord I) and 32-bit (some Overlord II) triangle lists.
  The engine skinning module poses and skins real shipped character meshes in
  a test, not only synthetic records. `treovl_render::geometry_skin_palette`
  transposes the row-vector matrices and conjugates them with the Z-up -> Y-up
  swap, so geometry pose matrices can be written into `BonesUniform` unchanged;
  a renderer test renders a real offscreen GPU frame through `render_to_view`
  with that palette and verifies the translated pose changes the pixels.
  Opening a shipped `.prp` (Load Mesh dialog or a `.prp` resource) routes
  through `SceneRenderer::load_geometry_pack`: the model's meshes become
  character parts, and the scene builds its GPU palette from
  `pose_skeleton` + `skin_palette` while that geometry rig is active. Assets
  opened as single meshes or character assemblies keep the NLA palette.
- `image` (17): `dds`, `png`, `image`, `stb_codecs`, `zlib`, `colour565`.
  TREOVL PNG decodes bit depths 1/2/4/8/16, palette+tRNS, gray+alpha and
  Adam7 interlace; the encoder writes RGBA8, non-interlaced. Not full
  image-format parity.
- `interface` (3): `layout.hpp`. TREOVL UI layouts; partial.
- `map` (21): `map.hpp`, `map_file`, `texture_set`, `quests`, `references`,
  `reach`, `stage`, `slot`, `spreadsheet`, `material_class`. TREOVL OMP terrain
  `0x21`, `0x25`, B1..B4, side atlas, item 120 cutscenes + class49/59 item103,
  quests; **unknown map fields raw-preserved** (structural edits replace known
fields in place, so their order survives). Cutscene unknown fields are now also
typed by their shipped wire shape (see `docs/rea/cutscene-rea-findings.md`);
their semantics remain unasserted for the ids listed there. Not full parity.
Ported: minimal
  `Map`/`Entity` model, placement, environment, texture sets, stage, script
  index, references (by id/script/map chunk), template records and script
  hooks. The Map panel edits entity positions and writes them back byte-exactly
  (`pack_omp_with_positions`); renames repack the entity/spawner/master
  containers (`pack_omp_with_entity_edits`) with Undo/Redo; added entities are
  fresh field-10/11/20/60/61 records with the record type, group and template
  global id chosen in the panel; the template picker indexes
  `build_template_records()` on demand, and removed entities are dropped from
  the table. The panel shows template refs, resolves entity names to scene
  entities for viewport selection, and lists references including cutscene
  events/scripts. Cutscene `EventScript`/`Event`/`Body` references are
  ported as `CutsceneScript`/`CutsceneEvent`/`CutsceneBody` over parsed
  cutscene bodies and shown in the panel. `AssetLibrary::build_template_records`
  indexes the full pack-driven template records (chunk, name, global id, model
  refs, distances, scales, state count) by global id.
- `save` (3): `slot.hpp`. TREOVL save slots (`slotN.osg.tzf` inflate/length,
  version+magic, meta names/values table, forge upgrades from field 57),
  `SaveSlot::meta_ints`, `read_slot_file` and `meta_ints_of` (slot meta table
  then `name=value` pairs). File never written; shipped slot test is ignored
  unless `TREOVL_TEST_SAVE` is set. Partial.
- `script` (12): `lua50`, `compile`, `script_calls`, `script_index`,
  `template_index`. TREOVL Lua 5.0.3 compiler + structured decompiler + 
  `lua-calls`; **not full source-level**. Structured roundtrips cover generic
  `for`/`TFORPREP`, closures and upvalues, vararg parameter lists (Lua 5.0
  reads the extra arguments through `arg`), and `and`/`or` including mixed and
  parenthesised forms. The decompiler now handles `SETTABLE` (`t[k] = v`),
  `POW` (`^`), `TAILCALL` (`return f()`) and `SELF` (`t:m()`); it still refuses
  `CLOSE` and `SETLISTO`, which the shipped scripts do not use. External
  `luadec50.exe`. `.luac` roundtrip on shipped 877 + synthetic edges.
- `shader` (6): `shader.hpp`. TREOVL `.PSP`/PSP shader, no HLSL recompile;
  partial.
- `text` (7): `localisation`, `spreadsheet`, `template_index`. TREOVL string
  tables/system tables/localization; partial.
- `video` (9): `video`, `ffmpeg`, `codecs`. TREOVL Bink1 sidecar + optional
  FFmpeg; Bink 2 container probed (no decode); MP4 needs FFmpeg; not full video parity.

## Unknown fields / byte-exactness

- Unknown event/track/body fields are **raw-preserved**; `structural_edit_
  preserves_unknown_raw_fields` proves retained under edit.
- **No-op byte-exact** holds for every original (short-circuit + shipped scan).
- No-op rebuilds are byte-exact for every shipped map (scan:
  `FIELD34_REBUILD_MATCH`, `BODY_REBUILD_MATCH`,
  `ITEM120_REBUILD_MATCH` all equal their totals). Structural edits preserve
  unknown field ids and their order (`replace_field`), but a rebuilt list
  reindexes its entries, so byte-exactness is only asserted for the no-op
  path; edited outputs are not byte-identical to the original by construction.
  Semantics of unknown ids remain unasserted.

## In-engine / runtime

- **No in-engine verification** in this work; static + (attempted read-only
  Frida) only.
- **Runtime character registry 421/503 unresolved**; not recovered statically.
- `testapp.exe`/`Overlord.exe.unpacked.exe` read-only runtime checks confirmed
  layout + class names, not cutscene semantics.

## Not ported

- TowerHeart C++ apps (`app`,`cli`,`core`,`export`,`lab`,`project`,`render`,
  `container`) not copied; `THIRD_PARTY` extras not vendored.
