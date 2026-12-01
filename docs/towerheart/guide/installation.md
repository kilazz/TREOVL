# The installation and its packs

What the folders of an Overlord installation hold, how a resource pack is built, and how `scan`, `info`,
`catalog`, `extract` and `dump` show it. The packs, the maps and the loose `.env` and `.spf` files are built from
one structure, the list (see [records](records.md)); a resource pack is a header, one top list and a tail. The
numbers on this page are those of the installed game: 2 450 content files, 192 packs, 37 maps.

## The folders

| folder | what it holds |
|---|---|
| the root | `Overlord.exe` and its libraries; `Language.dat` (the language name and a line end); the loading and legal screens as `.dds`, one of each per language, and `Overlord_Start.dds`; 21 of the 22 loose files the catalog calls unknown (below; the 22nd, `packdata.ini`, lies in the expansion); `dfe` |
| `Resources` | the resource packs: 173 `.prp`, the system pack `System.psp`, five voice packs `.pvp` and five index packs `.debug-vpk`; the quest list `System_Quests.spf`; folders `<pack>\images` of loose `.dds` pictures beside a few packs |
| `Maps` | the maps `.omp` in a folder per domain, and one environment preset as a loose file, `Env_Bluecave.env` |
| `Language` | 42 enciphered string tables `.8ld` (the scenes of the story, the minion speech, `Apps` for the launcher and the configuration tool); `ENGLISH` with three TrueType fonts and the 1 964 spoken lines as `.mp3` |
| `Video` | 17 videos `.bik` |
| `amBXData` | 68 `.8ld` files of the same cipher around an XML text for ambient light peripherals; 66 decipher, 2 are empty |
| `Expansion\SplitScreenPack` | the two player expansion: 8 packs in `Resources`, a map, `CONFIG_FILES\<LANGUAGE>\Language.dat`, `packdata.ini` |

```powershell
thcli scan $game
thcli scan $game --list
```

```text
2450 content files under D:/Games/Overlord
  resource pack: 192 files, 3 248 634 887 bytes
  map: 37 files, 58 909 743 bytes
  environment: 1 files, 561 bytes
  quests: 1 files, 24 706 bytes
  video: 17 files, 235 353 628 bytes
  speech: 1964 files, 141 621 888 bytes
  font: 3 files, 245 548 bytes
  localisation: 6 files, 52 bytes
  ambient light: 110 files, 3 561 527 bytes
  texture: 97 files, 46 337 720 bytes
  config: 22 files, 84 962 bytes
```

`scan` sorts the files by their extension and place: every `.8ld` is counted under `ambient light`, the string
tables of `Language` among them; the six `Language.dat` are `localisation`; the 22 loose files of the table at
the end of this page are `config`. `--list` adds a line per file: its kind, its size and its path. `--json` gives
`root`, `files` and `kinds`, with `--list` also `list`.

## The catalog

`catalog` indexes every asset of the installation: each record of the main list of every pack, each template,
effect and sound action of the namespaces, and each loose file but `dfe`. It prints a count per kind, then, with a
filter, one line per asset: the kind, the name, the chunk and the file that holds it.

```powershell
thcli catalog $game
thcli catalog $game --kind sound --search beetdeath
thcli catalog $game --kind unknown
thcli catalog $game --expansion --kind model
thcli catalog $game --unknown
```

```text
sound  beetdeath01  [FIRE_BEETLE]SFX\10  Character Beetle.prp
sound  beetdeath02  [FIRE_BEETLE]SFX\11  Character Beetle.prp
sound  beetdeath03  [FIRE_BEETLE]SFX\12  Character Beetle.prp
sound  beetdeath04  [FIRE_BEETLE]SFX\13  Character Beetle.prp
```

The kinds (`--kind`): `model`, `mesh`, `animation`, `texture`, `material`, `shader`, `sound`, `voice`, `script`,
`template`, `effect`, `action`, `editor`, `map`, `video`, `speech`, `font`, `text`, `peripheral`, `layout`,
`unknown`. The installed game holds 67 404 assets. `--search` matches the name or the chunk, case aside;
`--expansion` keeps the assets of the expansion alone. `--unknown` lists the record classes that fall into no
kind: none do. Every one of the 56 202 chunks of the 192 packs belongs to a known class. The kind `unknown`
holds the 22 loose files the game is not known to read. `--cache <dir>` keeps the index (`catalog.bin`) in a
folder of your choice, and a later run given the same folder reuses it; without it each run builds the index
anew.

## A resource pack

A pack is a header of 176 bytes, the top list, and a tail of 16 bytes. The extensions: `.prp` (173 in
`Resources`, 8 in the expansion), `.psp` (`System.psp` alone), `.pvp` (voice packs), `.debug-vpk` (index packs).
A map names the packs it loads with the extension `.rpk`; the files carry `.prp`.

| offset | size | content |
|---|---|---|
| 0 | 4 | `RPK` and a zero byte |
| 4 | u16 | version: 6, or 7 on `System.psp` |
| 6 | u16 | 70 on every pack (`info` prints it as the tag) |
| 8 | u32 | the pack id, the same number as top item 20; 0 on `System.psp` |
| 12 | u32 | the payload size: the size of the top list, which is the file size less 192 |
| 16 | 160 | the title, padded with zero bytes |
| 176 | list | the top list; it ends 16 bytes before the end of the file |
| end - 16 | 16 | the tail: `0xDEADBEEF`, `0xFEEDDEAF`, a word that differs per file, and a word that is `0x10C` on 168 `.prp` and the five `.pvp`, `0x110` on the 8 expansion packs and `System.psp`, and other values on the 5 `.prp` and 5 `.debug-vpk` left |

Numbers are little endian on PC. The top list holds the items of the pack:

| item | content |
|---|---|
| 19 | the next index of the global ids the pack hands out (see [records](records.md)); absent in 34 packs |
| 20 | the pack id; absent in `System.psp` |
| 21 | index packs only (and the five `.clr` stubs of the root, below): the path of the editor library the pack was built from |
| 22 | the title |
| 23 to 25, 30 to 40 | the namespaces: templates, effects, sound actions, environment presets, window layouts (see [records](records.md)) |
| 26 | the main asset list: meshes, models, animations, textures, materials, sounds, pictures, shader programs |
| 27 | in 18 packs: the paths of the editor libraries `.CLB` whose records the pack uses; the file name is the namespace of the chunks built from it, `RESOURCES\PROPS\FIREOBJ.CLB` gives `[FIREOBJ]OBJ\0` |
| 28 | the string table of the pack: 10 the path it was written from, 11 the size of the text, 12 the XML text (see [texts](texts.md)) |
| 18 | `Interface Patch.prp` only: one path, `Interface.xml` |
| 60 to 91 | `System.psp` only: the tables of game data (see [system-pack](system-pack.md)) |
| 5555 | one byte 1, on the console packs only |

```powershell
thcli info "$game\Resources\Character Beetle.prp"
thcli lab hex "$game\Resources\Character Beetle.prp" --offset 0 --end 48
thcli lab hex "$game\Resources\Character Beetle.prp" --offset 6610651
```

```text
Character Beetle.prp: resource pack (6 610 667 bytes)
  title      : Character Beetle
  pack id    : 29
  version    : 6  tag 70
  payload    : 6 610 475 bytes
  top items  : 19, 20, 22, 23, 24, 25, 26, 28, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40
  records    : 92
    (0,0,161,0)  x51   e.g. [FIRE_BEETLE]SFX\0  beet_hop01
    (5,0,65,0)  x14   e.g. [FIRE_BEETLE]ANIM\1  Run
    (61,0,65,0)  x11   e.g. [FIRE_BEETLE]TX\1  Fire_Beetle_Normal_Map.dds
    (75,0,65,0)  x6   e.g. [FIRE_BEETLE]OBJ\10  Green_Beetle
    (53,0,65,0)  x5   e.g. [FIRE_BEETLE]MESH\10  EYE
    (36,6,65,0)  x3   e.g. [FIRE_BEETLE]MAT\0  Red
    (8,6,65,0)  x2   e.g. [FIRE_BEETLE]MAT\15  Explody
  item 23: 16 records, e.g. (52,0,115,0) LightningForBug
  item 31: 9 records, e.g. (3,64,70,0) Fire Beetle
  item 37: 41 records, e.g. (176,0,0,4) Beetle Fire Death
```

`info` reads the header, lists the top items, counts the records of the main list by class with an example of
each, and names the namespaces that hold records. On a file that is no pack it says what it is (a map, a list
file, a video, a sound) or prints its first bytes.

### The records of the main list

Every record of item 26 carries its chunk in field 20 and its display name in field 21. A chunk is unique
inside its pack, and it is what models, meshes and materials name when they refer to each other. The classes
of the main list over the 184 packs of the base game:

| class | records | chunk | content | page |
|---|---|---|---|---|
| `(53,0,65,0)` | 25 933 | `MESH\` | mesh | [models](models.md) |
| `(75,0,65,0)` | 7 551 | `OBJ\` | model | [models](models.md) |
| `(61,0,65,0)` | 6 756 | `TX\` | texture (its own mip list, not a DDS file) | [textures](textures.md) |
| `(0,0,161,0)` | 6 383 | `SFX\` | sound effect, a RIFF/WAVE inside; 6 515 with the expansion | [sound-video](sound-video.md) |
| `(5,0,65,0)` | 2 805 | `ANIM\` | animation | [models](models.md) |
| `(x,6,65,0)` | 2 969 | `MAT\` | material; `x` is the shader class | [models](models.md) |
| `(152,0,65,0)` | 199 | `IMG\` | TIF icons of `Interface.prp` | [interface](interface.md) |
| `(118,0,65,0)`, `(119,0,65,0)` | 88 | `IMG\` | BMP interface pictures | [interface](interface.md) |
| `(153,0,65,0)` | 13 | `TX\` | cube maps | [textures](textures.md) |
| `(2,0,65,0)`, `(3,0,65,0)`, `(187,0,65,0)` | 149 | `VS\` `PS\` `IS\` | 77 vertex programs, 68 pixel programs, 4 include texts of `System.psp` | [system-pack](system-pack.md) |

### Voice packs and index packs

A `.pvp` has the same layout; its main list holds sound records `(0,0,161,0)`, 727 over the five languages. A
`.debug-vpk` is a pack of 683 bytes with an empty main list, empty namespaces and item 21, the path of the
library it was built from.

```powershell
thcli info "$game\Resources\MinionVoiceData_ENGLISH.debug-vpk"
```

### Pack ids

Pack ids are not unique: the 192 files carry 179 ids. The five `MinionVoiceData_*.pvp` and their `.debug-vpk`
share 141, three sewer packs share 145, `Character Mistress` and `Character Molly` share 63, `Env Halfling` and
`Env Halfling - Dungeon 2` share 17. Where an id names a pack, the tool takes the first file by sorted path; a
map gives its own environment pack priority (see [maps](maps.md)).

## The structure of a file: `dump`

`dump` prints the list tree of any list based file: a pack, a map, a `.env`, a `.spf`. Each line is an entry:
its id in brackets, `@` its offset in the file, `+` its size, then what it is. A list shows its type byte, its
count of entries and their ids; a string shows its text; a four byte field shows its value read both as an
int32 and as a float32; any other leaf its first bytes.

```powershell
thcli dump "$game\Resources\Character Beetle.prp" --depth 1
thcli dump "$game\Resources\Character Beetle.prp" --offset 6433933 --end 6439573 --depth 2
thcli dump "$game\Resources\System_Quests.spf" --depth 2 --children 4
```

```text
[0] @176 +6610491  list type=132 entries=19 [19,20,22,23,24,25,26,28,30,31,32,33,34,35,36,37,38,39,40]
  [19] @309 +4  i32=70 f32=9.80909e-44
  [20] @313 +4  i32=29 f32=4.06377e-44
  [22] @317 +20  "Character Beetle"
  [23] @337 +54287  list type=130 entries=3 [20,21,30]
  ...
  [26] @54670 +6379263  list type=1 entries=1 [1]
  [28] @6433933 +5640  list type=3 entries=3 [10,11,12]
```

`--depth` is the depth of the tree (6 unless given), `--children` the entries shown under a node (48 unless
given), `--offset` and `--end` a range of the file to read as a list. `dump` lets the top list run to the end of
the file, so the size it prints for the top list and for the last item counts the 16 bytes of the tail as well:
6 610 491 against the payload of 6 610 475 above. The tree is read from the bytes alone; for one record with the
names of its fields, use `lab tree` ([records](records.md)).

## The bytes of one record: `extract`

`extract` writes the bytes of a record of the main list as they are stored: the four class bytes, then its list.
`--all` writes every record of the main list, each into a file `<chunk>.bin` of a folder, a `\` of the chunk
turned into `_`.

```powershell
thcli extract "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]SFX\10" "$work\beetdeath01.bin"
thcli extract "$game\Resources\Character Beetle.prp" --all "$work\beetle"
thcli lab hex "$work\beetdeath01.bin" --end 64
```

```text
[FIRE_BEETLE]SFX\10  69899 bytes  ->  .../beetdeath01.bin
```

Without `<out>` the file goes into the current folder under the chunk as its name. `extract` does not convert:
a texture comes out as the record, not as a DDS file. To get pictures, sounds and models in common formats,
see [textures](textures.md), [sound-video](sound-video.md) and [models](models.md).

## Strings and their encodings

A string is stored as an int32 length and its bytes; the terminating zero byte is usually counted in the
length. No string declares its encoding. Two encodings occur, and the kind of text decides which:

- The string tables (item 28 of a pack, items 82 to 85 and 90 of `System.psp`, the `.8ld` files) are XML
  spreadsheets in UTF-8.
- Every other string (names, chunks, keys, script sources, paths) was typed into the editor on Windows and is
  Windows-1252.

Over the whole installation, 514 110 strings were read: every field the schema types as a string in the 192
packs, the 37 maps, the loose `.env` and `.spf`, the five `.clr` stubs and the seven console packs; the pack
titles; the stored Lua sources and the string constants of every script; the extra text items of `System.psp`
and the texts of the 110 `.8ld`. 74 of them hold a byte above `0x7F`. The 50 that are valid UTF-8 are all string
tables. The 24 that are not are all editor text, and the only byte above `0x7F` in them is `0x92`, the right
single quote of Windows-1252. No Windows-1252 string is valid UTF-8 by accident, and no string mixes the two.

The tool reads a string that is valid UTF-8 as UTF-8 and any other as Windows-1252; the five bytes
`0x81 0x8D 0x8F 0x90 0x9D`, which Windows-1252 leaves empty, read as U+FFFD. Text you set is written back as
Windows-1252 outside the string tables, and a character Windows-1252 lacks is refused; inside the string tables
it is written as UTF-8 (see [edit-text](edit-text.md)).

```powershell
thcli lab find "$game\Resources\Character Beetle.prp" --text beetdeath01 --limit 3
```

## Console packs in the root

Seven loose files in the root are packs of the console build written through its compressor:
`lightset1.dta` to `lightset6.dta` and `diffuse1.clr`. Every command that takes a pack, and the Format Lab,
reads them as the pack inside.

```powershell
thcli info "$game\lightset2.dta"
```

```text
lightset2.dta: packed resource pack (1 094 bytes)
  packed     : 1 026 bytes of LZX in blocks of 1 024, 2 009 bytes unpacked
  console    : item 5555 - the values inside the lists are big endian
  title      : CS_gates
  pack id    : 309
```

The packed form: a little endian word with the size of the pack without its tail, the magic `0x0FF512EE`, and
from there on big endian: the version, the window (128 KB), the sizes, the block size, then blocks of LZX data,
each an independent stream that unpacks to exactly one block, with the call translation of LZX undone after it.
The 16 byte pack tail stays in the clear at the end. Unpacked, it is a full pack: the header and the list frames
(type byte, count, ids, offsets) are little endian as on PC, the values inside the lists big endian, and item
5555 is present.

| file | title of the pack inside | pack id | unpacked |
|---|---|---|---|
| `lightset1.dta` | TutorialMessages | 137 | 7 549 bytes |
| `lightset2.dta` | CS_gates | 309 | 2 009 bytes |
| `lightset3.dta` | CS PaladinBoss | 311 | 65 629 bytes |
| `lightset4.dta` | Env Paladin - Temple | 94 | 27 765 bytes |
| `lightset5.dta` | SFX Quarry | 55 | 34 276 bytes |
| `lightset6.dta` | State Invisible WP | 92 | 54 122 bytes |
| `diffuse1.clr` | Tower Objects - Interface | 4 | 16 381 bytes |

Their ids and titles are those of shipped packs; their contents differ and are smaller, 13 main list records in
all. The tool shows the values inside them as stored, unflipped: it has no reader of console values. `lab
rewrite` writes such a file back as the plain pack inside; there is no compressor, so the packed form cannot be
written.

## Loose files

| file | count | what it is | catalog kind |
|---|---|---|---|
| `Resources\System.psp` | 1 | the system pack, version 7, id 0 ([system-pack](system-pack.md)) | each record by its kind |
| `Resources\System_Quests.spf` | 1 | a bare list `{10 i32 99, 1 -> 82 quest records (92,0,70,0)}`, byte for byte the copy in item 70/99 of `System.psp` ([quests](quests.md)) | text |
| `Maps\...\Env_Bluecave.env` | 1 | the fields of one environment preset as a bare list without the record around it: the bytes of "Blue cave_07" `(131,0,0,4)`; schema class `environmentPreset` | editor |
| `Language.dat` | 6 | the language name and a line end, 8 or 9 bytes | text |
| `Language\ENGLISH\*.ttf` | 3 | TrueType fonts; window layouts name them by stem | font |
| `Language\*.8ld`, `Language\Apps\*.8ld` | 42 | enciphered subtitle and string tables, 2 310 rows in five languages ([texts](texts.md)) | text |
| `amBXData\**\*.8ld` | 68 | the same cipher around an `<amBX>` XML text; 66 decipher, 2 are empty | peripheral |
| `lightset1..6.dta`, `diffuse1.clr` | 7 | console packs (above) | unknown |
| `diffuse2..6.clr` | 5 | small PC packs of an older build: an `RPK` header, empty namespaces, item 21 its own library path; `diffuse3` and `diffuse6` are the same bytes | unknown |
| `textureset1..6.map` | 6 | damaged copies of the console particle map `CPTX` of `System.psp` item 87: zero bytes replaced by spaces, the magic damaged, a few junk inserts | unknown |
| `lang.ini`, `packdata.ini` | 2 | UTF-16 INI files: `[DEFAULT] LANGUAGE=0x09`; `Type=Multiplayer`, `NumMaps`, `Map1=...` | unknown |
| `Retail.dta` | 1 | 11 bytes: one line of text and its line end | unknown |
| `installscript.vdf` | 1 | the installer script of the store (version 1.4.0, `Pack3 = SplitscreenPack`) | unknown |
| `*.dds` in the root | 15 | a loading and a legal screen for each of the five languages, and `Overlord_Start.dds` | texture |
| `dfe` | 1 | 160 258 bytes without header, tail or string, 7.999 bits per byte; the `.8ld` key does not fit | not listed |

```powershell
thcli info "$game\Maps\domain_03\Sub 01 - Blue Cave\Env_Bluecave.env"
thcli info "$game\Language.dat"
```

## What is settled and what is not known

Settled: the list structure of every pack and map (all 192 packs and 37 maps parse without a damaged list, and
every list based file of the installation is written back byte for byte by the writer of `lab rewrite`, the
seven console packs as the pack inside); the header and the
top items above; the class of every chunk of the main lists; the two encodings of the strings; the layout of
the console packs.

Not known:

- The meaning of the last two words of the pack tail. Not proven: memory left behind by the program that wrote
  the files (some values are addresses of the kind a Windows process uses). The tool stops 16 bytes before the
  end and copies the tail as it is.
- Whether the game reads any of the 22 `unknown` files: no string `lightset`, `diffuse<n>` or `textureset` occurs
  in `Overlord.exe` or the other binaries, but the code of the executable is encrypted, so this is an observation,
  not a proof.
- What `dfe` is: a cipher or a compression; no reader of it is known.
- The console packs of other builds (`.3rp`, `.xrp`) are not in the installation; the big endian values of
  meshes and textures cannot be checked on the 13 records the seven console packs hold.
- The loose `.dds` pictures in the `images` folders beside some packs: whether the game reads them.
