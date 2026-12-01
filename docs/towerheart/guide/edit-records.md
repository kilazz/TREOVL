# Editing records and fields

How `lab set`, `lab copy`, `lab remove` and `lab rewrite` change the records of a pack and the fields a walk
names, what each writes, and what the game was seen to take. A record of a pack is found by `<file>|<chunk>`; a
field inside it by the path or the name the schema gives it; a field anywhere in a pack, map, `.env` or `.spf`
by a walk from the top list of the file. The entities of a map have a page of their own
([edit-maps](edit-maps.md)), and so do strings ([edit-text](edit-text.md)) and the controls of a window
([edit-interface](edit-interface.md)).

## Finding the record and the field

`<file>|<chunk>` names a record the way `lab tree` finds it: the file below the game root (or a copy given by
its full path), the chunk in the main list of the pack, then in its namespaces. A script record of the system
pack that the catalog keys as `Resources/System.psp|script:70/92/1/0` is refused by `lab set`, `lab copy` and
`lab remove`; a walk reaches its fields. Look at the record first:

```powershell
thcli lab tree $game "Resources/Env Halfling.prp|[2196]0\0" --depth 1
```

The field is named by its schema path (`36`, `31/20`) or its name (`minScale`). The value is read by the type
the schema gives the field:

| type | value |
|---|---|
| byte, int32, uint32 | a number; an int32 also as `0x` and its bits; an id takes -1 for `0xFFFFFFFF` |
| float32 | a number (nine digits bring every float back); a value that is no number as its `0x` bits |
| vec3, quaternion, sphere, box, floats | numbers separated by commas: `308.5,168.08,255.35` |
| string | the text, written in Windows-1252 |
| bytes, strings | hex digits |
| colour | `#RRGGBB` (red the first byte), or `#AARRGGBB`; `#RRGGBB` into a four byte field keeps the alpha it holds |

`--value-file <f>` takes the bytes of a file as the value (a text field as its text). A value that starts with
two dashes goes as `--value=--x`; an empty value as `--value=`. Refused: a field typed as a list, and a field of
a fixed size type whose stored size differs from that type.

## One field of a record: `lab set <root> <file>|<chunk> --field`

```text
thcli lab set <root> <file>|<chunk> --field <path> --value <text> | --value-file <f> --out <copy> [--json]
```

```powershell
thcli lab set $game "Resources/Env Halfling.prp|[2196]0\0" --field 36 --value 1.8 --out "$work\oak-step1.prp"
thcli lab set $game "$work\oak-step1.prp|[2196]0\0" --field maxScale --value 2.2 --out "$work\Env Halfling.prp"
thcli lab diff $game "Resources/Env Halfling.prp|[2196]0\0" "$work\Env Halfling.prp|[2196]0\0"
```

It writes a copy of the pack. The two lines double the scale range of the brown oak template (36
`minScale` 0.9 to 1.8, 37 `maxScale` 1.1 to 2.2); the second takes the copy the first wrote, and the file keeps
its 53 636 129 bytes. The command prints the old and the new value, the lists from the top to the field and what
it recomputed, then reads the copy back.

**Seen in the game, gate 1 (2026-10-08):** with this pack carried in, the brown oaks of the Mellow Hills stood
visibly larger, and the land loaded without a fault.

## A field by its walk: `lab set <file> --walk`

```text
thcli lab set <file> --walk <path> --value <text> | --value-file <f> --out <copy> [--json]
thcli lab get <file> --walk <path> [--json]
```

A walk names a field from the top list of the file, whatever record holds it: the tables of `System.psp`, the
quests of `System_Quests.spf`, the controls of a window, the string tables of item 28. Its steps:

| step | meaning |
|---|---|
| `70/92/44`, `28/12` | field ids from the top list, separated by slashes |
| `buyables`, `cost`, `defaultHitPoints` | the name the schema gives a run of steps: `buyables/#7/cost` is `70/92/#7/44` |
| `#7` | the record of a list of records whose field 1 holds 7 |
| `#'Banner B'` | the record whose name holds the text, for records without an id; an entity of a map by its script name |
| `#@2` | the record at that place of the list, 0 the first, where two records share a name |
| `:int32`, `:float32`, `:string` behind the last step | the type of a field the schema does not name |

`lab get` reads the field back with its class, name, type, standing (fact or hypothesis) and meaning:

```powershell
thcli lab get "$game\Resources\System.psp" --walk "buyables/#7/cost"
thcli lab set "$game\Resources\System.psp" --walk "buyables/#7/cost" --value 1234 --out "$work\System.psp"
thcli lab get "$work\System.psp" --walk "70/92/#7/44"
thcli lab get "$game\Resources\System.psp" --walk defaultHitPoints
thcli lab get "$game\Resources\System.psp" --walk "66/41:float32"
```

It writes a copy of the file. A walk is resolved on the bytes of the file each time, so it finds its record
wherever an edit in front of it moved it. Refused, with the reason: an id or a name no record of the list
carries, two records that carry it, a step into something that is no list of records, a walk that ends on a
record.

**A field the record lacks** is put in when the walk names a field of a record entered by `#`: it goes in front
of the first field that the other records of the same list store behind it, and it is refused when no other
record of the list carries it. A field 20 of a block the record leaves at a zero byte (the key of a reference)
takes the block as the game writes it; an empty value takes such a block back to the zero byte the game writes
for a property that is not set:

```powershell
thcli lab set "$game\Resources\System_Quests.spf" --walk "1/#9/50" --value 12 --out "$work\System_Quests.spf"
```

(`counterMax` put into the quest with id 9, which had none; the line prints "put in : the record lacked the
field; it went in at place 10, behind field 49", and its `--json` the file 24 706 to 24 712 bytes.)

**A value from a file.** The whole string table of `Interface.prp`, item 28/12, set from its own text as the
export writes it, gives the pack back byte for byte; a text changed in that file changes the table, and 28/11
follows:

```powershell
thcli export $game --out "$work\text" --text-only
thcli lab set "$game\Resources\Interface.prp" --walk 28/12 --value-file "$work\text\Interface.prp\text\Interface.xml" --out "$work\Interface.same.prp"
```

**Seen in the game:**

- Gate 1 (2026-10-08): the table 28/12 of `Interface.prp` set from a file in which `New Game` read `New Game
  (TowerHeart)` (10 374 897 to 10 374 910 bytes, 28/11 519 570 to 519 583): the first button of the title screen
  read "New Game (TowerHeart)" and a new game started. The game takes a pack whose size an edit changed, with
  the payload size recomputed.
- Gate 4 (2026-11-14): the cost `70/92/#<id>/44` of the 44 buyables of the Tower that carry one set to 1234 by
  walks in one batch of a recipe: the buy menu of the Tower showed the price 1234. `defaultHitPoints` (70/85)
  set from 150 to 300: read from the save files, not seen on the screen, a new game started with the copy holds
  300, and a save made earlier keeps its own value.
- Gate 8 (2026-11-20): fields of the window Options set by walks ([edit-interface](edit-interface.md)).

**Not played in the game:** gate 7. Its set gave the description and done keys of the 23 quests of the first
domain one text in `System_Quests.spf` and another in the copy of that file inside `System.psp` (`70/99/11`,
with its size `70/99/10` following), so as to show which copy the game reads; it was not played. Which copy the
game builds its quests from is not known, and any edit of a quest is not played. A field put into a record by a
walk is not played either, except the key of a picture reference of gate 11.

## A copy of a record: `lab copy <root> <file>|<chunk>`

```text
thcli lab copy <root> <file>|<chunk> [--chunk <chunk>] [--id <id>] --out <copy> [--json]
```

```powershell
thcli lab copy $game "Resources/Env Halfling.prp|[2196]0\0" --out "$work\oak-copy.prp"
```

It writes a copy of the pack with the record copied at the end of the list of the original. The copy takes:

- the chunk with the namespace and kind of the original and the highest index the pack holds for that pair plus
  one (`[2196]0\37` beside the oak, whose highest is 36), unless `--chunk` names one; a chunk in use is refused;
- for a record with a global id (field 22: templates, effects, actions, presets), the next id of the pack,
  `(pack id << 22) | item 19`, and item 19 goes up by one (`recomputed : 19 200 -> 201`; the oak copy takes 71
  303 368); `--id` gives one by hand, and an id a record of the pack carries is refused;
- every other field as stored. A texture carries no global id, and item 19 stays.

Nothing else refers to the copy until an edit points at it: a slot of a material
([edit-textures](edit-textures.md)), an entity of a map by `--template` ([edit-maps](edit-maps.md)).

**Seen in the game:** gate 12 (2026-11-21) carried a texture copied in its pack under a chunk and a name of its
own, given a picture, with a slot of the hip armour pointed at it: the hip armour showed the new picture
([edit-textures](edit-textures.md)). **Not played in the game:** a copy of a record that carries a global id (a
template, an effect, an action), and a copy placed on a map.

## A record taken out: `lab remove <root> <file>|<chunk>`

```text
thcli lab remove <root> <file>|<chunk> --out <copy> [--json]
```

```powershell
thcli lab remove $game "$work\oak-copy.prp|[2196]0\37" --out "$work\oak-removed.prp"
```

It writes a copy of the pack without the record; the entries of the list behind it take their numbers again (the
game's files number the entries of every such list of a pack from 0 in order). What refers to the record
(entities of the maps by its global id, records by its chunk) is not searched, and the command says so. Item 19
does not go down. **Not played in the game.**

## The file written back: `lab rewrite`

```text
thcli lab rewrite <file> --out <copy> [--json]
```

```powershell
thcli lab rewrite "$game\Resources\Character Beetle.prp" --out "$work\Character Beetle.prp"
```

It writes a copy of a pack, map, `.env` or `.spf` written back from what the parser holds and compares it with
the original: "identical to the original", or the first byte that differs and exit 1. A console pack comes out
as the plain pack inside it. It changes nothing; it is the check that the writer under every edit knows the
whole file. All 243 list based files of the installation come back byte for byte, the seven console packs as the
pack inside.

## In a recipe

The same edits are lines of `mod recipe --set` ([mods](mods.md)): `record=<chunk> <field> <value>`, `walk=<path>
<value>`, `copy record=<chunk> [chunk=<chunk>] [name=<name>] [id=<id>]`, `remove record=<chunk>`.

## What is settled and what is not

- Settled: the writer gives every list based file back byte for byte (a console pack as the pack inside); the
  game takes a pack whose size an edit changed (gate 1) and values set in a template (gate 1) and in the tables
  of `System.psp` (gate 4).
- Left as stored, with a warning: the counts and sizes beside a field that [edits](edits.md) does not list as
  recomputed, so an edit of the arrays of a mesh, an animation or a sound gives a file the game may not read.
- Not known: whether the game checks the pack id of the header against item 20, or reads the 16 byte tail of a
  pack (the writer copies both).
