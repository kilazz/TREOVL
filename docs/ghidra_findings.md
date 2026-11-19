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
- Dispatcher: follow the vtables that contain the type getters.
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
- Full Ghidra dispatcher by `GetType()` vtable slots is still not identified.
- Tag-level semantics for `ai_actions`, sockets and raw_flags are still incomplete.
- Footer magic handling code was found at `0x448168` and `0x448251`:
  `DAT_deadbeef` / `0xFEEDDEAF` are compared and written there, but the second
  footer value is still copied/`0x80004005`-style status rather than recomputed
  in those functions. The `FUN_0087C45E` helper seen near `DEADBEEF` XORs is only
  a signed division helper, not the hash.
