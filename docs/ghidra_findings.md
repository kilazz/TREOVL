# Ghidra findings (Overlord.exe.unpacked.exe)

Date: 2026-11-19

Binary:
```text
E:\Games\SteamLibrary\steamapps\common\Overlord\Overlord.exe.unpacked.exe
PE32 x86, image base 0x400000
```

`testapp.exe` is essentially the same binary plus a `.bind` section and a different entry point; it was not analysed separately.

## 1. `type_id` is a C++ class type id

Ghidra decompilation confirmed that each asset class has a virtual
getter returning a constant type id.

### Virtual getters

```text
0x70FE20 → return 0x46304A   Projectile
0x670440 → return 0x464003   Actor
0x465A90 → return 0x41004B   Object
0x496F00 → return 0x410624   Material
0x7781B0 → return 0x46BA00   FaceFX
0x4C7190 → return 0x40000B0  Event
```

### Family predicates

```text
0x70FDB0  Projectile-like:
    0x46304A | 0x46461D | 0x461043

0x6704A4  Actor-like:
    0x464003 | 0x464019

0x4B0D44  Object-like:
    0x41004B | 0x410025 | 0x1

0x496E84  Material-like:
    0x410624 | 0x410604 | 0x410602 | 0x410025 | 0x1

0x778224  FaceFX-like:
    0x46BA00 | 0x400005F | 0x410025 | 0x1

0x4C7204  Event-like:
    0x40000B0 | 0x73003F | 0x410025 | 0x1
```

Interpretation:

- `type_id` in a chunk header is a game class identifier.
- Several ids can belong to the same asset family.
- `0x1`, `0x410025`, `0x923434` appear as generic/base-like ids in predicates.
- This explains why different `type_id_hex` values can have nearly identical
  container structure.

These variants were added to `type_id_name()`, `projectile_template()` and
`material_template()`.

## 2. Strings observed in the binary

Useful strings:

```text
0x530B20  "The file does not contain a valid container object."
0x55A1E0  "SYSTEM_RPK@MULTIPLAYER_STATUS_INFO@CONNECTION_LOST_PC"
0x55C454  "System Content1.rpk"
0x55C468  "System Content2.rpk"
0x55C47C  "Interface Patch.rpk"
0x55C490  "Interface.rpk"
```

The container error string is referenced from `FUN_008757EB`, which is a large
HRESULT/error-message table; it did not directly expose the container parser.

## 3. Constants observed

Raw byte constants in the binary:

```text
DEADBEEF little-endian  ef be ad de   (footer magic 1)
FEEDDEAF little-endian  ad de ed fe   (footer magic 2)
DEADBEEF big-endian     de ad be ef
FEEDDEAF big-endian     fe ed de af

0x0046304A  Projectile main id
0x00464003  Actor main id
0x0041004B  Object main id
```

Code references to the type constants were found as `cmp eax, imm32` and
`mov eax, imm32`, which led to the getters/predicates above.

## 4. Vtable slots

The type getters are referenced from data, not directly from code. Observed
vtable/data slots:

```text
Projectile getter 0x70FE20 → slot 0x9AC404
Actor      getter 0x670440 → slot 0x993B84
Object     getter 0x465A90 → slots 0x962F9C, 0x967524
Material   getter 0x496F00 → slot 0x964D3C
FaceFX     getter 0x7781B0 → slots 0x980D74, 0x9BE0D4
Event      getter 0x4C7190 → slots 0x96903C, 0x96B8E4
```

No direct code references to these individual slots were found, which means
the vtable base is loaded elsewhere and the slot is called through an offset.
Following the vtable base is the next step for finding the parser dispatcher.

## 5. Vtable bases and FaceFX constructor

A direct code reference to a vtable base was found:

```text
0x777170  FUN_00777170(undefined4 *param_1)
    *param_1 = &PTR_FUN_009BDFC4;   // vtable base
```

This confirms that the FaceFX type-getter slot `0x9BE0D4` is at offset
`0x110` inside the vtable based at `0x9BDFC4`.

Additional FaceFX-related code:

```text
FUN_00776C00 uses "Resources\\FaceFX\\"
```

This confirms where the editor should look for `.fxa/.fxe` files.

## 6. Vtable bases found in constructors

Further constructor decompilation found explicit vtable base assignments:

```text
Projectile constructor @ 0x6EA93A:  *obj = &PTR_FUN_009AC324
Actor      constructor @ 0x6703E3:  *obj = &PTR_FUN_00993B6C
Object     constructor @ 0x4ADCE9:  *obj = &PTR_FUN_0096750C
Material   constructor @ 0x48B9CC:  *obj = &PTR_FUN_00964C48
Event      constructor @ 0x4C2C5D:  *obj = &PTR_FUN_00968FA0
FaceFX     constructor @ 0x777170:  *obj = &PTR_FUN_009BDFC4
```

Slot offsets from base:

```text
Projectile getter 0x9AC404 - base 0x9AC324 = 0xE0
Actor      getter 0x993B84 - base 0x993B6C = 0x18
Object     getter 0x967524 - base 0x96750C = 0x18
Material   getter 0x964D3C - base 0x964C48 = 0xF4
Event      getter 0x96903C - base 0x968FA0 = 0x9C
FaceFX     getter 0x9BE0D4 - base 0x9BDFC4 = 0x110
```

A common vtable/data pointer `0x95A4EC` appears in many constructors, probably a
shared destructor/base implementation.

## 7. Open questions for future Ghidra work

- Footer `hash2`: how is it calculated?
- Container parser: find the code that validates TOC and control byte.
- Tag semantics: `0x3481`, `0x5B8D44`, `0x377BA927`, etc.
- `ai_actions` TLV layout.
- exact meaning of raw_flags bits.
- compression/endian variants for non-PC packages.

## 8. Current archive-level understanding

`.prp` layout:

```text
[ HEADER 176 bytes ][ PAYLOAD recursive container tree ][ FOOTER 16 bytes ]
```

Header:
```text
magic[4]
major_version u16
minor_version u16
file_id u32
data_size u32
pack_name[160]
```

Footer:
```text
0xDEADBEEF
0xFEEDDEAF
original_crc32
hash2
```

Payload is a recursive container tree using small/large TOC entries. Leaves are
written as `chunk_XXXX_id0xXX.bin`.

## 9. Archive-level roundtrip results — FIXED

Initial test showed `Interface Patch.prp` failing archive-level roundtrip.
Root cause: v2 JSON for typed containers stores top-level `type_id`/
`type_id_hex`, but the generic v2 import path only looked under
`_engine_metadata`. As a result, `sync → pack` rebuilt typed containers without
their 4-byte `type_id` header.

After the fix, all tested archives are byte-for-byte identical:

```text
Character Archie.prp  roundtrip=True  2915402 bytes
Interface Patch.prp   roundtrip=True   750032 bytes
TutorialMessages.prp  roundtrip=True     8803 bytes
System Content2.prp   roundtrip=True 63999888 bytes
System Content1.prp   roundtrip=True 64310378 bytes
```

## 10. Additional archive roundtrip sample

A broader sample of 15 archives was tested:

```text
14 / 15 roundtrip=True
1  / 15 roundtrip=False
```

Only `Exp - System.prp` failed:

```text
original  4228302
rebuilt   4228240
difference 62 bytes
```

The 62 bytes come from three rewritten chunks:

```text
chunk_0370_id0x37   144 → 125  (-19)
chunk_0371_id0x38   139 → 120  (-19)
chunk_0372_id0x39   142 → 118  (-24)
```

`chunks_vanilla` versions contain a valid 13-entry TOC. After `sync`, the working
chunks still claim 13 entries but only 8 slices are valid and several entry ids
are corrupted. So this is a TOC re-encoding bug in the asset importer, not a
parser loss.

## 11. Not yet proven

- Footer `hash2` semantics remain unknown.
- Fixed — see sections 9/10 (archive-level roundtrip now passes on `Exp - System.prp`).
- Dispatcher found — sections 12/16.
- Tag semantics — section 16 (see also 15: footer `hash2`).
- Footer magic handling code was found at `0x448168` and `0x448251`:
  `DAT_deadbeef` / `0xFEEDDEAF` are compared and written there, but the second
  footer value is still copied/`0x80004005`-style status rather than recomputed
  in those functions. The `FUN_0087C45E` helper seen near `DEADBEEF` XORs is only
  a signed division helper, not the hash.

## 12. Dispatcher — `FUN_00665780` @ 0x665780

The engine dispatches on `type_id` in **FUN_00665780**. It is the static
type-id → parser table: it issues `FUN_00443af0(type_id, parser)` calls.
`FUN_00443af0` @ 0x443af0 is the registration entry point.

Full registration table (type_id → parser), from the decompilation:

```text
0x463033 → FUN_006712f0
0x463034 → FUN_00670cb0
0x463036 → FUN_00670bf0
0x463035 → FUN_00670b30
0x4000098 → FUN_00670a80
0x464016 → FUN_00670860
0x464017 → FUN_00670660
0x464018 → FUN_006704e0
0x464019 → FUN_00670370
0x464016 → FUN_00670f80
0x464017 → FUN_00602b0
0x464018 → FUN_006701f0
0x464019 → FUN_00670130
0x464016 → FUN_00670070
0x464017 → FUN_0066ffa0
0x464018 → FUN_0066fed0
0x464019 → FUN_0066fcb0
0x400009 → FUN_0066fbf0
0x400009 → FUN_0066fb20
0x40000a → FUN_0066fa50
0x46b002 → FUN_0066f980
0x46b002 → FUN_0066f800
0x46b002 → FUN_0066f680
0x46b002 → FUN_0066f500
0x46b002 → FUN_0066f380
0x46b002 → FUN_0066f1e0
0x46b002 → FUN_0066f060
0x46b002 → FUN_0066eec0
0x46b002 → FUN_0066ecf0
0x46b002 → FUN_0066eb70
0x46b002 → FUN_0066eaa0
0x46b039 → FUN_0066e930
0x46b039 → FUN_0066e720
0x400009 → FUN_0066e4e0
0x46b002 → FUN_0066e360
0x46b015 → FUN_0066e140
0x46b002 → FUN_0066dfc0
0x46b002 → FUN_0066ddd0
0x400009 → FUN_0066dd20
0x400009 → FUN_0066dc50
0x400009 → FUN_0066db80
0x400009 → FUN_0066dac0
0x400009 → FUN_0066da00
0x40000a → FUN_0066d930
0x400009 → FUN_0066d870
0x400009 → FUN_0066d7b0
0x400009 → FUN_0066d6f0
0x400009 → FUN_0066d630
0x400009 → FUN_0066d550
0x400009 → FUN_0066d490
0x400009 → FUN_0066d3e0
0x400009 → FUN_0066d310
0x46b01a → FUN_0066d160
0x46b01a → FUN_0067ed70
0x46b01a → FUN_0066cfc0
0x46b01a → FUN_0066cdb0
0x410604 → FUN_00498da0
0x400009 → FUN_004a2910
&DAT_00923434 → FUN_004a2860
&LAB_00904954 → FUN_004a2790
0x405947 → FUN_004a26b0
0x405945 → FUN_004a24a0
&LAB_00909544 → FUN_004a23e0
0x41010b → FUN_004a21f0
0x400009 → FUN_004a1f50
0x40000a → FUN_004a1de0
0x41062f → FUN_004a1b90
0x41062f → FUN_004a1970
0x410025 → FUN_004a18b0
0x400009 → FUN_004a17f0
0x410025 → FUN_004a14f0
0x400009 → FUN_004a1420
0x41003d → FUN_004a1230
0x410025 → FUN_004a1180
0x410012 → FUN_004a10a0
0x410025 → FUN_004a0fe0
0x400009 → FUN_004a0f20
0x410041 → FUN_004a0cc0
0x410041 → FUN_004a0be0
0x410041 → FUN_004a0a20
0x410025 → FUN_004a0970
0x410072 → FUN_004a08b0
0x410072 → FUN_004a07f0
0x410072 → FUN_004a0720
0x410072 → FUN_004a0650
0x410025 → FUN_004a05a0
0x400009 → FUN_004a04e0
0x40000d → FUN_004a0370
0x410025 → FUN_004a02c0
0x41004e → FUN_004a0200
0x41004e → FUN_004a0150
0x410025 → FUN_004a00a0
0x4000072 → FUN_00719910
0x4000075 → FUN_00719850
0x400a00b → FUN_006c2dd0
0x4000074 → FUN_00719790
0x400005d → FUN_007196c0
0x4000073 → FUN_007195f0
0x400009 → FUN_00719540
0x463033 → FUN_00719480
```

Registration entry point — `FUN_00443af0` decompilation:

```c
undefined4 FUN_00443af0(void)
{
  int iVar1;
  undefined *in_stack_ffffffe4;
  undefined4 local_18;
  undefined1 local_10[16];

  FUN_00450750(local_10 + -0xc, local_10 + -0x10);
  iVar1 = DAT_00a7c774;
  if ((in_stack_ffffffe4 == 0) || (in_stack_ffffffe4 != &DAT_00a7c770)) {
    FUN_008787df();
  }
  if (local_18 == iVar1) {
    FUN_00450080(local_10, local_10 + -0xc);
    return 0;
  }
  return 0x80004005;
}
```

(The decompiler names the function `FUN_00443af0(void)` while callers pass
`(type_id, parser)` — the map insert is likely inside `FUN_00450750`.)

## 13. Family predicates (type_id sets)

```text
0x70FDB0  Projectile:
    param_1 == 0x46304A | 0x46461D | 0x461043

0x6704A4  Actor:
    in_EAX == 0x464003 | 0x464019

0x4B0D44  Object:
    in_EAX == 0x41004B | 0x410025 | 0x1   (vtable-ptr compares)

0x496E84  Material:
    in_EAX == 0x410624 | 0x410604 | 0x410602 | 0x410025 | 0x1

0x778224  FaceFX:
    in_EAX == 0x46BA00 | 0x400005F | 0x410025 | 0x1

0x4C7204  Event:
    in_EAX == 0x40000B0 | 0x73003F | 0x410025 | 0x1
```

### `FUN_0066a6c0` — generic Actor-family fallback

```c
bool FUN_0066a6c0(code *param_1)
{
  if (((param_1 == (code *)0x463035) || (param_1 == (code *)0x4000074)
       || (param_1 == (code *)0x400000b))
      || ((param_1 == (code *)0x400005f) || (param_1 == FUN_00410020 + 5)
          || (param_1 == (code *)&DAT_00923434))) {
    return true;
  }
  return param_1 == (code *)((int)&IMAGE_DOS_HEADER_00400000.e_cparhdr + 1);
}
```

### Actor gap

The reference to `0x464003` @ 0x66582f inside FUN_00665780 has no visible
`FUN_00443af0(0x464003, ...)` entry in the decompiled table — dump disassembly
at 0x66582a–0x6658cd to see how the Actor main id is dispatched.

## 15. Footer `hash2` — formula still unknown

Footer layout (16 bytes at the end of the file):

```text
offset  size  field
0       4     0xDEADBEEF  (magic1)
4       4     0xFEEDDEAF  (magic2)
8       4     original_crc32
12      4     hash2
```

- Overlord does **not** recompute hash2 when packing — it preserves the
  original footer value (`pack → unpack → pack` roundtrip is byte-identical;
  cmp_prp shows identical hash2 on re-pack). The formula lives in the original
  game packer, which is not present (Overlord.exe only copies the value).
- Empirical candidates tried (all ≠ hash2):
  `crc32(header)`, `crc32(payload)`, `crc32(magic)`, `crc32(pack_name)`,
  `crc32(crc)`, `crc32(crc + DEADBEEF)`, `crc32(file)` variants.
- Observed values:
  - `0x10c` (268) — Character Archie, Human Standard [Shared], and 166 other
    archives (168 total);
  - `0x110` (272) — Exp - System, and others (~78);
  - `0x7c809b8b` — Interface Patch, Interface, System Content1,
    System Content2, TutorialMessages (the five system archives).
- Notable: Archibald and Human Standard [Shared] share hash2 = 0x10c despite
  different pack names and original CRCs.

Status: **footer hash2 — not identified** (see "Not yet proven" item 1).

## 16. Tag semantics — TREActor (Overlord)

### TREActor vtable

```text
0x993B6C  Actor vtable base (Actor constructor: *obj = &PTR_FUN_00993B6C)
```

### Dispatchers

Two dispatchers (both call `FUN_00443af0(type_id, parser)`):

1. **FUN_00665780** — full table documented in section 12
   (projectiles 0x463033-36, actor variants 0x464016-19, faces 0x46b002/0x46b039/0x46b015/0x46b01a,
   characters 0x410025/0x41004e/0x410072/0x41062f/0x41010b/0x405947/0x405945, objects 0x400009/0x40000a/0x4000003/0x4000098).
2. **FUN_00582350** @ 0x582350 — second dispatcher (registered lazily via `DAT_00a7c664`):
   registers the **AI action** type ids:

```text
0x00460755 → FUN_00586fe0
0x00460754 → FUN_00586f20
0x00460754 → FUN_00586e60
0x00460754 → FUN_00586da0
0x00460756 → FUN_00586ce0
0x00460754 → FUN_00586c00
0x00460750 → FUN_005868b0
0x460730  → FUN_00584d60
0x460736  → FUN_00584b30
0x46073a  → FUN_00585040 / FUN_005849c0
0x460730  → FUN_00584600
(plus 0x400001a/18/1b/1c/6a/03/a7/13/09/93/0e/15/55/5f/98/0a/14/65 → FUN_0058xxxx parsers)
```

All those "parsers" (FUN_00584600, 0058b0b0, 0058d4d0, 00585100, ...) are object
constructors — they init vtables and malloc; the actual TLV walk for characters and
actions is done by the engine container parser and the Rust-side scanners.

### TREActor tag ids (Rust `field_schema.rs`, class TREActor | TREPlayerActor | TRECaptiveObject)

```text
21  character_name        22  entity_handle        23  is_enabled
30/31 model_binding       44  impact_vfx           45  secondary_vfx
50/70 animation_states    86  socket_offsets (also 128)
88  ai_actions            95  behavior_state_flags
100 threat_level          101 is_elite_or_boss
112 ai_behaviors          114 alert_distance      117 effect_receptors
146 transformations
```

### AI actions

- AI actions are nested typed containers with action type_ids
  `0x00460750`–`0x00460756` (table found in Ghidra at 0x5829bf, in function
  `FUN_00582350`; hits also in code at 0x586a85, 0x586b61, 0x586bd1).
- Rust-side parser: `parse_ai_actions_detailed` (`crates/treovl-core/src/engine/assets/character/actor/ai.rs`):
  - scans nested containers; actions have `hi == 0x0046 && mid == 0x07 or 0x47`;
  - action object fields (from `fields`): name = tag **20 or 21** (length-prefixed string),
    plus f32 fields at tags **26/28/30** (e.g. range/duration/speed);
  - `is_plausible_action_name` filters out bone/camera names (wrist, finger, head,
    "_l"/"_r", etc.) and image extensions (.tif/.dds/.png) → recorded in
    `ai_actions_discarded` with reason (`image_name`, `bone_or_non_action_name`).
- C++ side: parsers are constructors; the TLV loop is in the engine container
  walker — the action tags and field meanings above are from Rust + Ghidra constants.

### effect_receptors

- Tag **117** (`effect_receptors`). C++ side: `FUN_00728090` @ 0x728090
  (references type_id 0x00460754 @ 0x7280cb).

### socket_offsets

- Tags **86 and 128** (`socket_offsets`).
- Rust: `character/import.rs` line 516 — `elements.push((128, build_actor_attachments(&parsed.socket_offsets, endian)))`
  — sockets are appended as a typed container with tag 128.

### Status

- TREActor vtable: identified (0x993B6C).
- Dispatcher→parser mapping: documented (sections 12 + 16).
- AI action TLV fields (tags 20/21/26/28/30) and plausibility filter: documented
  from Rust (`ai.rs`); cross-checked with the action type_id table in Ghidra.
- effect_receptors / socket_offsets C++ parsers: partially identified
  (FUN_00728090, constructor-style).
- Remaining: verify the C++ TLV loop that dispatches tags 88/128/117 for characters
  (the FUN_004a* family parsers are constructors; the engine walker is the TLV loop).
- Roadmap tags `0x3481`, `0x5B8D44`, `0x377BA927` — not found as LE u32
  sequences anywhere in this binary (Python scan of the file, whole range).
  Either they appear in decompressed data at runtime or this binary predates them.

Open items are in section 11 (see also section 17 for UI screens).

## 17. Mini-TLV inside UI screens

UI screens = typed containers with type_id `0x00710023`. The UI screen table
lives in the element with **tag 1** of the container (`parse_with_schema` in schema.rs).

### Structure (Rust side)

- `parse_ui_screen` (schema.rs:132):
  - pattern `[04 00 71 00 81]` at the first occurrence (the Rust scan requires
    the first occurrence to be at position ≤ 16);
  - `count` (u32) at base+5;
  - entries start at base+9: `(id u16, flags u16, offset u32)` — for `i == 0`
    there are 2 extra bytes between `flags` and `offset`.
- Each entry points (`base + offset`) at the nearest printable ASCII run
  (`read_nearby_ascii`), e.g. `'Main_Window_Frame.TIF[0]'`.
- `parse_ui_screen_table` (validator.rs:375) — same structure; creates TagNodes
  with context `"ui_screen_entry"`.

So the "mini-TLV" inside a UI screen = the per-entry triple
`(tag id, flags, offset)` referencing ASCII text elsewhere in the chunk.

### Real dump — `Resources_Interface\chunks\chunk_0279_id0x0.bin` (pattern at 66)

```text
pattern idx 66, count 21
[0] id=0x14 flags=0x16 off=10962 text='Main_Window_Frame.TIF[0]'
[1] id=0x17 flags=0x0 off=10982 text='F[0].........[MAIN_TEXT]'
[2] id=0x19 flags=0x0 off=10986 text='.........[MAIN_TEXT]IMG\'
[3] id=0x1a flags=0x0 off=10990 text='.....[MAIN_TEXT]IMG\0...'
[4] id=0x1b flags=0x0 off=10994 text='.[MAIN_TEXT]IMG\0....Tex'
[5] id=0x1d flags=0x0 off=10995 text='[MAIN_TEXT]IMG\0....Text'
[6] id=0x1f flags=0x0 off=10996 text='MAIN_TEXT]IMG\0....Text_'
[7] id=0x21 flags=0x0 off=10997 text='AIN_TEXT]IMG\0....Text_B'
[8] id=0x28 flags=0x0 off=11001 text='TEXT]IMG\0....Text_Black'
[9] id=0x8c flags=0x0 off=11005 text=']IMG\0....Text_Black35%.'
[10] id=0x8d flags=0x0 off=11009 text='\0....Text_Black35%.TIF.'
hex at base: 04 00 71 00 81 15 00 00 00 14 00 16 00 00 00 d2 2a 00 00
             17 00 00 00 e6 2a 00 00 19 00 00 00 ea 2a 00 00 1a 00 00 00 ee 2a ...
```

Note the id/flags pattern: ids like 0x14 (text), 0x28, 0x8c, 0x8d — flags 0x16 on the
first entry, 0 elsewhere; text strings resolve via offsets to ASCII in the chunk.

### C++ side

- type_id `0x00710023` referenced in `FUN_0056a5d0` @ 0x56a5d0 (UI screen dispatcher —
  registers 0x710000, 0x710002, 0x71000e, 0x71000c, 0x710010, 0x710014, 0x710016,
  0x410025, 0x410027, 0x410041, 0x710002, 0x710002, ... → parsers
  `LAB_0056cbe0`, `LAB_0056cb70`, `LAB_0056cb00`, `LAB_0056ca80`, `LAB_0056c7c0`,
  `LAB_0056c750`, `LAB_0056c6d0`, `LAB_0056c4f0`, `LAB_0056c290`, `LAB_0056c220`,
  `LAB_0056c1a0`, `LAB_0056c100`, `LAB_0056c080`, `LAB_0056bff0`, `LAB_0056bf40`,
  `LAB_0056bed0`, `LAB_0056bc50`, `LAB_0056b530`, `LAB_0056b4b0`, `LAB_0056b330`,
  `LAB_0056b160`, `LAB_0056b0f0`, `LAB_0056b070`, `LAB_0056af10`, `LAB_0056aea0`,
  `LAB_0056ada0`, `LAB_0056ad20`, `LAB_0056a870`).
- All those parser addresses (0x56cbe0, 0x56cb00, 0x56ca80, ...) are object
  constructors in this build (malloc + vtable init, no TLV parse) — decompiled
  (`DecompList8`). The UI screen table structure is therefore documented from
  the Rust side; the C++ parsing of the screen itself is not fully mapped.
- type_id 0x00710023 found in 998 chunk locations (challenge packs).

Status: **mini-TLV structure documented** (Rust structure + real dump + C++ dispatcher).
Remaining: C++ parse loop for the UI screen data itself.

## 18. FaceFX — FXE format (the universal static FxCompiledFaceGraph)

FXE files (`.fxe`) — FaceFX compiled graphs — live in `assets\facefx\`
(both in the game root and unpacked archives). Real examples:
`female.fxe` (54590), `scarecrow.fxe` (88205), `chunk_0105_id0x0_face.fxe` (27946).

### Header (from real dumps)

```text
00000000  46 41 43 45 a4 06 00 00 10 00 00 00
          "FACE"  u32(0x6a4)  u32(16)  "Triumph Studios\0" (at 0x0C)
0000001C  09 00 00 00
00000020  "Overlord\0"                   (at 0x20)
00000029  E8 03 00 00 01 00 07 ...       (values follow)
```

Notes:
- Magic `"FACE"` (4 bytes) at 0x00.
- `0x6a4` = 1704 at 0x04 — constant across all dumps — likely the static
  graph size or a version stamp.
- `16` at 0x08 — string length of the next string.
- `"Triumph Studios\0"` (0x0C-0x1B) — file creator/author.
- `"Overlord\0"` at 0x20 — second string.
- `E8 03 00 00` at 0x29 = 0x3E8 (1000?) — a value after the strings.

### Graph structure (universal static FxCompiledFaceGraph)

The graph is a tree of "FxObject"-family nodes (strings at 0x3F+):
`FxObject`, `FxAnim`, `FxAnimSet`, `FxNamedObject`, `FxName`, `FxAnimCurve`,
`FxAnimGroup`. Node names/values are embedded strings (the rig name —
e.g. `scarecrow`, `female` — and the clip names — e.g. `bobintro`,
`d0_cs_intro@100@10`, `R_Lip_State`, `L_Lip_state`).

Face curves (named anim curves, "the universal static" set):
`Orientation Head Pitch`, `Orientation Head Roll`, `Orientation Head Yaw`,
`Gaze Eye Pitch`, `Gaze Eye Yaw`, `Emphasis Head Pitch`, `Emphasis Head Roll`,
`Emphasis Head Yaw`, `Emphasis Hea[d Yaw]`, `Eyebrow Raise`, `Blink`,
`R_Lip_State`, `L_Lip_state`, `Eyes_X_Rot`, `Eyes_Y_Rot`, `AU9-Nose Sneer`...

### C++ side

- FaceFX type_id: `0x46BA00` (`fn_7781b0` @ 0x7781b0).
- The dispatcher table (`FUN_00665780`) does NOT contain `0x46ba00` — the
  FaceFX type is not registered there — so the FXE parse is not via the
  type_id dispatcher (or registered elsewhere).
- Interesting: the runtime "universal static" graph — `0x6a4` (1704) — the
  constant size of the graph? The FXE file sizes vary (19..88205) — so
  `0x6a4` is not the file size — it's likely the static graph struct size.

### Status

- FXE header + node types: documented from real dumps.
- Universal static graph: partially (strings + header).

## 19. FaceFX — animation blob layouts (universal static FxCompiledFaceGraph)

The "universal static FxCompiledFaceGraph" — the FXE contains a compiled
face graph — the same structure is universal (shared across rigs) — the
animation data lives inside the FXE.

### FXE structure (observed in real dumps)

```text
offset  size       content
0x00    4          "FACE" magic
0x04    4          u32 0x6a4 (1704 — constant, likely the static graph size)
0x08    4          u32 16 (string length of next string)
0x0C    16         "Triumph Studios\0" — creator string
0x1C    4          u32 9? (some count — the dump shows `09 00 00 00` after "Triumph Studios")
0x20    9          "Overlord\0" — game name string
0x29    4          u32 0x3E8 (1000?)
0x2D+   ...        the universal static graph + animation data
```

Wait — this is a rough readout; the exact parsing of the FXE headers is a
follow-up (need to parse the header programmatically against real files).

### Universal static graph — node types

```text
FxObject       — base node type (the graph root is an FxObject)
FxAnim         — an animation
FxAnimSet      — a set of animations (the "clip"?)
FxNamedObject  — named object
FxName         — a name string
FxAnimCurve    — an animation curve
FxAnimGroup    — an animation group
```

### Face animation curves (names observed)

The FXE contains these named curves ("the universal static set"):

```text
Orientation Head Pitch
Orientation Head Roll
Orientation Head Yaw
Gaze Eye Pitch
Gaze Eye Yaw
Emphasis Head Pitch
Emphasis Head Roll
Emphasis Head Yaw (truncated in dump as "Emphasis Hea")
Emphasis (some)
Eyebrow Raise
Blink
R_Lip_State
L_Lip_state
AU9-Nose Sneer
Eyes_X_Rot
Eyes_Y_Rot
```

### Animation blob

- The "blob" = the FxAnimCurve data inside the graph — value curves
  (time → value) per node; the universal static curves above.
- The graph root is an `FxObject` (the file starts with `46 78 4f 62 6a 65 63 74`
  = "FxObject" after the header).
- The rig name is an `FxNamedObject` node (e.g. `scarecrow`, `female`).

### C++ side — FaceFXDLL.dll (imported to Ghidra, project "FaceFX")

- FaceFX DLL — `F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll` (147456 bytes) —
  contains `FxCompiledFaceGraph`, `FxFaceGraph`, `FxAnimCurve`, `FxAnimSet`,
  `FxAnimGroup`, `FxAnimBoneWeight`, `FxBone`, `FxBonePoseNode`,
  `FxCurrentTimeNode`, `FxMorphTargetNode`, `FxLinkFn` (Linear/Cubic/
  ClampedLinear/OneClamp/Quadratic/Inverse/Negate/Null/Constant/Delta/
  Corrective), `FxName`, `FxNamedObject`, `FxArchiveStoreFileFast` etc.
- FFX API (exported): FFXActorLoadFromFile, FFXActorLoadFromMemory,
  FFXActorCreateInstance, FFXActorMount, FFXActorInstancePlayAnimation, ...
- FXE parse chain (decompiled):
  - `FFXActorLoadFromFile` @ 0x100015c0: `FUN_10015380(this, 0x60a4)` (load)
    → `FUN_100023a0(puVar1)` → `FUN_100031f0(this_00, param_1, _DAT_1001bc9c)`.
  - `FUN_100031f0` @ 0x100031f0 — the FXE parse (reads the graph, validates).
  - `FUN_10009a40` @ 0x10009a40 — loads the FXE from the archive store —
    sets the vtable `OC3Ent::Face::FxArchiveStoreFileFast::vftable`
    (allocates 0x24 bytes — the FxArchiveStoreFileFast object).
- The "universal static FxCompiledFaceGraph" — the FXE contains the compiled
  graph; the FXE "FaceFX" type_id is `0x46BA00` (FaceFX GetType,
  fn_7781b0) — not in the type_id dispatcher (see section 18).
- Animation blob layouts — not fully mapped (the FxAnimCurve data inside the
  graph — the universal static curves: Orientation Head Pitch/Roll/Yaw, Gaze
  Eye Pitch/Yaw, Emphasis Head Yaw, Eyebrow Raise, Blink, R_Lip_State,
  L_Lip_state, AU9-Nose Sneer, Eyes_X_Rot/Eyes_Y_Rot...).

### Status

- FXE header + universal static graph + curve names: documented from real
  dumps + FFX API decompilation (sections 18/19).
- Animation blob layouts: partially.
- Native rig mappings: not done.

### Status

- FXE header + universal static graph + curve names: documented from real
  dumps.
- Animation blob layouts: partially (curve names + rough structure); exact
  blob parsing needs a parser written against the FXE.
- Native rig mappings: not done.

## 21. Overlord.exe.unpacked.exe — attribute schema (2026-11-20)

New lead for roadmap Items 4/7/8 (combat attributes / raw flags / material
float parameters). The Overlord 1 exe contains a **string-named attribute
schema** that maps each field name to a struct offset.

Evidence (Ghidra, FaceFX project, program `/Overlord.exe.unpacked.exe`):

- `FUN_006590d0` (decompiled) is a field builder for a combat attribute group:
  - mode 2 (enumerate): writes `*(char **)(entries + i*0xc) = "Strike Range(m)"`,
    tooltip pointer `&DAT_0095b304`, metadata `0x400201`;
  - mode 0 (read): `param_1[0x3d]` → float;
  - mode 1 (write): `param_1[0x3d]` ← float.
  - Same pattern for `"Touch Range(m)"` → `param_1[0x3c]` and
    `"Default Weapon Range(m)"` → `param_1[0x3e]`.
- `FUN_005d45a0` constructs the `"Combat"` attribute group with default values
  loaded from `DAT_009d2a58`, `DAT_009d2a84`, `DAT_009d2a2c`, `DAT_00959144`,
  `DAT_009d2a48`, `DAT_0093bc18`, ... (struct indices 4..0x13).
- `F:\zzz.txt` (Ghidra strings export supplied by the operator) contains the
  editor field names + tooltips around 0x0097d000..0x0098b000, e.g.
  `MaxHealth Description`, `MinionCap Description`, `PhysicalDamage Description`,
  `"A scaling value that is applied to the maximum health of the character..."`
  (0x0098aab0, xref → FUN_006590d0), `Cast Shadow`, `Specular Power (1.0-64.0)`.
- RTTI names (same exe) include `TCharacterR` @0x00a71004, `TCharacterE`,
  `TBossCharacterResource`, `TREMaterial` @0x00a68a14, `TMinionGate*` —
  earlier "no symbols" conclusion applied to *symbols* only; RTTI strings exist.

Implication: the Overlord 1 asset `Resources\Character Minion Master.prp`
(where minionmaster flags/attributes live) uses this schema. TREOVL currently
rejects it (`try_parse_bones: 43/50 invalid bone records`). A future pass could
use these name→offset pairs to parse the Overlord 1 character attribute blocks
and map the TREActor tags 80..93 / 250..254 to concrete meanings — closing
Items 4/7 statically without a game DLL. Direct xrefs from RTTI strings or
tooltip strings to vtables were not found (MSVC COL uses relative offsets), so
the full schema still needs a systematic decompile of builder functions.
