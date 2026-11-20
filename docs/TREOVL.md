# TREOVL — unified documentation

> Single consolidated reference (2026-11-20). Merged from the former ROADMAP.md, ghidra_findings.md, facefx.md, facefx_binary.md, mods.md, raw_hex.md and python/FACEFX_MAPPING.md.


## Game versions: mark, do not fork

Overlord I and II share the container engine, so TREOVL keeps **one codebase**
and tags the game instead of splitting crates:

- `engine::container::header::GameVersion` is derived from the PRP header:
  `major=6, minor=0x46 (70)` → `Overlord1`; `major=6, minor=0x6A4 (1700)` →
  `Overlord2`; anything else → `Unknown`.
- `unpack` writes `"game": "overlord1" | "overlord2" | "unknown"` into
  `project.json` (`ProjectManifest::game`, `#[serde(default)]` for old manifests)
  and prints the game in the extraction log.
- Game-specific knowledge stays **explicitly named**: `field_schema`'s
  `OVERLORD1_COMBAT_FIELDS` (49 fields, word indices) and
  `OVERLORD1_MATERIAL_FIELDS` (6 fields, byte offsets) are Overlord I only;
  the generic schema/type-id tables are Overlord II.
- Future game-specific parsers (e.g. Overlord I sockets) should be added as
  separate functions selected by the `game` tag, not as branches scattered
  through shared code.

## Contents

- [Status and roadmap](#status)
- [Ghidra findings](#ghidra)
- [FaceFX concepts](#facefx)
- [FaceFX binary format](#facefx-binary)
- [Mod manager](#mods)
- [Raw hex handling](#raw-hex)
- [FaceFX mapping workflow](#mapping)

---

<a id="status"></a>

## Status and roadmap

## Roadmap — статус и продолжение (2026-11-20)

Хендоф: текущее состояние + всё выученное за последние конфы + что осталось + как
продолжить. Новая конфа: прочти этот файл первым делом (он написан так, чтобы
продолжить работу без потерь контекста).

### 1. Что закончено

| # | Задача | Где детали |
|---|--------|-----------|
| 1 | Archive-level roundtrip: **248/248** — все `.prp` байт-в-байт идентичны (`unpack → pack → SHA256`) | `this document` §9–10; свип `E:\Temp\TREOVL_rt_all` (`rt_all.out`, `rt_all_fails.txt`) |
| 2 | v2 transition (GUI): персонаж инспектор читает `semantic_view` — `character_name`, `resource_tag`, `model_binding` | `codec.rs` (`entity_fields_from_v2`), `gui/worker/inspectors/entity.rs` (v2-only чтение), commit `d7bf0d7` |
| 3 | v1-дубли удалены из экспорта (`character_name`, `resource_tag`, `model_binding` из `CharacterExport`/`CharacterActorJson`) | `actor/types.rs`, `export/mod.rs`, `export/identity.rs`, `export/equipment.rs`, `character/import.rs`, `gui/worker/asset.rs` |
| 4 | `cargo test` / `cargo clippy -D warnings` — зелёно (tests exit 0, clippy exit 0) | |

### 2. Всё выученное (findings)

#### 2.1 Архитектура `.prp` (binary format — структура разобрана, парсить больше не надо)

```
[ HEADER 176 ][ PAYLOAD — рекурсивное дерево контейнеров ][ FOOTER 16 ]
```

- **HEADER**: `RPK\0`, version (u16+u16), file_id u32, data_size u32, pack_name[160].
- **PAYLOAD**: контейнер = TOC (small/large entry: `id + offset`, для large ещё `size`)
  + данные по Relative offset. Два вида элементов:
  1. **chunk element** — `(tag u32, bytes)` — разбирается в `schema_fields`/`semantic_view`;
  2. **typed container** — 4-байтный `type_id` (виртуальный C++ class id,
     например `0x00464003` = Actor) + внутри такой же TOC.
- **FOOTER**: `DEADBEEF`, `FEEDDEAF`, original_crc32, `hash2` (значение
  копируется движком при упаковке — формула не доказана; §15).
- `type_id → parser` идёт через диспетчеры (§12): `FUN_00665780` (полная таблица),
  `FUN_00582350` (AI actions), `FUN_0056a5d0` (UI screens).

#### 2.2 Dispatchers (§12, `this document`)

- **`FUN_00665780` @ 0x665780** — основной диспетчер type_id → parser
  (60 записей — таблица в документе §12).
- **`FUN_00582350` @ 0x582350** — диспетчер AI actions:
  `0x00460750–0x00460756 → FUN_00584d60/00584b30/00585040/005849c0/00586c00/00586ce0/00586da0/00586e60/00586f20/005868b0/00586fe0`.
- **`FUN_0056a5d0` @ 0x56a5d0** — диспетчер UI screens (0x71xxxx, 0x00710023).

#### 2.3 GetType + family predicates (§1, §13)

- GetType: `0x70FE20` Proj `0x46304A`, `0x670440` Actor `0x464003`,
  `0x465A90` Object `0x41004B`, `0x496F00` Material `0x410624`,
  `0x7781B0` FaceFX `0x46BA00`, `0x4C7190` Event `0x40000B0`.
- Family predicates: `0x70FDB0`, `0x6704A4`, `0x4B0D44`, `0x496E84`, `0x778224`, `0x4C7204`;
  fallback `FUN_0066a6c0`.

#### 2.4 Tag semantics (§16)

TREActor-теги: 21/22/23/30/31/44/45/50/70/86/88/95/100/101/112/114/117/128/146 —
c значениями из `crates/treovl-core/src/engine/assets/field_schema.rs` (с confidence).
AI actions — теги 20/21 (имя), 26/28/30 (f32), `is_plausible_action_name`
(wrist/finger/head/_l/_r + .tif/.dds/.png → `ai_actions_discarded`).
Sockets — теги 86/128; структура сокета (тип `0x0046105A`: тег 30 translation,
34 quat, 35 name). effect_receptors — тег 117.

#### 2.5 Mini-TLV в UI screens (§17)

UI screen = типизированный контейнер `0x00710023`, тег 1. Структура:
`[04 00 71 00 81] + count(u32) + entries (id u16, flags u16, offset u32)`.
Реальный дамп — `Resources_Interface\chunks\chunk_0279_id0x0.bin` (21 энтрия,
`[0] id=0x14 flags=0x16 text='Main_Window_Frame.TIF[0]'`).

#### 2.6 FaceFX (§18–19, `this document`, `this document`)

- **FaceFXDLL.dll** — импортирован в Ghidra (проект "FaceFX"). Содержит
  `FxCompiledFaceGraph`, `FxFaceGraph`, `FxAnimCurve`, `FxAnimSet`, `FxAnimGroup`,
  `FxAnimBoneWeight`, `FxBone`, `FxBonePoseNode`, `FxCurrentTimeNode`,
  `FxMorphTargetNode`, `FxLinkFn` (Linear/Cubic/ClampedLinear/OneClamp/
  Quadratic/Inverse/Negate/Null/Constant/Delta/Corrective), `FxName`,
  `FxNamedObject`, `FxArchiveStoreFileFast` (vtable `OC3Ent::Face::...`).
- **FFX API**: FFXActorLoadFromFile @ 0x100015c0 → `FUN_100031f0` (FXE-парсер),
  → `FUN_10009a40` (загрузка из хранилища).
- **FXE-формат (real dumps)**: `FACE` + `u32 0x6a4` + `u32 16` + `"Triumph Studios\0"`
  + `"Overlord\0"` + граф. Узлы: `FxObject`, `FxAnim`, `FxAnimSet`, `FxAnimCurve`,
  `FxAnimGroup` + имена кривых (Orientation Head Pitch/Roll/Yaw, Gaze Eye
  Pitch/Yaw, Emphasis Head Yaw, Eyebrow Raise, Blink, R_Lip_State, L_Lip_state...).
- `this document` — концептуальный обзор FaceFX и что TREOVL парсит (parse_face_rig_names).
- `this document` — двоичный формат FaceFX 1070 (тип-таблицы, поток данных).

#### 2.7 v2 transition (частично)

- GUI персонаж: `entity_fields_from_v2` (codec.rs) — `character_name`, `resource_tag`,
  `model_binding` читаются из `semantic_view` (группы: identity/model_binding).
- v1-дубли из `CharacterExport`/`CharacterActorJson` — убраны (импорт/экспорт,
  identity/equipment, тесты, form-save).
- Тесты и clippy — зелёные.

#### 2.8 Roundtrip

- Все 248 `.prp` — byte-exact (`unpack → pack` → SHA256 equal).
  Данные: `E:\Temp\TREOVL_rt_all` (`rt_all.out`, `rt_all_fails.txt`).

### 3. Что осталось делать (roadmap)

1. **Animation blob layouts** (FaceFX, universal static FxCompiledFaceGraph) — частично.
   - ✅ Добавлен `find_facefx_graph_start()` — авто-поиск graph-потока (0x44c7,
     24 записи в `chunk_0105_id0x0_face.fxe`; не 4-байт выровнен, выход не
     зависит от хедер-смещения). Тесты: 2 новых юнит-теста. См. `this document`.
   - ✅ Опровергнуты гипотезы: `type` не индекс curve palette и не индекс
     name table — промежуточная таблица отображения всё ещё не найдена.
   - ✅ Точная грамматика из FaceFXDLL.dll (Ghidra): 0x48-record =
     `u32 id + FxName + 4×f32 + u32 count + 0x14-массив + 0x20-массив`;
     0x14-массив = `u32 count + count×5u32` (FxName + dynamic array);
     0x20-массив = `count×FxFaceGraphNodeUserProperty` (0x20 each) — см. `this document`.
   - ✅ Mapping link-function → contribution: получено через runtime-пробу
     (`python/facefx_mapping_probe.py` + `facefx_dump.exe` + `FaceFXDLL.dll`):
     - minionmaster: `python/out/minionmaster.json` (25 кривых, 28 костей) → rig "minionmaster" (R0);
     - Expansion: `python/out/expansion.json` (actor `chunk_0105_id0x0_face.fxe`) → rig "expansion";
     - `facefx_mapping.rs` пересобран через `gen_facefx_mapping_all.py` → `FACEFX_RIG_MAPPINGS`.
   - ✅ Семантика 0x14/0x20 из Ghidra (FUN_1000AE90, FUN_1000D440, FUN_1000D480,
     FUN_1000D5E0, FUN_1000DD40): 0x14-rec = 5u32 `[+0][+4 flag][+8 FxName][+12 dyn][+16]`,
     0x20-rec = FxFaceGraphNodeUserProperty (vtable+0xC); подробнее — `this document`.
   - Осталось: значения полей 0x20 (user properties) — полезные без minionmaster-данных/game DLL.
2. **Native rig mappings** — rigs → models (game maps rigs at runtime).
   - ✅ Investigated (Overlord2.exe Ghidra + minionmaster.dll scan): minionmaster.dll
     is not shipped with the game; Overlord2 has zero symbols with "minionmaster"
     in the name (770 minion-related strings, all UI/class names — no rig→model
     functions by name). minionmaster.fxe (master set) is in Overlord II Resources
     but the game references it by no "minionmaster" symbol.
   - What exists: TREOVL-native rig mappings via probe — minionmaster (R0),
     expansion (R1) — `facefx_mapping.rs` + `python/out/*.json`.
   - Blocked: minionmaster static game mapping unavailable; minionmaster.dll absent.
3. ✅ **v2 transition — GUI save path** — форма-сейв теперь пишет имя/тег/model_binding
   в v2-дерево: `save_character_from_form` читает `form_char_name`/`form_char_tag`/
   `form_model_*` и применяет `entity_fields_to_v2()` (codec.rs) перед сохранением;
   roundtrip через `entity_fields_from_v2` верифицирован юнит-тестами (2 tests).
4. ✅ **v2 transition — остаток GUI полей (частично)** — GUI теперь читает
   socket_offsets из v2 (`entity_socket_offsets_from_v2()` →
   `semantic_view.attachments.socket_offsets`), с fallback на v1 (entity.rs);
   combat_attributes/actor_flags — мигрировать нельзя: для них нет
   semantic_view-дескрипторов (Ghidra-meanings не найдены; scalar_preference
   даёт теги 80..93/250..254 как f32, значения полей неизвестны).
5. ✅ **v2 transition — v1-дубли остаток (частично)** — `on_apply_semantic_edits` (assets.rs)
   пишет model_binding + socket_offsets только в semantic_view (`entity_fields_to_v2`);
   GUI читает через `entity_fields_from_v2`/`entity_socket_offsets_from_v2`.
   CharacterActorJson top-level-поля оставлены для import/compat (не дубли).
6. **v2 transition — `raw_decode`** — убрать из основного пути.
7. **raw_flags биты** — Ghidra-скан по маскам битов.
   ✅ Новый зацеп (Overlord.exe.unpacked.exe, `F:\zzz.txt` strings): найдена
   схема атрибутов Overlord 1 — `FUN_006590d0` мапит имена полей
   ("Strike Range(m)" → `param_1[0x3d]`, "Touch Range(m)" → `param_1[0x3c]`),
   `FUN_005d45a0` строит группу "Combat"; RTTI-классы `TCharacterR`,
   `TREMaterial`. Путь к Item 4/7 через Overlord 1 prp — см. this document §21.
   Статус: Ghidra Overlord2.exe (импорт + анализ): символов с "actor"/"character"/
   "OC3Ent" — 0 (классы не нейминг-через-T/Actor в этом exe — строки только:
   minion-class-наменования типа `.?AVTMinionGateOR@@`).
   Найдено: `field_schema::flag_meaning` — TREProjectile bits + 1 Unmapped
   (flag_meaning line 381); TREActor/character flags (base_health и т.п. —
  Ghidra-tags 80..93, 250..254 — `scalar_preference_for_property` f32, значения
   полей неизвестны). Если Ghidra-имена классов найдены вне символов
   (xref по type-id 0x464003 Actor, 0x00410624/0x00410626/0x00410636 материалы) —
   тогда приоритетно разобрать Ghidra-tables (FUN_00665780).
8. **Material float parameters** — доработать MaterialTemplate (старые теги 20/40...).
   Статус: MaterialTemplate + per-template float-lists есть (WeaponFull →
   diffuse/normal/refmap/mask/spec, Helmet → diffuse/normal/refmap/mask,
   Banner → diffuse/normal/mask/speccol); Ghidra-теги для материал-классов
   (type-id 0x00410624/0x00410626/0x00410636) — не сопоставлены с float параметрами.
9. **Misc** — mini-TLV в UI screens (§2.5, сделано), FaceFX "universal static"
   по this document (см. 1).

### 4. Как продолжить (следующие шаги)

**Первое: прочти `this document` (этот файл).**

Ключевые файлы:
- `this document` — все Ghidra-находки (структура prp, dispatchers,
  tag semantics, FaceFX).
- `this document`, `this document` — FaceFX-форматы.
- `crates/treovl-core/src/engine/assets/codec.rs` — `entity_fields_from_v2`.
- `crates/treovl-core/src/engine/assets/field_schema.rs` — теги и confidence.

Приоритетные первые шаги:
1. **FaceFX animation blob layouts** — рекомендую начать с этого (§3.1):
   разобрать `this document` — тип-таблицы и поток данных — и написать FXE-парсер.
2. При желании — **v2 GUI save path** (§3.3) или миграция combat_attributes (§3.4).
3. Проверки: `cargo test --workspace` (exit 0), `cargo clippy --workspace --all-targets -- -D warnings` (exit 0).
4. Свипы: `& "C:\Users\Zed\AppData\Local\Temp\opencode\rt_all.ps1"` (перезапустить,
   если нужно) — результаты в `E:\Temp\TREOVL_rt_all` + `rt_all.out` + `rt_all_fails.txt`.
5. Ghidra (FaceFX): проект — `analyzeHeadless "C:\Users\Zed\AppData\Local\Temp\opencode\ghidra_proj" "FaceFX" -process "FaceFXDLL.dll" -postScript ...`
   (см. `tools/ghidra/FXDump.java` — декомпилирует FFX-API).

### 5. Окружение (key paths)

- Игра: `E:\Games\SteamLibrary\.steam?\common\Overlord` (путь без комментариев —
  найти через Python: `glob.glob(r'E:\Games\SteamLibrary\**\Overlord.exe.unpacked.exe', recursive=True)`).
- Свип: `E:\Temp\TREOVL_rt_all` — `chunks/`, `chunks_vanilla/` per archive.
- Скрипты: `C:\Users\Zed\AppData\Local\Temp\opencode\` (cmp_prp, prp_chunk_diff,
  find_uiscreens2, dump_char_json, rt_all.ps1, ghidra_scripts\*.java).

---

Хорошего продолжения! Первым делом прочти этот файл (`this document`).

---

<a id="ghidra"></a>

## Ghidra findings

## Ghidra findings (Overlord.exe.unpacked.exe)

Date: 2026-11-19

Binary:
```text
E:\Games\SteamLibrary\steamapps\common\Overlord\Overlord.exe.unpacked.exe
PE32 x86, image base 0x400000
```

`testapp.exe` is essentially the same binary plus a `.bind` section and a different entry point; it was not analysed separately.

### 1. `type_id` is a C++ class type id

Ghidra decompilation confirmed that each asset class has a virtual
getter returning a constant type id.

#### Virtual getters

```text
0x70FE20 → return 0x46304A   Projectile
0x670440 → return 0x464003   Actor
0x465A90 → return 0x41004B   Object
0x496F00 → return 0x410624   Material
0x7781B0 → return 0x46BA00   FaceFX
0x4C7190 → return 0x40000B0  Event
```

#### Family predicates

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

### 2. Strings observed in the binary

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

### 3. Constants observed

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

### 4. Vtable slots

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

### 5. Vtable bases and FaceFX constructor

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

### 6. Vtable bases found in constructors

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

### 7. Open questions for future Ghidra work

- Footer `hash2`: how is it calculated?
- Container parser: find the code that validates TOC and control byte.
- Tag semantics: `0x3481`, `0x5B8D44`, `0x377BA927`, etc.
- `ai_actions` TLV layout.
- exact meaning of raw_flags bits.
- compression/endian variants for non-PC packages.

### 8. Current archive-level understanding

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

### 9. Archive-level roundtrip results — FIXED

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

### 10. Additional archive roundtrip sample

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

### 11. Not yet proven

- Footer `hash2` semantics remain unknown.
- Fixed — see sections 9/10 (archive-level roundtrip now passes on `Exp - System.prp`).
- Dispatcher found — sections 12/16.
- Tag semantics — section 16 (see also 15: footer `hash2`).
- Footer magic handling code was found at `0x448168` and `0x448251`:
  `DAT_deadbeef` / `0xFEEDDEAF` are compared and written there, but the second
  footer value is still copied/`0x80004005`-style status rather than recomputed
  in those functions. The `FUN_0087C45E` helper seen near `DEADBEEF` XORs is only
  a signed division helper, not the hash.

### 12. Dispatcher — `FUN_00665780` @ 0x665780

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

### 13. Family predicates (type_id sets)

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

#### `FUN_0066a6c0` — generic Actor-family fallback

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

#### Actor gap

The reference to `0x464003` @ 0x66582f inside FUN_00665780 has no visible
`FUN_00443af0(0x464003, ...)` entry in the decompiled table — dump disassembly
at 0x66582a–0x6658cd to see how the Actor main id is dispatched.

### 15. Footer `hash2` — formula still unknown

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

### 16. Tag semantics — TREActor (Overlord)

#### TREActor vtable

```text
0x993B6C  Actor vtable base (Actor constructor: *obj = &PTR_FUN_00993B6C)
```

#### Dispatchers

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

#### TREActor tag ids (Rust `field_schema.rs`, class TREActor | TREPlayerActor | TRECaptiveObject)

```text
21  character_name        22  entity_handle        23  is_enabled
30/31 model_binding       44  impact_vfx           45  secondary_vfx
50/70 animation_states    86  socket_offsets (also 128)
88  ai_actions            95  behavior_state_flags
100 threat_level          101 is_elite_or_boss
112 ai_behaviors          114 alert_distance      117 effect_receptors
146 transformations
```

#### AI actions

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

#### effect_receptors

- Tag **117** (`effect_receptors`). C++ side: `FUN_00728090` @ 0x728090
  (references type_id 0x00460754 @ 0x7280cb).

#### socket_offsets

- Tags **86 and 128** (`socket_offsets`).
- Rust: `character/import.rs` line 516 — `elements.push((128, build_actor_attachments(&parsed.socket_offsets, endian)))`
  — sockets are appended as a typed container with tag 128.

#### Status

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

### 17. Mini-TLV inside UI screens

UI screens = typed containers with type_id `0x00710023`. The UI screen table
lives in the element with **tag 1** of the container (`parse_with_schema` in schema.rs).

#### Structure (Rust side)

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

#### Real dump — `Resources_Interface\chunks\chunk_0279_id0x0.bin` (pattern at 66)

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

#### C++ side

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

### 18. FaceFX — FXE format (the universal static FxCompiledFaceGraph)

FXE files (`.fxe`) — FaceFX compiled graphs — live in `assets\facefx\`
(both in the game root and unpacked archives). Real examples:
`female.fxe` (54590), `scarecrow.fxe` (88205), `chunk_0105_id0x0_face.fxe` (27946).

#### Header (from real dumps)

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

#### Graph structure (universal static FxCompiledFaceGraph)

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

#### C++ side

- FaceFX type_id: `0x46BA00` (`fn_7781b0` @ 0x7781b0).
- The dispatcher table (`FUN_00665780`) does NOT contain `0x46ba00` — the
  FaceFX type is not registered there — so the FXE parse is not via the
  type_id dispatcher (or registered elsewhere).
- Interesting: the runtime "universal static" graph — `0x6a4` (1704) — the
  constant size of the graph? The FXE file sizes vary (19..88205) — so
  `0x6a4` is not the file size — it's likely the static graph struct size.

#### Status

- FXE header + node types: documented from real dumps.
- Universal static graph: partially (strings + header).

### 19. FaceFX — animation blob layouts (universal static FxCompiledFaceGraph)

The "universal static FxCompiledFaceGraph" — the FXE contains a compiled
face graph — the same structure is universal (shared across rigs) — the
animation data lives inside the FXE.

#### FXE structure (observed in real dumps)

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

#### Universal static graph — node types

```text
FxObject       — base node type (the graph root is an FxObject)
FxAnim         — an animation
FxAnimSet      — a set of animations (the "clip"?)
FxNamedObject  — named object
FxName         — a name string
FxAnimCurve    — an animation curve
FxAnimGroup    — an animation group
```

#### Face animation curves (names observed)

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

#### Animation blob

- The "blob" = the FxAnimCurve data inside the graph — value curves
  (time → value) per node; the universal static curves above.
- The graph root is an `FxObject` (the file starts with `46 78 4f 62 6a 65 63 74`
  = "FxObject" after the header).
- The rig name is an `FxNamedObject` node (e.g. `scarecrow`, `female`).

#### C++ side — FaceFXDLL.dll (imported to Ghidra, project "FaceFX")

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

#### Status

- FXE header + universal static graph + curve names: documented from real
  dumps + FFX API decompilation (sections 18/19).
- Animation blob layouts: partially.
- Native rig mappings: not done.

#### Status

- FXE header + universal static graph + curve names: documented from real
  dumps.
- Animation blob layouts: partially (curve names + rough structure); exact
  blob parsing needs a parser written against the FXE.
- Native rig mappings: not done.

### 21. Overlord.exe.unpacked.exe — attribute schema (2026-11-20)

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

**Overlord 1 character prp / bone warning (2026-11-20):** `treovl unpack` of
`Resources\Character Minion Master.prp` works but prints
`try_parse_bones: 43/50 invalid bone records; rejecting container`. The blob is
7200 bytes = 50×144 passed to the mesh-skeleton parser. Its valid records carry
**FaceFX face-bone names** (`Back_High_Attach`, `Head`, `Lips_Lower_Inner_R`,
`Wink_R`, `Squint_L`, `shield_itemem`) interleaved with garbage at the 144-byte
stride — this is a face-rig/master-bone blob, not a mesh skeleton. The strict
validator correctly refuses to build a rig.glb from it; no asset data is lost.
A dedicated Overlord-1 face-master-bone parser now exists:
`animation::parse_facefx_master_bones()` scans for an unaligned run of ≥8
144-byte records with ASCII face-bone names and finite transforms. On
`Character Minion Master.prp` (blob at file offset `0x3ca9`) it extracts **29
face bones** with correct hierarchy: `Back_High_Attach` (bone_id 87, parent 20),
`Jaw` (89), `Lips_*` (88, 90..97), `Eyebrow_*` (98, 99, 102, 105),
`Wink_R/L` (101/106), `Squint_R/L` (103/107), `Eye_R/L` (108/109),
sideburns (110/111), ears (112..115). Use
`TREOVL dump-face-bones <prp> 0x3ca9` (JSON output). Project rig discovery
(`discover_all_project_rigs`) also scans `chunks/*.bin` for face-master bone
runs and exposes them as a separate `FaceFX Master Rig [...]` rig for the GUI.
A sniffer rule to keep
this blob out of the mesh-skeleton path is implemented:
`bone::is_face_master_bone_blob()` makes `try_parse_bones()` silently skip
face-rig blobs (markers: `Lips`, `Jaw`, `Wink`, `Squint`, `Eyebrow`, `Eye_`,
`Back_High_Attach`, ...). Verified: unpacking the prp no longer prints the
`43/50 invalid bone records` warning.

**Regression guard:** the name-marker heuristic runs **only in the rejection
branch** (after most records fail validation) — never before it — so a real
body skeleton containing face bones is still parsed. Project rig discovery
appends face-master rigs **last**: GUI's default `current_rig_index = 0`
stays a body/mesh rig, which is required for Composite ON and root motion.
Both cases have unit tests.

**Material builders (2026-11-20):** xrefs from `Diffuse Texture` (0x00964084),
`Reflection Mask` (0x00964188) and the other editor strings lead to three
material-field builders — `FUN_0048f990`, `FUN_00487fe0`, `FUN_00486330`.
They yield 6 unique name→byte-offset pairs (`Diffuse Texture`→0x54,
`Blend Mode`→0x90, `Blend Value`→0x94, `Reflection Mask`→0xd0,
`Reflection Map`/`Pulse Curve Power`→0x98 in different classes), now in Rust as
`field_schema::OVERLORD1_MATERIAL_FIELDS`. The shader-side strings
(`Specular Power (1.0-64.0)`, `Specular Size`, `Specular Strength`,
`GlowColorR`, `Bump Weight`) have no xrefs in this exe — they are shader
parameters, not editor fields, so they cannot be mapped this way.

**Overlord 1 socket_offsets — negative results (2026-11-20):** the Overlord 2
socket magic `0x0046105A` is absent from `Character Minion Master.prp`.
`Overlord.exe.unpacked.exe` RTTI has `TAttachPoint` (0x00a73ef0) but no
`TRE...Socket` class; xrefs from `TAttachPoint` / `Attach Points` strings lead
to validation code, not to a serialization magic. The type-id dispatch chain
around 0x265700–0x266800 contains 43 distinct `0x00xx xxxx` constants, but none
of them appears in the character prp as a typed-container magic (only
`0x00c70000`, likely padding). A dedicated Overlord-1 asset-format pass is
needed to locate socket data; not achievable with current TREOVL parsers.

**Extracted table (2026-11-20):** the contiguous field-name strings around
0x00989d88..0x0098a2c0 (`Strike Range(m)`, `Walk Speed`, `Run Speed`,
`Sprint Speed`, `Step Speed`, `Base Damage`, `ManaRR (pcnt/sec)`,
`Reaction Speed [0..10]`, `Turn Speed (rad/sec)`, `Move Acceleration (m/sec2)`,
`Contact Radius`, `FaceFX File`, `Brightness Multiplier`, `Gib Threshold [0-1]`,
...) all xref to the single master builder `FUN_006590d0`. Decompiling it yields
**49 scalar name→struct-word pairs**, now encoded in Rust as
`field_schema::OVERLORD1_COMBAT_FIELDS` (with
`overlord1_combat_field_index()`). Boolean/object fields in the same builder
have no direct scalar offset and are omitted.

---

<a id="facefx"></a>

## FaceFX concepts

## FaceFX: the files, the runtime and the lip sync in the viewport

The Overlord characters carry a FaceFX rig. This note collects what the formats hold,
how the runtime of the game is called and how the lip sync ends up in the viewport.

### The files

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

### What TREOVL reads natively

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

### The FaceFX runtime of the game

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

#### The helper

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

### The lip sync in the viewport

`src/engine/assets/media/facefx_animation.rs` reads the dump and turns it into the
clips of the viewport. `discover_companion_animations()` picks the dumps up from
`assets/facefx/`, so the lip sync shows up in the animation list of the mesh next to
the clips of the game.

The rig of FaceFX and the bone palette of the mesh agree on the rotations: the local
rotation of every face bone is the same in both, and it is the identity at rest. The
positions differ, because the FaceFX rig is a face only rig with its own rest pose.
The translations of the curves are therefore turned into offsets to the rest pose of
the mesh, which the skinning adds to the bone (`translations_are_deltas`).

### The modern SDK

`bin/FaceFX_Runtime_Binaries_3.1.0` holds the current SDK:

* `facefx.h` with the runtime API (`fxActorCreate`, `fxBoneSetCreate`,
  `fxFrameStateCreate`, `fxActorProcessFrame`, `fxFrameStateComputeBoneTransforms`).
* `samples/game/src/character.cpp` with the reference integration.
* `tools/compiler/.../ffxc.exe`, the compiler that turns authoring files into runtime
  data.

The compiler rejects the Overlord files: they are version 1070, the runtime needs
2013.2 or newer. `libfacefx.lib` is only an import library, the runtime
`facefx.dll` is not installed, so the current SDK cannot be used either.

#### Why the shipped compilers do not help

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

### What is still missing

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

---

<a id="facefx-binary"></a>

## FaceFX binary format

## FaceFX 1070 binary format — reverse-engineering notes

This file records what has been established about the Overlord `.fxe` files and
the runtime `FaceFXDLL.dll`. Facts are separated from inferences; unknown parts
are listed explicitly.

### Archive header (observed)

All `.fxe` files start:

```
FACE | u32 version | string app | string project | u32 1000 | u16 1 | ...
```

Overlord uses `version = 1700` (SDK 1.7.0). The header then contains a type
table (class names with counts) before the flat data stream.

#### Type table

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

### Name table

After the type table comes a flat list of length-prefixed strings:

- index 0: actor (`NewActor`)
- indices 1..29: face-rig bones (`Back_High_Attach`, `Jaw`, ...)
- then phonemes (`4Eat`, `Earth`, `If`, ...)
- then link functions (`AU4-Brow Lowerer Right`, `Blink`, ...)

Name indices are used directly in binary records.

### Animation-set files (`minionmaster.fxe`, `scarecrow.fxe`)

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

### Compiled face graph (`chunk_*_face.fxe`)

#### Ghidra findings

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

#### Correlation evidence

Differential probes (set one curve weight to 1, all others 0, dump bone poses)
showed the face graph is linear:

- weight 0.5 gives exactly half the transform delta of weight 1.0.
- For `minionmaster`: 13 active link functions affect 29 bones.
- For `scarecrow`: 26 curve segments affect 28 bones.

These probes produced `python/out/*.json` and generated
`src/engine/assets/media/facefx_mapping.rs`.

### Tooling

- `python/facefx_mapping_probe.py` — universal probe for one rig (needs
  `facefx_dump.exe` + `FaceFXDLL.dll` **once**).
- `python/gen_facefx_mapping_all.py` — generates the Rust mapping table.
- `this document` — workflow.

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

### Exact record grammar from FaceFXDLL.dll (2026-11-20, decompilation)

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

#### 0x14-record semantics (from Ghidra decompiles)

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

#### 0x20-array semantics (from Ghidra decompiles — partial)

- 0x20-array = `u32 count + count × 32-byte` polymorphic objects, each a
  `OC3Ent::Face::FxFaceGraphNodeUserProperty` (per `FUN_100105D0`), read via
  `vtable+0xC` (`FUN_1000D440` is invoked from `FUN_1000D5E0` for cleanup).
- `FUN_1000D480` reads `count` (from the stream) and loops reading each
  32-byte object via the per-object virtual reader.
- The semantic meaning of the user-property fields is still open: needs real
  minionmaster data (absent from the bundle) or the game DLL.

#### Mapping link-function → contribution — status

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

### Auto-detection of the compiled-face record stream (2026-11-20)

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

#### Negative results about the contribution `type`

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

### Compiled face graph streams — current state (2026-11-20)

#### The Expansion rig graph (`chunk_0105_id0x0_face.fxe`, 27946 bytes, 118 names)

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

##### FG decomp — static-compatibility notes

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

#### minionmaster

`minionmaster.fxe` (1079249 bytes) is the master **animation set**
(FxAnimSet/FxAnimGroup/FxNamedObject; 452 names, palette: 389 clips / 25
curves). It contains **no** compiled-face-graph (`FxCompiledFaceGraph` strings
not present; the `FxCompiledFaceGraph` objects live in the game DLL, which is
not in this bundle). `assets/facefx/chunk_0063/0064_face.fxe` are other
(non-face) chunks. The minionmaster mapping therefore comes from the
per-rig runtime probe:

- `python/out/minionmaster.json` — 25 curve names → bone changes (28 rest
  bones), generated by `facefx_mapping_probe.py` (this document).

### Mapping link-function → contribution — status (2026-11-20)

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

### Unknown / not implemented

- Full static parser for `FxCompiledFaceGraph` 1070:
  - ✅ exact record grammar (0x48 node record, 0x14 and 0x20 arrays — see above),
  - mapping from link-function records to contribution records — **done via runtime probe** (above),
  - per-field semantics of the 0x14/0x20 sub-arrays — partially known
    (0x20 = `FxFaceGraphNodeUserProperty` objects; 0x14 = 5-u32 records with an
    FxName + dynamic array, exact field meanings still unknown).
- Universal static bone-dump without a one-time runtime probe for each new rig.

---

<a id="mods"></a>

## Mod manager

## Mod manager

A mod is a folder:

```
mods/<mod_id>/
  manifest.json
  overlay/
    chunks/chunk_XXXX_id0xY.bin
    assets/textures/...
```

`manifest.json`:

```json
{
  "id": "my_mod",
  "name": "My Mod",
  "version": "1.0",
  "author": "me",
  "description": "replaces a texture",
  "touched_files": ["assets/textures/foo.json"],
  "dependencies": []
}
```

`overlay/` mirrors the project root. Applying copies every overlay file into the
project. `touched_files` is used by revert.

### GUI

- **Apply Mod…** — select `mods` folder, project folder, then mod folder.
- **Revert Mod…** — same selection; restores `chunks_vanilla/` files or removes
  files created by the overlay.
- **Apply Mod Profile…** — applies `mods_profile.json` (ordered `mods` list).
- **Package Mod…** — zstd-compresses `manifest.json` + `overlay/` into one file.
- **Install Mod Package…** — unpacks a zstd package into the project.
- **Mass Unpack (folder)…** — unpacks all `.prp` files in a folder.

Applied mods are recorded in `<project>/.applied_mods.json`; profiles in
`<project>/mods_profile.json`.

### Limits

- No virtual filesystem: mods modify the unpacked project files directly.
- Revert is best-effort and relies on `touched_files` + `chunks_vanilla/`.
- Load order only exists through profiles; no conflict resolution.

---

<a id="raw-hex"></a>

## Raw hex handling

## Raw hex normalization

Hex fields in exported JSON are raw bytes, not encrypted data. The decoder in
`src/engine/assets/raw_decode.rs` performs structural normalization, not semantic
interpretation.

### `DecodedRaw.kind`

| kind | Meaning |
|---|---|
| `byte` | One byte; value in `byte`. |
| `scalar` | Four bytes; both `u32` and `f32` candidates, `preferred = ambiguous` without field context. |
| `ascii` | A plain ASCII string or a length-prefixed ASCII string; value in `ascii`. |
| `tlv` | Strict Triumph container: `tlv_count` equals the number of `elements`. |
| `words` | Raw 4-byte groups without a valid TLV structure. |
| `unknown` | Too short or unrecognized. |

Mechanical views (`u32s`, `f32s`, `words`, `nested`) remain for compatibility.
They are also grouped under `mechanical`.

### Strict TLV rules

A blob is TLV only when:

- the declared count from the control byte equals `elements.len()`;
- all element offsets are inside the payload;
- all elements together consume the whole payload;
- recursion is limited to depth 4.

Length-prefixed strings inside an element are decoded as `kind = ascii`, e.g.
`0A0000005B31363032305D305C30` → `[16020]0\0`.

### Known ambiguity

`00000040` can be `u32 1073741824` or `f32 2.0`; `01010000` can be flags or a
one-element TLV. Without the owning field there is no safe choice, so the
decoder reports both candidates and does not guess.

---

<a id="mapping"></a>

## FaceFX mapping workflow

## FaceFX mapping generation

Native FaceFX bone tracks need a one-time mapping from link functions (curve names)
to bone transform deltas. The mapping is generated with differential probes while
the game runtime is available, then embedded in Rust. After that the editor does
not load `FaceFXDLL.dll`.

### Add a rig

```bat
python python\facefx_mapping_probe.py ^
  --actor "<path>\chunk_XXXX_id0x0_face.fxe" ^
  --set   "<path>\<actor>.fxe" ^
  --rig   "<rig_name>" ^
  --helper "F:\Dev\Edit\TREOVL\target\i686-pc-windows-msvc\release\examples\facefx_dump.exe" ^
  --dll    "F:\Dev\Edit\TREOVL\bin\FaceFXDLL.dll" ^
  --out    "python\out\<rig_name>.json"
```

Then regenerate the Rust table:

```bat
python python\gen_facefx_mapping_all.py python\out\*.json --out src\engine\assets\media\facefx_mapping.rs
cargo build
```

The rig name is matched against the first name in the `.fxe` name table
(`--rig minionmaster`, `--rig scarecrow`, ...).

### Scripts

- `facefx_mapping_probe.py` — universal probe for one rig.
- `gen_facefx_mapping_all.py` — generates `facefx_mapping.rs` from probe JSON files.
Obsolete one-off probe/generator scripts were removed; only the two universal
scripts above are needed.

---
