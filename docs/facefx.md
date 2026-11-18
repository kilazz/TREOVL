# FaceFX: the files, the runtime and the lip sync in the viewport

The Overlord characters carry a FaceFX rig. This note collects what the formats hold,
how the runtime of the game is called and how the lip sync ends up in the viewport.

## The files

| File | Size | Content |
|---|---|---|
| `assets/facefx/chunk_0063_id0x0_face.fxe` | 33 KB | the face **graph** of the character, embedded in the character chunk (element 166) |
| `assets/facefx/minionmaster.fxe` | 1 MB | the **animation set** of the actor, 389 lip sync clips |

Both `.fxe` files start with the same header:

```
FACE | version:u32 | app:string | project:string | u32 | u16 | top_level_count:u32
```

The face graph file holds the tagged objects `FxMasterBoneList`, `FxNamedObject`,
`FxName`, `FxPhonemeMap`, `FxAnimGroup`, `FxLinkFnParameters`, `FxCompiledFaceGraph`,
`FxActor`, `FxObject` and `FxBone`. The animation set file holds `FxObject`, `FxAnim`,
`FxAnimSet`, `FxAnimCurve` and `FxAnimGroup`.

The objects are a tagged graph: each one starts with a length prefixed class name and
carries a flag word, a payload size, the number of children and the children
themselves. `FxLinkFnParameters` carries the plain list of the rig.

## What TREOVL reads natively

`src/engine/assets/media/facefx.rs` provides `parse_face_rig_names()`, which reads the
rig list of a `.fxe` without any external library:

```
[0]  NewActor          <- the actor
[1]  Back_High_Attach  <- 29 bones of the face rig
[..] 4Eat, Earth, If    <- 157 phonemes of the lip sync
```

The bones are the same names the bone palette of the mesh uses, so the two can be
cross checked. For `chunk_0063_id0x0_face.fxe` and `polySurface21` 25 of the 45
palette bones are FaceFX bones; the rest (head, hands, items) belong to the body rig.

Run `cargo run --example fxrig -- <fxe> [mesh.bin] [dump.json] [project]` to see the
comparison and the clips the project offers.

## The FaceFX runtime of the game

`bin/FaceFXDLL.dll` (Overlord II, 32 bit) exposes the old OC3 C API. The signatures
were recovered with Ghidra, see `tools/ghidra/FXDump.java`:

```c
int   FFXInitialize(void);
int   FFXActorLoadFromFile(const char *file, void **actor);
int   FFXActorGetBoneCount(void *actor);
const char *FFXActorGetBoneName(void *actor, int index);
int   FFXActorGetAnimationCount(void *actor);
int   FFXAnimationSetLoadFromFile(const char *file, void **set);
int   FFXAnimationSetGetCount(void *set);
const char *FFXAnimationSetGetName(void *set, int index);
float FFXAnimationSetGetDuration(void *set, const char *name);
int   FFXActorMount(void *actor, void *set);
int   FFXActorCreateInstance(void *actor, void **instance);
int   FFXActorInstancePlayAnimation(void *instance, void *set, const char *name);
int   FFXActorInstanceBeginFrame(void *instance);
int   FFXActorInstanceTick(void *instance, float time, float clip_time);
int   FFXActorInstanceRetrieveBoneTransform(void *instance, int bone, float *matrix);
int   FFXActorInstanceEndFrame(void *instance);
```

Four things are not obvious and cost a lot of time to find:

* **The convention is `stdcall`.** Every export cleans its own arguments
  (`ret $0x4`, `ret $0x8`, `ret $0xc`), only `FFXInitialize` is a `cdecl` function
  without arguments. Calling them as `cdecl` shifts the stack by four bytes per call
  and produces results that look plausible but are wrong.
* **`FFXActorInstancePlayAnimation` takes the animation set, not the actor.** The
  second argument is searched for the set the clip belongs to; the name is looked up
  inside that set afterwards.
* **`FFXActorInstanceTick` takes the absolute time *and* the time inside the clip.**
  The third argument is the time of the clip, the second one the time of the game.
  With a constant third argument the pose never changes.
* **`FFXActorMount` refuses a set the actor already carries.** The face graph of a
  character embeds the animation set of that character, so mounting the very same set
  again returns `-1`. The clips play anyway, the actor simply uses the set it owns.

`FFXActorInstanceRetrieveBoneTransform` writes the local transform of a bone into the
first eight floats of the matrix: the quaternion (x, y, z, w), the translation
(x, y, z) and the scale.

### The helper

The runtime is a 32 bit library, so the curves are extracted with a helper that is
built for the 32 bit target:

```
cargo build --release --example facefx_dump --target i686-pc-windows-msvc
target\i686-pc-windows-msvc\release\examples\facefx_dump.exe ^
    "E:\Games\SteamLibrary\steamapps\common\Overlord II\FaceFXDLL.dll" ^
    assets\facefx\chunk_0063_id0x0_face.fxe ^
    assets\facefx\minionmaster.fxe ^
    assets\facefx\minionmaster.facefx.json 30
```

The arguments are the runtime, the face graph, the animation set, the file to write,
the sampling rate (30, the rate the game plays at) and an optional limit for the number
of clips. A name filter can be appended to only dump the clips of one voice line.
The animation set of the master minion holds 389 clips, so a filter keeps the dump
small.

The dump holds the rest pose of the rig and, for every clip, the curves of the bones.
The samples are reduced to the keys that are needed, so a clip of a few seconds stays
small.

## The lip sync in the viewport

`src/engine/assets/media/facefx_animation.rs` reads the dump and turns it into the
clips of the viewport. `discover_companion_animations()` picks the dumps up from
`assets/facefx/`, so the lip sync shows up in the animation list of the mesh next to
the clips of the game.

The rig of FaceFX and the bone palette of the mesh agree on the rotations: the local
rotation of every face bone is the same in both, and it is the identity at rest. The
positions differ, because the FaceFX rig is a face only rig with its own rest pose.
The translations of the curves are therefore turned into offsets to the rest pose of
the mesh, which the skinning adds to the bone (`translations_are_deltas`).

## The modern SDK

`bin/FaceFX_Runtime_Binaries_3.1.0` holds the current SDK:

* `facefx.h` with the runtime API (`fxActorCreate`, `fxBoneSetCreate`,
  `fxFrameStateCreate`, `fxActorProcessFrame`, `fxFrameStateComputeBoneTransforms`).
* `samples/game/src/character.cpp` with the reference integration.
* `tools/compiler/.../ffxc.exe`, the compiler that turns authoring files into runtime
  data.

The compiler rejects the Overlord files: they are version 1070, the runtime needs
2013.2 or newer. `libfacefx.lib` is only an import library, the runtime
`facefx.dll` is not installed, so the current SDK cannot be used either.

### Why the shipped compilers do not help

Both `ffxc.exe` versions in `bin/` refuse the files:

```
error: the input file "minionmaster.facefx" is in an unsupported format
       (it is a version 1070 file and the minimum supported version is 2013.2)
```

The version sits at offset 4 of the file and counts `major * 1000 + minor * 100 +
patch * 10 + build`, so the file is SDK 1.7.0 and the compilers want 1.7.2 or newer.
Patching the field does not help: the compiler then reads the archive with the newer
reader and stops with "The archive format is newer than the current FaceFX SDK", and
the file itself is runtime data, not the authoring format the compiler expects.

`libfacefx.lib` is only an import library, the runtime `facefx.dll` is not part of the
SDK, so the current runtime cannot be used either.

## What is still missing

The lip sync curves are decoded natively: `parse_facefx_curve_palette()`
reads the palette between the name table and the curve data,
`parse_facefx_curve_stream()` reads the continuous `[time, value, tangent_in,
tangent_out]` key stream (splitting curves at time resets), and
`parse_facefx_named_curves()` binds the segments to the palette names.

`facefx_mapping.rs` contains generated linear mappings from link functions to
bone transforms for the minionmaster and scarecrow rigs. They were derived once
from differential runtime probes and let the editor produce bone tracks
entirely in Rust, without loading FaceFXDLL. Other characters need their own
generated mapping.
