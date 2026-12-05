# REA findings: Overlord.exe.unpacked.exe cutscenes

Target: `E:\Games\SteamLibrary\steamapps\common\Overlord\Overlord.exe.unpacked.exe`
PE x86, image base `0x400000`, sha256 `f73684ae64bc400a5b631f1fec5c63fbb5b98095e749e665f9fe92a9c28cbfc7`.
Provider: REA + Ghidra 12.1.4. Ghidra references `Overlord.pdb`
(GUID `2ca9baff-1a29-420f-894f-87e065ace197`, age 1, RSDS); **no `.pdb` file
ships** in the install and REA does not admit a caller-selected PDB companion,
so names are recovered-default `FUN_*`, types unproven.
Evidence bundle: `docs/rea/overlord-unpacked-evidence.json`.

This report separates **observed** (in binary bytes / string tables / evidence),
**inferred**, and **unknown**. It does not prove runtime behavior; no in-engine
run was performed.

## Observed: cutscene class hierarchy (RTTI / `__stricmp` `IsKindOf`)

Recovered string names (`search_strings`):
- Base: `TCutSceneTrackItem`, `TCutSceneTrackItemList`, `TCutSceneTrack`,
  `TCutSceneMR`, `TCutSceneSC`, `TCutSceneManager`, `TCutSceneCommand`,
  `TCutSceneCamera`, `TCutSceneEventMRI`, `TCutSceneEventMRSC`,
  `TCutsceneMRLink`, `TCutSceneInputControl`, `TCutScenePreviewTCD`, `Cutscene`.
- `TScriptCSTI`: `IsKindOf` `FUN_0073e330` returns true for `TScriptCSTI`,
  `TCutSceneTrackItem`, `TEObject` (evidence `ev_8d754aef...`). Second
  `IsKindOf` `FUN_0073cdd0`. 
- **`TScriptControlCSTI`** exists: name string `0x9b44b4`,
  RTTI `.?AVTScriptControlCSTI@@` `0xa7446c`, `IsKindOf` `FUN_0073cdd0`
  (evidence `ev_b3890145...`). Not a shipped event class in scanned OMPs.
- Event classes `T*CSTI` match `event_class` ids `(class,6,70,0)`:
  `TAnimationCSTI`(92), `TFaceExpressionCSTI`(93), `TShakeCSTI`(94),
  `TFadeInCSTI`(95), `TCameraPositionCSTI`(96), `TScriptCSTI`(97),
  `TDialogueCSTI`(99), `TSoundFXCSTI`(100), `TFadeOutCSTI`(104),
  `TEndCSTI`(106), `TSpawnMinionCSTI`(110), `TCenterCSTI`(113),
  `TVideoCSTI`(116).
  (`TCameraShakeLink`, `TCameraShakeManager`, `TCFaceExpressions`,
  `TMultimediaFaceExpressionItem` are support types, not event classes.)

## Observed + corroborated by TowerHeart (MIT reference, `F:\TowerHeart`)

`parseCutsceneEvent` / `parseCutsceneBodies` (`map.cpp`) model the same fields
we retain raw. **Additional semantics recovered** that TREOVL did not model:

- **Script hooks** (`TScriptControlCSTI`-adjacent): records
  `kScriptHookFlag = (156,0,0,4)`; hook id = field `10` (u32); attached in
  slot lists under `findAll(10)`. Attached at:
  - **cutscene body field `40`** (`body.hooks`) — explains scanned body `40`;
  - **track field `31`** (`track.hooks`) — explains scanned track `31`;
  - **cutscene (class 49/59) field `31`** (`scene.hooks`).
- track `31` script hooks; track `30/32/33` not read by TowerHeart either.
- Camera sequence (separate **class 49 cut list / 59 camera rail**, not item
  120 event tracks): body `50` duration, `21` camera ref, `31` hooks, `20`
  steps with `50` from-camera / `51` to-camera / `52` duration f32.
  (Explains scanned **body field `51`** partly; that scan was item-120 body.)
- SCRIPT event field `30` = `{21 source,22 size,23 bytecode}`; `readChunkBlock`.
- body `47` byte on most, camera ref `{10 id}` on few; `48` centerEntity;
  `10` id; `12` name. Matches TREOVL.

## Inferred

- **Event field `24`**: present on **every** event; value `[0]` on ~all;
  `count=3` distinct values in scan; two events carry an embedded script block
  inside field `24` containing Lua `if (GetMetaInt("TOWER@TO_MISTRESS1"/2==1)
  then return true else return false end`. Class name `TScriptControlCSTI`
  + this suggests field `24` = **script control / conditional-execution hook**.
  **Semantics not fully decoded**; raw-preserved. Not modeled by TowerHeart.
- Event extra `34/35` (ANIMATION/FACE/SPAWN_MINION), `36`, `23`, etc.:
  present + preserved; meaning not asserted here.


## Typed wire table (all 57 shipped OMPs)

The scan behind `scan_shipped_cutscene_structure` was extended to every field
of every item-120 body, track and event. TREOVL now exposes unmodeled fields as
`CutsceneField { id, value, raw }`; `value` uses this table while `raw` stays
authoritative. "Meaning" is only asserted where a name/parser exists.

| Record | Field | Wire type | Evidence / note |
|---|---|---|---|
| any event | 20 | f32 | seconds |
| any event | 21 | length-prefixed string | label |
| any event | 22 | i32 | `2 * index`, `0xFFFFFF` on END |
| any event | 23 | u8 | `1` on 2 CAMERA and 4 DIALOGUE events |
| any event | 24 | Lua block, `[0]` on 11 288 events | 4 DIALOGUE events carry `{21 -> source}`, e.g. `if (GetMetaInt(...) == 1) then return true else return false end` |
| ANIMATION 92 | 34 | string | `target`: marker entity (ANIMPOINT), hypothesis |
| ANIMATION 92 | 35 | u32 | `mode`: 0/1/2, hypothesis |
| FACE 93 | 33 | f32 | `blendIn`: 0/0.1/0.2, hypothesis |
| FACE 93 | 34 | f32 | `blendOut`: 0/0.1/0.2, hypothesis |
| FACE 93 | 35 | u8 | `1` on 36 events |
| FACE 93 | 36 | f32 | 3 events |
| SHAKE 94 | 50 | `{20 iterations u8, 21 min frequency f32, 22 max frequency f32, 23 min amplitude f32, 24 max amplitude f32, 25 relaxation f32, 26 direction 3×f32, 27 duration f32}` | exact layout of the executable shake table; all 173 shipped shakes parse |
| FADE 95/104 | 30 | u32 colour | matches `color` |
| FADE 95/104 | 31 | f32 | duration |
| CAMERA 96 | 30 | `{10 -> u32 id}` | camera of item 102 |
| CAMERA 96 | 31, 32 | f32 | 139 / 1 162 events |
| CAMERA 96 | 33 | f32 | `fieldOfView`: 15..80 deg, hypothesis |
| SCRIPT 97 | 30 | `{21 source, 23 bytecode}` | `script` |
| SCRIPT 97 | 32 | structure `{30 -> ...}` | 2 302 events; inner payload stays raw |
| DIALOGUE 99 | 40 | `{20 -> text key}` | subject |
| DIALOGUE 99 | 43 | string | actor |
| SOUND 100 | 30 | `{20 chunk, 21 name}` | pair |
| SOUND 100 | 32 | string | actor |
| SOUND 100 | 33 | u32 | 15 events |
| SPAWN 110 | 30 | string | spawn point |
| SPAWN 110 | 31 | string | player group, `PLAYER1` on all 247 shipped spawn events |
| SPAWN 110 | 33 | u8 | count |
| SPAWN 110 | 34 | structure `{20..24}` | `minionTypes` mask, hypothesis |
| SPAWN 110 | 35 | u32 | `mode`: 0/1/2, hypothesis |
| SPAWN 110 | 36 | string | `target`: target entity |
| CENTER 113 | 50 | string | centre entity |
| VIDEO 116 | 31 | string | video file |
| track 84 | 20, 21 | string | title, description |
| track 84 | 30 | u8 | `1` on 133 tracks |
| track 84 | 31 | hook list | `{10 -> hook id}` |
| track 84 | 32, 33 | Lua block | 2 tracks each, `{21 -> source}` |
| track 84 | 34 | event list | `{30 -> {1 -> events}}` |
| body 83 | 10 | u32 | body id |
| body 83 | 11 | i32 | `-1` on all 431 bodies |
| body 83 | 12 | string | name |
| body 83 | 20 | track list | |
| body 83 | 40 | hook list | |
| body 83 | 41 | u32 | layer id activated by the cutscene; executable string `ID of layer that will be activated in the CutScene`; 352 bodies, inferred, not runtime-proven |
| body 83 | 42, 43, 45, 49, 51 | u8 | 16 / 18 / 211 / 7 / 3 bodies |
| body 83 | 46 | f32 | 9 bodies |
| body 83 | 47 | u8 or `{10 -> id}` | camera id |
| body 83 | 48 | string | centre entity |

Still unasserted: what the ids mean where the table gives only a type
(especially body `42/43/45/46/49/51`, face `35/36`, camera `31/32`,
sound `33`). Animation `34/35` (target/mode), face `33/34` (blend in/out),
camera `33` (field of view), spawn `34/35` (minion types/mode) and spawn
`36` (target) are now named fields, but their semantics rest on TowerHeart's
hypothesis-level schema, not on runtime proof. Body `41`, spawn `31` and
SHAKE `50` are decoded; the inner slots of SPAWN `34` are typed `u8` but
unnamed.

## Unknown (not recovered; honest boundary)

- Exact meaning of event `23`, `34`, `35`, `36`, track `30`, `32`, `33`,
  body `11`, `41`, `42`, `43`, `45`, `46`, `49`, `51` — their wire types are
  now known and exposed, their semantics are not. Event `24` is decoded as a
  Lua conditional block on the 4 events that carry one. No `.pdb`.
- **Runtime character registry** (`421/503` unresolved marker refs): a runtime
  structure populated at game start (`TCharacter`/spawned `TMR` instances,
  `SpawnCharacter`, `TSpawnMinionCSTI`...). Static scan cannot recover live
  contents; needs runtime observation (REA runtime workflows) or engine API.
- No in-engine verification of constructed events or auto-recompiled bytecode.
