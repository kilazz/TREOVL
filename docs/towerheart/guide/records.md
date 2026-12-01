# Records, classes and the schema

How the game's files are built from lists and records, how a record is named and shown by `lab tree`, `lab hex`,
`lab find` and `lab diff`, and how to read the schema `lab schema` prints. Packs, maps,
the loose `.env` and `.spf` files and the save slots share this structure; the file around it is described in
[installation](installation.md), [maps](maps.md) and [saves](saves.md).

## The list

A list is a header followed by the data of its entries. Each entry has an id and an offset; its size is never
stored.

```text
u8  type
type < 128:   type byte pairs   (u8 id, u8 offset)
type >= 128:  i32 count, then (type - 128) byte pairs (u8 id, u8 offset), then count wide pairs (i32 id, i32 offset)
```

| rule | detail |
|---|---|
| offsets | count from the first byte after the header; the first entry starts at offset 0 |
| the extent of an entry | from its offset to the next offset in the list, the last entry to the end of the range that holds the list |
| the two sections | an entry is a byte pair exactly when its id is below 128 and its offset below 256, otherwise a wide pair; a list takes the long header exactly when one entry needs a wide pair, so no list of the game has a long header with count 0 |
| order | the offsets rise inside each section; the two sections interleave in the data, so the entries are sorted by offset across both to find the extents |
| ids | small numbers meaning "field N" of what holds the list; the same id means different things in different lists |
| empty list | the single byte `00` |

Every entry of every list the tool reaches in the installation, 7 077 754 of them, sits in the section this rule
names, and no list repeats an id or puts two entries at one offset. The byte section of a list never holds more
than 52 pairs in the game's files; what the game's own writer does past its cap of 127 is not known, and the tool
refuses an edit that would need it.

## The record

A record is four class bytes `(b0,b1,b2,b3)` followed by a list. The class bytes name the class; `b2` and `b3`
name the family:

| class bytes | family |
|---|---|
| `(*,*,65,0)` | the assets of the main list of a pack: mesh `(53,0,65,0)`, model `(75,0,65,0)`, animation `(5,0,65,0)`, texture `(61,0,65,0)`, material `(x,6,65,0)` |
| `(0,0,161,0)` | sound effect |
| `(class,kind,70,0)` | placeable objects, the templates of the packs and the entities of the maps; the kind is 70 object, 80 structure, 64 spawner or character, 48 destructible, 33 light or zone, 32 item, 0 logic |
| `(52,0,115,0)` | particle effect |
| `(*,0,0,4)` | editor objects, scripts and tables: `(149,0,0,4)` map script, `(30,0,0,4)` row of the resource table of a map, `(176,0,0,4)` sound action, `(131,0,0,4)` environment preset |

Fields every record of a pack carries:

| field | content |
|---|---|
| 20 | the chunk, the name other records refer to it by |
| 21 | the display name |
| 19 | the int32 -1, second to last, on all 54 081 records of the main lists and all 10 930 records of the namespaces |
| 1 | always the last field: a nested list, the payload; empty (the byte `00`) on many records |

The editor folder records `(87,0,0,4)` carry none of these four: their fields are 10 and 11 (below).

The values of the fields:

| kind | bytes |
|---|---|
| string | an int32 length, then the bytes; the zero byte at the end is usually inside the length (encodings: [installation](installation.md)) |
| number | four bytes, an int32 or a float32 |
| vector | three float32 |
| quaternion | four float32: x, y, z, w |
| matrix | sixteen float32, row by row |
| wrapped records | `list { 1 -> list of records }` |
| reference | `list { 20 chunk, 21 name }`: the record of that chunk; the name beside it is a copy |

A field of exactly four bytes is always a leaf, even when its first byte is `01` and could pass for the header
of a list of one entry.

### A record in bytes

The material `[FIRE_BEETLE]MAT\0` of `Character Beetle.prp`:

```powershell
thcli lab hex $game "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0" --end 96
```

```text
00134000  24 06 41 00 8a 03 00 00 00 14 00 15 16 1e 1d 2a  $.A............*
00134016  55 2b 8d 2c 8e 2d cd 2e d1 2f d5 31 d9 34 00 00  U+.,.-.../.1.4..
00134032  00 19 01 00 00 13 00 00 00 1d 01 00 00 01 00 00  ................
          [20] chunk @134053 22 bytes
00134048  00 21 01 00 00 12 00 00 00 5b 46 49 52 45 5f 42  .!.......[FIRE_B
```

`24 06 41 00` is the class `(36,6,65,0)`, a Metal material. `8a` is the type 138: ten byte pairs and a count,
`03 00 00 00`, of three wide pairs. The byte pairs are `14 00` (field 20 at 0), `15 16` (21 at 22), `1e 1d`
(30 at 29) and so on up to `31 d9` (49 at 217). Field 52 sits at offset 281, past 255, so it and the two fields
after it, 19 and 1, are wide pairs: `34 00 00 00 19 01 00 00` is field 52 at 281. The data starts at 134 053,
with the chunk: the length `12 00 00 00` (18) and `[FIRE_BEETLE]MAT\0` with its zero byte.

## Chunks

| where | the form of the chunk | example |
|---|---|---|
| the main list of a pack | `[NAMESPACE]KIND\index` | `[FIRE_BEETLE]TX\1` |
| a namespace of a pack | `[number]group\index` | `[3729]0\0` |

The kinds of the main list are `MESH`, `OBJ`, `TX`, `SFX`, `ANIM`, `MAT`, `IMG`, `VS`, `PS`, `IS`. The namespace
of a main list chunk is the file name of the editor library `.CLB` the record was built from. A chunk is unique
inside its pack. The same chunk in several packs (8 790 chunks are) always has the same class.

The index is not dense: 1 142 of the 2 302 pairs of namespace and kind in the main lists have gaps, where records
were deleted.

## Namespaces, folders and templates

Items 23 to 25 and 30 to 40 of a pack are namespaces, `list { 20 number, 21 -> wrapped records, 30 -> wrapped
records }`: the number as a string, the records, and the editor folders. 2 688 namespaces in 192 packs hold
10 930 records: 5 973 templates, 2 576 particle effects, 1 984 sound actions and 397 others (environment
presets, terrain texture sets, window layouts). Each of them carries a global id in field 22.

Branch 30 is the folder table of the editor: records `(87,0,0,4)` `{10 folder name, 11 folder id 0 to 16}`, 886
in all, empty in most namespaces. The middle part of a namespace chunk is the folder id: in
`Env Dwarf - Arcadium Mine.prp`, namespace 3092, `[3092]1\0` is "Point Light - Latern 1" in folder 1 and
`[3092]9\0` "Smoke_1" in folder 9. 10 709 of the 10 930 records carry the number of their own namespace; 194
carry a foreign one, templates copied between packs with their chunk kept; 27 are the terrain texture sets
`[number]TS\0` of the environment packs, whose middle part `TS` is no folder id.

```powershell
thcli dump "$game\Resources\Character Beetle.prp" --offset 6439596 --end 6547749 --depth 3 --children 3
```

### Template records

A template `(class, kind, 70, 0)` is the prefab a map entity of the same kind is placed from:

| field | content |
|---|---|
| 20 | the chunk `[number]folder\index` |
| 21 | the name |
| 22 | the global id |
| the model field | a reference to an `OBJ\` record; which field depends on the kind (below) |
| 33, 34 | view and fade distance, numbers on the kinds 70 and 48 only (33 from 20 to 1000, 34 from 5 to 60); on a structure, 34 is the chunk of the walkable mesh |
| 36, 37 | the lowest and highest random scale, on the kinds 70 and 48 only (0.4 to 3.5) |

| kind | templates | model field |
|---|---|---|
| 0 logic | 241 | none |
| 32 item | 172 | 30 |
| 33 light or zone | 198 | 31, else 30 |
| 48 destructible | 949 | 31, else 30 |
| 64 spawner or character | 216 | 67 |
| 70 object | 1 841 | 31 (five objects hold an `ANIM\` chunk in 67; 31 wins) |
| 80 structure | 2 338 | 50 |
| 186 cutscene head | 18 | none |

Templates link to effects and sounds through wrapped lists of `(86,7,70,0)` and `(88,7,70,0)` records, which name
the effect by its global id and its name (see [effects-actions](effects-actions.md)).

## Global ids

```text
global id = (pack id of the pack that created the record << 22) | index
```

In `Character Beetle.prp` (pack 29), "Fire Beetle" `[3729]0\0` is 121 634 816 = `(29 << 22) | 0` and "Fire
Beetle - Baby" `[3729]0\1` is 121 634 847 = `(29 << 22) | 31`: the index of the global id is not the index of the
chunk. A template copied into another pack keeps its id; 5 973 template records carry 5 263 distinct ids. A map
entity names its template by this id in its field 11, `0xFFFFFFFF` for none (see [maps](maps.md)); 99.78 % of the
88 445 entities of the 37 maps that carry an id find their template; the 32 ids that find none belong to
templates deleted from their pack. Item 19 of a pack is the next index it hands out; a record the tool adds
takes it, and item 19 goes up by one (see [edit-records](edit-records.md)). The records of a main list carry no
global id.

```powershell
thcli lab find $game "Resources/Character Beetle.prp|[3729]0\0" --i32 121634816 --fields
```

## Looking at a record

The Format Lab names a record by its file below the game root and its chunk, `<file>|<chunk>`:
`"Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0"`. It finds records of the main list and of the namespaces.
A script record of `System.psp` goes by the key the catalog gives it, `Resources/System.psp|script:70/92/1/0`.

| command | what it shows |
|---|---|
| `lab tree` | the tree of the record, each field with its id, its name in the schema, its offset, its size and its value |
| `lab hex` | the bytes, with the start of each field marked; `--depth` marks the fields of nested lists too |
| `lab find` | the offsets of a value: `--text`, `--i32`, `--f32` (a value or a range `lo:hi`), `--bytes`; `--fields` looks only inside leaf fields and counts the hits per field path |
| `lab diff` | two records field by field: only in A, only in B, the same, or different with the first byte that differs |
| `lab stats` | every record of a class over the installation, field by field: how many carry it, its sizes, the kind of its bytes, the ranges and the most frequent values |
| `lab unknown` | the same, only for the fields no class of the schema names |

```powershell
thcli lab tree $game "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0"
thcli lab tree $game "Resources/Character Beetle.prp|[3729]0\0" --depth 2 --children 20
thcli lab tree $game "Resources/System.psp|script:70/92/1/0"
thcli lab hex $game "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0" --depth 2
thcli lab find $game "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0" --f32 12 --fields
thcli lab diff $game "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0" "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\5"
thcli lab stats $game --class texture
thcli lab unknown $game --class "3,64,70,0"
```

```text
Character Beetle.prp|[FIRE_BEETLE]MAT\0  "Red"  @134000 +343  record (36,6,65,0), 13 fields
[0] @134000 +343  record (36,6,65,0) type=138 entries=13 [20,21,30,42,43,44,45,46,47,49,52,19,1]
  [20] chunk @134053 +22  "[FIRE_BEETLE]MAT\0"
  [21] name @134075 +7  "Red"
  [30] diffuseMap @134082 +56  list type=2 entries=2 [20,21]
    [20] @134087 +21  "[FIRE_BEETLE]TX\0"
    [21] @134108 +30  "Fire_Beetle_Color copy.dds"
  [43] reflectionMap @134194 +1  raw[1] 00  .
  [45] fresnelMin @134258 +4  i32=1065353216 f32=1
  [47] specularPower @134266 +4  i32=1094713344 f32=12
  [19] endMarker @134338 +4  i32=-1 f32=-nan
  [1] payload @134342 +1  raw[1] 00  .
```

The first line names the record: its key, its name, `@` its offset in the file, `+` its size, its class and the
count of its fields. A field the schema names carries that name after its id. A field the schema does not type
is read from its bytes: four bytes show their value as an int32 and as a float32, and a short leaf its bytes;
that reading is a guess, which the schema settles where it names the field. `lab tree <file>` without a key
prints a whole file, as `dump` does. With `--json`, a node of the tree has `id`, `offset`, `size`, `type`
(`list`, `record`, `string`, `int32`, `floats` or `raw`), `name`, a leaf its `value`, a list or a record its
`entries`, a record its `class`, then `children` and `cut`.

`lab stats` and `lab unknown` take `--class` as class bytes (`3,64,70,0`), a schema class name (`model`) or an
asset kind (`mesh`, `material`). They go through the catalog of the installation, which each run builds anew
unless `--cache <dir>` keeps it in a folder.

## References that point nowhere

A reference is the block `{20 chunk, 21 name}`. Over all packs 2 336 references, to 816 distinct chunks, find
their chunk in no pack: 673 mesh slots of models, 86 animation references, 220 texture slots of materials and
1 357 materials of meshes. Most name a namespace the pack holds with an index it does not; of the rest, which
name a namespace their own pack lacks, all but six name one no pack holds (814, of which 808). The name beside
the chunk is a copy that lags behind renames: inside one pack it matches the record of the chunk on more than
99.5 % of the references, across packs it is unreliable.

The tool resolves a reference by its chunk. When no pack holds the chunk, it takes the record of the needed class
in the reference's own pack whose name is exactly the stored name, when there is exactly one (a mesh only when it
fits the bone palette of the slot). That closes 841 of the 2 336; a reference that resolves by its chunk is never
changed.

## The schema

The schema is the tool's table of what each field of each class means. It is fixed data built into the tool:
112 classes, 978 fields that are facts and 486 that are hypotheses. `lab tree`, `lab get`, `lab set`, `lab
stats` and `lab unknown` take their field names and types from it.

```powershell
thcli lab schema
thcli lab schema --class model
thcli lab schema --class "36,6,65,0"
thcli lab schema --class storyInt
thcli lab schema --class model --markdown
```

The list of classes has one line per class:

```text
model                 (75,0,65,0)     pack  13 fields   12 facts, 1 hypothesis
material              (x,6,65,0)      pack  6 fields    5 facts, 1 hypothesis
materialMetal         (36,6,65,0)     pack  17 fields   10 facts, 7 hypotheses
```

The columns: the class name; its class bytes, where `x` stands for any value (`material` covers every
`(x,6,65,0)`, and a more exact class such as `materialMetal` adds the fields of one shader) and `-` marks a class
that is no record but a list at a known place (the top list of a pack is the class `pack`, a namespace
`packNamespace`, the tables of `System.psp` `systemTables`); the scope, `pack` or `map`; the count of fields; how
many of them are facts and how many hypotheses.

`--class` takes a name or the class bytes and prints the fields of that class:

```text
class model (75,0,65,0) (pack): The object a map places: mesh references and a skeleton.
  1         payload             empty       fact        always  Always empty: a model keeps no payload of its own.
  19        endMarker           int32       hypothesis  always  Always -1; the marker every record of the game carries.
  20        chunk               string      fact        always  Chunk of the record, [namespace]OBJ\index.
  30        meshRefs            records     fact        always  Mesh references, one record per drawn part.
  33        skeleton            list        fact        always  Bones of the model; an empty list on a model without one.
  33/21     boneCount           int32       fact                Number of bones in the table that follows.
```

How to read a line:

| column | meaning |
|---|---|
| path | the field ids from the record down, separated by `/`: `33/21` is field 21 of the list in field 33; `*` stands for every entry of a list |
| name | the name `lab tree` prints and `lab get`, `lab set` and a walk accept in place of the path |
| type | how the bytes are read (below) |
| confidence | `fact`: the meaning is proven over the installation, or in the game; `hypothesis`: the meaning is a reading not proven, and the meaning column says what it rests on |
| always | `always` when every record of the class carries the field; empty when some leave it out (in the tables of `System.psp` a field left out takes the default of its property, 0 for a number; for other classes what the game takes is not proven) |
| meaning | what the field holds, often with its range or its count over the installation |

A class that lives inside another says so in a line `nested in <class> at <path>`: `storyInt` is nested in
`systemTables` at `70/59/1/*`. `--markdown` prints the path, name, type and confidence as a Markdown table;
`--json` gives the class and its fields as data.

The types of the schema:

| type | the bytes |
|---|---|
| `int32`, `float32` | four bytes |
| `byte`, `bool8` | one byte; `bool8` read as a flag |
| `uint64` | eight bytes |
| `id` | an id, four bytes: a global id, the id of an entity inside a map, the id of a template |
| `color` | a packed colour, four bytes; `colors` several |
| `vec3`, `quaternion` | three and four float32 |
| `box`, `sphere` | an oriented box of 60 bytes; a centre and a radius, 16 bytes |
| `ints` | several int32 |
| `string`, `strings` | a counted string; a count and several strings |
| `bytes` | bytes the schema does not split further, such as a bone table |
| `list` | a nested list whose own fields are given by longer paths |
| `ref` | a reference block `{20 chunk, 21 name}` |
| `records` | wrapped records, each read by its own class |
| `empty` | always the empty list `00` |

A name belongs to a path of a class, not to the bytes: `lab tree` prints the name of the path even on a record
where the meaning does not apply. Field 50 of a template is `structureModel` in the schema, the model of a
structure; on the spawner "Fire Beetle" above it holds something else, and the meaning column says so ("kind
80"). Read the meaning before trusting a name.

## What is settled and what is not known

Settled: the list and its two sections; the record and its class bytes; the chunk, the name and the global id;
the namespaces and their folders; the model field of each kind of template; every field marked `fact` in the
schema. Every list based file of the installation is written back byte for byte from what the tool parses (the
seven console packs as the pack inside).

Not known:

- What field 19 (always -1) stands for. Not proven: a marker of the end of the fields or a data version.
- The fields marked `hypothesis`, and the fields no class names; `lab unknown` lists the latter per class. Over
  the installation 26.8 % of the bytes lie in leaves the schema does not name.
- The template links `(91,7,70,0)` and `(94,7,70,0)` are not decoded.
- Whether the 1 495 references that still point nowhere resolve anywhere outside their pack.
