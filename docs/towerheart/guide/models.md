# Models and materials

A model is a record that names its meshes, the material each mesh is drawn with, a skeleton and its animations.
This page says how these records and the shader programs behind the materials are stored and how `thcli` shows
and exports them. Every number below is a count over the whole installation (192 packs) unless it says otherwise.

## The records

All of them live in the resource packs (`.prp`, and the system pack `System.psp`), under the namespace of a pack
(see [records](records.md) for packs, chunks and namespaces).

| record | class | chunk | count | holds |
|---|---|---|---|---|
| model | `(75,0,65,0)` | `[NS]OBJ\n` | 7 741 | mesh references, bone maps, a skeleton, animation links |
| mesh | `(53,0,65,0)` | `[NS]MESH\n` | 26 666 | the geometry of one draw slot of a model |
| animation | `(5,0,65,0)` | `[NS]ANIM\n` | 2 848 | one track per bone |
| material | `(x,6,65,0)` | `[NS]MAT\n` | 2 969 | a class `x`, texture slots and numbers |
| mesh reference | `(103,0,65,0)` | inside model field 30 | 26 603 | a mesh chunk and a material chunk |
| bone map | `(160,0,65,0)` | inside model field 35 | 26 603 | the palette of bones of one mesh slot |
| track | `(7,0,65,0)` | inside animation field 1 | 148 006 | the keys of one bone |
| skeleton | none | model field 33 | 1 043 | 35 132 bones, nested in the model |
| vertex / pixel program | `(2,0,65,0)` / `(3,0,65,0)` | `[SHADERS]VS\n`, `[TERRAINSHADERS]PS\n` ... | 77 / 68 | in `System.psp` |

A reference is a chunk and a name. A chunk written with an empty namespace, `[]ANIM\1`, takes the namespace of
the record that holds the reference: `[FIRE_BEETLE]OBJ\10` naming `[]ANIM\1` means `[FIRE_BEETLE]ANIM\1`. A
reference may name a record of another pack, or a record no pack holds at all. Where the chunk finds nothing but
exactly one record of that class in the pack carries the name, the tool takes that record; 1 495 references on 638
chunks still find none. The tool leaves such a slot empty and says so; it never fails on it.

## Looking at a model

`thcli model` takes a pack and the chunk of a model. With `--root` it also finds the meshes and materials the
model names in other packs; without it only those of the pack itself resolve.

```powershell
thcli model "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]OBJ\10"
thcli model "$game\Resources\Structures Halfling Surface.prp" "[PROPS_SPREE]OBJ\3" --root $game
thcli model "$game\Resources\Env Halfling.prp" "[HALFLING_VEGETATION]OBJ\0" --json
```

```text
model      : Green_Beetle  ([FIRE_BEETLE]OBJ\10)
skeleton   : 43 bones, roots Root, skinned
meshes     : 2
  [FIRE_BEETLE]MESH\12  Green_Beetle_Mesh_Lod_01  1914 vertices, 2500 triangles, skinned in skin space  material [FIRE_BEETLE]MAT\10 (resolved)  bvh 541 nodes, depth 14  local nodes 44
  [FIRE_BEETLE]MESH\13  EYE  82 vertices, 144 triangles, skinned in skin space  material [FIRE_BEETLE]MAT\10 (resolved)  bvh 29 nodes, depth 4  local nodes 3
animations : 1
  [FIRE_BEETLE]ANIM\1  Run  13 frames, 39 tracks at 15.000150 fps
```

A mesh line gives the mesh chunk and name, its vertices and triangles, whether it is skinned or rigid and the space
its vertices are stored in (below), the material and whether it was found, the tree of boxes over its triangles,
and where present: its local nodes, its volumes, a sprite sheet (the leaf cards of a tree) and vertex colours.
`volumes` on the model line is the sphere the model reports. To find a model, `thcli catalog $game --kind model
--search <text>` lists the models whose name or chunk holds the text, with their packs.

The fields of any of these records, numbered and named as far as they are known, come from the Format Lab:

```powershell
thcli lab tree $game "Resources/Character Beetle.prp|[FIRE_BEETLE]OBJ\10" --depth 2
```

The application shows a model in its model viewer; *View > Vertex colours* switches the colours of the vertices on
and off.

## The model record

| field | holds |
|---|---|
| 20 / 21 | chunk / name |
| 30 | the mesh references, one per slot: field 31 the mesh, field 33 the material or an empty list (988 references) |
| 32 | a scale, three floats; (1,1,1) on 7 687 models |
| 33 | the skeleton: field 21 the bone count, field 22 the bones, 144 bytes each |
| 34 | a box of 60 bytes: three axes, three half sizes, a centre (15 floats) |
| 35 | the bone maps, exactly one record per slot of field 30; a record without fields is a slot without a map |
| 36 | the animation links: chunk and name in pairs; empty on 7 199 models |
| 37 | a sphere (centre, radius): a copy of field 51 of the mesh that carries volumes on 3 859 of 3 916 such models; other bytes left over elsewhere |
| 1 / 19 | always an empty list / always -1 |

No field says "skinned". A model is skinned when one of its slots has a bone map longer than one element (733
models). 1 043 models have a skeleton; 310 of them draw only rigid meshes.

Field 34 of a mesh reference holds a number in 113 references (0.3 on 85, 0.4 on 25); what it means is not known.

## Meshes

The geometry of a mesh is field 1, a list of items:

| item | holds |
|---|---|
| 10 | the indices: 16 bit, always a triangle list (no strips anywhere) |
| 11 | the vertices: a declaration of elements and one buffer |
| 13 | the skin data and the local nodes (below) |
| 14 / 16 | a box of 60 bytes in the space of the stored vertices / in the space of the game |
| 15 | a tree of boxes over the triangles |
| 17 | one byte, always 1 where present (20 299 meshes); meaning not known |
| 18 | the material of the mesh itself (13 707 meshes); a mesh reference may name one too |
| 19 | a texture named directly instead of a material (5 meshes) |

Fields 20 and 21 of the mesh record are its chunk and name, often the node name the modelling program gave it
(`polySurface505_lambert1`). Field 50 holds volumes (below) and field 51 a sphere on the 3 832 meshes that carry
them (zeros or fill bytes on the others).

### Vertex elements

The declaration lists elements of 4 bytes (usage index, stream, usage, type); the data is one buffer with the
elements of a vertex in declaration order, its stride the sum of their sizes, whatever the stream column says.

| usage | element | bytes |
|---|---|---|
| 1 | position | 3 floats |
| 4 | normal | 3 floats |
| 5 | texture coordinate (usage index 1: a second layer, 149 meshes) | 2 floats |
| 6 | vertex colour, bytes B, G, R, A | 4 |
| 9 | tangent | 4 floats |
| 10 | bone weights, 1 or 2 columns | 1 byte each |
| 11 | bone indices, 2 or 3 columns, into the bone map of the slot | 1 byte each |
| 13 | sprite anchor, in front of the position (151 leaf meshes) | 3 floats |

The installation uses 14 sets of elements; the most common (19 760 meshes) is position, normal, texture
coordinate, colour, tangent. A declaration starts with a byte of 1 or 2: 2 on 119 rigid props of one bone, whose
meaning is not known. The texture coordinate `v` counts from the top of the picture.

### The space of the vertices

The vertices of a mesh are stored in the space of one of its local nodes (item 13, field 23); the product of the
node matrices up to the root puts them into the space of the game. By the result the tool names three spaces:
`game` (no change, 24 680 meshes), `skin` (1 571 meshes, the matrix S that takes `(x, y, z)` to `(x, -z, y)`) and
`local` (another matrix, 415 meshes). A rigid mesh of a skinned model takes the world matrix of its bone instead.

The local nodes are 160 bytes each: a name of 32 bytes, a matrix, scale, translation, a quaternion, and six
numbers: the index of the node's inverse bind matrix, of its box, its parent, next sibling, first child, and a flag
of 0 or 1 whose meaning is not known.

### Boxes and volumes

The tree of item 15 is a full binary tree of boxes over the triangles of the mesh, the leaves covering all
triangles without overlap; it is empty in one mesh, `[STRUCTURE_ANCIENTRUINS]MESH\453`. Its purpose is not known
(picking or hits are guesses).

Field 50 of a mesh is a list of up to 132 boxes (3 832 meshes, 11 272 boxes), carried by one mesh of the model on
3 863 of the 3 916 models that have them. They are tight volumes around parts of the model (the legs of a ramp, a
chest), not boxes of the carrier mesh: their union holds all its vertices on 783 of the 3 832 only. Not proven:
they are the hit volumes of the model.

## Skeletons and skinning

A bone is 144 bytes:

| offset | holds |
|---|---|
| 0 | the name, 32 bytes |
| 32 | the local rest matrix, 16 floats, row vectors, the translation in the last row |
| 96 | the same rotation as a quaternion (x, y, z, w) |
| 112 | the same translation |
| 124 | five numbers: the skin id (-1 for a helper bone), the parent, the next sibling, the first child, 0 |

Parents come before their children; a skeleton may have several roots (1 469 roots in 1 043 skeletons). The skin
ids of a skeleton are 0 to k-1 without a gap. The matrix is what counts: on 14 bones it carries a scale and the
quaternion only names the rotation. With row vectors, the world matrix of a bone is its local matrix times the
world matrix of its parent.

A bone map is the palette of a mesh slot: a list of skin ids (not bone indices). The bone index of a vertex points
into that list. The same mesh can get different palettes from different models, so the palette belongs to the
slot, not to the mesh. The largest palette is 59 bones.

A skinned vertex carries 3 indices and 2 weights (1 332 meshes) or 2 and 1 (62 meshes): a weight is its byte over
255 and the last weight is 1 minus the others. A skinned position is the sum over its bones of `weight x (vertex x
inverse bind x world matrix of the bone)`, with the inverse bind matrices stored in the mesh (item 13, field 24).
Rebuilding the bind pose from the skeleton instead is wrong on about one pair in six, where the rest pose was
edited after binding. A rigid slot (a bone map of one, no matrices) takes the world matrix of its bone.

## Animations

| field | holds |
|---|---|
| 1 | the tracks |
| 20 / 21 | chunk / name |
| 30 | frames per second: 15 on 2 245 clips, 30 on 495, about 14.3 on 12, absent on 96 (single poses such as `Pose_*`) |
| 31 | the duration in microseconds |

15 frames per second is stored as 15.00015, which `thcli model` shows as it is. A track names its bone (field 20)
and holds its positions (field 24: keys of a time in microseconds and x, y, z, sparse on most tracks, dense on
13 018) and its rotations (field 25: one key per frame). A rotation frame is three 16 bit numbers x, y, z over
32 767; w is the square root of what is left, and its sign is one bit per frame in a separate list, lowest bit
first. 18 236 tracks are static: one position, one rotation.

The tool plays a clip so: the rotation of a time is the frame `round(t x fps)`, with the frames per second of
the clip record (on the 96 clips without one, the rate each track stores); the positions are interpolated
between their keys; a bone without a track keeps its rest matrix. A track belongs to the bone of exactly its
name, case counting; a track whose name no bone carries is passed by.

Many clips are shared by several models: `Human Standard [Shared].prp` holds 75 clips of the human set. A clip
fits a skeleton when at least 70 % of its tracks, and at least 3, name a bone of it.

## Leaf cards

The crowns of trees and bushes are not effects but meshes: 151 meshes (149 named `*_PARTICLE`, 2
`PartyTree_Leaf`) carry a sprite anchor in front of the position, four vertices per anchor (9 893 cards). They are
drawn with the material class 40, *Tree*, whose vertex program places a corner at `WM x anchor + RotationMatrix x
offset`. `RotationMatrix` is set by the engine while it draws, it is not in the files; that it turns every card to
the camera is a guess from the name. The oak `[HALFLING_VEGETATION]OBJ\0` holds such a mesh,
`D0_Oak_Trunk_PARTICLE`.

## Helper boxes

458 meshes are a unit cube: 24 vertices and 12 triangles, every corner at -0.5 or 0.5 on each axis about the origin
of its model (504 slots) or of the bone it rides (10). 328 of them are named `*_lambert1`, the default material
name of the modelling program; most of the others are named after collision, physics, a hit box, a pivot, a dummy
or a block (`COLL` 57, `COLL2` 22, `pivotBlockMaterial` 17, `Phys` 8, `Hitbox` 2), a few otherwise (`Mirror`,
`Select`, `Helmets1`). 328 carry the volumes of their model (field 50). 496 models
name one; 136 models hold nothing else.

The same shape alone does not make a helper box: 585 other boxes of 24 vertices have another size or place (the
planks of a broken cart, coffins, crates). A model of one box, such as `WallFallen`, is what it shows.

Told from play (2026-11-23), not a look at one place: no grey cube was ever seen at the foot of pillars, tombs
or wells, while 320 placed pieces of 25 maps carry a helper box that reaches out of their body. The files do not
say whether the game draws it; not proven: it carries the collision of its model. The tool leaves the helper
boxes out of a model that has another mesh, in the viewer (*View > Helper Boxes* draws them), in its boxes and
in an export (`--helper-boxes` keeps them).

## Materials

A material record has the class in its first flag byte; the class decides what each field means.

```powershell
thcli material "$game\Resources\Character Beetle.prp" "[FIRE_BEETLE]MAT\10"
thcli material "$game\Resources\Env Halfling.prp" "[HALFLING_VEGETATION]MAT\0" --json
thcli lab tree $game "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0"
thcli material "$game\Resources\Props Elf.prp" "[CHESTS]MAT\1"
thcli texture "$game\Resources\System Content1.prp" "[REFLECTIONMAPS]TX\2"
```

```text
material   : [FIRE_BEETLE]MAT\10  (class 36, Metal)
slot 30    : colour map
  texture  : [FIRE_BEETLE]TX\9 Green_Beetle_Color copy.DDS
slot 42    : normal map
  texture  : [FIRE_BEETLE]TX\6 Blue_Beetle_NMAP.dds
slot 44    : mask
  texture  : [FIRE_BEETLE]TX\3 Fire_Beetle_Specular_Mask_Map.dds
slot 49    : specular colour
  texture  : [FIRE_BEETLE]TX\10 Green_Beetle_Specular_Color.dds
slot 43    : reflection
  texture  : [REFLECTIONMAPS]TX\9 refmap_brown.DDS  (not in the pack)
```

`thcli material` lists the slots of the class, each with the texture it names and whether the pack holds it;
`lab tree` shows the numbers and the blend byte as well. The type names below are matched from the data (the
slots, the numbers, the names of the textures, the samplers of the shaders), not read from the engine; the name
of class 32 (Default or Glow) and of class 55 is not known.

| class | records | type | slots |
|---|---|---|---|
| 8 | 721 | Default Vertex Lighting | 30 colour |
| 10 | 464 | Default Per Pixel Lighting | 30 colour, 50 normal |
| 15 | 122 | Reflective Vertex Lighting | 30 colour, 42 reflection (cube), 43 reflection mask |
| 18 | 48 | Reflective Per Pixel Lighting | 30, 42 reflection, 43 reflection mask, 50 normal |
| 22 | 35 | Fill | 30 (empty on 30 of 35); 42/43/44 the fill colour red/green/blue |
| 27 | 56 | Wind Vertex Lighting | 30 |
| 32 | 28 | not known (Default or Glow; unlit) | 30 |
| 36 | 904 | Metal | 30, 42 normal, 43 reflection, 44 mask, 49 specular colour |
| 38 | 421 | Relief | 30, 42 normal, 43 always empty, 44 mask, 49 specular colour |
| 40 | 57 | Tree | 30 |
| 42 | 45 | Wind Per Pixel Lighting | 30, 50 normal |
| 48 | 23 | Lava | 30 |
| 50 | 20 | Waterfall | 30 |
| 54 | 24 | Overlord | 30, 42 normal, 43 reflection, 44 mask |
| 55 | 1 | not named | 30 |

The class is read from the data (the slots, the numbers, the samplers of the programs); the game's own table of
classes is not readable in the executable. Common to all classes: 20 chunk, 21 name, 30 the colour map, 40 the
blend byte, 41 the blend value. A field the record leaves out has its default: a missing fill colour is white, a
missing number 0.

A slot is a block of a chunk and a name. It is looked up in the pack of the material, an empty namespace taking
the material's own, and then in the other packs: 7 031 of the 8 661 slots resolve in their own pack, 1 409 in
another (1 374 of them in a system pack: `System.psp`, `System Content1.prp`, `System Content2.prp`), 220 in no
pack. A slot names a texture `(61,0,65,0)` or a cube map `(153,0,65,0)`: a cube map stands in slot 43, and the
classes 15 and 18 name a `[REFLECTIONMAPS]` map in field 42 (106 of 122 and 48 of 48 records); the last two lines
of the first block of this section show one, `refmap_gold_32` of `[CHESTS]MAT\1`, a cube map of six faces. A
slot is set to another texture with `thcli material --slot`; see [edit-textures](edit-textures.md).

The mask (slot 44) holds three channels: red the alpha, green the strength of the specular, blue the reflection
(or the height of the relief, class 38). The layout of a normal map is on [textures](textures.md).

### The blend byte

| field 40 | records | mode |
|---|---|---|
| absent | 852 | opaque |
| `0x00` | 1 263 | opaque |
| `0x01` | 203 | alpha blend, with field 41 as the alpha (decals, stained glass, banners, sky domes) |
| `0x06` | 60 | an effect blend (light beams, fireballs, shields, webs); the blend function is not stored. Not proven: additive |
| `0x7f` | 591 | alpha test (all *Tree* materials, most wind ones) |

No other value occurs. The alpha comes from the colour map on the Default, Reflective, Tree and Wind classes, and
from the red of the mask on Metal, Relief and Overlord. 25 materials of classes 8 and 10 with `0x00` have a cut-out
alpha in their colour map; how the game draws them is not known.

### The numbers

| class | field | name | status |
|---|---|---|---|
| 36, 38, 54 | 47 | specular power (the exponent of the one power in the program; 8 on most) | fact |
| 22 | 42 / 43 / 44 | fill colour red / green / blue | fact |
| 36, 54 | 46 | specular strength | guess |
| 36, 54 | 45 / 52 | fresnel min / max | guess (the order too) |
| 36, 38 | 50 / 51 | fade start / range (always equal) | guess from the editor's labels; not read by the programs |
| 38 | 45 | relief strength | guess |
| 18 | 51 / 52 | fresnel min / max | guess |
| 40 | 52 / 53 | shade strength / its variation | guess |
| 27, 42 | 42 | wind frequency | guess |
| 42 | 51 | bump weight | guess |
| 48 | 52 / 53 / 54 | distortion amplitude / frequency / speed | guess |
| 50 | 50 | scroll speed | guess |
| all | 41 | blend value | guess |
| 8, 10, 22, 32, 48, 50 | 31 | depth write mode | guess |
| 54, 55 | 48; 50, 51, 59 | not named | not known |

## Shader programs

The vertex and pixel programs live in `System.psp`: 77 vertex programs (54 of `[SHADERS]`, 23 of
`[TERRAINSHADERS]`), 68 pixel programs and 4 include texts (`VSTypes`, `VSProc`, `PSTypes`, `PSProc`). Each
program holds its byte code in profile 2.0 (`vs_2_0`, `ps_2_0`) with its constant table, and a second build for
the console (profile 3.0, big endian); the name of its source file is stored, the source is not.

```powershell
thcli shader $game
thcli shader $game Metal
thcli shader $game "[SHADERS]PS\0" --disasm
thcli shader "$game\Resources\System.psp" VSTypes --source
```

```text
[SHADERS]VS\0              Metal                    vs_2_0  1736 bytes   82 instructions   6 constants   0 samplers  VS\Metal.fva
```

A name gives both programs of that name with their inputs, samplers and constants; `--disasm` prints the byte
code instruction by instruction, `--source` the text of an include. The suffixes of the names:

| suffix | means |
|---|---|
| `W2` | skinning with two weights (`BoneMatrices`, 60 bones) |
| `PL4` | point lights |
| `D` | dithering |
| `Masked` | the alpha from a separate mask |
| `Pulse5` | the wind pulse |
| `Ex` | a reflection mask |
| `VL` / `PPL` | light per vertex / per pixel (the second reads a normal map) |

Beside the material programs the pack holds those of the landscape, water, sky, shadows, the screen passes
(`Bloom*`, `HeatDistortion`, `MotionTrail` ...) and the particles (`Particle`, `ParticleT`, see
[effects-actions](effects-actions.md)).

### What a class does with the vertex colour

Read off the byte code of the vertex programs of each class (red, green, blue, alpha are the bytes R, G, B, A):

| class | red, green, blue | alpha |
|---|---|---|
| 8, 10, 15, 36, 38, 48, 54 | a tint multiplied into the light | not read |
| 18, 50 | a tint | reaches the alpha of the pixel (not in the `_PL4` programs of class 18) |
| 22, 32 | no colour input | not read |
| 27 (wind) | red: the light; green: a flutter; blue: a bend along the wind | the pulse weight in the `Pulse5` programs |
| 40 (tree) | the same as 27 | not read |
| 42 (wind) | the same as 27 (green also the pulse weight in `Pulse5`) | the sign of the bitangent |

Not known: which of a pair (with `Pulse5` or without) the engine draws a wind material with, and what fills
`DeformSettings1/2` and `PulseSettings` (constants of the engine, not in the files). Not proven:
`DeformSettings1.w` is the clock and `DeformSettings1.xy` the wind on the ground.

## Export

`thcli export` writes a model as glTF 2.0 beside PNG pictures of its textures (the default), as one GLB, or as an
OBJ with a `.mtl`. `--search` picks the models whose name or chunk holds the text (as `thcli catalog` does), and
`report.json` beside the files lists what was written.

```powershell
thcli export $game --out "$work\beetle" --kind model --search Green_Beetle
thcli export $game --out "$work\beetle-obj" --kind model --search Green_Beetle --model-format obj
thcli export $game --out "$work\beetle-glb" --kind model --search Green_Beetle --model-format glb --embed-textures
thcli export $game --out "$work\well" --kind model --search Waterwell --helper-boxes
```

| option | what it does to a model |
|---|---|
| `--model-format gltf\|glb\|obj` | the file: a document with a `.bin` and pictures, one binary file, or an OBJ |
| `--embed-textures` | the pictures inside the model file |
| `--animations own\|all\|none` | the clips the model links (the default), those and every clip of the installation that fits its skeleton, or none |
| `--helper-boxes` | keep the helper boxes |
| `--preset` | a named set of these options, applied before the options given on the line (`thcli help export` lists the names) |
| `--dry-run` | print the files it would write and write nothing |

What goes into the document:

- the skeleton as nodes from the rest matrices, one skin per slot with its palette and its stored inverse bind
  matrices, one set of joints and weights; a rigid slot hangs under its bone;
- the clips: rotations at `i / fps`, positions at their own times;
- per material: the colour map, the normal map rebuilt into three channels (`<chunk>_normal.png`), the alpha
  mode from the blend byte (`0x7f` a mask at 0.5, `0x01` and `0x06` a blend), the red of the mask put into the
  alpha of the colour map where Metal, Relief or Overlord cut out or blend; Fill and the unlit class are unlit;
  the class, the blend byte and the numbers go into `extras`;
- the vertex colour as `COLOR_0`, only what the program multiplies into the surface: RGBA on the classes that read
  the alpha (18, 50), RGB elsewhere with an alpha that is not opaque beside it as `_VERTEX_ALPHA`; on the wind and
  tree classes the red as a grey, the green as `_WIND_FLUTTER`, the blue as `_WIND_BEND`, the alpha of class 27 as
  `_WIND_PULSE`; classes 22 and 32 write no colour. Each attribute starting with `_` is one float per vertex;
- the leaf cards turned away from the upright line through the middle of their crown and tipped back by 30
  degrees, since a document has no camera to turn them to; the extras of the mesh say so under `cards`.

The boxes and the trees of boxes are not exported. An OBJ names the material of every part; a part without one,
beside parts that name one, gets a neutral grey material. A mesh, an animation, a material or a shader exported
on its own (`--kind mesh`, `animation`, `material`, `shader`) is written as the bytes of its record:

```powershell
thcli export $game --out "$work\clips" --kind animation --search "[FIRE_BEETLE]ANIM" --layout flat
```

Maps go out as whole scenes; see [maps](maps.md).

## What is not known

- The meaning of mesh item 17, of the first byte of a vertex declaration, of the flag of a local node and of the
  number in field 34 of a mesh reference.
- What the tree of boxes (item 15) and the volumes (field 50) serve; hit volumes are a guess.
- Whether the game draws the helper boxes (it was not seen to), and that they carry the collision of a model.
- That `RotationMatrix` turns the leaf cards to the camera, and so whether the game draws them two sided.
- Which material field feeds which constant where only the editor labels and the values point at it (the
  guesses in the table of numbers); the blend function of `0x06`.
- The records the 1 495 dead references point at: they are in no pack.
