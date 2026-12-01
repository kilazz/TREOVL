# Editing textures

How `texture --picture`, `--from`, `--cube-face`, `--add` and `material --slot` change the pictures of a pack,
what they write, and what the game was seen to show. A picture of a pack is one of three records: a texture (a
chain of levels in DXT1, DXT3, DXT5, BGR or BGRA), a cube map (six such chains), or an interface picture (one
level, BGRA or RGB565, without levels). The formats are told in [textures](textures.md).

## Looking at a texture and a material

```powershell
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\19"
thcli material "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]MAT\7"
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\13" "$work\hip.tga"
```

The third line writes one level of a texture as a TGA picture (`--face`, `--mip` choose another); the lines
below use it as a picture file. A picture file may be a PNG, a TGA or a DDS file of any size.

## A picture in place: `texture <pack> <chunk> --picture` and `--from`

```text
thcli texture <pack> <chunk> --picture <file> [--picture-size] [--format <format>] [--levels <whole|top>] [--turn-normal] --out <copy> [--json]
thcli texture <pack> <chunk> --from <pack|chunk> [--picture-size] [--format <format>] [--levels <whole|top>] [--turn-normal] --out <copy> [--json]
```

```powershell
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\19" --picture "$work\hip.tga" --out "$work\armor-picture.prp"
```

It writes a copy of the pack. Unless a form is asked (below), the record keeps its size, format and number of
levels: the picture is scaled to the stored size, the levels made anew by halving (each level the one above
halved, every channel on its own) and every level encoded into the stored format; a picture of that format and
size with at least as many levels (a texture of the game, a DDS file) is copied level by level. The record keeps
its tail and every other byte, and no list above it moves: the file keeps its size. `--from` takes another
texture of the game as the picture, given as `<full path of its pack>|<chunk>`.

The encoder over the installation (every texture decoded, encoded again and decoded again): DXT1 at least 41.31
dB, median 54.43 dB; DXT3 at least 52.88 dB; DXT5 at least 45.74 dB; BGR and BGRA exact.

The channels go in as given. A normal map of the game keeps x in the alpha and y in the green (36 material records,
26 distinct materials, name one whose alpha is constant and carries no x); a picture that
looks like a normal map of the blue kind (x in red, y in green) given to a texture the materials of its pack
read as a normal map draws a warning that names `--turn-normal`, which turns it into the layout of the game. A
turn into a format without an alpha (DXT1, BGR) is refused.

**Seen in the game, gate 6 (2026-11-17):** the torso colour map of the three armours of the Overlord
(`[OVERLORD_MINION]TX\19`, `[OVERLORD_STEEL]TX\45`, `[OVERLORD_ARCADIUM]TX\23`, 512 x 512 DXT1, 10 levels) given
a picture file of magenta and yellow squares, 600 x 400: scaled, halved and encoded by the tool. The colour map
of the brown minions (`[MINION]TX\46` of `System Content2.prp`, 1024 x 512 DXT1, 11 levels) given that of the
blue ones by `--from`, copied level by level. With the four packs carried in and a save in the Tower, the
armour of the Overlord was in squares and the brown minions were blue.

## Another shape: `--picture-size`, `--format`, `--levels`

```powershell
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\19" --picture "$work\hip.tga" --picture-size --out "$work\armor-size.prp"
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\15" --from "$game\Resources\Overlord - Armor - 01.prp|[OVERLORD_MINION]TX\15" --format bgra --out "$work\armor-bgra.prp"
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\2" --from "$game\Resources\Overlord - Armor - 01.prp|[OVERLORD_MINION]TX\2" --levels top --out "$work\armor-top.prp"
```

| option | the record takes |
|---|---|
| `--picture-size` | the size of the picture: both sides powers of two from 8 to 2 048, one at most 8 times the other (as every texture of the game) |
| `--format dxt1\|dxt3\|dxt5\|bgr\|bgra` | that format |
| `--levels whole\|top` | the whole chain, or its top level alone |

When the shape changes, the level list of the record is written anew and the lists above follow, so the file
changes its size (`written` of the `--json` of a line above gives the new size). A form is offered only where
the game holds such a texture for every use its pack gives it (a colour map, a normal map, a mask, a specular
colour, a terrain picture) and refused otherwise with the reason; a texture its pack names nowhere takes what
any texture holds. A form asked of a cube map or an interface picture is refused.

**Seen in the game, gate 12 (2026-11-21):** one set made by the lines of a recipe, on the three armours, read
on one Overlord, back and front: the torso
colour map at half its size (512 to 256, 9 levels) showed red and white squares; the legs colour map written as
BGRA showed blue and white bands; the gauntlet colour map with its top level alone showed green and black
squares.

## A cube map: `texture <pack> <chunk> --cube-face`

```text
thcli texture <pack> <chunk> --cube-face <file> (six times) --out <copy> [--json]
```

```powershell
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\3" "$work\face0.tga" --face 0
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\3" "$work\face1.tga" --face 1
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\3" "$work\face2.tga" --face 2
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\3" "$work\face3.tga" --face 3
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\3" "$work\face4.tga" --face 4
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\3" "$work\face5.tga" --face 5
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\2" --cube-face "$work\face0.tga" --cube-face "$work\face1.tga" --cube-face "$work\face2.tga" --cube-face "$work\face3.tga" --cube-face "$work\face4.tga" --cube-face "$work\face5.tga" --out "$work\System Content1.prp"
```

It writes a copy of the pack with the six faces, in the order +X, -X, +Y, -Y, +Z, -Z, each scaled to the stored
size, halved and encoded (every cube map of the game is DXT1). `--picture` takes a DDS cube map instead. The 13
cube maps of the game written from their own pixels give their packs back byte for byte. **Not played in the
game.**

## An interface picture

`--picture` writes an interface picture in its size and format: BGRA with the stored padding of a row, RGB565 by
rounding each channel, the keyed class with its colour key for every texel with an alpha under 128. A form of a
texture is refused for it.

```powershell
thcli texture "$game\Resources\Interface.prp" "[MAIN_TEXT]IMG\0" --picture "$work\hip.tga" --out "$work\Interface.picture.prp"
```

**Seen in the game, gate 12 (2026-11-21):** `Text_Black35%.TIF` (`[MAIN_TEXT]IMG\0` of `Interface.prp`, 64 x 64
BGRA), the ground of the column of the menus, given yellow and cyan squares: the column of Options and of the
main menu showed them.

## A texture added: `texture <pack> <chunk> --add`

```text
thcli texture <pack> <chunk> --add <name> [--chunk <chunk>] (--picture <file> | --from <pack|chunk>) [--picture-size] [--format <format>] [--levels <whole|top>] [--turn-normal] --out <copy> [--json]
```

```powershell
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\13" --add "Hip_Added.dds" --picture "$work\hip.tga" --out "$work\armor-added.prp"
```

It writes a copy of the pack with a copy of the texture `<chunk>` at the end of the main list, under the next
index of its namespace (`[OVERLORD_MINION]TX\30`) or `--chunk`, and the name given (plain ASCII; a name need not
be unique in a pack), then gives it its picture as `--picture` would. A texture carries no global id. Nothing
uses it until a slot of a material names it.

## A slot of a material: `material <pack> <chunk> --slot`

```text
thcli material <pack> <chunk> --slot <field|role> --texture <chunk|pack|chunk> --out <copy> [--json]
```

```powershell
thcli material "$work\armor-added.prp" "[OVERLORD_MINION]MAT\7" --slot colour --texture "[OVERLORD_MINION]TX\30" --out "$work\Overlord - Armor - 01.prp"
thcli material "$work\Overlord - Armor - 01.prp" "[OVERLORD_MINION]MAT\7"
thcli material "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]MAT\7" --slot mask --texture "Resources/System.psp|[SYSTEM]TX\14" --out "$work\armor-mask.prp"
```

It writes a copy of the pack with the slot, the block `{20 chunk, 21 name}`, set to the texture. The slot is its
field (30) or its role (`colour`, `normal`, `mask`, `specular`, `reflection`); the texture is a chunk of the
pack, or a texture of a system pack (`Resources/System.psp`, `System Content1`, `System Content2`; not proven:
that the game holds them on every map) as `<path below the game root>|<chunk>`. A cube map goes only into a
reflection.

**Seen in the game, gate 12 (2026-11-21):** one set made by the lines of a recipe, on the three armours: in each
a texture added (`Gate12_Hip_Added.dds`, a copy of the hip colour map, given orange and purple bands) with the
colour slot of the hip armour material (`MAT\7`) pointed at it; read on one Overlord, back and front, the hip
armour showed the bands. **Not played in the game:** a slot pointed at
a texture of a system pack.

## In a recipe

The lines of `mod recipe --set` ([mods](mods.md)):

| line | edit |
|---|---|
| `texture=<chunk> [size=picture] [format=<f>] [levels=whole\|top] [normal=turn] @<picture>` | a picture from a file; the rest of the line after `@` is the path of one file |
| `texture=<chunk> [form words] <pack below the game root>\|<chunk>` | a picture from another texture of the game |
| `texture=<chunk> faces=@<file>\|@<file>\|...` | the six faces of a cube map |
| `copy record=<chunk> chunk=<chunk> name=<name>` | a texture added under a name of its own |
| `slot=<material> <field or role> <chunk>` or `... <pack below the game root>\|<chunk>` | a slot pointed at a texture |

The picture file of a texture edit goes beside the recipe as `<file>.pictures\<name>`, and the recipe names it
there.

```powershell
thcli mod recipe "Resources/Overlord - Armor - 01.prp" --game $game --set "copy record=[OVERLORD_MINION]TX\13 chunk=[OVERLORD_MINION]TX\30 name=Hip_Added.dds" --set "texture=[OVERLORD_MINION]TX\30 @$work\hip.tga" --set "slot=[OVERLORD_MINION]MAT\7 colour [OVERLORD_MINION]TX\30" --set "texture=[OVERLORD_MINION]TX\15 format=bgra Resources/Overlord - Armor - 01.prp|[OVERLORD_MINION]TX\15" --out "$work\mod-armor"
```

## What is settled and what is not

- Settled (gates 6 and 12): the game shows DXT1 levels the tool scaled, halved and encoded, levels copied from
  another record, a texture at another size, in BGRA, with its top level alone, a texture added and named by a
  slot, and the pixels of a BGRA interface picture.
- Not played in the game: DXT3, DXT5 and BGR written by the tool, a cube map, a normal map turned, an RGB565 or
  keyed interface picture, a slot pointed at a texture of a system pack, a DXT1 texture that leaves texels out,
  a short chain kept short.
- Not known: whether the game reads the tail of a texture record (the writer keeps it).
