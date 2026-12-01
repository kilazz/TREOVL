# The system pack

`Resources\System.psp` holds the shader programs, shared effects, templates and sound actions, and the tables of
game data in its top items 60 to 91. The tables cover the minions, the detail presets, the camera, the forge,
the campaign, the target priorities and the action slots. This page says what each table holds, which of it is
settled, and how to read and set a field of it with the tool. The pack layout itself is on
[installation](installation.md), records and walks on [records](records.md).

## The pack

`System.psp` is the only pack of version 7, and its pack id is 0: its header carries 0 and its top list has no
item 20. The global id of a record it created is therefore its index alone, `(0 << 22) | index`, and the first
template of the pack is the only record of the game whose global id is 0. Item 19, the next index it hands out,
is 2077.

```powershell
thcli info "$game\Resources\System.psp"
thcli dump "$game\Resources\System.psp" --depth 1 --children 60
```

| item | content |
|---|---|
| 26 | the main list: 77 vertex and 68 pixel programs and 4 include texts (`[SHADERS]VS\`, `PS\`, `IS\`), and a few textures, meshes, models, animations and one material of its own (`[SYSTEM]...`) |
| 23 | 596 particle effects `(52,0,115,0)` (see [effects-actions](effects-actions.md)) |
| 24 | one terrain texture set `(126,0,0,4)`, "Default" |
| 25 | four environment presets `(131,0,0,4)`: "Default Day", "Default Night", "MapEditorFriendly", "Tower_Start" |
| 30 to 36 | templates: items `(55,32,70,0)` such as "Life Force - Brown", spawners such as "Overlord", destructibles, structures, objects |
| 37 | 311 sound actions `(176,0,0,4)` in the editor folder "Controller SFX" |
| 27 | 34 paths of editor libraries `.CLB`; 33 of them name records of other packs (`System Content1/2`, `Overlord - Armor - 01..03`, `Props - MultiPlayer`) |
| 28 | the string table `System.xml`, 307 rows with a key (see [texts](texts.md)) |
| 60 to 91 | the tables of game data, below |

```powershell
thcli shader $game
thcli effect $game
thcli action $game
thcli text "$game\Resources\System.psp"
thcli catalog $game --kind editor
```

The last line lists the terrain texture set and the four environment presets of the pack by their names, each with
`System.psp` beside it.

## The tables

Items 60 and above are not namespaces. Each has a layout of its own: a list of fields, blocks and lists of
records, whose field names come from the property tables of `Overlord.exe` (a table lists the editor properties
of a class in the order of their ids). A field a table leaves out takes the default of its property, 0 for a
number. Present: 60 to 75, 77, 78, 80 to 91; 76 and 79 are absent.

| item | what it holds | settled |
|---|---|---|
| 60 | minion settings: morale, the target priorities of objects, stealth levels | morale and the object sets fact; the rest hypothesis |
| 61 to 64 | four graphics detail presets, lowest to highest | the items fact, the field names hypothesis |
| 65 | camera: field of view and three camera shakes | the shakes fact; the field of view and the order of the shakes hypothesis |
| 66 | 24 float32 scalars from 0 to 50 | not known what they set |
| 67, 72 | an empty list | - |
| 68 | `{40 byte 55, 41 f32 40, 42 f32 0.015, 43 f32 0.14, 44 to 46 two bytes each}` | not known |
| 69 | the forge and the armoury of the tower: prices and string keys | fact as described below |
| 70 | the campaign: domains, sub maps, story variables, corruption titles, hit points and mana, dungeon creatures, buyables, debug commands, the quest list | fact |
| 71 | the target priority sets of the minion colours | fact |
| 73 | `{30 f32 4, 35 f32 3}` | not known |
| 74 | eight packed colours | hypothesis: player or minion colours |
| 75 | five scalars (f32 20, 0.1, 5; i32 0, 0) | not known |
| 77 | three blocks of 9 to 11 float32, two scalars and a block | hypothesis: camera |
| 78 | the action slots: 57 slots, each naming a sound action or an effect | fact |
| 80 | five numbers and a palette of eleven colours with their icons | the palette fact; the numbers hypothesis |
| 81 | `{47 f32 0.15}` and 12 blocks of colours and floats | hypothesis: lighting or auras |
| 82 to 85, 90 | string tables: `System_Quests.xml`, `Tower_GeneralMessages.xml`, `TutorialMessages_Mouse.xml`, `TutorialMessages_Gamepad.xml`, `FE_Credits.xml` | fact |
| 86, 87 | the particle map: the cells of the particle sheet, for PC and for the console build | fact |
| 88 | `{10 size 151, 11 text}`: six lines naming the multiplayer maps, `mpMaps\2P_PartyCrashers.omp` and on | fact |
| 89, 91 | one and three float32 parameters | not known |

## Reading a field: `lab get --walk`

A field of a table is named by a walk: the path of field ids from the top list, or the name the schema gives it.

```powershell
thcli lab schema --class systemTables
thcli lab get "$game\Resources\System.psp" --walk 60/44
thcli lab get "$game\Resources\System.psp" --walk maxMoralePoints
thcli lab get "$game\Resources\System.psp" --walk "70/92/#7/44"
thcli lab get "$game\Resources\System.psp" --walk "70/52/42/#'SlaveCamp - Halfling'/40"
thcli lab get "$game\Resources\System.psp" --walk "70/48:int32"
```

```text
walk       : 70/92/#7/44  buyables/#7/cost
subject    : Banner 07 V 03
field      : cost of towerBuyable (int32, fact)
meaning    : Cost in gold, 10 to 5000, on 44 of the 45; the one without it is the broken starting banner.
value      : 10
```

| step of a walk | meaning |
|---|---|
| `60/44` | field 44 of item 60, by its path |
| `maxMoralePoints` | the same field by the name the schema gives it; a field of a block that occurs at several paths goes by its class (`60/37/20` is `requiredPoints` of `moraleLevel`) |
| `#7` | the record of a list of records whose field 1 (its id) is 7: `70/92/#7/44` is the cost of the buyable with id 7, also `buyables/#7/cost` |
| `#'SlaveCamp - Halfling'` | a record by its name, for a record that carries no id (eight of the 21 sub maps, the debug commands); either quote, single quotes inside a PowerShell line |
| `:int32` | a field the schema does not name, read by the type given (`70/48:int32`, `66/41:float32`) |
| a reference block | named by the field that holds it: `70/92/#7/40` reads its key `40/20`, `SYSTEM_RPK@BUYABLE_MENU_NAME@BANNER_07_V_03` |

A walk names a record by its id or its name, never by its place, so it still finds the record after one is
copied or removed in front of it. The output names the field, the class that defines it, its type and
confidence, its meaning in the schema, and the value as `lab set` takes it back. A colour reads `#RRGGBB`, or
`#AARRGGBB` where the alpha byte is not zero.

## Item 60: minion settings

| field | name | value |
|---|---|---|
| 35 to 43 | Morale Level 1 to 9, each `{20 Required Points, 21 Move Speed Bonus %, 22 Attack Speed Bonus %, 23 Damage Bonus}` (class `moraleLevel`) | points 10, 20, 40, 70, 110, 150, 200, 250, 300; move 10 to 50; attack speed 20 to 100; damage 1 to 9 |
| 44 | Max Morale Points | 400 |
| 45 | Sustain Morale Time | 3 seconds |
| 46, 47 | Morale Reduction at Minion Death, at Avatar Down | 50, 50 |
| 48, 49 | Morale Multiplier at Enemy Dismemberment, at Collapse | 2, 3 |
| 50 | Morale Increase at Beverage | 500 |
| 51 | Target Priorities of objects: `{10 next id 141, 1 -> 34 sets (59,0,70,0)}`, ids 105 to 140 | the objects the minions are sent at: `Rally Flag`, `Wheel`, `Pushable`, `Minion Gate, Brown` and others |
| 54 | f32 15 | Not proven: Minion Search Radius Max (its range is 0 to 40 m) |
| 55, 59 | f32 0.3, f32 10 | not known |
| 65 | `{20 f32 0.25, 23 f32 0.25}` | Not proven: the drown settings, percentage of hit points and move speed |
| 70 to 79, 81 to 85 | fifteen empty blocks | Not proven: Minion Stealth Level 1 to 15, by the order of the properties |
| 80 | f32 3 | Not proven: Follow Fail Guard Time |

```powershell
thcli lab get "$game\Resources\System.psp" --walk "60/37/20"
thcli lab get "$game\Resources\System.psp" --walk "60/51/1/#105/2"
```

## Items 61 to 64: detail presets

Four graphics presets, lowest to highest. The executable lists their properties: soil cover range, shadow fade,
shadows, normal map fade, object and block visibility ranges, bloom, water reflection, sun glare, normal
mapping, distortion, debris detail, anti aliasing, particle detail, texture detail and view distance, the same
set the configuration tool offers under Custom. The values rise with the preset.

| item | content |
|---|---|
| 61 | every effect off (fields 34 to 39 zero bytes), 41 and 42 = 0.3, no shadow field |
| 62 | shadows on (25 = 1), two effect fields off (34, 37), 41 and 42 = 0.6 |
| 63 | everything on, 28 = 40, 40 = 2 |
| 64 | the defaults with shadows on |
| all four | 0 = f32 36, 26 = f32 40, 27 = f32 20, 30 = f32 100, 31 = f32 50 |

Which field is which property is not proven: the schema calls 41 and 42 debris and particle detail and 25 the
shadows as hypotheses, and leaves the others unnamed (class `detailPreset`).

```powershell
thcli lab get "$game\Resources\System.psp" --walk 61/41
```

## Item 65: camera

46 is f32 60 (Not proven: the field of view in degrees). 47 to 49 are three identical camera shakes (class
`cameraShake`): `{20 Iterations (1 to 5) byte 2, 21 Min Frequency 40, 22 Max Frequency 60, 23 Min Amplitude 0.15,
24 Max Amplitude 0.3, 25 Relaxation 0.5, 26 Direction x y z}`. The names and ranges are those of the shake table
of the executable, and the shake event of the cutscenes has the same layout. That 47, 48 and 49 are Tumble,
Collide and Explosion follows the order of the properties and is not proven.

```powershell
thcli lab get "$game\Resources\System.psp" --walk "65/47/21"
```

## Item 69: forge and armoury

Prices per upgrade step: fields 38, 41, 44 = 175, 325, 675; 39, 42, 45 = 300, 575, 1150; 40, 43, 46 = 500, 1000,
2000; counters in 47 to 70; string keys in 71 to 96 and 109 to 111 (`SYSTEM_RPK@ARMORY_DESCRIPTIONS@...`,
`system_rpk@forge@recipe_option`); prices 1500 to 8000 in 97 to 105. The schema names none of these fields, so a
walk gives the type:

```powershell
thcli lab get "$game\Resources\System.psp" --walk "69/38:int32"
```

## Item 70: the campaign

| field | content |
|---|---|
| 52 to 56 | the five story domains; 57 the dungeon, 58 a test domain, 88 the spawning pit. Each `{2 name ("Mellow Hills"), 41 main map (`domain_01\Main Domain\HalflingMain.omp`), 42 sub maps, 44 to 48 the names of gates 0 to 4, 49 the key of the name (`SYSTEM_RPK@DOMAIN_NAMES@D1`), 52 to 56 the keys of the gates, 50 a byte}` (class `campaignDomain`) |
| 89, 90, 95 | three more blocks of the domain shape: 89 and 90 with neither a name nor a map, 95 the tower with the main map `Tower\Tower.omp` |
| a sub map `(94,0,70,0)` | `{1 id, 2 name, 40 .omp path, 43 key (`SYSTEM_RPK@SUB_DOMAIN_NAMES@D1_S1`), 44 byte}` (class `subMap`); a quest names a sub map by its place in list 42; 13 of the 21 carry an id, the others are named by their name |
| 59 | twelve story variables `{1 id, 2 name}`: one `(90,0,70,0)` `META_INT_01` (class `storyInt`) and eleven `(89,0,70,0)` such as `META_BOOL_01`, `GOLDMINE01_GATE01`, `D5_ONEWAY01` (class `storyBool`); not proven: by their names they are the meta int and meta bool classes of the executable, whose description and initial value are absent here, so 0 |
| 84 | 35 corruption titles `(133,0,70,0)` `{1 id, 2 name, 42 Corruption points}`: six `..._GOOD` titles give -2, the other 29 +1 to +15; quest scripts activate them by name, `ActivateCorruptionTitle("PLAYER1", "D1_FOOD_GOOD")` |
| 85, 86 | Default Hit Points and Default Mana, f32 150 each |
| 87 | 34 dungeon enemy types `(167,0,70,0)` `{1 id, 2 name ("Battler Beetle"), 20 Screen Name, 23 Min Spawns 2 to 50, 24 Max Spawns, 25 Entry Point Alias ("DUNGEON_OEP_02"), 26 key}`: the creatures the tower dungeon spawns |
| 92 | 45 tower buyables `(191,0,70,0)`: 1 id (1 to 57), 2 name, 40 and 41 keys of the menu name and description, 42 and 43 Lua scripts, 44 cost in gold 10 to 5000 (on all but `Banner 01 Broken`), 45 an int32 1 on all 45 |
| 98 | 62 debug commands `(199,0,70,0)`: 20 a Lua script, 21 name (`Unlock Tower Heart`); no id |
| 99 | `{10 size 24 706, 11 the quest list}`: a copy of `System_Quests.spf`, 82 quests (see [quests](quests.md)) |

The other leaf fields of item 70 (48 to 51, 61, 62, 73 to 76, 96) have no name. The campaign holds no water
level of any map. 180 of the 207 Lua scripts of the pack sit in item 70 (see [scripts](scripts.md)).

```powershell
thcli lab get "$game\Resources\System.psp" --walk "70/52/2"
thcli lab get "$game\Resources\System.psp" --walk "70/59/#1/2"
thcli lab get "$game\Resources\System.psp" --walk "70/84/#91/42"
thcli lab get "$game\Resources\System.psp" --walk 70/85
thcli lab get "$game\Resources\System.psp" --walk "70/87/#64/23"
thcli lab get "$game\Resources\System.psp" --walk "70/98/#'Unlock Tower Heart'/21"
thcli script "$game\Resources\System.psp" 70/92/1/0
```

## Item 71: target priority sets

`{40 f32 10, 43 byte 0, 45 -> {10 next id 11, 1 -> 7 sets (59,0,70,0)}, 46 f32 10}`. Each set weighs what a
character goes for: 20 to 23 the brown, red, green and blue minions, 26 the Overlord; a field a set leaves out
means never.

| id | name | brown | red | green | blue | 25 | Overlord |
|---|---|---|---|---|---|---|---|
| 4 | Default Target | 1000 | 900 | 800 | 600 | 0 | 700 |
| 5 | Zombies - Overlord, then Minions | 10 | 10 | 10 | 10 | 0 | 100 |
| 6 | Wisp - Minions (BRG) Only | 1 | 1 | 1 | - | 0 | - |
| 7 | Fallen Knight - Minions, then Overlord | 100 | 100 | 100 | 100 | 0 | 10 |
| 8 | Cut Scene Rolling Beast - NPCs Only | - | - | - | - | 1 | - |
| 9 | `<class> - Overlord, then Minions` | 1 | 1 | 1 | 1 | 0 | 50 |
| 10 | `<class> - Overlord Only [Chase]` | - | - | - | - | 0 | 100 |

`<class>` stands for the name of a character class of the game. The chase `(61,64,70,0)` and guard `(1,73,70,0)`
behaviours of a character, in field 112 of its template, name a set by its id in field 32: the Wisp set 6, the
Zombie 5, the Fallen Knight 7, two bosses 9, the Dwarf War Machine 10, the other 24 set 4. No template names set
8, and nothing names a set by its name. Not proven: 25 weighs other characters (it is 1 on the NPC set alone), 32
is a flag, 40 and 46 are distances. Field 24 is on no set.

```powershell
thcli action $game --priorities
thcli lab get "$game\Resources\System.psp" --walk "71/45/1/#4/20"
```

## Item 78: action slots

`{40 i32 5121}` and 69 fields with ids 41 to 115: 57 slots `{20 -> {19 global id, 20 name}}` and twelve numbers.
The id in a slot is the global id of a record of `System.psp`: 54 slots name sound actions of item 37
(`279 Recall Minion`, `300 Set Rally Flag`, `312 Split Horde`, the minion selections, the spell selections,
`1340 Health Warning`, the minion speech), three name effects (41 `Fire_Small_Outside`, 42 and 43 `Cursor`). The
name stored beside the id equals the record on 52 of the 54 actions. Not proven: a slot is an event of the engine,
an interface or controller sound, and its field id the event code; no names of the slots are found in the
executable.

```powershell
thcli action $game --slots
```

## Items 74, 80, 81: colours

80/38 is a palette: eleven colours in fields 40 to 50 (red in the low byte, alpha 255 in the high one) and eleven
references 60 to 70 to the pictures `[ICON_COLOURSMP]IMG\n` `Icon_<colour>.tif` in the same order: black, white,
yellow, orange, pink, red, purple, blue, green, brown, silver. Each colour matches the picture beside it. The other
fields of 80 (`31 byte, 32 i32 1000, 33 i32 15000, 34 i32 1000, 36 i32 7500`) are not known.

74 holds eight colours, red in the low byte: `#FF3737` red, `#00FF00` green, `#FFFF00` yellow three times,
`#666666` grey, `#FF8000` orange twice. Not proven: the colours of the players or the minions. 81 holds
`{47 f32 0.15}` and twelve blocks 48 to 59 of colours and floats, the last nine with only `33 #AAAAAA, 36 -1,
40 -1`; not known what they colour.

```powershell
thcli lab get "$game\Resources\System.psp" --walk "80/38/40"
thcli lab get "$game\Resources\System.psp" --walk 74/41
```

## Items 86, 87: the particle map

`{10 size, 11 data}`: the magic `CPT_` (86) or `CPTX` (87), a zero byte, then cells of 16 bytes, each four float32
(left u, lower v, right u, upper v; v grows downward, with a margin of half a texel). 86 holds 95 cells, 87 holds
88 for the sheet height of the console build. The cells cut the particle sheet `[PARTICLES]TX\0` of
`System Content1.prp` (512 by 1024): 32 small cells of 32 pixels, 56 of 64, 4 of 128, 3 of 256, cell 0 the lower
left small one. The particle types of the effects name their sprite by its cell index. The executable names the
file `Particles.cpt`. The six `textureset*.map` files in the root are damaged copies of item 87, not game data.
`effect` prints the cells an effect uses (see [effects-actions](effects-actions.md)).

```powershell
thcli effect $game Char_Water_Splash
```

## Setting a field

Every field of items 60 to 91 is set by a walk, in a copy of the pack:

```powershell
thcli lab set "$game\Resources\System.psp" --walk "70/92/#7/44" --value 1234 --out "$work\System.psp"
thcli mod recipe Resources/System.psp --game $game --set "walk=70/85 300" --out "$work\mod"
```

A field the schema does not name takes its type in the walk (`70/48:int32`); a reference block takes its key
(`70/92/#7/40` sets `40/20`); a colour `#RRGGBB` keeps the alpha the field holds, `#AARRGGBB` sets it. The
lists of records of the tables are grids in the System tables document of the application: 42 tables (60/51, the
sub maps of the domains, 70/59, 70/84, 70/87, 70/92, 70/98, 70/99/11, 71/45). See
[edit-records](edit-records.md) and [mods](mods.md).

Gate 4 (2026-11-14): the cost of the 44 buyables that carry one was set to 1234 as one batch (88 bytes changed,
the file size kept), and the buy menu of the tower showed 1234. Default Hit Points was set from 150 to 300: the
slot of a new game started with it holds, at two places, a pair of floats 150 and 300, where a slot made with the
original file holds 150 and 150, the bytes around the pair the same; a save loaded later keeps its own pair (see
[saves](saves.md)). The hits themselves were not compared on the screen.

## What is not known

- What items 66, 68, 73, 75, 77, 81, 89 and 91 set. The executable has sections that would fit (characters,
  controls, scanner colours, combat, the follow camera, sound), but no item is tied to a section.
- 60/54, 55, 59; fields 24, 27 and 31 of the 34 object sets in 60/51; fields 25 and 32 of the sets of item 71.
- Field 50 of the domains, field 44 of the sub maps, the domains 89 and 90, the leaves of item 70 named above,
  the twelve numbers of item 78 and the event of each slot, what the colours of item 74 colour.
- The names of the detail preset fields beyond the hypotheses above.
- Which number of the pair in a save slot is the hit points and which the mana.
