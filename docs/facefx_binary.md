# FaceFX 1070 binary format — reverse-engineering notes

This file records what has been established about the Overlord `.fxe` files and
the runtime `FaceFXDLL.dll`. Facts are separated from inferences; unknown parts
are listed explicitly.

## Archive header (observed)

All `.fxe` files start:

```
FACE | u32 version | string app | string project | u32 1000 | u16 1 | ...
```

Overlord uses `version = 1700` (SDK 1.7.0). The header then contains a type
table (class names with counts) before the flat data stream.

### Type table

Example from `chunk_0063_id0x0_face.fxe`:

| class | count-ish field |
|---|---|
| `FxBone` | 17 |
| `FxCompiledFaceGraph` | 26 |
| `FxObject` | 28 |
| `FxActor` | 79 |
| `FxMasterBoneList` | 95 |
| `FxNamedObject` | 100 |
| `FxName` | 109 |
| `FxPhonemeMap` | 117 |
| `FxAnimGroup` | 121 |
| `FxLinkFnParameters` | 187 |

The exact semantics of the trailing numbers is still unknown; they look like
indices/counts into the flat stream.

The archive does **not** wrap objects in `[len][class name][flags][size][count]`
records in this version; those names only appear in the header type table.

## Name table

After the type table comes a flat list of length-prefixed strings:

- index 0: actor (`NewActor`)
- indices 1..29: face-rig bones (`Back_High_Attach`, `Jaw`, ...)
- then phonemes (`4Eat`, `Earth`, `If`, ...)
- then link functions (`AU4-Brow Lowerer Right`, `Blink`, ...)

Name indices are used directly in binary records.

## Animation-set files (`minionmaster.fxe`, `scarecrow.fxe`)

Object type list includes `FxAnimCurve`; the data after the name table is:

1. Curve palette:
   - 8 bytes padding/version (`0,0,1,0`)
   - u32 `clip_count`
   - u32 flags = 2
   - u32 `curve_count`
   - u32 `first_name_index`
   - `curve_count - 1` pairs `(0, name_index)` with consecutive indices.
2. `u32 total_key_count`.
3. Continuous key stream:
   - each key is `[time, value, tangent_in, tangent_out]` (4 float32)
   - version 1070 stores no per-key `u16` flag (the `FxAnimCurve` reader only
     emits that in newer archive modes)
   - curves are separated by a time reset (time decreases / goes negative).
   - Example: `minionmaster.fxe` has `0xB7 = 183` at the curve-stream start.

`parse_facefx_curve_palette()`, `parse_facefx_curve_stream()` and
`parse_facefx_named_curves()` implement this in Rust.

## Compiled face graph (`chunk_*_face.fxe`)

### Ghidra findings

- `FFXAnimationSetLoadFromFile` → `FUN_100031F0` → `FUN_10009A40` →
  `FxArchiveStoreFileFast`.
- `FxCompiledFaceGraph` load dispatch is `FUN_1000C6C0`:
  - checks version `>= 0x6A4`;
  - reads object data via `FUN_10008350` / `FUN_100085F0`;
  - then `FUN_1000D740` reads an array of `0x48`-byte records;
  - `FUN_1000D8D0` reads another array.
- `FUN_1000B290` parses one `0x48`-byte record. From its assembly:
  - `[0x00]` saved pointer/vtable
  - `[0x04]` u32
  - `[0x08]` `FxName`
  - `[0x18..0x23]` four floats
  - `[0x24]` saved u32
  - `[0x28]` array of `0x14`-byte records (`FUN_1000D5E0`)
  - `[0x30]` array of `0x20`-byte records (`FUN_1000D480`)
- Reader primitives:
  - `FUN_10008020` reads a u32/float with progress callback
  - `FUN_10015E30` reads an `FxName`
  - `FUN_10008080` reads a float
  - `FUN_100089F0` reads 4 bytes and byte-swaps for big-endian archives
- Contribution records observed in the file:
  - bone name index at `+0x18` (24) relative to an inferred record start
  - translation delta (3 floats) at `+0x1C` (28)
  - orientation/conjugate fields follow
  - bone id at `+0x44` (68)
- The compiled-face data between `0xF45` and ~`0x1300` is a sequence of
  **24-byte records**, not one 72-byte record. Observed shapes:
  - `[u32 type][u32 bone_name_index][f32 x][f32 y][f32 z][f32 w]` — contribution
    (e.g. `type=99`, name `2`, delta `(0, -0.0222, 0, -1)` at `0xF45`).
  - `[0x80000000][0][0][0][0][0]` — separator/sentinel.
  - `[u32 bone_id][f32 pos.x][f32 pos.y][f32 pos.z][f32 q][f32 0]` — bone rest
    pose (e.g. bone id `3`, `(0.1084, 0.026, 0.2773, -1)` at `0xF75`).
  - `[0][0][1][1][1][-1]` — scale/flags record.
  Three consecutive 24-byte records were previously mistaken for one 72-byte
  record; this explains the `0x48` size in `FUN_1000D740` (it allocates arrays
  of three sub-records).
- The `type` field values found so far: `6, 7, 14, 15, 24, 27, 31, 40, 79,
  94, 95, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108`.
- The `type` value is constant for all contributions of one curve, so it acts as
  a per-rig source-node id. Examples:
  - minionmaster: `99 → AU4-Brow Lowerer Right`, `95 → AU4-Brow Lowerer Left`,
    `94 → Eyebrow_Raise_Right`, `79 → AU10-Upper Lip Raiser`,
    `31 → AU30-Jaw Sideways`, `15 → Wink_Right`.
  - scarecrow: `6 → Size`, `7 → Church`, `14 → Cage`, `40 → OpenWide`.
  The ids are **not** universal across rigs. No direct `type ↔ name_index`
  table was found in the file (searched ±64 bytes), so the association is
  probably stored through an intermediate node table that is not decoded yet.
- A recurring 20-byte (`0x14`) sub-record shape was found around `0x6801`:
  `[link_fn_name_index, 1, 2, 1.0, 0]`. This matches the `0x14`-byte array
  reader `FUN_1000D5E0`. Examples: name indices `130`, `131`, `132`, `144`,
  `145`. These are likely link-function → bone/link entries, but the general
  grammar and the transition between record types are still unknown.
- Link-function records are a variable-length table; fixed 36-byte stride works
  only for a prefix (phoneme-like records). The general grammar is not known.

### Correlation evidence

Differential probes (set one curve weight to 1, all others 0, dump bone poses)
showed the face graph is linear:

- weight 0.5 gives exactly half the transform delta of weight 1.0.
- For `minionmaster`: 13 active link functions affect 29 bones.
- For `scarecrow`: 26 curve segments affect 28 bones.

These probes produced `python/out/*.json` and generated
`src/engine/assets/media/facefx_mapping.rs`.

## Tooling

- `python/facefx_mapping_probe.py` — universal probe for one rig (needs
  `facefx_dump.exe` + `FaceFXDLL.dll` **once**).
- `python/gen_facefx_mapping_all.py` — generates the Rust mapping table.
- `python/FACEFX_MAPPING.md` — workflow.

The 24-byte records are parsed by `parse_facefx_graph_records(data, start,
name_count)` into `FaceFxGraphRecord` values classified as `Contribution`,
`Sentinel`, `BoneRest`, `ScaleFlags` or `Unknown`.

The contribution `type` indexes a 36-byte link-node table starting at
`0x4E1D` for minionmaster (verified for ids `31, 43, 79, 94, 95, 99, 100,
111`). The table entries have `[u32 id][u32...8]`, e.g. id `99` is
`[99, 0, 1, 1, 1, 0, 0, 0, 4]`. `parse_facefx_link_nodes()` finds the longest
run of such records. The table does not contain curve names directly.

Ghidra confirmed that `type` is the **curve index** in the frame state:
`FFXActorInstanceRetrieveBoneTransform` reads
`curves[0x20 + type * 0x48]` and multiplies the bone delta by that value.

Correlation attempts with the name table:
- minionmaster types: `99 → AU4-Brow Lowerer Right`,
  `95 → AU4-Brow Lowerer Left`, `94 → Eyebrow_Raise_Right`,
  `79 → AU10-Upper Lip Raiser`, `31 → AU30-Jaw Sideways`,
  `15 → Wink_Right`, `28 → jaw_open`.
- The link-function table records `[len][name][u0][u1][u2]` have `u0` values
  like `100, 99, 95, 28, 43, 111` for the same names, but `u0` is not a stable
  offset from `type` (some curves differ by 1, others by 68 or more).
- Sorting the link-function entries by `u0` or by file order also does not
  reproduce the `type` values, so an intermediate mapping table is still
  missing.
- For scarecrow some names have `u0 == type` (`Size 6`, `Church 7`, `Cage 14`),
  but e.g. `OpenWide` has `u0=87` and `type=40`, so this is not a general rule.

A second table was found around `0x7000..0x8000`: printable length-prefixed
names followed by three `u32` values, e.g.
`"Eyebrow_Raise_Right", [95, 796, 1]`,
`"AU4-Brow Lowerer Left", [99, 805, 1]`,
`"Wink_Right", [111, 1342, 2]`. It is parsed by
`parse_facefx_link_functions()`. The first value is per-rig and close to, but
not identical with, the contribution `type`; its exact relation is still being
investigated.

## Exact record grammar from FaceFXDLL.dll (2026-11-20, decompilation)

Decompiled in the Ghidra project "FaceFX" (FaceFXDLL.dll):

- `FUN_1000C6C0` — `FxCompiledFaceGraph` load: checks version >= 0x6A4.
- `FUN_1000D740` — reads an array of **0x48-byte records** (the node records).
- `FUN_1000B290` — parses one 0x48-byte record (order of reads from the stream):

```text
u32 id                         (FUN_10008020)
FxName name                    (FUN_10015E30)
f32 f0, f1, f2, f3             (4 × FUN_10008080)
u32 u14_count                  (FUN_10008020)
0x14-byte array (u14_count)    (FUN_1000D5E0)
0x20-byte array                (FUN_1000D480)
```

- `FUN_1000D5E0` — the 0x14-byte array: `u32 count` followed by `count` records.
  In-memory record = 5 u32 (20 bytes): `[u32][u32][FxName][dynamic array count][dynamic array data]`.
  Each record is read by `FUN_1000AE90`: two u32 + an `FxName` (FUN_10011810),
  with a dynamically allocated array at [0xC]/[0x10].
- `FUN_1000D480` — the 0x20-byte array: `u32 count` followed by `count × 32-byte`
  polymorphic objects, each read via virtual `vtable+0xC` (FUN_1000D440).
- `FUN_100105D0` — constructs those 0x20-byte objects:
  `OC3Ent::Face::FxFaceGraphNodeUserProperty` (vtable, owner pointer, fields).
  So the 0x20 array = per-node **user properties**.
- `FUN_1000DD40` — default-initializes a 0x14 record to `[-1, -1, 0, 0, 0]`.
- Archive mode is at `param_1 + 4`; mode 0/1 requires version >= 0x6A4;
  modes 2/3/4 use a different code path. Version is at `param_1 + 0x14`.

### 0x14-record semantics (from Ghidra decompiles)

- In-memory record = 5 u32 (20 bytes), editable default from `FUN_1000DD40`:
  `[0xFFFFFFFF, 0xFFFFFFFF, 0, 0, 0]`.
- `FUN_1000AE90` reads:
  - `iVar1 = *(+4)`;
  - `FxName` at `+8` via `FUN_10011810` (`FUN_10006150`: `u32 count + count×u32`);
  - `if (iVar1 == 0)`: sets `*(+8) = 0`, reads `iVar1 = *(+12)`, zeroes
    `*(+12)` and `*(+16)`, and `FUN_10015480(iVar1 * 4)` — frees a heap array
    of u32 pointed to by `+12`.
  - So **`+4 != 0` = "has dynamic array"**, and the array at `+12`
    (elements = the freed count) is associated with the record.
- Static (archive mode 4): 0x14-array = `u32 count + count × 0x14` records
  (`FUN_1000D5E0`: `FUN_1000AE90(param_1, *stream + i * 0x14)`).

### 0x20-array semantics (from Ghidra decompiles — partial)

- 0x20-array = `u32 count + count × 32-byte` polymorphic objects, each a
  `OC3Ent::Face::FxFaceGraphNodeUserProperty` (per `FUN_100105D0`), read via
  `vtable+0xC` (`FUN_1000D440` is invoked from `FUN_1000D5E0` for cleanup).
- `FUN_1000D480` reads `count` (from the stream) and loops reading each
  32-byte object via the per-object virtual reader.
- The semantic meaning of the user-property fields is still open: needs real
  minionmaster data (absent from the bundle) or the game DLL.

### Mapping link-function → contribution — status

The 0x14 records carry `[u32][u32][FxName][dynamic array]` — a plausible place
for the intermediate mapping (the first u32 could be the contribution `type`,
the `FxName` the link-function name), but no stable relation has been found yet.

**Signature search (2026-11-20):** tried to locate the link-function table by
the `FUN_1000AE90` 0x14-record signature (`[u32][u32][FxName][dynamic array]`):
- scanned `minionmaster.fxe` and `scarecrow.fxe` for
  `[name_index, 1, 2, 1.0f32, 0]` (the older shape from the doc) — 0 hits;
- scanned for `[u32][u32][len][ASCII curve name]` — 0 hits (the `FxName`
  reader `FUN_10011810` calls `FUN_10006150`, so the on-disk FxName is probably
  a name-table *index*, not an inline string).
So the 0x14 record grammar in memory is known, but its on-disk layout and the
link-function table remain unlocated.

Decompiled `FUN_10006150` (the on-disk `FxName` reader): it reads a `u32` count
from the stream, allocates `count * 4` bytes and fills an array of `u32`
(via `FUN_10005B40`). So an on-disk `FxName` is **not** a length-prefixed ASCII
string — it is a `u32 count` followed by `count × u32` values. That explains
why the `[u32][u32][len][ASCII]` signature search produced 0 hits.

Next: determine the meaning of the FxName u32 array (name indices? UTF-32
characters?) to build the on-disk 0x14-record signature. The per-rig runtime
probe (`python/facefx_mapping_probe.py` + `facefx_dump.exe` + `FaceFXDLL.dll`)
still works and produces `src/engine/assets/media/facefx_mapping.rs`.
The per-rig runtime probe (`python/facefx_mapping_probe.py` +
`facefx_dump.exe` + `FaceFXDLL.dll`) still works and produces
`src/engine/assets/media/facefx_mapping.rs`.

**Important correction (2026-11-20):** raw-byte inspection of `minionmaster.fxe`
around `0xF0..0x160` shows the name table is a flat run of `[u32 len][ASCII]`:
`Actor`, `idle_minionmaster`, `AU4-Brow Lowerer Right`, `AU4-Brow Lowerer Left`,
`Eyebrow_Raise_Right`, ... There are **no** `u0/u1/u2` fields after those names.
The earlier `parse_facefx_link_functions()` scan of `[len][name][u0][u1][u2]`
was misparsing this table: `u0` was the *next string length*, and `u1/u2` were
ASCII bytes (e.g. `values = [21, 758404417, 2003792450]`). A plausibility filter
(`values[1] < 0x10000 && values[2] < 0x10000`) now removes those false entries
(226 → 1 in `minionmaster.fxe`). The `type → curve name` table is still missing;
the real link-function table has a different layout.

## Auto-detection of the compiled-face record stream (2026-11-20)

The 24-byte record stream start is **not** stored in the header and is **not
4-byte aligned** in real files. `find_facefx_graph_start(data, name_count,
min_run)` in `crates/treovl-core/src/engine/assets/media/facefx_archive.rs`
scans every byte offset, keeps the longest run of consecutive classified
(non-`Unknown`) records and returns `(offset, records)`.

Real result:
`Expansion_RaisingHellPack_Resources_Exp - Character Bob\assets\facefx\chunk_0105_id0x0_face.fxe`
(27946 bytes, 118 names) → stream at **0x44c7**, 24 records:

```text
rec @0x44c7 Contribution first=54 second=25 values=[-0.009446766, 0.0, -0.0047622677, -1.0]
rec @0x44df Sentinel     first=0x80000000 second=0 values=[0,0,0,0]
rec @0x44f7 Contribution first=56 second=25 values=[-0.0035017338, 0.001364626, 0.0, -1.0]
rec @0x450f Sentinel     ...
```

A plausible 24-record run is Contributions alternating with Sentinels; the
values are real bone deltas (≈±0.01) and quaternion w=-1.

The classifier was tightened: subnormal floats (`f32::from_bits(1)`) must not
count as bone deltas (a byte-wise scan otherwise finds false runs). Covered by
unit tests `find_graph_stream_finds_unaligned_run` and
`find_graph_stream_rejects_subnormal_garbage`.

### Negative results about the contribution `type`

Tested on `minionmaster.fxe` (1079249 bytes, 452 names, curve palette:
389 clips / 25 curves; `curve[0] = AU4-Brow Lowerer Right`,
`curve[2] = Eyebrow_Raise_Right`, `curve[6] = AU30-Jaw Sideways`):

- `type` is **not** an index into the animation-set curve palette
  (curve 0 ↔ type 99, curve 2 ↔ type 94, curve 6 ↔ type 31).
- `type` is **not** an index into the FXE name table
  (`names[99] = d0_cs_intro@100@90`, `names[31] = Oat`,
  `names[15] = Squint_Right` — not the curve names).
- The early `[len][name][u0][u1][u2]` table (misparsed type-table at 0x3b+)
  gives small `u0` values (AU4-Brow Lowerer Right = 21,
  Eyebrow_Raise_Right = 18, Wink_Right = 9, Church = 6) — not the
  contribution `type` either.

## Compiled face graph streams — current state (2026-11-20)

### The Expansion rig graph (`chunk_0105_id0x0_face.fxe`, 27946 bytes, 118 names)

The stream found by `find_facefx_graph_start` (0x44c7, 24 records) is the
24-byte format documented above (Contribution/Sentinel alternating). It is
**not** the 0x48 format:

- 11 contributions: `first = 54..64, 87` (bone ids in the rig), `second = 25`
  (name index), values ≈ ±0.01 (real bone deltas, quaternion w = -1).
- Followed by the terminal `BoneRest` (first=26, pos ≈ [0.033, 0.0285, -1, -0])
  + `ScaleFlags` [0,0,1,1,1,-1] at 0x46d7/0x46ef — matches the documented
  grammar (`rec @0x46d7 kind=BoneRest ... rec @0x46ef kind=ScaleFlags`).

The 0x48-node parser `FaceFxGraphNodeRecord`/`parse_facefx_graph_node_records()`
(added 2026-11-20, see the decompile note above) finds only 1 bogus record on
this file — the 24-byte stream has a different layout, as expected.

#### FG decomp — static-compatibility notes

- `parse_facefx_curve_palette(fg, 2451)` → **None**: at the name-table end the
  words are `pad1=0, pad2=0, version=28, pad3=1` (needs `version==1`,
  `flags==2`, `curve_count>0`) — so the minionmaster-style curve-palette/
  curve-stream layout does **not** exist in the FG file.
- Consequently `parse_facefx_named_curves` (which reads the SET curve stream,
  not the graph) returns nothing, and `native_facefx_clips` returns
  empty. FG is *graph-only*: the runtime curve weights live in the game DLL.
- All 11 contributions: `second = 25` → `names[25] = "Lips_Lower_Outer_L"`
  (a bone of the rig), `first` = 54..87 (node ids). Matches the runtime-probe
  mapping (expansion.json: `AU30-Jaw Sideways` → Lips_Lower_Outer_L).
- Graph end 0x4707. Tail from 0x4707 (uninterpreted):
  `[0, 0x80000000, 0x80000000, 0x7fffffff, 1.0f]` then
  `[28, 0, 26, floats...]` — different from minionmaster's palette layout.
- Quaternion note: the `w = -0` in BoneRest (2^-127, i.e. zero with the sign
  bit) is the usual zero quaternion w — same convention as minionmaster's
  terminal BoneRest.

### minionmaster

`minionmaster.fxe` (1079249 bytes) is the master **animation set**
(FxAnimSet/FxAnimGroup/FxNamedObject; 452 names, palette: 389 clips / 25
curves). It contains **no** compiled-face-graph (`FxCompiledFaceGraph` strings
not present; the `FxCompiledFaceGraph` objects live in the game DLL, which is
not in this bundle). `assets/facefx/chunk_0063/0064_face.fxe` are other
(non-face) chunks. The minionmaster mapping therefore comes from the
per-rig runtime probe:

- `python/out/minionmaster.json` — 25 curve names → bone changes (28 rest
  bones), generated by `facefx_mapping_probe.py` (FACEFX_MAPPING.md).

## Mapping link-function → contribution — status (2026-11-20)

- minionmaster: **done via runtime probe** — mapping in
  `python/out/minionmaster.json`, embedded as rig `"minionmaster"` (R0) in
  `crates/treovl-core/src/engine/assets/media/facefx_mapping.rs` (FACEFX_RIG_MAPPINGS).
- Expansion: **done via runtime probe** — `python/out/expansion.json`
  (25 curves, 28 rest bones, 10 curves with bones, generated against
  `chunk_0105_id0x0_face.fxe`), embedded as rig `"expansion"` in
  `facefx_mapping.rs`.
- Static finding worth keeping: Ghidra-verified type table (36-byte link
  nodes) — in minionmaster `type → curves[0x20 + type*0x48]` at runtime; the
  node table for minionmaster is not fully enumerated statically.

## Unknown / not implemented

- Full static parser for `FxCompiledFaceGraph` 1070:
  - ✅ exact record grammar (0x48 node record, 0x14 and 0x20 arrays — see above),
  - mapping from link-function records to contribution records — **done via runtime probe** (above),
  - per-field semantics of the 0x14/0x20 sub-arrays — partially known
    (0x20 = `FxFaceGraphNodeUserProperty` objects; 0x14 = 5-u32 records with an
    FxName + dynamic array, exact field meanings still unknown).
- Universal static bone-dump without a one-time runtime probe for each new rig.
