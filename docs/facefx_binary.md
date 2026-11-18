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

## Unknown / not implemented

- Full static parser for `FxCompiledFaceGraph` 1070:
  - exact record grammar in the flat stream,
  - mapping from link-function records to contribution records,
  - per-field semantics of the `0x14` and `0x20` sub-arrays.
- Universal static bone-dump without a one-time runtime probe for each new rig.
