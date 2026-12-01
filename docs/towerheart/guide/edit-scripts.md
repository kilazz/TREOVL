# Editing scripts

How `script --source-file` and the `script=` line of a recipe compile a Lua source into its place in a map or a
pack, what they write, and what the game was seen to run. The game's scripts are Lua 5.0 byte code, most of them
kept beside their source lines; how they are stored and listed is told in [scripts](scripts.md), and what they
may call in [functions](functions.md).

## The places a script is written

| place | chunks in the installation | written |
|---|---|---|
| a script record of a map, item 25 (named by its name) | 4 890 | yes |
| the scripts of the map itself, items 33, 36, 45, 122, 123, 127 (`scripts33` ... `scripts127`) | 96 | yes |
| a script event of a cutscene body, item 120 (by its walk) | 1 210 | yes |
| the condition of a line of a spawner (by its walk), source alone | 390 | yes: compiled to be checked, the source lines alone written |
| a template of a pack (the block of its class) | 1 101 | yes |
| a buyable of the Tower, `System.psp` 70/92 | 90 | yes |
| a debug command, `System.psp` 70/98 | 62 | yes |
| the quest scripts, `System_Quests.spf` and its copy in `System.psp` 70/99 | 28 and 28 | refused: which copy the game reads is not known |
| loose `.luac` files below `Resources` | 20 | refused: no files of the game (an extraction left them), with no list around them |

Every place was checked so: each chunk written again from its own source gives its file back byte for byte (the
6 171 chunks of the records of maps and packs, two of them with their stored byte code, which their texts do not
compile to: `EVIL_MINIONS_05_B` of `HalflingMain.omp` and `DEBUG` of `Citadel.omp`; 1 695 of the 1 696 chunks
outside item 25 of the maps, the one left, `SLAVE1 / line 0` of `SlaveCamp.omp`, being no Lua and refused).

## Naming a script

`thcli script <file>` lists every chunk of a map or a pack with its kind and the selector the other forms take;
`thcli script <file> <name>` shows one, its byte code listing and its source:

```powershell
thcli script "$game\Maps\Tower\Tower.omp" "Msg - Tower Heart - On"
thcli script "$game\Maps\Tower\Tower.omp" scripts36
thcli script "$game\Maps\Tower\Tower.omp" "21/20/#'BASE'/32/#'JESTER_MINION'/49/#@4/20/25"
```

| selector | names |
|---|---|
| the name of the record, or its number among the script records of item 25 | a script of item 25 of a map |
| `scripts33`, `scripts36`, `scripts45`, `scripts122`, `scripts123`, `scripts127` | the chunk that is that item of the map (a bare `33` is the record numbered 33) |
| `120/#'<body>'/20/#@<track>/34/30/#'<label>'/30` | a script event of a cutscene body |
| `21/20/#'<group>'/32/#'<spawner>'/49/#@<line>/20/25` | the condition of a line of a spawner |
| the chunk or the name of a record of a pack; `70/92/1/0`, a field path of a campaign record | a template, a buyable, a debug command |
| `#<n>` behind the name | one chunk of a record that holds several |

A walk is resolved on the bytes each time, so it survives an edit that moves the record.

## A script compiled into a copy: `script <file> <name> --source-file`

```text
thcli script <file> <name> --source-file <file.lua> --out <copy> [--json]
```

The source is a text file you write: UTF-8, or Windows-1252 when it is not UTF-8. The tool compiles it with Lua
5.0.3 the way the stored chunk was compiled, and writes into a copy of the file the byte code, its size and,
where the block keeps it, the source lines; every list above the block is laid out again. A condition is
compiled to be checked and its source alone written. A compile error is refused with the line of the compiler
("line 1: `=' expected near `=='"), and so are a character Windows-1252 lacks and a quest script.

A change of a script of the Tower: write a file `heart.lua` below `$work` holding `DisplayTutorialMsg("PLAYER1",
574619668, 0)`, then

```text
thcli script "$game\Maps\Tower\Tower.omp" "Msg - Tower Heart - On" --source-file "$work\heart.lua" --out "$work\Tower.omp"
```

The source of a script of a pack can be taken out by the export and written back; the copy is the pack byte for
byte, and a changed file changes the script:

```powershell
thcli export $game --out "$work\scripts" --kind script --search "Unlock Tower Heart"
thcli script "$game\Resources\System.psp" "Unlock Tower Heart" --source-file "$work\scripts\System.psp\script\Unlock Tower Heart.stored.lua" --out "$work\System.script.psp"
```

The export writes two files a script: `<name>.lua`, decompiled from the byte code, and `<name>.stored.lua`, the
source the record keeps. The command prints the old and the new size of the byte code, the fields it recomputed
(the size 22 and the lines 21 of the block) and what it read back from the copy.

**Seen in the game:**

- Gate 5 (2026-11-16): in `Tower.omp` the record `Msg - Tower Heart - On` written from the source `local gate =
  5` and `DisplayTutorialMsg("PLAYER1", 574619668, 0)` (196 bytes of byte code where the file has 162, the file
  52 bytes longer), and `Msg - Tower Heart - Off` written to close the same message. On a save with the Tower
  Heart back in the Tower, the Heart showed "Press SPACE to Forge Items" (the text of message 574619668) where
  the installed file shows "Press SPACE to activate the Tower Heart"; the message went away when the Overlord
  stepped back and came again when he came near; the Tower loaded and played as before.
- Gate 9 (2026-11-21): six lines added at the end of item 36 of the Tower (`Enable("WALKWAY_FIRE_01")` to `06`)
  and a message put before the test of the four greeting conditions of the jester. On a save, the fires of the
  walkway burned in a hall still in ruins (the map lights them only once the statues of the walkway are bought),
  so item 36, the post load script, runs when the Tower loads from a save; and "Press TAB to view your Quests
  and Status" stood on the screen while the jester greeted, so the game weighs the condition of a line from the
  source the tool wrote. A first set that asked for messages from items 33, 36 and 127 showed none; not proven:
  that a message asked for while the map loads reaches no screen.

**Not played in the game:** a template of a pack, a buyable and a debug command of `System.psp`, a script event
of a cutscene, the items 33, 45, 122, 123 and 127 of a map. Not proven: item 33 is the pre load script and item
127 the start simulation script, as their own lines say.

## In a recipe

The line `script=<name> @<file.lua>` of `mod recipe --set` compiles the file into the script; `script=<name>
<source>` takes the rest of the line as the source. The name is one word of the line: a name without spaces, a
number of item 25, a field path, or a walk whose quoted `#'...'` steps may hold spaces. The recipe keeps the
selector and the whole source text, so a replay compiles it again ([mods](mods.md)).

`thcli script "$game\Resources\System.psp"` lists the selector of `Unlock Tower Heart`, `70/98/1/2`:

```powershell
thcli script "$game\Resources\System.psp"
thcli mod recipe Resources/System.psp --game $game --set "script=70/98/1/2 @$work\scripts\System.psp\script\Unlock Tower Heart.stored.lua" --out "$work\mod-script"
```

## What is settled and what is not

- Settled: the game runs a chunk the tool compiled into a script record of a map (gate 5) and into item 36 (gate
  9), and weighs a condition whose source the tool wrote (gate 9).
- Not known: which event runs the items 33, 45, 122, 123 and 127; when the game compiles a condition; whether
  the game reads the quest scripts from `System_Quests.spf` or from the copy in `System.psp`.
