# Command line

`thcli <command> ...` reads files and prints what it finds; nothing it does writes to the game folder.
The examples below use `$game` for the installation folder and `$pack` for one resource pack:

```powershell
$game = "D:\Games\Overlord"
$pack = "$game\Resources\Character Beetle.prp"
$map  = "$game\Maps\domain_01\Sub 01 - Slave Camp\SlaveCamp.omp"
$domain = "$game\Maps\domain_01\Main Domain\HalflingMain.omp"
$tower = "$game\Maps\Tower\Tower.omp"
```

The index of the templates of every pack, which `map --root`, `map --stage`, `lab` and an export of a map
need and a cold pass builds from every pack, is kept between runs in the temporary folder of the user:
`th_cli\templates.bin` for the commands, `th_export\templates.bin` for an export (about 1 MB each, checked
against the size and the time of every pack and built again when one changed). The temporary folder is the
one `TMP` names, so `$env:TMP = "D:\Cache"` in front of a run puts them there; deleting them costs one cold
pass. `--cache <dir>` of `catalog`, `export` and `lab stats` keeps the catalog of the installation in a
folder of its own.

A record of a pack is named by its chunk key, `[NAMESPACE]KIND\index`, shown in the *Chunk* column of
the asset browser and printed by `catalog`. `thcli help` lists every form of every command (see below);
the output here is cut to its first lines.

## Help, the manifest and the exit codes

`thcli help` prints every form of every command, the usage on the left and what it does on the right.
`thcli help <command>` (`thcli help lab set` for a subcommand of `lab` or `mod`), or `thcli <command> ...
--help`, prints that command alone, then the arguments and options of each form one per line: the kind of
the value, whether it is required, and what the command writes.

Each command is described once, as data, and the help, the parser and the manifest are made from that
description. An option a command does not take is refused, as is an argument more than its forms take and
a value that should be a number and is not one:

```
error: info takes no option --depth; thcli help info lists what it takes
usage: thcli info <file> [--json]
```

A line runs when it fits a form of its command: the count of its arguments lies between the required ones
and all of them, it gives no option the form does not list (the common options aside), every option the form
requires, and exactly one option of each group of the form (`--value` or `--value-file`). A line that fits no
form is refused with the reason of the form nearest it: what that form needs and the line does not give, what
the line gives and that form does not take. The nearest form is the one that leaves the fewest of the line's
arguments and options untaken, then the one that misses the fewest of what it needs; forms that tie are all
named, and a command of several forms names the form:

```
error: lab copy needs --entity (form lab.copy.entity)
usage: thcli lab copy <root> <map.omp> --entity <id|name> [--position <x,y,z>] [--id <id>] [--keep-name] --out <copy>
       thcli lab copy <root> <file>|<chunk> [--chunk <chunk>] [--id <id>] --out <copy>
```

The two forms of `text` both take one path, a game root or a file of one; a line fits both, and the command
tells them apart by what the path is.

A token that starts with two dashes is never the value of the option in front of it: `--root --json` and
`--depth --children 3` give `--root` and `--depth` no value and are refused with exit 2 and the usage. A value
that starts with two dashes goes with `=` (`--value=--json`); one that starts with one dash stands as it is
(`--value -1`, `--i32 -5`).

Every command ends with one of three exit codes:

| code | meaning |
|---|---|
| 0 | the command did what it was asked |
| 1 | the command ran and failed: a file it could not read or write, a name it could not find, data it refused, an asset an export could not write; or the tool found a fault in itself (`error: internal`) |
| 2 | a wrong call, refused before the command writes anything: an unknown command, subcommand or option, an option the command does not take, more arguments than it takes, a number that is not one, a line that fits no form of the command (an argument or an option the form needs and the line does not give, an option of another form, two options of a group); the reason and the usage of the command go to stderr, nothing to stdout |

A line that holds `--json` gets exactly one JSON document on stdout whatever happens, printed once the outcome
is known: the document of the command, or an error document; stderr keeps its text and the exit codes stay.

```
{
  "error": {
    "kind": "usage",
    "message": "lab copy needs --entity (form lab.copy.entity)",
    "form": "lab.copy.entity",
    "usage": [
      "thcli lab copy <root> <map.omp> --entity <id|name> [--position <x,y,z>] [--id <id>] [--keep-name] --out <copy>",
      "thcli lab copy <root> <file>|<chunk> [--chunk <chunk>] [--id <id>] --out <copy>"
    ]
  }
}
```

`kind` is `usage` for a wrong call (exit 2: a line that fits no form, an unknown command or subcommand, a
refusal of the parser), `failed` for a command that ran and failed (exit 1) and `internal` for a fault of the
tool (exit 1); `message` is the text stderr prints behind `error:` (for an unknown command its line). A wrong
call adds `form`, the id of the form nearest the line (null when the line names no command or subcommand or the
parser refused it), and `usage`, the usage of each form of the command (none for an unknown command). A run that
ends with a code other than 0 always carries `error`, and stderr carries the same message behind `error:`, with
`--json` or without. A command that fails with a result of its own keeps the result beside `error` in the one
document: `export` its report when an asset could not be written (the message says how many), `lab rewrite`
its members when the copy is not the image it is compared with (the message says where it differs).

`thcli help --json` prints the manifest, one JSON document from which a script or a program that drives the
tool learns the commands; `thcli help <command> [<subcommand>] --json` (or `--help --json` behind the
command) prints the part of one command, equal to its place in the whole. The members, which stay:

- `tool` (`"thcli"`), `version`, and `contract`: a number that goes up whenever the command line or an
  output changes in a way a program that drives the tool would notice;
- `exitCodes`: `code` and `meaning` of 0, 1 and 2;
- `kinds`: `name` and `meaning` of each kind of value;
- `commonOptions`: the options every command takes, each as an option below;
- `commands`: each with `name`, `summary`, `forms` and `subcommands` (those of `lab` and `mod`, with the
  same members; a command with subcommands has no forms of its own).

A form has `id` (stable: `lab.set.walk`), `usage` (one line), `description`, `arguments`, `options`, `json`
(whether it takes `--json`: every form does but those of `serve`, whose stdout carries the messages of the
protocol), `writes` (whether it writes a file or a folder) and `written` (the arguments and
options that name what it writes, as the usage spells them: `<out.tga>`, `--out`). An argument has `name`,
`spelling` (as the usage spells it), `kind`, `required` and `meaning`, in the order the command takes them.
An option has `name` (without the dashes), `kind`, `placeholder` (its value as the usage spells it, empty for
a flag), `choices` (the values of a choice), `required`, `repeatable`, `group` (the options of a form of which
exactly one is given share a group, empty for the others) and `meaning`.

The kinds: `flag` (an option without a value), `game-root` (the folder of an installation, read only), `file`
(a file the command reads), `file-or-root` (a file, or a game root that stands for a file of it), `folder` (a
folder the command reads files under, the `--read` of `serve`), `file-chunk` (a file the command reads and a
chunk in it, `<file>|<chunk>`: the record of `lab`, `texture --from`), `cache` (a folder the command keeps an
index in and writes it to when it is stale), `out-file` and `out-folder` (what the command writes), `number` (a
whole number: decimal, or hexadecimal behind `0x`, with a sign in front if any; a leading zero does not make it
octal, `010` is ten and `08` eight), `text` and `choice`. Every value of the kind
`number` is read by that one rule; an option that takes a range (`--seed` 0 to 255, `--id` above zero) says so
when the value lies outside it.

A form whose `writes` is true writes on every run that ends with 0, and one whose `writes` is false never
writes: `map` writes its CSV in the form `map.csv`, `texture` its picture in the form `texture.tga`. Two
things stay as they are and say so in their meaning: `export --dry-run` writes no export, and a `cache` folder
is written whenever its index is stale, by any form.

## Look at the installation

```powershell
thcli scan $game                          # content files by kind
thcli catalog $game --kind sound --search beetdeath   # the asset catalog, filtered
thcli info $pack                          # header and records of a pack, a map or a media file
thcli info "$game\lightset2.dta"          # a pack of the console build, unpacked on the fly
thcli dump $pack --depth 1                # structure tree of any list based file
```

```
2450 content files under <game root>
  resource pack: 192 files, 3 248 634 887 bytes
  map: 37 files, 58 909 743 bytes
```

```
sound  beetdeath01  [FIRE_BEETLE]SFX\10  Character Beetle.prp
sound  beetdeath02  [FIRE_BEETLE]SFX\11  Character Beetle.prp
```

```
lightset2.dta: packed resource pack (1 094 bytes)
  packed     : 1 026 bytes of LZX in blocks of 1 024, 2 009 bytes unpacked
  console    : item 5555 - the values inside the lists are big endian
  title      : CS_gates
```

`scan --json` gives `root`, `files` (their count) and `kinds` (each `kind` with its `files` and `bytes`), with
`--list` also `list`, each file with its `kind`, `bytes` and `path`. `dump --json` gives `file`, `offset`, `end`
and `tree`; `lab tree --json` the file or the record (`file`, `chunk`, `name`, `offset`, `size`, a record also
`class` and `fields`) and `tree`. A node of the tree has `id`, `offset`, `size`, `type` (`list`, `record`,
`string`, `int32`, `floats` or `raw`), `name` (as the schema names it, empty where it does not), a leaf its
`value` as the text shows it, a list or a record its `entries` and a record its `class`, then `children` and
`cut`, whether `--depth` or `--children` left nodes below it out; the tree is cut where the text is. The
markdown table of `lab schema --class <c> --markdown` is a form of its own (`lab.schema.markdown`, both options
required); with `--json` its document holds `class` and the table as one string, `markdown`.

Seven loose files in the root of the installation (`lightset1.dta` to `lightset6.dta` and `diffuse1.clr`)
are packs of the console build written through its compressor. Every command that takes a pack, and the
Format Lab, reads them as the pack inside.

## Models, pictures, sound, video

```powershell
thcli model $pack "[FIRE_BEETLE]OBJ\10"        # skeleton, mesh slots, animations
thcli texture $pack "[FIRE_BEETLE]TX\9" out.tga # size, mips, faces; with a file name, the picture
thcli texture $pack "[FIRE_BEETLE]TX\0" --picture brick.png --out Beetle.prp   # the picture replaced in a copy
thcli texture $pack "[FIRE_BEETLE]TX\0" --from "$game\Resources\Props Elf.prp|[ELF_PROPS]TX\0" --out Beetle.prp
thcli texture $pack "[FIRE_BEETLE]TX\0" --picture brick.png --picture-size --format dxt5 --out Beetle.prp
thcli texture $pack "[FIRE_BEETLE]TX\0" --add Brick.dds --picture brick.png --out Beetle.prp  # a texture added
thcli material $pack "[FIRE_BEETLE]MAT\0"     # the slots of a material and the textures they name
thcli material $pack "[FIRE_BEETLE]MAT\0" --slot colour --texture "[FIRE_BEETLE]TX\2" --out Beetle.prp
thcli sound $pack "[FIRE_BEETLE]SFX\10"        # codec, rate, channels, frames, loop
thcli video "$game\Video\Attract.bik"          # size, frame rate, frames, audio track
thcli video "$game\Video\Attract.bik" --frame 100 frame.tga   # one decoded frame
```

```
model      : Green_Beetle  ([FIRE_BEETLE]OBJ\10)
skeleton   : 43 bones, roots Root, skinned
meshes     : 2
animations : 1
  [FIRE_BEETLE]ANIM\1  Run  13 frames, 39 tracks at 15.000150 fps
```

```
sound      : beetdeath01  ([FIRE_BEETLE]SFX\10)
container  : wav
codec      : IMA ADPCM 4 bit
rate       : 48000 Hz
```

`extract` writes the bytes of a record as the pack stores them, which is the way to hand one record
to another program:

```powershell
thcli extract $pack "[FIRE_BEETLE]SFX\10" beetdeath01.bin
thcli extract $pack --all raw\                 # every main list record
```

## Maps and cutscenes

```powershell
thcli map $map                                 # terrain, camera, environment, resources, scripts, map states,
                                               # the scripts a stage can be made of, in the order laid
thcli map $map --entities --root $game --csv entities.csv   # the placed objects, named from their templates
thcli map $domain --root $game                 # with the root: the environment zones, their presets and radii
thcli map $map --calls                         # the calls of its scripts and the arrows they draw
thcli map $tower --entities --root $game --stage "_S03_Fixed,_S03_M01_Lvl1"   # at a stage of the story
thcli map $tower --stage "_S03_Fixed,CS Buyable - OnEnd CS" --ints Buy_Throne=3   # with the meta ints it reads
                                               # (--save-slot <slot> reads them from a save slot of a profile)
thcli cutscene $map                            # the cutscene bodies of the map
thcli cutscene $map FATTY --root $game --lang English       # one scene, event by event, lines as text
```

The meta ints of `--ints` and `--save-slot` are those of every script of the stage alike: a script that writes one
does not change what the next script of the stage reads. A slot keeps the flags of `GetMetaBool` in the same table, so
an int given decides the flag of its name too: 0 is false, any other number true (`--ints Buy_R_PQ01=1` buys the
botanical garden of the private quarters); a flag whose name is not given stays not known, and its sites are listed
as undecided. Inside a script a read the script can write before it
(`SetMetaInt` or `SetMetaBool` of that name, of a name made at run time, or a call of a function not known at the
call, a global the script itself gives anything but a function it makes, as `Alias = SetMetaInt`) is not known, and
the sites it decides are listed as undecided; a function the script makes itself writes what its body writes; a
function the script does not make, a global another chunk makes, is taken to write nothing, and a global given
through the table of globals (`_G.Alias = SetMetaInt`, `setfenv`) is not followed. A script that takes `SetState` as a
value (`Alias = SetState`, `local S = SetState`, `pcall(SetState, ...)`) may set any piece anywhere: each such read is
listed among the sites read at run time (`SetState taken as a value, which may set any piece`, with the pieces the script lays), and no piece of that script is laid as the
last of two numbers; one reached through `_G` or `setfenv` is not seen.

```
map        : SlaveCamp  (D1_SUB1_MAP1)
size       : 512 x 512  terrain 512 x 512  water level 16
environment: Environment Halfling - WorkCamp (id 159383553, pack 38)
states     : 3 map states, start DEFAULT, music Halfling_Tunnel_Dimly_lit.mp3
  Default  30 layers: 0 on, 6 off, 24 as they are
  SubConquered  29 layers: 4 on, 0 off, 25 as they are
```

```
zones      : 16 environment zones (16 of 16 entities with a template of the resource table), 6 presets (16 found); 7 with radii of their own, 9 take the Range Start/End of their preset; outer radius 30..80
  33557637  BASE  -  Env Halfling Red -> Halfling Surface Red  range 40..60 (preset)
  33555560  BASE  -  Env Halfling  Elf entrance -> Halfling Elf Entrance  range 10..30
```

```
  name                     tracks  events  length     hooks  centre
  CS1_START                1       5       6.00 s     3      -
  FATTY                    1       35      15.00 s    2      -
```

## Scripts and text

```powershell
thcli script $map                              # every chunk of the map: its kind, lines, bytes and selector
thcli script $map c_open_gate --source         # Lua 5.0 source decompiled from the byte code
thcli script $map c_open_gate                  # the byte code listing, with the stored source under it
thcli script $map c_open_gate --source-file gate.lua --out SlaveCamp.omp   # the script compiled into a copy
thcli script $tower scripts36                  # a script of the map itself, item 36, by its selector
thcli script $tower "21/20/#'BASE'/32/#'JESTER_MINION'/49/#@4/20/25" --source-file c.lua --out Tower.omp
thcli text $game --search troll --lang English # string tables: TAG@SCENE ID@TEXT ID and the text
thcli quests $game --lang English              # the quest records with their strings resolved
thcli quests $game --links                     # what ties the quests: who enables, completes, counts and reads each
```

A map keeps Lua in four places: the records of item 25, named by their name (or their number where another
record carries the name); the scripts of the map itself, the items 33, 36, 45, 122, 123 and 127 (their sources
call themselves the pre load, post load, resource pack load, title and start simulation scripts); the script
events of the cutscene bodies; and the conditions of the lines a spawner can say, which keep their source alone
and no byte code. The last three are named by the walk from the main list to their block, the way `thcli lab get
--walk` follows it: a record on the way by its name where no sibling carries it and by its place where one does
(`scripts36`, `120/#'BUYABLE_CS'/20/#@1/34/30/#'Script - Bought Interface SFX'/30`). The listing prints that
selector, every form takes it, and a write goes through the edit session as any step: a condition is compiled
to be checked and its lines alone written, and a text that is no Lua is refused with the line of the compiler. A
number names a record of item 25 and nothing else.

Nothing in a quest record says what follows what: a quest is enabled, completed, counted and read by the calls
of nine functions of the script API (`SetQuestEnabled`, `SetQuestCompleted`, `SetQuestCompletedEvil`,
`SetQuestCompletedSilent`, `IncreaseQuestCounter` and the four that read). `--links` reads those calls off the
byte code of every chunk of the installation and lists them per quest: the function, the file, where the chunk
lies (a script of a map, a template of a pack, the OnCompleted chunk of a quest, a chunk of a map named by its
walk) and the line, then every call of the quest's own OnCompleted chunk. A map also keeps Lua as source alone, with
no byte code beside it: the condition of a line a spawner can say (`return GetQuestCompleted("TOWER_WIZARD2")`).
Those are compiled first and read the same way, as the place `entity condition` named by the spawner and the
line (`JESTER_MINION / line 12`); a text that does not compile is named in the totals and not read. The totals
follow: the sites by function and by place, the names no record carries, the sources that are no Lua, the quests
no site enables, completes or reads. No script is run and no flow of control is followed, so a site says that a
chunk makes the call, never under which condition. With `--json` the document holds `quests` (each with
`enabledBy`, `completedBy`, `countedBy`, `readBy` as indices into `sites`, `chunk` and `completion`), `chunks`
(each with `selector`, what `thcli script` takes, and `entity`, the id of the spawner of a condition, null
elsewhere), `sites`, `edges` and `totals` (with `notCompiled`).

```
9    D1_WORLDSTONE            Mellow Hills
     enabled by    SetQuestEnabled          Maps/Tower/Tower.omp  map script CS Intro - OnEnd - D1_WORLDSTONE  line 2
     completed by  SetQuestCompleted        Maps/domain_01/Main Domain/HalflingMain.omp  map script TUT_Worldstone_Oncommit  line 2
```

```
D1_SD1_WorkCamp@200@20     That Troll ate my brother!
```

## The system pack and the interface

```powershell
thcli shader $game                             # vertex and pixel programs, one line each
thcli shader $game Metal --disasm              # one program, instruction by instruction
thcli effect $game Char_Water_Splash           # particle effect: types, events, sprite cells
thcli action $game Overlord_Hit                # sound action: its events and the sound each plays
thcli layout $game                             # the windows of Interface.prp and the copy of each the game reads
thcli layout $game AnnounceWin                 # interface window: tree of controls where the game places them
thcli layout "$game\Resources\Interface Patch.prp" Options --json   # the same as JSON: each control with its walk, its
                                               # place in its parent and on the screen, and per picture whether it is drawn
```

```
[SHADERS]VS\0   Metal   vs_2_0  1736 bytes   82 instructions   6 constants   0 samplers  VS\Metal.fva
```

Every control of a window carries its `walk` in that JSON, the path `lab get` and `lab set` follow from the
top list of the pack: `39/21/#"Options"/1/30/#"OptionsPnl"/20/#"BackBtn"` names the window by its name, then
each control on the way down (`20` the contents of a control, `61` the pages of a tab control, `68` the scroll
bar of a memo or a list box). A name another record of the same list carries goes by its place instead,
`#@1` the second record (`Line_Top` twice in a column, `P2MultiPlayerScore` twice in the patch pack). A name
takes either quote, `#'Options'` as well, which a PowerShell line keeps inside double quotes.

## Export

```powershell
thcli export $game --out out --kind model --search Green_Beetle           # glTF with textures
thcli export $game --out out --kind texture --search Green_Beetle_Color --texture-format png
thcli export $game --out out --kind sound --search beetdeath01 --audio-format wav
thcli export $game --out out --kind map --search SlaveCamp                # scene, entities, scripts
thcli export $game --out out --text-only                                  # every string table and quest
thcli export $game --out out --kind model --dry-run                       # print the plan, write nothing
```

```
1 assets: 1 ok, 0 failed, 0 skipped
5 files, 1 481 750 bytes
report: out/report.json
```

## Format Lab on the command line

The Format Lab reads a record by `<file>|<chunk>` under the game root; a script record of the system pack
goes by the key the catalog gives it, `Resources/System.psp|script:70/92/1/0`, which `lab tree`, `lab hex`,
`lab diff` and `lab find` take and `lab set`, `lab copy` and `lab remove` refuse (a walk reaches its fields).
These commands print what the Format Lab window shows:

```powershell
$key = "Resources/Character Beetle.prp|[FIRE_BEETLE]OBJ\10"
thcli lab tree $game $key                      # structure of one record
thcli lab hex $game $key                       # hex dump with the field starts marked
thcli lab stats $game --class model            # every record of a class, field by field
thcli lab unknown $game --class mesh           # only the fields the schema does not name yet
thcli lab diff $game $key "Resources/Character Beetle.prp|[FIRE_BEETLE]OBJ\5"   # two records
thcli lab find $pack --text beet_hop01 --limit 3   # offsets of a value
thcli lab schema --class model                 # the known fields of a class; needs no game
thcli lab schema --class model --markdown      # the same as the field table of a format note
thcli lab rewrite $pack --out copy.prp         # the file written back from the parsed lists, byte for byte
thcli lab set $game $key --field 21 --value Bug --out copy.prp   # one field changed in a copy of the file
thcli lab set $game Maps/Tower/Tower.omp --entity 33554756 --field position --value "308.5,168.08,255.35" --out copy.omp
thcli lab set $pack --walk 28/12 --value-file sheet.xml --out copy.prp   # a field of the top list, from a file
thcli lab set "$game\Resources\System_Quests.spf" --walk "1/#27/50" --value 12 --out copy.spf   # a field of a record by its id, put in when the record lacks it
thcli lab set "$game\Resources\Interface.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/left" --value 300 --out copy.prp   # a control of a window by its walk
thcli lab copy $game Maps/Tower/Tower.omp --entity 33554756 --position "306.54,168.08,255.35" --out copy.omp   # a copy of an entity
thcli lab copy $game "Resources/Env Halfling.prp|[2196]0\0" --out copy.prp   # a copy of a record of a pack
thcli lab remove $game Maps/Tower/Tower.omp --entity PILLAR_BASE --out copy.omp   # an entity taken out
thcli lab add $game Maps/Tower/Tower.omp --template "Forge Torch" --position "310.5,168,262" --out copy.omp   # a new entity
thcli lab set "$game\Language\D1_MAIN.8ld" --text D1_MAIN@100@10 --language english --value "Hello" --out D1_MAIN.8ld   # a string
thcli text D1_MAIN.8ld --key D1_MAIN@100@10      # the tables of one file read back, a copy among them
```

`lab set` finds the field by the path or the name the schema gives it and reads the value by the
schema type: a number, a vector as numbers separated by commas, a string (written in Windows-1252, or
UTF-8 in the string tables of item 28), bytes as hex. Every list above the field is laid out again,
the length in front of a string and the size field 28/11 of a string table follow the new text, and
the other counts and sizes the game keeps beside a field are left as stored, which the command says
when it applies. It writes a copy and refuses a path inside the game folder; the copy is carried into
the game by hand, after a backup of the original.

An empty value for key 20 of a block that holds it alone, or keys 20 and 21 alone, takes the whole block
out in any file: `lab set <file> --walk <record>/<field>/20 --value ""` leaves the field at the zero byte the
game writes where a property is not set (a reference of a control of a window keeps no picture), the name
in 21 going with it.

`lab copy` puts a copy of an entity at the end of the list of its group with the next free id of the map
(one above the highest id of its records), the position given (the navigation cell follows it) and no
script name unless `--keep-name` asks for it; a copy of a record of a pack takes the next chunk index of
its namespace and kind and the next global id of item 19, which goes up by one. `lab remove` takes an
entity or a record out of its list; what refers to an entity by id or by name is listed and left as it is.
Both write a copy of the file, as `lab set` does.

`lab add` puts a new entity from a template (by its global id or its name) at the end of the list of a group
(`BASE` unless `--group` names one). The record is built from what the entities of the game carry: the class
bytes from the template's class, the fields every entity of that class carries with the values most of them
hold, and the id, template, position, navigation cell and rotation (`--rotation yaw,pitch,roll` in degrees,
no turn otherwise) from the command line; `--seed` adds the seed byte where the family stores one. A spawner,
a logic entity, a point light and a few rare classes are refused, since every one of them carries a field
nothing in the request fills. `lab set` on a field the record lacks puts it in at the place the records of
its class store it, and says so. A structure piece is turned by its quarter turns, field 61: a rotation set on
one that carries no field 21 is written there ("written as : field 61"), one that carries it gets both, and
a turn that is no whole quarter turn about y is refused.

`thcli mod recipe <file> --game $game --set "<locator> <field> <value>" ... --out mod` makes several
edits of one file in one go (the locator `record=<chunk>`, `entity=<id>` or `walk=<field path>`, where a
step `#<id>` names a record of a list of records by its id and `#'<name>'` one that carries no id by its name,
`walk=70/92/#7/44 1234`, and `:<type>` types a field the schema does not name, `walk=70/48:int32 5`; a value
`@<path>` read from a file; a line `copy entity=<id> [position=<x,y,z>] [id=<id>] [keep-name]`, `copy
record=<chunk> [chunk=<chunk>] [id=<id>]`, `remove entity=<id>` or `remove record=<chunk>` copies or removes
a record, `add template=<global id> position=<x,y,z> [group=<name>] [id=<id>] [rotation=<x,y,z,w>] [seed=<n>]`
adds an entity, `text=<key> <language> <text>` sets a string of the table of a pack or a `Language/*.8ld`
file, the rest of the line after the language being the text, `script=<name> @<file.lua>` compiles a script
into its record, `texture=<chunk> @<picture>` or `texture=<chunk> <pack below the game root>|<chunk>` replaces
the picture of a texture, with the words `size=picture`, `format=<dxt1|dxt3|dxt5|bgr|bgra>`, `levels=whole|top`
and `normal=turn` in front of the picture asking a texture of another shape and `faces=@<file>|@<file>|...`
giving a cube map its six faces (the rest of a line is the path of one picture), `copy record=<chunk>
chunk=<chunk> name=<name>` adds a record under a name of its own, `slot=<material> <field or role> <chunk>`
or `... <pack below the game root>|<chunk>` points a slot of a material at a texture) and writes the result
into the mod folder in the layout of the game, beside it `<file>.recipe.json`: the file, a check of its size and first and last bytes, and the edits in order; the
picture file of a texture edit goes beside it as `<file>.pictures/<name>`, and the recipe names it by that path.
With `--batch "<label>"` every `--set` line goes into one batch: one edit of the session, written to the
recipe as `{"batch": "<label>", "edits": [ ... ]}` and replayed as one; a refused line refuses them all.
`thcli mod apply <recipe.json> --game $game --out mod` replays a recipe on the file of another
installation and refuses one made for other bytes; a mod folder inside the game folder is refused.

Every form that writes takes `--json`, and its document names what it wrote in one member, `written`: an
array with an object for each file, `file` (its path) and `bytes` (its size on disk). `export` names its
folder instead: `folder`, `report` (its `report.json`), `files` and `bytes` (the totals of the report); `export
--dry-run` gives an empty array. Beside `written`:

- `extract`: `pack`; each file of `written` carries the `chunk` and the `name` of its record (the member was
  called `extracted` before contract 2);
- `texture <pack> <chunk> <out.tga>`: the report of the texture; the picture with its `face`, `mip`, `width`
  and `height`; `video ... --frame N <out.tga>`: the report of the video; the frame with its `frame` and `time`;
  `map ... --csv <out>`: the summary of the map; the CSV with its `entities`;
- `lab rewrite`: `file`, `kind`, `read` (the bytes read), `comparedWith` (`original`, or `unpacked image` for a
  console pack), `identical` and `differsAt` (the first byte that differs, null when none); a copy that differs
  ends with 1, `error` in front of these members;
- `lab set`: `file`, `record` and `flag` (null for a walk), `class`, `field` (`path`, `name`, `type`), `edit`
  (the request as a recipe keeps it), `oldValue`, `newValue`, `size` (`old`, `new`), `lists` (each list from the
  top to the field: `offset`, `size`, `entries`, `type` and `widePairs` as `old` and `new`, `relaid`,
  `formChanged`, `renumbered`), `recomputed`, `warnings`, `inserted` and `writtenAs` where they apply, and
  `readBack`, the check of the copy; with `--text`: `key`, `language`, `cells`, and `readBack` is the string
  read from the copy;
- `lab copy`, `lab remove`, `lab add`: `file`, `record`, `edit`; a copy `from`, `subject`, `class` and the
  `id` it took (an entity also `position` and `keepName`, a record its `chunk`), a removal the `references`
  that still point at it, a new entity `subject`, `template`, `id`, `group`, `class` and `fields`; then `size`,
  `lists`, `recomputed`, `warnings` and `readBack`;
- `script ... --source-file`: `file`, `script`, `place` (`map record`, `template`, `buyable`, `debug command`),
  `edit` (`{"script", "source"}`), `oldValue` and `newValue` (the sizes of the byte code), `size`, `lists`,
  `recomputed` (fields 22 and 21 of the block), `warnings` and `readBack` (`bytecodeBytes`, `instructions` and
  `lines` of the chunk read from the copy);
- `texture ... --picture`, `--from`, `--cube-face` and `--add`: `pack`, `texture` (the chunk), `name`, `edit`
  (`{"texture", "picture"}`, `{"texture", "from": {"pack", "chunk"}}` or `{"texture", "faces": [...]}`, with
  `"form"` when one was asked; for `--add` the batch of the copy and the picture), `oldValue` (the size, format
  and levels of the record), `newValue` (what the picture became), `size`, `lists` (none when every level keeps
  its byte count, the lists laid out again when the record changed its shape), `warnings` (a normal map of the
  blue kind going into a normal map unturned), `normalMapOf` (the materials of the pack that read the texture as
  a normal map), `added` (`--add`: `chunk`, `name`, `copyOf`) and `readBack` (`width`, `height`, `format`,
  `mips`, `faces` of the texture read from the copy);
- `material ... --slot`: `pack`, `material`, `slot` (its role), `edit` (`{"slot", "field", "texture": {"chunk",
  "name"}}`, with `pack` for a texture of a system pack), `oldValue` and `newValue` (the chunk and the name the
  slot named and names), `size`, `lists`, `recomputed`, `warnings`;
- `mod recipe`, `mod apply`: `file`, `size`, `edits` (each with its `label`, its `edit` and what it did, a
  batch with its `parts`), `recipe` (the recipe as written beside the file); `written` holds the file, the
  recipe and the picture files of the texture edits.

```
Character Beetle.prp|[FIRE_BEETLE]OBJ\10  "Green_Beetle"  @1946751 +6835  record (75,0,65,0), 11 fields
  [20] chunk @1946818 +23  "[FIRE_BEETLE]OBJ\10"
  [21] name @1946841 +16  "Green_Beetle"
```

## The guide

The guide of the tool says what the files of the game are and how to look at each with `thcli`, every edit
the tool makes with a line that runs and what the game was seen to take of it, how a mod is carried into the
game by hand, and the functions the scripts of the game call, each labelled fact or guess. Its pages are the
Markdown files of [guide/](../guide/start.md), baked into `thcli` when it is built, so the tool prints them with
no file beside it; the archive carries the folder as well.

```powershell
thcli guide
thcli guide start
thcli guide --search "mod folder" --limit 20
```

`thcli guide` lists the pages (id, title, size, what each holds), `thcli guide <page>` prints one as it is
written, `thcli guide --search <text>` prints the lines that hold a text, case aside, each with its page, its
heading and its line. A client program of `thcli serve` reads the same pages as the resources
`towerheart://guide/<id>` (`resources/list`, `resources/read`), or through the tools `guide`, `guide_page` and
`guide_search`.

## Serve the tool to a client program

`thcli serve` speaks the Model Context Protocol (MCP) on its standard streams, so that a client program can drive the
tool: every form of every command but `help` and `serve` is a tool whose input schema is made from the
description of the form, and a call runs the line of that form with `--json` as a child process of the server
and answers with its JSON document. The server is bound to one installation; without `--work` only the forms
that only read are tools, with it the forms that write are tools too and write below that folder. A path a call
reads has to lie under the game root, the work folder or a folder of `--read`, one it writes under the work
folder: the server refuses any other path value before a line runs, and the line itself is fenced to those
folders wherever it opens a file (a picture named by `@<file>` in a line of `--set` too). One call runs at a
time, within `--max-result` bytes (262 144 unless given) and `--timeout` seconds (600). It speaks the revisions
`2025-11-25`, `2025-06-18` and `2024-11-05` of the protocol, which begin with `initialize`, and `2026-07-28`,
whose requests each name their revision in their `_meta` and need no `initialize`; it tells the two eras apart
by each message, so one server serves a client of either and one of both (`server/discover` first).

Any run of `thcli` may be fenced the same way: `TH_READ_FOLDERS` names the folders it may read files under,
separated by `;`, and `TH_WRITE_FOLDER` the one folder it may write under; a file opened outside them is
refused and the run ends with 1. A fenced run keeps the index of the templates in `cache` below its folder to
write instead of the temporary folder of the user.

```powershell
thcli help serve
thcli serve <game root> --work <folder> [--read <folder>]... [--max-result <bytes>] [--timeout <seconds>]
```

The page [guide/server.md](../guide/server.md) says how a client starts it, the messages of each revision, how
the tools and their inputs are made, how a path is written, how the folders are held, the result of a call and
the kinds of its errors, the limits and what the server does not do.

## Options

```
common options: --verbose  --quiet  --log <file>  --help
```

`--json` replaces the text report of a command with one machine readable JSON document on stdout, for
scripting and automated checks; every form takes it, and a line with `--json` that fails or is refused gets
the error document instead.
`--quiet` lowers logging to errors only; `--log <file>` also writes every log line to that file; `--help`
prints the help of the command instead of running it.

`script` names the chunk the way the file stores it: on a map it is the name of the script record
(or its number), in a pack the chunk or the display name of the entity template that carries the
byte code; a file that is one chunk needs no name at all. Maps keep the Lua source beside the byte
code, and it is printed under the listing. `--source` prints the source decompiled from the byte
code instead of the listing (on a map the stored source follows it for comparison; packs and the
quest file keep no source, so the decompiled text is the only one). The decompiled source compiles
back to the same byte code with the compiler of the game, Lua 5.0, apart from a few chunks whose
byte code was patched by hand.

`script <file> <name> --source-file <file.lua> --out <copy>` changes a script: the text of the file (UTF-8,
or Windows-1252 when it is not UTF-8) is compiled by Lua 5.0.3 the way the stored chunk was, and the byte
code, its size and the source lines are written into a copy of the file; the copy is read back. It takes a
record of item 25 of a map, the chunk of a template of a pack (`#1` behind the name for the second chunk of
a record that holds two) and a buyable or a debug command of `System.psp`. A text that does not compile
and a character the code page lacks are refused with their line (`line 2: ...`), and so are the quest
scripts, which live twice (`System_Quests.spf` and its copy in `System.psp`). In a recipe the edit is
`script=<name> @<file.lua>`.

`texture <pack> <chunk> --picture <file> --out <copy>` replaces the picture of a texture record in a copy of
the pack: a PNG, TGA or DDS file of any size, or with `--from "<pack>|<chunk>"` another texture of the game.
The record keeps its size, its format (BGR, BGRA, DXT1, DXT3 or DXT5) and its number of levels unless asked
otherwise: the picture is scaled to the stored size, the levels are made again by halving (the mean of the
bytes, cut down, as the stored chains were made) and every level is encoded into the stored format; a DXT1
texture whose blocks hold transparent texels keeps that mode. A picture of the same format and size with as
many levels, a texture of the game or a DDS file, is copied level by level, byte for byte.

Asked, the record takes another shape and its list of levels is written anew: `--picture-size` the size of the
picture, `--format` another format, `--levels whole` the whole chain and `--levels top` its top level alone.
What is offered is what the game holds, read from the 6 893 textures of the installation by what names them:
both sides a power of two from 8 to 2048, one side at most 8 times the other; colour maps and normal maps in
all five formats, masks in DXT1, DXT3, DXT5 or BGR, specular colours in DXT1, DXT3 or BGR, the pictures of a
terrain set in DXT1, DXT3, DXT5 or BGRA and always with the whole chain; the rest is refused with the reason.
The use is told by the materials, the terrain set and the windows of the pack the texture lies in.

The channels are written as they are given: a normal map of the game keeps x in the alpha and y in the green (z
is rebuilt by the shader), so a normal map exported as a texture goes back as it was. The blue normal map a
model export writes (x in red, y in green, z in blue) goes into that layout with `--turn-normal`; given
without it to a texture the materials of the pack read as a normal map, the command says so and names the
switch. A cube map takes a DDS file with six faces (`--picture`) or six pictures (`--cube-face` six times, +X,
-X, +Y, -Y, +Z, -Z), an interface picture a picture; both keep their size and format, the 16 bit interface
pictures written as RGB565 and the keyed ones taking their colour key for every clear texel.

`texture <pack> <chunk> --add <name> --picture <file> --out <copy>` adds a texture: a copy of the texture
`<chunk>` under the next chunk of its namespace (or `--chunk`) and the name given, then given its picture,
one step of the session. `material <pack> <chunk>` lists the slots the class of a material reads and the
texture each names; `--slot <field or role> --texture <chunk> --out <copy>` points one at a texture of the
pack by its chunk and its name, or at one of a system pack (`Resources/System.psp`, `System Content1`,
`System Content2`, which the game holds on every map) as `<path below the game root>|<chunk>`; a texture of any
other pack is refused, since the game finds it only on a map that loads that pack too, and a cube map goes only
into a reflection. In a recipe the edits are `texture=<chunk> [words] @<picture>`, `copy record=<chunk>
chunk=<chunk> name=<name>` and `slot=<material> <field or role> <chunk>`.
