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

## Ported from TowerHeart in this pass

- **Nested container model.** `treovl_base::format::list` now has the strict
  `List`/`Record` tree (`parse_list`, `parse_record`, span-based entry data,
  ascending-offset validation) of TowerHeart's `container::parseList`.
  The old helpers treated a leading `01 01 00` as a magic signature; in the
  engine's format those bytes are an ordinary one-entry list header
  (`type 1`, entry `(1, 0)`), so skipping them merged two nesting levels and
  the object-group walk landed on the group table instead of the entities.
- **Map object groups and entities** (`world/map/entities.rs`): the full
  `21 -> 20 -> [1] -> groups -> 32 -> [n] -> entities` walk, with field 10
  entity id, 11 template global id, 12 script name, 20 position, 21
  quaternion, 22/23 navigation coordinates, 41 seed, 60 display name, 61
  quarter turns of structure pieces, 70 link id, 3080 point-light block and
  class/family bytes from the record flag. Verified over the 36 installed
  maps: 88 728 entities (HalflingMain 7 389 instead of 174), 3 653 lights
  (TowerHeart counts 3 704 over the whole game, the rest in the expansion).
- **Terrain cell spacing.** One cell is one world unit on both horizontal
  axes (`terrain.rs`); over 2 361 positioned entities of HalflingMain the
  median distance to the terrain surface is 0.005 units with spacing 1 and
  6.1 with the old spacing 2.
- **Template catalogue** (`AssetLibrary::build_object_template_catalog`):
  one pass over the installation builds the mesh, label, kind, asset-path
  and parsed-template-record indices (TowerHeart `TemplateIndex`), keyed by
  global id `(pack << 22) | index`. Model links are read as `{20 chunk, 21
  name}` lists. On SlaveCamp and ElfMain every entity with a template id
  resolves to a mesh; PlayerMap resolves 497 of 630 (the rest point at
  runtime-only templates).
- **Placement math.** The instance matrix is the game's row-vector
  `T * R * S` transposed for glam (the old code used the conjugate
  quaternion), the template scale range with the placement seed is applied,
  and water/normal transforms share one matrix helper.
- **Environment preset in the viewport.** The active preset of item 28 (with
  item 27 as fallback) resolves by name/id through the asset library
  (`load_environment_preset`) and drives the scene's first/second light
  direction and colour, ambient, fog and clear colour. Colours follow the
  game rule (double the stored gamma value, then linearise).
- **Water surface.** Maps with a stored water level (field 36) and at least
  one submerged cell get a translucent quad at that level in the preset's
  water colour, drawn by a new alpha-blended mesh pipeline without depth
  write (shadow and pick passes skip it).
- **Layer visibility.** Every level part keeps its object group; the
  viewport GRP popup toggles groups and the scene filters them like the
  marker categories.
- **Terrain texture density.** The bake repeats a ground atlas tile every 4
  world units and a side texture every 8 (TowerHeart spans) instead of the
  old stretched mapping, and samples a CPU-built mip chain of the atlas so
  the denser repeat does not alias.
- **Screen-space terrain texturing.** The terrain fragment shader samples the
  4x4 atlas and the 2x2 side atlas directly with world-space UVs, using the
  per-cell tile/side/ground data interpolated from the vertices; the baked
  texture stays for the debug views. This is TowerHeart's `terrainCellColour`
  and removes the 8 texel/unit resolution limit of the bake.
- **Sky dome.** A fullscreen sky pass samples the preset's 5x8 grid (five
  elevation rows, eight azimuth sectors, bilinear) by view direction; below
  the horizon it falls back to the fog colour.
- **Water basins.** When a map stores no water level, the TowerHeart bed
  heuristic runs on the height grid (equal-height connected beds, bank-tile
  share, a pour that must not reach the grid border) and the largest basins
  are drawn as water quads.
- **Map states.** Item 35 records parse (name, qualified layer names, state
  numbers, order, flag) and the Map panel lists them; picking one applies its
  0/1 layer switches to the group visibility.
- **Viewport picking.** A click casts the camera ray against the visible,
  non-terrain level part boxes and selects the nearest one.
- **Cutscene cameras.** Item 102 cameras parse (id, name, position, forward,
  up) and a camera event in the Logic tab has a *Look* button that stands the
  viewport camera in it.
- **Map camera and scripts.** Main items 22..24 are the map's own camera shot
  (the old reader took item 24 for a waypoint list and got one bogus waypoint
  per map), applied when a level opens. Item 25 scripts parse (732 over four
  sampled maps, 724 with byte code) into the `Map` model.
- **Structure states and stages.** Template field 70 entries 40..47 parse as
  the model link of each state; the Map panel detects stage scripts (24 over
  the same maps, 404 pieces), and applying one reloads the level with each
  piece in its stage state.
- **Environment zones.** Influencer templates and preset chunks are indexed
  in the template catalogue (128 shipped zone entities, every one with a
  resolved preset); zones draw as rings and the innermost zone containing the
  camera overrides the map's lighting.
- **Terrain point lights.** The terrain shader sums the level point lights
  with the same falloff as the mesh shader.
- **Water detail.** Below the stored water level the scene fogs to the water
  colour, and water spans a four-unit texture repeat.
- **Animated water pass.** Water parts draw with their own shader: crossing
  wave trains over the world position advance with the viewport clock, with
  fresnel opacity, a sun highlight and the scene fog.
- **Sky sun, clouds and stars.** The sun disc and halo use the preset's sun
  colour and glare around the first light direction; clouds are a projected
  fbm and stars a hashed sparkle faded in on a dark sky.
- **Live structure states.** Stage-referenced state models are preloaded at
  level load; applying a stage in the Map panel now toggles their visibility
  instead of reloading the level.
- **DEFAULT map state** is applied to the layer switches when a level opens.
- **Avatar light and glare.** The preset's avatar light becomes a point light
  on the player start, glare drives the sun halo.
- **Direct pack reading.** `treovl_base::format::PackArchive` indexes a
  `.prp`/`.rpk` in place (a self-contained module over the container
  primitives); `AssetLibrary::scan_packs` builds the library from the game's
  archives without unpacking anything, reading record bytes on demand through
  a small archive cache. The Library tab rescans in either mode. Verified
  against the real installation: the same identity key reads identical bytes
  from both sources, and the pack scan indexes more records (94 324 vs
  71 356) because it also sees packs the Extract folder lacks.
- **Characters from pack records.** Object chunks are parsed with the same
  exporter that writes `edit/objects/*.json` and fed to the shared character
  index builder, so actors assemble in pack mode too (16 348 characters,
  10 091 with mesh parts, against 968 in the incomplete Extract; a known
  character resolves to the same id and part count in both modes).

## Still not ported

- Structure states are applied through the Map panel's stage checkboxes
  (live), but the DEFAULT map state is only applied when a level opens.
- Environment zones switch the preset by camera proximity (an approximation
  of the game's runtime logic); avatar glare and sun disc use the preset
  fields, the sky has no cloud layers of the game.
- The water clock only advances while the viewport redraws, and the water
  surface of basins stays at the stored bed level.
- Terrain side textures use the horizontal x axis as tangent (an
  approximation of the game's per-cell tangent).

## Not ported (historical)

- TowerHeart C++ apps (`app`,`cli`,`core`,`export`,`lab`,`project`,`render`,
  `container`) not copied; `THIRD_PARTY` extras not vendored.
