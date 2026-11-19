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
- Investigate `Exp - System.prp` 62-byte loss.
- Dispatcher found — see section 12. The Actor main id `0x464003` is
  referenced at `0x66582f` inside `FUN_00665780` but has no visible
  `FUN_00443af0(0x464003, ...)` registration entry — dump disassembly at
  `0x66582a-0x6658cd` to see how it is dispatched.
- Tag-level semantics for `ai_actions`, sockets and raw_flags are still incomplete.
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
