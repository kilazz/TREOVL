# Textures

The textures of the game are records in the resource packs that hold their pictures without any file header,
plus 97 loose DDS files. This page says how they are stored, what uses them and how `thcli` reads and exports
them. Every number is a count over the whole installation unless it says otherwise. Writing a texture (a new
picture, another size or format, a texture added) is on [edit-textures](edit-textures.md).

## The records

| record | chunk | holds | count |
|---|---|---|---|
| `(61,0,65,0)` | `[NS]TX\n` | a texture: its chain of levels | 6 893 |
| `(153,0,65,0)` | `[NS]TX\n` | a cube map: six chains, face after face | 13 |
| `(152,0,65,0)` | `[NS]IMG\n` | an interface picture, BGRA 32 bit | 199 |
| `(118,0,65,0)` | `[NS]IMG\n` | an interface picture, RGB565 | 53 |
| `(119,0,65,0)` | `[NS]IMG\n` | an interface picture, RGB565 with a colour key | 35 |
| `.dds` files | outside the packs | 11 in the game root (five loading screens, five legal screens, `Overlord_Start.dds`) and 86 in the folders `images` of eight `Resources\Character ...` folders and of `Exp - Character Reaper` of the expansion (`thcli scan $game --list` lists them) | 97 |

The catalog counts all of them as the kind `texture`: 7 290. `thcli catalog $game --kind texture --search <text>`
finds one by its name or chunk. Materials name textures by chunk and name in their slots (see
[models](models.md)); the windows of the interface name the interface pictures (see [interface](interface.md));
the maps name the pictures of their landscape (see [maps](maps.md)).

## Looking at a texture

`thcli texture` takes a pack and the chunk of a texture, a cube map or an interface picture. Given a file name
as well, it writes one level of one face as a TGA picture: `--mip` picks the level (0, the largest, unless
given), `--face` the face of a cube map.

```powershell
thcli texture "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]TX\9"
thcli texture "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]TX\9" --json
thcli texture "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]TX\9" "$work\beetle.tga" --mip 2
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\9" "$work\refmap-face1.tga" --face 1
thcli texture "$game\Resources\Interface.prp" "[PLACEHOLDER]IMG\40"
```

```text
texture    : Green_Beetle_Color copy.DDS  ([FIRE_BEETLE]TX\9)
size       : 512 x 512
stored as  : BC1 (DXT1)  (source DXT1)
mips       : 10
faces      : 1
colour key : no
wrote      : 128 x 128  ->  C:/.../beetle.tga
```

`stored as` is the form the tool holds the pixels in, `source` the form of the record; an RGB565 picture is
widened to BGRA8, its colour key made clear (`colour key : yes`). The record itself, field by field:

```powershell
thcli lab tree $game "Resources/Character Beetle.prp|[FIRE_BEETLE]TX\9" --depth 4
```

## A texture record

```text
field 1 -> { 20 -> [1] -> list of level records,  21 -> four bytes, the tail }
level record (36,0,65,0) -> { 20 width, 21 height, 23 format code, 22 the pixels }
```

The record carries no DDS header, no flags and no count of levels: the levels are the length of the list, and each
level says its own size and format. All 6 906 textures and cube maps parse and decode.

| format code | 3 | 5 | 7 | 9 | 11 |
|---|---|---|---|---|---|
| format | RGB 24 bit (bytes B, G, R) | BGRA 32 bit | DXT1 (BC1) | DXT3 (BC2) | DXT5 (BC3) |
| textures | 11 | 22 | 4 446 | 553 | 1 861 |

- Every level of a record has the same format.
- A level holds exactly the bytes its size and format need: a row of the plain formats is padded to a multiple of
  eight bytes, a block format holds 8 bytes (DXT1) or 16 (DXT3, DXT5) per block of 4 x 4. The padding is not always
  zero.
- The largest level is a power of two on both sides (38 sizes from 8 to 2 048, one side at most 8 times the
  other; 512 x 512 on 2 489 records). Each next level is half the one before, down to 1.
- 6 837 chains are whole; 54 hold the largest level alone (every texture named `*.tga` among them) and 2 stop one
  level early (`kettle.DDS`, `farm_wood_burned`).
- The tail (field 21) is 0 on 6 598 records, 1 on 195, 4 on 30 and `0x19001804` on 70. It is not made from the
  pixels (the same levels stand in two records with two tails) and goes with no format, size or namespace. What it
  stands for is not known; not proven: a setting of the program that exported the texture. The tool keeps it.
- The stored levels were made by halving the level above with the plain mean of its bytes (5 874 chains are
  nearer that than the mean of the light).
- 20 of the DXT1 records use the fourth colour of a block in its three colour mode, the texel left out (clear),
  inside a level.

## Cube maps

The 13 cube maps differ from a texture in the class number alone: six chains of one shape, all of face 0 first,
then face 1 and so on. The tool takes the faces in the order +X, -X, +Y, -Y, +Z, -Z (the face order of a DDS
file); a cube map written was not tried in the game. All are DXT1, 8 to 128 texels a side.

## Interface pictures

An interface picture holds its pixels without levels: field 32 the width, field 33 the height, field 1 -> 30 the
pixels, rows padded to eight bytes as in a texture. Their names keep the files they came from
(`Item_Longsword.TIF`, `CheckBox_Stone.BMP[0]`), but no TIF or BMP data is inside. Their sizes are free: 253 of
the 287 have a side that is no power of two.

- Class 152 is BGRA, 4 bytes a pixel; classes 118 and 119 are RGB565, 2 bytes.
- Class 119 adds field 40, the colour key, and fields 43 and 44, copies of the width and height. The key is
  `0xF800` (pure red) on 27 records and covers their clear corners. The other value, `0x62D2` on the eight
  pieces of `Main_StoneFrameGold.BMP`, matches 3 texels in each; that it is a key is a guess.
- The windows name pictures of classes 152 and 118 by chunk; a keyed picture is named by its name alone, which the
  game does not draw (see [interface](interface.md)).

## Loose DDS files

The 97 `.dds` files outside the packs are the only real DDS files of the game. The catalog lists them as textures
and the export reads them; `thcli texture` reads records only. 214 texture records carry the name of one of them:
the top level is the same in 210 of these.

## Normal maps and masks

The game stores a normal map with x in the alpha and y in the green; z is rebuilt (`x = 2A - 1`, `y = 2G - 1`,
`z = sqrt(1 - x^2 - y^2)`), as every program that reads one does. Red and blue carry nothing (about 3 on most
DXT5 maps). 1 708 material records name a normal map. 36 of them, 26 distinct materials, name one with a
constant alpha, which carries no x (DXT1 has no alpha); nothing in the records marks them, and the programs read them as all others.

A mask holds the alpha in red, the strength of the specular in green and the reflection, or the height of a relief,
in blue (see [models](models.md)).

## What uses a texture

By what names a texture in its own pack (a texture named twice counts under each use):

| use | records | formats | chains |
|---|---|---|---|
| colour map (slot 30) | 2 564 | DXT1 1 944, DXT3 416, DXT5 188, BGR 7, BGRA 9 | top level alone 29, short 2 |
| normal map | 1 532 | DXT5 1 449, DXT3 68, DXT1 11, BGR 1, BGRA 3 | top level alone 9 |
| mask and reflection mask | 1 215 | DXT1 1 167, DXT5 33, DXT3 14, BGR 1 | top level alone 7 |
| specular colour | 1 074 | DXT1 1 070, DXT3 3, BGR 1 | top level alone 7 |
| reflection (a texture, not a cube map) | 3 | DXT1 3 | whole |
| a picture of a landscape set | 349 | DXT5 194, DXT1 125, DXT3 15, BGRA 15 | whole |
| a picture of a window | 0 | no window names a texture record by its chunk | |
| nothing in its pack | 308 | DXT1 208, DXT5 51, DXT3 43, BGR 1, BGRA 5 | |

A texture of a system pack (`System.psp`, `System Content1.prp`, `System Content2.prp`) is named from other packs:
1 374 slots of materials of other packs find their texture there. No map lists a system pack among the packs it
loads. Not proven (a guess from the data: every slot into them resolves): the game holds them on every map.

The one sheet the particles of the game are cut from, `[PARTICLES]TX\0` of `System Content1.prp` (512 x 1024,
BGRA, 11 levels), is described on [effects-actions](effects-actions.md).

## Export

`thcli export --kind texture` writes the pictures it finds as PNG (the default), TGA or DDS, and a `report.json`.

```powershell
thcli export $game --out "$work\pictures" --kind texture --search Green_Beetle_Color
thcli export $game --out "$work\cube" --kind texture --search refmap_brown --layout flat
thcli export $game --out "$work\cube-dds" --kind texture --search refmap_brown --texture-format dds --layout flat
thcli export $game --out "$work\start" --kind texture --search Overlord_Start.dds --texture-format tga --flip
```

| option | what it does |
|---|---|
| `--texture-format png\|tga\|dds` | the file format |
| `--mip N` | the level of a PNG or TGA (0 unless given); a picture without that level fails, the others go on |
| `--flip` | the first row at the bottom, for a reader that wants it so; the records, glTF and the tool keep the top row first |

- PNG and TGA hold RGBA 8 bit, the alpha as stored (a normal map keeps x in its alpha).
- A DDS is built around the record's own levels, copied byte for byte, with a header of 124 bytes: `DXT1`, `DXT3`,
  `DXT5`, or plain RGB of 24 or 32 bit; a cube map with all six faces. A loose `.dds` is copied as it lies.
  `--mip` and `--flip` do nothing to a DDS and leave a warning in the report.
- A cube map as PNG or TGA is six files, `_posx`, `_negx`, `_posy`, `_negy`, `_posz`, `_negz`.
- An interface picture goes out under the kind `texture` as well, named by its chunk, the key colour clear.
- A model export writes the textures of its materials beside it (see [models](models.md)).

## What the game was seen to take

- Gate 6 (2026-11-17): the colour map of the Overlord's torso (512 x 512, DXT1, 10 levels) given a PNG of 600 x
  400, scaled, halved down the chain and encoded by the tool, showed its new colours on the Overlord; the colour
  map of the brown minions given the levels of the blue ones showed blue minions.
- Gate 12 (2026-11-21): the game showed a texture written at half its size, one written in another format (DXT1
  as BGRA), one holding its top level alone, one added to its pack with a slot of a material pointed at it, and the
  new pixels of an interface picture (`[MAIN_TEXT]IMG\0` of `Interface.prp`, BGRA).

Not tried in the game: a DXT3, DXT5 or BGR texture written, a DXT1 texture that leaves texels out, a cube map
written, a normal map turned from the blue kind, an RGB565 or keyed interface picture.

## What is not known

- What the tail (field 21) of a texture stands for, and whether the game reads it.
- Whether `0x62D2` of `Main_StoneFrameGold.BMP` is a colour key.
- How the game draws the 25 materials whose colour map has a cut-out alpha while their blend byte says opaque.
