# Maps

The maps of the game, one `.omp` file each, and how `thcli map`, `thcli cutscene` and `thcli export` show them.
A map holds its terrain, its entities in layers, its map states, cameras, cutscenes and scripts; some structure
pieces it places take states, which its scripts set, and the tool reads those scripts as stages of the story.
Changing a map is [edit-maps](edit-maps.md); the Lua a map keeps is [scripts](scripts.md).

## The map files

The installation holds 37 maps: 36 in `Maps` (the five domains, their sub-maps, the Tower with
`Tower_Dungeon` and `Tower_Spawnpit`, six two player maps in `Maps\mpmaps` and `PlayerMap`; the Blue Cave
has a second file, `BlueCave - Copy.omp`) and one in
`Expansion\SplitScreenPack\Maps\mpmaps` (`2P_RockyRace`); `thcli scan $game --list` lists each with its
path and size:

```powershell
thcli scan $game --list
```

Together they place 89 782 entities; 99.8 % of their
template references resolve to a template of a pack.

A map does not hold the models, textures or templates it places: it names templates by their global id, and
its resource table (item 32 of the main list) names packs of `Resources` by id, name and file, `.rpk` in
the table standing for `.prp` on disk. One file beside a map is no map: `Env_Bluecave.env` in the folder of
the Blue Cave (the same listing shows it) holds the fields of one environment preset without the record around
them (see "Lighting, water, sky" below).

## Looking at a map

```powershell
thcli map "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp"
thcli info "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp"
thcli lab tree "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" --depth 1
```

`map` prints the summary: the name and id, the size of the terrain and its water level, the start camera, the
terrain texture set and the environment preset, the resource table, the scripts of item 25 (source and byte
code sizes), the cutscene bodies, every layer with its count of entities, the point lights, the environment
zones, the map states, the scripts a stage can be made of and the count of entities of each kind. `info`
prints the same after the size of the file. `lab tree` shows the raw main list, one line an item, with the
names the schema gives the items:

```text
map        : SlaveCamp  (D1_SUB1_MAP1)
size       : 512 x 512  terrain 512 x 512  water level 16
texture set: Terrain Textures Workcamp (id 159383552)
environment: Environment Halfling - WorkCamp (id 159383553, pack 38)
states     : 3 map states, start DEFAULT, music Halfling_Tunnel_Dimly_lit.mp3
  Default  30 layers: 0 on, 6 off, 24 as they are
```

The options of `map`:

| option | what it adds |
|---|---|
| `--entities` | every entity of every layer: id, template id, class, position, script name; a light with its colour and radius, a zone with its preset |
| `--root <gameRoot>` | the installation: template names and models of the entities, the presets and radii of the environment zones |
| `--calls` | the calls of the scripts of item 25, counted per function, and the arrows of the calls that move, teleport or spawn |
| `--csv <out>` | the form `map.csv`: the entities written as CSV (needs `--root`) |
| `--stage`, `--ints`, `--save-slot` | the states a stage of the story gives the pieces (see "Stages of the story") |
| `--json` | one JSON document instead of the text |

```powershell
thcli map "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" --calls
thcli map "$game\Maps\domain_01\Main Domain\HalflingMain.omp" --root $game
thcli map "$game\Maps\Tower\Tower.omp" --entities --root $game
thcli map "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" --csv "$work\SlaveCamp.csv" --root $game
```

The text of the Tower is about 18 KB (the first line below), 108 KB with `--entities --root` (the third line
above); its JSON is about half a megabyte (the second line below), more than 1.6 MB with `--entities --root`
(the line under "What the tool draws"):

```powershell
thcli map "$game\Maps\Tower\Tower.omp"
thcli map "$game\Maps\Tower\Tower.omp" --json
```
 The JSON holds `file`, `displayName`, `mapId`, `width`, `height`,
`terrain`, `camera`, `textureSet`, `environment`, `resources`, `scripts`, `cutsceneBodies`, `groups` (each with
its `entities` under `--entities`), `families`, `states`, `startState`, `stageScripts` and `warnings`, and
with `--root` `counts` and `zones` too. With `--root` the first run builds an index of the templates of the 192
packs and keeps it in the temporary folder; the next runs read it.

The CSV has one row an entity: `id`, `template`, `templateName`, `family` (`logic`, `object`, `structure`,
`prop`, `light_zone`, `spawner`, `item`), `group`, `x`, `y`, `z`, `yaw`, `scale`, `script`, `modelChunk` (the
model the template names), `targetId` (the target of a spawner) and `drawnModel` (the model the entity is drawn
with; it differs from `modelChunk` for structure pieces with states). The `scale` is not stored in the map:
the tool reads it as `min + (max - min) * seed / 255` over the range of the template, which is not proven.

## The layout of the file

| offset | what |
|---|---|
| 0 | `OMP\0` and the rest of a head of 43 bytes (one `i32` in it differs per map), which no reader uses and the writer copies |
| 0x2B | the header list: 20 width, 21 height, 30 the display name (absent on sub-maps), small fields 33, 36, 38 on two player maps |
| after it | the main list, from its items 20 and 21 to the tail |
| end - 16 | the tail every pack carries, `DEADBEEF FEEDDEAF` and 8 bytes that differ per map; `PlayerMap.omp` has none |

The main list:

| item | what |
|---|---|
| 20 | the terrain (below) |
| 21 | the layers (object groups) and their entities |
| 22 / 23 / 24 | the start camera: position, forward, up, three floats each |
| 25 | the scripts: records with an id, a name and a Lua 5.0 chunk, 4 997 on the installation (107 of them separators of the editor with a name and no code), 117 on the Slave Camp |
| 26 | the terrain texture set, by global id and name |
| 27 / 28 | environment presets by global id: 28 the one the map is lit by, 27 the one picked when the map was saved. The name beside an id is an old copy; the id holds |
| 30 | timers |
| 31 | the start state: a record `DEFAULT` on every map (`HalflingHomes1of2` has a second one; the loader takes `DEFAULT`), with two hook slots (filled on `ArcaniumMine` alone), on 12 maps a music track |
| 32 | the resource table: pack id, name, file |
| 33 / 36 / 127 | the scripts of the map itself, one Lua chunk each with no record and no name (a zero byte instead on 8, 1 and 16 maps; 127 absent on one); by their sources the pre load (33), post load (36) and start simulation (127) scripts |
| 45 / 122 / 123 | the same on a few maps: the resource pack load script (6 maps), the title window scripts (`Tower`, `Tower_Spawnpit`, 123 on `GoldMine` too) |
| 34 | the map id, `D1_SUB1_MAP1` |
| 35 | the map states |
| 46 | the names of the level xml files, `D1_MAIN.xml` |
| 100 | spawn groups |
| 102 / 103 / 120 | cutscene cameras, cutscenes and camera rails, cutscene bodies |

`lab tree` shows a few more items on a map (on the Slave Camp 39, 40, 42, 43, 104, 124, by the line
`thcli lab tree ... --depth 1` above) whose meaning is not known.

## The terrain

Item 20 holds a grid of 512 x 512 cells on every map, 4 bytes a cell; one cell is one game unit on both
horizontal axes.

| bits | what |
|---|---|
| `b0` and the low 4 bits of `b1` | the height, 12 bits; the world height is height / 32 (0 to 127.97) |
| high 4 bits of `b1` | flags; bit 1 marks level ground and is clear on cliffs |
| low 4 bits of `b2` | the tile of the atlas, 0 to 15: the paint of roads, forests, clearings |
| high 4 bits of `b2` | the cover variant, 0, 1 or 2, and 8 on two cells; 1 switches the soil cover of the tile on |
| `b3` | four 2-bit weights of the side textures B1 to B4; exactly one is set |

Beside the grid: the names `IndoorSet` and `OutdoorSet`, the water level (field 36, on 20 maps), a mask of one
bit per quarter cell (field 37, 1024 x 1024), one byte per 32 x 32 cells (field 39) and two bytes `01` (38,
40). What the mask is (not proven: the soil cover, by its overlap of 49 to 60 % with the cells of cover
variant 1), what 38, 39 and 40 do and what the flag bits 0, 2 and 3 mean is not known.

The terrain texture set is a record of an environment pack (the pack is the global id >> 22): a 2048 x 2048
atlas of 4 x 4 tiles of 512 x 512 (tile i at column i % 4, row i / 4) with its normal map, the four side
textures, a palette of 64 rows (rows 0 to 15 name the tiles, 16 to 31 the same tiles with soil cover), the sky
textures and meshes, the water textures. A tile repeats every 4 units. The alpha of the atlas is a specular
mask. `Tower`, `Tower_Spawnpit` and `2P_Deathtrap` have no atlas (their set is a sky dome alone).

## Entities

An entity record has the class `(class, kind, 70, 0)`. The kinds, counted over the 37 maps:

| kind | family | count | what |
|---|---|---|---|
| 70 | `object` | 41 505 | placed objects |
| 80 | `structure` | 29 814 | structure pieces (see "Structure pieces") |
| 48 | `prop` | 9 038 | destructible props |
| 33 | `light_zone` | 3 905 | point lights and environment zones |
| 64 | `spawner` | 3 478 | spawners |
| 32 | `item` | 749 | items |
| 0 | `logic` | 1 293 | sides, squads, script agents: no position, their name in field 60 |

The class byte of an entity is not its template's: the template's class picks it (a template of class 23
gives entities of class 20). The kind and the bytes 70 and 0 are the template's, but on 50 entities whose global
id two records of different classes carry, in the two packs that share the pack id 17.

| field | what |
|---|---|
| 10 | the id: unique among every record of the map that carries a field 10 (entities, spawn groups, cameras, cutscenes, bodies, scripts); no field of the map stores the next free id |
| 11 | the template id, `0xFFFFFFFF` for none |
| 12 | the script name, the name scripts call the entity by |
| 20 | the position x, y, z |
| 21 | the rotation, a quaternion x, y, z, w; an entity without it is read unturned (a structure piece by its field 61, 0 on every such piece of the installation) |
| 22 / 23 | the navigation cell, `floor(2x)` and `floor(2z)` (55 009 of 55 146 pairs agree) |
| 24 | the culling group, 127 almost everywhere |
| 41 | the seed byte |
| 42 | 1 on objects, props and lights; on a spawner the id of its target entity (3 478 of 3 478 resolve) |
| 60 | the name of a logic entity; the cell of a structure piece |
| 61 | the quarter turns of a structure piece; the members of a logic entity of class 21; hook slots of props |
| 70 | a link `{10 -> id}`: a `Character Spawner` names its spawn group, a `Waypoint Marker` the next waypoint |
| 3080 | the light of a point light (below) |
| 48 to 59 | the fields of a spawner, which no proof ties to a name; the executable holds the names "Spawn Capacity", "Initial Spawn Delay", "Spawn Delay", "Spawn Mode", "SpawnsBeforeDisable", "Timing Mode", "Target Group", "Spawn Radius (m)"; 49 holds the lines it can say |

A script hook is a block `{slot -> {10 -> {1 -> (156,0,0,4){10 id}}}}` whose id is a script of item 25 of the
same map: 4 563 hooks on 3 358 entities, none dead. The field that holds them depends on the class: 71 on
triggers, 48 on spawners, 75 on character and item spawners, 61 on props, and others. What each slot means
(71/30 entering, 71/31 leaving) is not proven. 2 508 of the 4 997 scripts of item 25 hang on a placed entity;
for the others the files show no placed entity (timers, other scripts or the game's own code may call them; 107
are separators with no code).

Of the 89 782 entities 2 168 are named by id by another record (a spawner target, a link, a member), 5 184 by
name (in a script, or in a field of a cutscene event or body), and 82 912 by nothing in their map.

### Placement

- The instance matrix is `T * R * S` with row vectors: the position, the rotation, the scale. The quaternion
  read as (w, x, y, z) turns a column vector the way the instance matrix does; 90 degrees about y take the
  model's +x to -z. The rotations do not follow the slope of the ground (their agreement with the ground normal
  is 0.036).
- The y of an entity outdoors lies on the ground at the median: the median distance is at most 0.032 on 20
  outdoor maps. The other 17 are interiors where objects stand on structures; on the Tower the structures stand
  about 150 above its flat terrain.
- The tool finds a model through the template, first in the environment pack of the map, then in the first pack
  by sorted path. An entity with a position and no model (no template, a dead id, a template without a model, a
  chunk in no pack) is drawn by the tool as a marker: 242 on the 36 base maps, 134 on `PlayerMap`.
- The models of the namespaces `MAPEDITOR` and `WNBLOCKERS` of `System Content2.prp` are stand-ins of the
  editor, told by the model chunk and not by the pack of the template (207 of the 1 465 placed entities of the
  Slave Camp).
- The tool stands skinned characters in their rest pose.

## Layers and map states

Item 21 holds the layers, the object groups `(9,0,70,0)`: a name (31) and the entities (32). `BASE` is the
first layer on all 37 maps (1 916 layers on the installation); switching it off in the view empties the map.
Scripts switch layers by `Enable` and `Disable` on entity names.

Item 35 holds the map states, 143 records on the 37 maps: each a name and rows that name layers
`MAPID@GROUP`, -1 to leave the layer as it is (10 006 rows), 1 to switch it on (734), 0 to switch it off (400).
Rows of 2, 3 or 4 (79) are read as layers with states of their own, which is not proven. The Slave Camp state
`Default` switches six challenge layers off. No call of a script of item 25 names a map state (19 662 calls
read). Item 31 is the state a map starts in, `DEFAULT`.

`map` prints the map states with their counts of rows; `map --json` gives each with its rows in `layers`
(`group`, `value`, `order`). A row names its layer as `MAPID@GROUP`; a few names match no layer of the map,
renamed or misspelt (5 of the 30 rows of the Slave Camp state `Default`, `D1_SUB1_MAP1@C1_DEFAUTL` among them,
by this line):

```powershell
thcli map "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" --json
```

## Spawn groups and spawners

A spawn group `(100,0,70,0)` (item 100, 402 on 36 maps) has an id, a name (12) and its units `(98,0,70,0)`:
a name, the global id of a character template (1 078 of 1 081 units, all resolve), a number 1 to 24 (read as
copies, not proven) and five hook slots. A group has no position: a `Character Spawner` entity names it by
field 70. On the Slave Camp only `A_SPWN_BACKUP` of its four groups has spawn points, three spawners.

A spawner (kind 64) keeps in field 49 the lines it can say: 994 entries on 298 spawners of 17 maps. An entry
holds the number of the line (0 to 459), the key of the line, three hook slots, and on 390 entries a condition:
Lua source with no byte code, mostly five or six lines, such as `return GetQuestCompleted("TOWER_WIZARD2")`.
Nothing compiled stands beside it, yet the game weighs it: in gate 9 (2026-11-21) the greeting conditions of
the jester of the Tower, written by the tool, showed the message put into them. When the game weighs a condition
is not known. [scripts](scripts.md) shows how the conditions are named and read.

## Structure pieces

A structure piece is an entity of kind 80: 29 814 on the 37 maps, 289 on the Tower. Its record always carries
10 (id), 11 (template), 20 (position), 60, 61 and 62; 12 (script name) where it has one and 21 (rotation) on
14 211:

| field | what |
|---|---|
| 60 | the cell: three i32, x / 4, z / 4 and y / 3 rounded down (29 814 of 29 814) |
| 61 | the quarter turns about y, 0 to 3 |
| 62 | an empty list (22 588) or a list of hook slots |
| 110 to 117 | slot lists on the classes 18 and 23 (502 records) |

A piece turns in the game by its field 61: in gate 3 (2026-10-29) a throne given 61 = 1 and no field 21 was gone
from its room; its mesh lies 57 units from its position, the corner of its block, so a quarter turn about that
point swings it out. Field 21, where a piece carries it, turns it about y alone by a multiple of 90 degrees;
the tool reads the turn of a piece without field 21 off field 61. The pivot of a piece
is its position, not the middle of its mesh.

## The states of a template

A template record may keep a list of states in its field 70: the entries 40 to 47, the states 0 to 7, all
eight on every list. The executable names them `State Animations`, `State #0` to `State #7`. 1 037 templates
of the packs carry one: 242 structures and 795 destructible props. Each entry is a list:

| entry field | what |
|---|---|
| 42 | the model of the state: a chunk and a name, a name alone, or nothing |
| 40 / 41 | animations, a chunk and a name; by their names 40 the one the state rests in and 41 the one that leads into it (not proven) |
| 43 | `{20 -> 00}` on every entry |
| 44 / 45 | effect links and sound links (on the Tower entry 40 of the torches and of a chandelier links effects) |

An entry 60 beside the eight holds 0 on 180 lists and `{0 -> 00}` on one, and is absent on the rest. That it
is the state a piece starts in is a guess; the entity record has no field for a state.

On the Tower 192 of the 289 pieces name in field 50 of their template the stand-in
`[OVERLORDTOWER_STATIC_OPTIMIZED]OBJ\0`, "Dummy Model [DO NOT REMOVE]"; 134 of them list states, 58 do not (the
invisible walk planes and the vision block). No other map places a piece whose template names the stand-in.
34 of the 37 maps place 502 pieces whose template lists states, 152 of them on the Tower.

### The number of a state

`SetState(piece, n)` in a script sets the piece by its script name to the state n, the entry 40 + n. On the
Tower 583 sites call it; the numbers, at the 537 sites that give one (46 read a meta int), are 0 to 7, and -1
at 23 sites that set the clones of a preview (what -1 does is not known). The states mean different things on
different pieces:

| pieces | states |
|---|---|
| `BLOCK_*` of the Tower | 0 broken, 1 fixed, 2 to 5 the levels of the two mistresses (`MediumUncorrupt`, `MediumCorrupt`, `FinalUncorrupt`, `FinalCorrupt`) |
| `VAULT` | 0 to 7 by the gold |
| `MANA_PILLAR`, `HEALTH_PILLAR`, `COMMAND_PILLAR`, `TO_FIRE`... | an upgrade level |
| `THRONE_BANNER` | 0 to 6 by the banner chosen |
| `SCAFF_01` to `SCAFF07` | the scaffolding: 1 in `_S02_Scaff` alone, else 0 |

## What the tool draws

The model a piece is drawn and exported with in state n: the chunk of entry n where it names one, else the
model in field 50 of the template. The stand-in is no model, nor is a state past the list. A piece without
a list draws field 50. Two readings behind this rule are not proven: that an entry with a name alone and no
chunk shows no model (read so, the statues of the walkway appear only once bought), and that field 50 stands in
where an entry names no model (45 templates outside the Tower would show nothing in state 0 otherwise).

- Told from play (2026-11-23), not a look at one place: no grey cube was ever seen at the foot of pillars, tombs
  or wells; so the tool draws nothing for the stand-in. It shows as a helper box does: *View > Helper Boxes* in
  the window, `--helper-boxes` in an export.
- A destructible prop draws the model of its template (field 31) until a script sets its state, then the chunk
  of that entry, else field 31. This is a choice of the tool: without it the pumpkins of the Halfling maps,
  whose lists were copied from a barrel, would stand as barrels.
- 255 prop templates hold a list that links nothing in any entry (4 037 placed props); the tool lists no
  states for them.
- Outside the Tower 54 pieces (one way bridges, doors, gates, spawn holes) are set by a script to a state whose
  entry links no model (an animation, sounds, a name alone, or nothing). The tool draws field 50 there, in its
  rest pose; that the game moves that model by the animation is read from the names and not proven.

The window opens a map in state 0 and, on the maps where a state past 0 changes a model (below), offers a
*Structure state* list on the Map panel; `map` and an export use state 0.

```powershell
thcli map "$game\Maps\Tower\Tower.omp" --entities --root $game --json
```

Each entity of that document has `modelChunk` (the model the template names) and `drawnModel` (the model it is
drawn with in state 0, empty for none), and a piece or prop whose template lists states has `states`: for each
of 0 to 7 the `chunk` and `name` of the entry and the `model` drawn. The throne `BLOCK_025` names the stand-in
in `modelChunk` and `[OVERLORDTOWER_BROKEN_OPTIMIZED]OBJ\140` in `drawnModel`. The CSV of `map.csv` carries
both columns.

## Stages of the story

The scripts set the states of the pieces by `SetState`; no gate has looked at the state a piece shows in the
game.
A stage is a set of scripts of item 25 that set pieces
each to one number. The tool reads them off the byte code and runs nothing: a site whose number is a literal,
or a global the chunk writes once with a literal before the call (`c = 0` ... `SetState("BLOCK_025", c)`),
gives its number; any other is read at run time.

Over the 37 maps 350 scripts of item 25 on 31 maps call `SetState` at 1 135 sites (151 script events of
cutscene bodies call it too, at 287 sites, and are no stage). 329 scripts on 29 maps can be a stage;
16 are left out because they set a piece to several numbers (switches, toggles, `CS Buyable - OnEnd CS` and
`Vault - In Tower Update` of the Tower). Outside the Tower a stage script is mostly one door, gate, bridge or
spawn hole (246 of the 329 set one piece).

The Tower has 15 stage scripts. Its stage scripts of the building carry the names of its map states with a
leading `_`: `_S00_Broken`, `_S01_Heart`, `_S02_Scaff`, `_S03_Fixed`, and `_S04_Jewel` (the map state is
`Jewel`). No record hooks them and no script calls them: who runs them, and which runs first, is not known.

| script | what it sets |
|---|---|
| `_S00_Broken`, `_S01_Heart` | the 50 pieces of the building at 0 (the same numbers) |
| `_S02_Scaff` | 45 at 0, the scaffolds and the walk planes at 1 |
| `_S03_Fixed` | 45 at 1, 4 at 0, `WALK` at 2 |
| `_S04_Jewel` | as `_S03_Fixed`, and the cage of the jewel at 1 |
| `_S03_M01_Lvl1`, `_S03_M01_Lvl2`, `_S03_M02_Lvl1`, `_S03_M02_Lvl2` | the levels of the mistresses: 11 pieces at 2; 2 at 2 and 9 at 4; 11 at 3; 2 at 3 and 21 at 5 |
| `_S03_All_Upgrades` | 7 pieces, the upgrades |
| `_PQ_M01_Static`, `_PQ_M01_Bought`, `_PQ_M02_Static`, `_PQ_M02_Bought` | the private quarters, at 0 |
| `CS Jewel - OnEnd - D5_CAPTUREJEWEL2` | the cage of the jewel at 1 |

A level of a mistress sets pieces `_S03_Fixed` sets too, to other numbers: the order of a stage matters. The
tool lays the scripts the more pieces a script sets the earlier, by name between two that set as many; on the
Tower `_S02_Scaff`, `_S04_Jewel`, `_S00_Broken`, `_S01_Heart`, `_S03_Fixed`, then the rest. `map --stage` and
`export --map-stage` keep the order they are given.

```powershell
thcli map "$game\Maps\Tower\Tower.omp" --entities --root $game --stage "_S03_Fixed,_S03_M01_Lvl1"
```

`map` lists the stage scripts of a map in the order laid (`stage scripts: none` on a map without one), each
with its pieces, sites and the sites read at run time; the JSON has them as `stageScripts`. With `--stage` the
text adds a line for the stage and ` state n by <script>` to each entity it sets; the JSON adds `stage`
(`scripts`, `pieces`, `unfolded`, `missing`, `ints`, `undecided`, `missingInts`) and a `stage` to each such
entity, and `drawnModel` follows the stage:

```text
    id 33554446 tpl 163578639 class (18,80)  pos (254, 168, 238) BLOCK_025 state 2 by _S03_M01_Lvl1
stage      : _S03_Fixed, _S03_M01_Lvl1: 50 entities set, 0 sites read at run time, 0 piece names the map lacks
```

A script the map does not hold, or one that is no stage (it sets a piece to several numbers, or no piece to a
constant state), is refused by its name (exit 1).
Pieces the stage does not set keep state 0.

Four hull pieces of the Tower stand twice at one place, a named entity and a bare copy equal to it but for the
id and the script name. A script can set only the named one, so at `_S03_Fixed` the tool draws the bare broken
piece beside the fixed one; what the game does with them is not known. 289 places of the 37 maps hold two
or more entities of one template at one position, most of them walls.

By the names of the quests and the states, the Tower with its Heart returned is at the map state `S01_Heart`
(not proven): `_S01_Heart` sets the building to the
numbers `_S00_Broken` sets. The Heart itself, `HEART` (a destructible prop, template `TowerHeart`), is set to 1
by the events of the cutscenes `TOWER_HEART_CS` and `XXTOWER_HEART_CS`, by no stage.

### Meta ints and flags

Some scripts read meta ints, the numbers a save keeps (`GetMetaInt`, `GetMetaBool`). `CS Buyable - OnEnd CS` of
the Tower sets the bought parts by them: `SetState(piece, GetMetaInt("Buy_Throne"))` inside `if 2 <=
GetMetaInt("Buy_Throne")`, the same for `Buy_Butress`, `Buy_Spire`, `Buy_FireBowl`, `Buy_Walkway`,
`Buy_Statue_Walkway`, `Buy_Statue_Throne`, and `Buy_Spikes` from 5; the furniture of the private quarters by
`GetMetaBool("Buy_R_PQ01")` and its kin. Without ints it is no stage. Given ints, the tool reads such a script
again: tests that compare constants with the ints given are decided, a site no path reaches sets nothing, a
site every path passes sets its piece, a site some path passes by is listed as undecided.

```powershell
thcli map "$game\Maps\Tower\Tower.omp" --stage "_S03_Fixed,CS Buyable - OnEnd CS" --ints Buy_Throne=3
thcli map "$game\Maps\Tower\Tower.omp" --stage "_S03_Fixed,CS Buyable - OnEnd CS" --ints Buy_R_PQ01=1
```

With `Buy_Throne=3` the script sets the throne `BLOCK_025` to 3 and nothing else of the bought parts; with
`Buy_R_PQ01=1` it sets `PQ_R1_01` to 0 and `PQ_MISTRESS_CHAMBER_WP` to 1. `--save-slot <slot>` reads the ints
from the meta table of a save slot (`slotN.osg.tzf`, see [saves](saves.md)); a pair of `--ints` wins over the
slot, and a name given twice in `--ints` is refused. The ints are read without a stage too: they decide which
scripts the listing offers.

- A flag reads the int of its name: 0 is false, any other number true. A flag or int whose name is not given
  stays not known, and the sites it decides are undecided.
- The ints are those of every script of a stage alike: a script that writes one does not change what the next
  reads.
- Inside a script a read the script can write before it is not known: `SetMetaInt` or `SetMetaBool` of that
  name or of a name made at run time, a call of a function not known at the call, a global the script gives
  anything but a function of its own (`Alias = SetMetaInt`). A reader the script writes itself
  (`function GetMetaInt(n) ... end`) is no read of the game.
- A function another chunk makes is taken to write nothing; a global given through the table of globals
  (`_G.Alias = SetMetaInt`, `setfenv`) is not followed.
- A script that takes `SetState` as a value (`Alias = SetState`, `local S = SetState`, `pcall(SetState, ...)`)
  may set any piece: each such read is listed among the sites read at run time. None of the 4 890 scripts of
  item 25 of the 37 maps does.
- Where every site of a piece runs on every path, one after the other, the last number stands, as a run leaves
  it; otherwise a piece set to two numbers refuses the script.

Over the 37 maps `GetMetaInt` stands at 804 sites, `SetMetaInt` at 696, `GetMetaBool` at 514.

### A stage in an export and in the window

```powershell
thcli export $game --out "$work\tower" --kind map --search Tower.omp --map-stage "_S03_Fixed,_S03_M01_Lvl1" --map-terrain-texture 0
```

An export writes the pieces in state 0, or with `--map-stage` in the states those scripts give them, laid in
that order; a map that lacks one of them, or holds one that is no stage, fails by its name.
`--map-ints` and `--map-save-slot` give the ints its scripts read; without `--map-stage` nothing reads them and
the run says so on stderr. `--map-structure-state N` puts the pieces no script sets in state N, 0 to 7 (any
other number is refused, exit 1). `--helper-boxes` writes the stand-in where a piece names it, and the entity
table then names it in `drawnModel`. The scene names the scripts of the stage in `extras.stage`.

The window takes the same as switches: `--map-stage "<script>[,<script>]"`, `--map-structure-state <n>`,
`--map-ints` and `--map-save-slot`. On the Map panel the *Stage* list holds the stage scripts by name with the
count of pieces each sets; the checked ones are laid in the order above, and a map state picked checks the
script of its name with a leading `_`. The *Structure state* list offers state 0 and each state in which a
placed piece links a model other than its model of state 0: 11 of the 34 maps that place such pieces show
it (the Tower 0 to 7).

## Cameras and cutscenes

- A camera `(115,0,70,0)` (item 102): a name, a position, a forward and an up vector (the vectors on 1 675).
  1 692 on 29 maps, 274 on the Tower.
- A cutscene `(49,7,70,0)` (item 103, 146): steps that name cameras and a duration. A camera rail
  `(59,7,70,0)` (69): steps that name a camera, its field 50 the whole duration.
- A cutscene body `(83,6,70,0)` (item 120, 248 on 29 maps): an id, a name, its tracks, eighteen hook slots of
  which 30 to 33 are filled (651 hooks, all resolve), on 47 bodies a camera, on 33 a centre entity. A track
  has a description, hook slots and its events; each track holds exactly one `End Point`.

An event has a time (field 20; 1 002 events have none), a label and an order; labels are Windows-1252 as
typed. The event classes:

| class | count | what it holds |
|---|---|---|
| `(92,6,70,0)` Animation | 627 | an animation chunk and the actor |
| `(93,6,70,0)` Face Expression | 226 | a face and a text key, the actor |
| `(94,6,70,0)` Shake | 81 | iterations, frequency, amplitude, relaxation, duration |
| `(95,6,70,0)` FadeIn, `(104,6,70,0)` FadeOut | 215, 241 | a colour, a duration |
| `(96,6,70,0)` Camera Position | 1 916 | a camera of item 102 (1 883 resolve) |
| `(97,6,70,0)` Script | 1 266 | a Lua chunk with its source on 1 210 |
| `(99,6,70,0)` Dialogue | 456 | a text key (451 have a voice file in `Language\ENGLISH`), the actor |
| `(100,6,70,0)` SFX | 326 | a sound chunk, the actor |
| `(106,6,70,0)` End Point | 386 | the time is the length of the track |
| `(110,6,70,0)` Spawn Minion | 150 | a spawn point, the player, a target |
| `(113,6,70,0)` Center | 4 | an entity name |
| `(116,6,70,0)` Video | 25 | a `.bik` file name |

The events of a track are in time order; an event without a time stands at its head; events at one time keep
the order of the file. Bodies and the cutscenes of item 103 do not name each other, and what starts a body is
not in the files.

```powershell
thcli cutscene "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp"
thcli cutscene "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" FATTY --lang english
thcli cutscene "$game\Maps\Tower\Tower.omp" CS2_THRONE2FORGE --source
```

Without a body `cutscene` prints the table of bodies: tracks, events, length, hooks, centre. With a body it
prints its hooks and every track event by event: the camera and where it stands, the line of a dialogue as
text with its key and voice file, the record a sound or an animation plays, the Lua a script event runs
(`--source` prints it whole). The game root is found above the map unless `--root` names it; `--lang` picks the
language of the lines (english, french, german, spanish, italian).

```text
      time  class      label                  what
      1.50  dialogue   Dialogue               CAGED_SLAVE_3: "Get us out of here!"
                                              key D1_SD1_WorkCamp@200@30, voice Language/ENGLISH/D1_SD1_WorkCamp/D1_SD1_WorkCamp@200@30.mp3
      1.60  shake      Shake1                 shakes
     15.00  end        End Point              end of the track
```

The Cutscenes panel of the window plays one track at a time on a clock. What it draws past the files is a
choice of the tool, not a fact of the game: the eye glides from one camera to the next (the game may cut
instead), a line without a voice file lasts 3 s, a shake moves the eye by at most 0.1 unit and lasts 0.5 s when
its duration is not positive. Actors stand still: their paths are not in the files (not proven: the
`MoveCharacterToTarget` calls of script events move them, by the name).

## Lighting, water, sky

- The environment preset `(131,0,0,4)` (210 records in the environment packs, and `Env_Bluecave.env`) holds the
  fog colour, start and end (linear by distance), the ambient light, two directional lights (colour and
  direction), the sun colour, the avatar light, a sky grid of 5 rows x 8 colours (row 0 the horizon, row 4 the
  zenith, a column per 45 degrees of azimuth), the water colour, alpha and specular. A field left out is 0.
  The fields `3020`/`3021` (read as the radii of a zone that stores none), `3039`, `3059`/`3067` and `4301` are
  named by guess; many others are not known. The tool finds the preset of a map in the pack `id >> 22`, then
  in the packs of its resource table; all 37 resolve.
- An environment zone `(0,33,70,0)` (128 on 37 maps) names an influencer template that names a preset (100 of
  the 101 influencer records name one); 93
  carry an inner and an outer radius (fields 63, 64). `map --root` lists them with their presets and radii.
  Scripts enable zones by name.
- A point light `(4,33,70,0)` (3 704 entities) keeps in field 3080 an effect (none, flicker, fade), a falloff
  (quadratic on 3 202, else linear), a colour, an offset upwards and a radius 1 to 31. `map --entities` prints
  them. No light maps are baked (none among the leaves of the environment packs, and a cell keeps no vertex
  colour); not proven: the engine lights each frame.
- The water level is field 36 of the terrain, on 20 maps. The other 17 store none and no file of the
  installation holds one for them; the game probably uses a default of its own (not proven). The tool guesses
  basins on those maps from the paint of the river banks; that is not a fact of the format.

## Scripts in a map

A map keeps Lua in four places: the records of item 25; the chunks of the map itself (items 33, 36, 45, 122,
123, 127); the script events of the cutscene bodies; the conditions of the lines of spawners. Four more blocks
of source alone lie in two cutscene bodies (see [scripts](scripts.md)). Item 36 of the Tower, the post load
script, holds `Destroy("PQ_BLOCKER_01")` behind the flags of the mistresses. In gate 9 (2026-11-21) lines the
tool added to item 36 of the Tower ran when the Tower loaded from a save; when the game runs the other chunks of
the map itself is not known. [scripts](scripts.md) shows how to list, read and decompile them (`thcli script`);
`map --calls` counts what the scripts of item 25 call:

```text
calls      : 253 call sites in 108 scripts, 41 functions, 1 through a field or a local; 28 arrows (2 teleport, 23 move,
 3 spawn, 0 waypoint); ends without position 34, dynamic 0, dead names 12, calls hanging on nothing placed 13, self arrows 0
```

## Export of a map

```powershell
thcli export $game --out "$work\slavecamp" --kind map --search SlaveCamp
```

An export of a map writes below `<out>\Maps\...\map`:

| file | what |
|---|---|
| `<map>.gltf`, `<map>.bin` | the scene: the terrain as one mesh (262 144 vertices, 522 242 triangles), a node per layer, a node per placed entity over its model, each model written once |
| `<map>_terrain.png` | the paint of the terrain baked into one picture, 4096 x 4096 unless `--map-terrain-texture N` (0 for none) |
| `<map>.terrain.json`, `.terrain_cells.png`, `.terrain_cover.png` | the raw cells (tile, flags, side weights, cover variant, one texel per cell), the mask of field 37, the texture set |
| `<map>.map.json`, `<map>.entities.csv` | the entities (the table of `map --csv`), the lighting, the water, the counts of the run |
| `<map>\*.lua` | the scripts as Lua source, with `<name>.stored.lua` beside where the map kept the source |
| the pictures | the textures of the models, as PNG |

The scene is in game space: Y up, +Z forward, the game unit (no metre scale); glTF positions are written as they
are, triangles with their winding turned. An entity that draws nothing gets no node unless `--map-empty-nodes`.
The stand-ins of the editor are placed and flagged. A water level the map does not store is marked as the guess
it is. The stage options (`--map-stage`, `--map-structure-state`, `--map-ints`, `--map-save-slot`) and
`--helper-boxes` are under "A stage in an export and in the window".

## What is not known

- What the flag bits 0, 2 and 3 of a cell, the mask of field 37 and the fields 38, 39, 40 of the terrain mean;
  where the water level of 17 maps comes from.
- What the hook slots mean; what starts a cutscene body; whether the game glides between camera events or cuts;
  whether the tracks of a body play in sequence.
- Entity field 40 (0 or 1 on 608 entities); the fields of spawner lines other than the number, the key, the
  hooks and the condition.
- Many fields of the environment preset; the size of the sun; the height of the five rows of the sky.
- Whether the scale of an entity follows its seed.
- That the game draws nothing for the stand-in, beyond no grey cube seen; that a name alone shows no model;
  that entry 60 is the state a piece starts in.
- What the state of `WALK` changes (its eight entries are empty); what -1 does.
- Which stage script the game runs first, and how it picks it.
- What the game draws for a piece set to a state whose entry links no model (the spawn holes of the Halfling
  Homes in state 2 link nothing at all), and for the bare copy of a piece a script fixes.
