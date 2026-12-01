# The scripts

The game's scripts are compiled Lua 5.0 chunks kept inside maps, packs and the quest file. This page says where
each kind lies, how `thcli script` lists, reads and writes them, and what is proven of when the game runs them. The
functions a script calls are the pages [functions](functions.md), [functions-running](functions-running.md) (how a
script runs) and [functions-language](functions-language.md) (what of Lua the game takes); writing a script back is
the page [edit-scripts](edit-scripts.md).

## A chunk and its block

A chunk starts with the bytes `1B 4C 75 61` (`ESC Lua`) and the version byte `0x50`, Lua 5.0. The installation
holds 7 525. A chunk stands in a block of three fields, the same in every place but the loose `.luac` files,
each a chunk alone:

| field | what it holds |
|---|---|
| 21 | the source the editor compiled: an `i32` count of lines, then each line as an `i32` length and its bytes, no NUL, no line feed inside a line |
| 22 | the size of the byte code, `i32` |
| 23 | the byte code, the chunk, which ends exactly where the field ends |

Every block of the 7 505 chunks of the maps, the packs and the quest file keeps its source in field 21. The source
and the string constants are Windows-1252, as the editor wrote them (20 lines of map scripts, one of a pack and one
string constant of `ElfMain` carry the right single quote `0x92`); the tool hands them out as UTF-8 and turns them
back to Windows-1252 when it compiles.

The header of a chunk is 22 bytes, the same in all 7 525: little endian, `int`, `size_t` and an instruction 4
bytes each, the opcode fields 6, 8, 9 and 9 bits, a number 8 bytes, and the test number 31 415 926.53589793. The
tool takes this layout alone and refuses any other. No chunk of the game holds a nested function; together they
hold 163 692 instructions and 57 984 constants (49 014 strings, 8 947 numbers, 23 nil, no boolean).

## Where the scripts lie

| place | chunks | what they are |
|---|---|---|
| a map (37 `.omp`), item 25 | 4 890 | the script records `(149,0,0,4)` of the map, each with a name (field 30/20) and its block in field 30; 107 more records of item 25 are separators of the editor and hold no code |
| a map, items 33, 36, 127 | 85 | the scripts of the map itself: each item is a block with no name, one chunk |
| a map, items 45, 122, 123 | 11 | the same kind, on a few maps (45 on six maps, 122 on `Tower` and `Tower_Spawnpit`, 123 on three) |
| a map, item 120 | 1 210 | the script events of the cutscene bodies `(97,6,70,0)` |
| a pack, a template record | 1 101 | the script of an entity template, in field 39, 92, 94, 115/13, 115/14 or 200 by its class |
| `System.psp` 70/92 | 90 | the buyables of the Tower (banners, rebuild blocks, upgrades), fields 42 and 43 |
| `System.psp` 70/98 | 62 | the debug commands of the campaign, field 20 |
| `System.psp` 70/99 | 28 | the copy of the quest file, field 48 |
| `System_Quests.spf` | 28 | the OnCompleted scripts of the quests, field 48 ([quests](quests.md)) |
| loose `.luac` in `Resources` | 20 | each file one chunk; left there by an extraction, no files of the game, and the tool's list of the installation passes them by |

A map also keeps Lua as source alone, with no byte code: the conditions of the lines a spawner can say (field 49
of the entity, block 20/25 of a line `(8,17,70,0)`), 390 of them over the 37 maps. Four more blocks of source
alone lie in two cutscene bodies (fields 32 and 33 of track 0 of `_00_INTRO` in `HalflingMain.omp`, field 24 of
two dialogue events of `BUYABLE_CS` in `Tower.omp`); the tool does not list them, and what they do is not known.

The maps with the most scripts in item 25 and the items 33, 36 and 127: `HalflingMain` 452, `PaladinMain`
327, `ElfMain` 297, `DwarfMain` 278, `BlueCave` 262, `TrollTemple` 259, `Quarry` 227, `Citadel` 188, `Tower` 161,
`SlaveCamp` 120; `PlayerMap` has none.

What the scripts in `System.psp` do: a buyable calls `GotoCutSceneEvent("..._BOUGHT")` in field 42 and the same
event without the suffix in field 43 (which of the two the game runs when is not known); a debug command sets
meta variables and skills (`SetMetaInt("TOWER@TO_FIRE1", 1)`, `EnableOverlordSkill("PLAYER1", "FIRE", 1)`); the
one named `Return to Tower` calls `ReturnToTower()` alone.

## The list of a file

`thcli script <file>` lists every chunk of a map, a pack, the quest file or a loose `.luac`: its kind, the lines of
its source, the bytes of its code, its name and the selector the other forms take.

```powershell
thcli script "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp"
thcli script "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" --json
thcli script "$game\Resources\Character Beetle.prp"
thcli script "$game\Resources\System.psp"
```

```text
chunks     : 143
  map record           3 lines    328 bytes  c_troll_move
  map chunk            68 lines  1458 bytes  item 36  scripts36
  entity condition     6 lines      no code  SLAVE1 / line 0  21/20/#'_001_PRESENT'/32/#'SLAVE1'/49/#@0/20/25
```

The kinds the list names:

| kind | the chunk | its selector |
|---|---|---|
| `map record` | a record of item 25 | its name, any case, or its number among the records of item 25 that hold a block |
| `map chunk` | item 33, 36, 45, 122, 123 or 127 | `scripts33` ... `scripts127`, the name the schema gives the item (a bare `33` is the number of a record) |
| `cutscene event` | a script event of a cutscene body | the walk `120/#'<body>'/20/#@<track>/34/30/#'<label>'/30` |
| `entity condition` | the condition of a line of a spawner | the walk `21/20/#'<group>'/32/#'<spawner>'/49/#@<line>/20/25` |
| `template` | the script of a template of a pack | the chunk of the record (`[3729]0\1`) or its name |
| `buyable`, `debug command` | a record of `System.psp` 70/92 or 70/98 | the field path (`70/98/1/0`) or the name of the record |
| `quest copy` | a chunk of the copy of the quest file in `System.psp` | its field path (`70/99/11/1/4`) or the name of the quest |
| `chunk` | a chunk of the quest file or of a loose `.luac` | its number in the file, from 0 |

The quest file itself is listed by numbers, without the names of the quests and without the stored sources; the
same 28 chunks in the copy inside `System.psp` are listed with the name of their quest and their stored source.

A walk is the path the form `thcli lab get --walk` follows from the main list of the file to the block: a record on
the way by its name where no sibling carries the same name (`#'BUYABLE_CS'`), by its place where one does (`#@1`,
from 0). The name of a cutscene body is unique in its map for all 1 210 events; a track has a title (field 20) but
no name, and always goes by its place; the label of an event is unique in its track for 904 of the 1 210, the
others go by place. The name of a group is unique for all 390 conditions; a spawner goes by its script name for
318, by place for 72; a line always by its place, the `line <n>` of its name. A walk is found again on the bytes
each time: one by names survives an edit that adds, takes out or reorders siblings; one by places survives an edit
that moves bytes but adds nothing in front of it; a rename leaves a walk by that name behind.

## Reading one

```powershell
thcli script "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" c_open_gate
thcli script "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" c_open_gate --source
thcli script "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" scripts127 --source
thcli script "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp" "21/20/#'_001_PRESENT'/32/#'SLAVE1'/49/#@0/20/25"
thcli script "$game\Maps\Tower\Tower.omp" "120/#'BUYABLE_CS'/20/#@1/34/30/#'Script - Bought Interface SFX'/30" --source
thcli script "$game\Resources\Character Beetle.prp" "Fire Beetle - Baby" --source
thcli script "$game\Resources\System.psp" "Return to Tower" --source
thcli script "$game\Resources\System_Quests.spf" 1 --source
thcli script "$game\Resources\System.psp" D1_GETROSE --source
```

Without `--source` the form prints the byte code listing, instruction by instruction with its line and the
constants, and the stored source under it. With `--source` it prints the source decompiled from the byte code, and
the stored source beside it where the block keeps one. A condition has no byte code: its source is printed, and a
source that is no Lua is said so with the line of the compiler.

```text
script     : c_open_gate
byte code  : 263 bytes, functions 1, instructions 11, constants 6
    0  [7]    GETGLOBAL 0 0         ; SetMetaBool
    1  [7]    LOADK     1 1         ; "D1_SUB1_C_GATE"
```

A record that holds two chunks (a buyable, a template with 115/13 and 115/14) is listed twice, its selector with
`#0` and `#1` behind it. The form that reads takes the selector without the `#<n>` and prints the first chunk; the
form that writes takes the `#<n>`.

The decompiled source is text the Lua 5.0 compiler builds into the same bytes again. One chunk of the
installation is refused: `EVIL_MINIONS_05_B` of `HalflingMain`, whose byte code calls `SetGlobalBoo` with a NUL
where its source has `SetGlobalBool`. `DEBUG` of `Citadel` decompiles, but one call in it carries the line
number -2147483647 and its text does not compile to its bytes. Some scripts call names that are typos of
functions (`TeleportCharacterEntity`, `PatrolGroupToTArget`, `GetTarGetAlias`, `SetGlobalBoo`,
`SetSideRelationShip`): they stand in no name table of `Overlord.exe` and no script defines them; not proven:
that such a call goes to nil in the game ([functions-missing](functions-missing.md)).

The calls in the scripts of item 25 of the 37 maps: 19 662 calls in 4 788 of the 4 890 scripts, 378 globals
read, 224 of them called. The tool reads a call off the byte code without running anything; see
[functions](functions.md).

## Writing one back

```powershell
thcli export $game --out "$work\scripts" --kind script --search "Return to Tower"
thcli script "$game\Resources\System.psp" 70/98/1/0 --source-file "$work\scripts\System.psp\script\Return to Tower.lua" --out "$work\System.psp"
```

The form with `--source-file` compiles the source with Lua 5.0.3 the way the stored chunk was compiled and
writes a copy of the file: the byte code, its size, the lines of the source where the block keeps them, the
offsets of every list above the block and the size of the pack. A condition is compiled to be checked and its
lines alone are written. A source that does not compile, or holds a character Windows-1252 lacks, is refused
with its line; `--out` inside the game is refused. The source file is UTF-8, or Windows-1252 where it is no
UTF-8.

What may be written: a record of item 25, every other chunk of a map by its walk, a template of a pack, a
buyable and a debug command of `System.psp`. Refused: the quest scripts, in the quest file and in its copy in
`System.psp`, since which copy the game reads is not known ([quests](quests.md)); and a loose `.luac`, which is
no file of the game. Every chunk of these places, written again from its own source, gives its file back byte
for byte (the two chunks above with their stored bytes), but the condition `SLAVE1 / line 0` of `SlaveCamp.omp`,
which is no Lua and is refused. The export of a map, a template or a quest file writes each script as a `.lua`
rebuilt from the byte code (`EVIL_MINIONS_05_B`, which the decompiler refuses, as its listing), a
`<name>.stored.lua` beside it where the record kept a source, and with `--script-listing` the listing; the
catalog kind `script` is the 135 records of `System.psp` that hold one (the buyables, the debug commands, the
quest copy). The rest, the window and the steps of a recipe: [edit-scripts](edit-scripts.md).

## What the game proves

- The game runs a chunk the tool compiled (gate 5, 2026-11-16). In `Maps/Tower/Tower.omp` the record `Msg -
  Tower Heart - On` was written from a source that shows another tutorial message (196 bytes of byte code where
  the file has 162, the file 52 bytes longer); at the Tower Heart the game showed "Press SPACE to Forge Items"
  instead of "Press SPACE to activate the Tower Heart", and `Msg - Tower Heart - Off`, written to take it away,
  ran too. The Tower loaded and played as before. Shown for records of item 25; a template and the places of
  `System.psp` are written the same way and were not tried in the game.
- Gate 9 (2026-11-21): lines added at the end of item 36 of the Tower, written by the tool, ran when the Tower
  loaded from a save (they lit the fires of the walkway in a hall still in ruins). The game weighed the
  condition of a line of a spawner from the source the tool wrote (the greeting conditions of the jester of the
  Tower). A first set that asked for tutorial messages from items 33, 36 and 127 and from the condition of line
  4 of the jester, which lies behind the four greeting lines, showed none; not proven: that a message asked for
  while the map loads reaches no screen.

## What is not known

- When the game runs the items 33, 45, 122, 123 and 127. What their own sources say of themselves: 33 "Pre Load
  Script", 36 "Post Load Script" (proven to run on a load from a save, above), 45 "Post ResourcePack Load
  Script" (it calls `LoadResourcePack`), 122 "Title Window Begin Script" (`StartCutScene("TITLE_CS")`), 123 run
  when the title camera sequence is left, 127 "Start Simulation Scripting".
- Which of the two copies of the quest scripts the game reads.
- What the game does with the one condition that is no Lua (`SLAVE1 / line 0` of `SlaveCamp.omp`, "line 1: `=`
  expected near `==`").
- What fields 32 and 33 of a cutscene track and field 24 of a cutscene event do; the schema names them `script32`,
  `script33` and `condition`. Not proven: a condition under which the event plays, two scripts at the start and the
  end of a track.
- Which of the two buyable scripts the game runs when.
