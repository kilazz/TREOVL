# Roadmap — статус и продолжение (2026-11-20)

Хендоф: текущее состояние + всё выученное за последние конфы + что осталось + как
продолжить. Новая конфа: прочти этот файл первым делом (он написан так, чтобы
продолжить работу без потерь контекста).

## 1. Что закончено

| # | Задача | Где детали |
|---|--------|-----------|
| 1 | Archive-level roundtrip: **248/248** — все `.prp` байт-в-байт идентичны (`unpack → pack → SHA256`) | `docs/ghidra_findings.md` §9–10; свип `E:\Temp\TREOVL_rt_all` (`rt_all.out`, `rt_all_fails.txt`) |
| 2 | v2 transition (GUI): персонаж инспектор читает `semantic_view` — `character_name`, `resource_tag`, `model_binding` | `codec.rs` (`entity_fields_from_v2`), `gui/worker/inspectors/entity.rs` (v2-only чтение), commit `d7bf0d7` |
| 3 | v1-дубли удалены из экспорта (`character_name`, `resource_tag`, `model_binding` из `CharacterExport`/`CharacterActorJson`) | `actor/types.rs`, `export/mod.rs`, `export/identity.rs`, `export/equipment.rs`, `character/import.rs`, `gui/worker/asset.rs` |
| 4 | `cargo test` / `cargo clippy -D warnings` — зелёно (tests exit 0, clippy exit 0) | |

## 2. Всё выученное (findings)

### 2.1 Архитектура `.prp` (binary format — структура разобрана, парсить больше не надо)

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

### 2.2 Dispatchers (§12, `docs/ghidra_findings.md`)

- **`FUN_00665780` @ 0x665780** — основной диспетчер type_id → parser
  (60 записей — таблица в документе §12).
- **`FUN_00582350` @ 0x582350** — диспетчер AI actions:
  `0x00460750–0x00460756 → FUN_00584d60/00584b30/00585040/005849c0/00586c00/00586ce0/00586da0/00586e60/00586f20/005868b0/00586fe0`.
- **`FUN_0056a5d0` @ 0x56a5d0** — диспетчер UI screens (0x71xxxx, 0x00710023).

### 2.3 GetType + family predicates (§1, §13)

- GetType: `0x70FE20` Proj `0x46304A`, `0x670440` Actor `0x464003`,
  `0x465A90` Object `0x41004B`, `0x496F00` Material `0x410624`,
  `0x7781B0` FaceFX `0x46BA00`, `0x4C7190` Event `0x40000B0`.
- Family predicates: `0x70FDB0`, `0x6704A4`, `0x4B0D44`, `0x496E84`, `0x778224`, `0x4C7204`;
  fallback `FUN_0066a6c0`.

### 2.4 Tag semantics (§16)

TREActor-теги: 21/22/23/30/31/44/45/50/70/86/88/95/100/101/112/114/117/128/146 —
c значениями из `crates/treovl-core/src/engine/assets/field_schema.rs` (с confidence).
AI actions — теги 20/21 (имя), 26/28/30 (f32), `is_plausible_action_name`
(wrist/finger/head/_l/_r + .tif/.dds/.png → `ai_actions_discarded`).
Sockets — теги 86/128; структура сокета (тип `0x0046105A`: тег 30 translation,
34 quat, 35 name). effect_receptors — тег 117.

### 2.5 Mini-TLV в UI screens (§17)

UI screen = типизированный контейнер `0x00710023`, тег 1. Структура:
`[04 00 71 00 81] + count(u32) + entries (id u16, flags u16, offset u32)`.
Реальный дамп — `Resources_Interface\chunks\chunk_0279_id0x0.bin` (21 энтрия,
`[0] id=0x14 flags=0x16 text='Main_Window_Frame.TIF[0]'`).

### 2.6 FaceFX (§18–19, `docs/facefx.md`, `docs/facefx_binary.md`)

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
- `docs/facefx.md` — концептуальный обзор FaceFX и что TREOVL парсит (parse_face_rig_names).
- `docs/facefx_binary.md` — двоичный формат FaceFX 1070 (тип-таблицы, поток данных).

### 2.7 v2 transition (частично)

- GUI персонаж: `entity_fields_from_v2` (codec.rs) — `character_name`, `resource_tag`,
  `model_binding` читаются из `semantic_view` (группы: identity/model_binding).
- v1-дубли из `CharacterExport`/`CharacterActorJson` — убраны (импорт/экспорт,
  identity/equipment, тесты, form-save).
- Тесты и clippy — зелёные.

### 2.8 Roundtrip

- Все 248 `.prp` — byte-exact (`unpack → pack` → SHA256 equal).
  Данные: `E:\Temp\TREOVL_rt_all` (`rt_all.out`, `rt_all_fails.txt`).

## 3. Что осталось делать (roadmap)

1. **Animation blob layouts** (FaceFX, universal static FxCompiledFaceGraph) — частично.
   - ✅ Добавлен `find_facefx_graph_start()` — авто-поиск graph-потока (0x44c7,
     24 записи в `chunk_0105_id0x0_face.fxe`; не 4-байт выровнен, выход не
     зависит от хедер-смещения). Тесты: 2 новых юнит-теста. См. `facefx_binary.md`.
   - ✅ Опровергнуты гипотезы: `type` не индекс curve palette и не индекс
     name table — промежуточная таблица отображения всё ещё не найдена.
   - ✅ Точная грамматика из FaceFXDLL.dll (Ghidra): 0x48-record =
     `u32 id + FxName + 4×f32 + u32 count + 0x14-массив + 0x20-массив`;
     0x14-массив = `u32 count + count×5u32` (FxName + dynamic array);
     0x20-массив = `count×FxFaceGraphNodeUserProperty` (0x20 each) — см. `facefx_binary.md`.
   - ✅ Mapping link-function → contribution: получено через runtime-пробу
     (`python/facefx_mapping_probe.py` + `facefx_dump.exe` + `FaceFXDLL.dll`):
     - minionmaster: `python/out/minionmaster.json` (25 кривых, 28 костей) → rig "minionmaster" (R0);
     - Expansion: `python/out/expansion.json` (actor `chunk_0105_id0x0_face.fxe`) → rig "expansion";
     - `facefx_mapping.rs` пересобран через `gen_facefx_mapping_all.py` → `FACEFX_RIG_MAPPINGS`.
   - ✅ Семантика 0x14/0x20 из Ghidra (FUN_1000AE90, FUN_1000D440, FUN_1000D480,
     FUN_1000D5E0, FUN_1000DD40): 0x14-rec = 5u32 `[+0][+4 flag][+8 FxName][+12 dyn][+16]`,
     0x20-rec = FxFaceGraphNodeUserProperty (vtable+0xC); подробнее — `facefx_binary.md`.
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
   `TREMaterial`. Путь к Item 4/7 через Overlord 1 prp — см. ghidra_findings.md §21.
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
   по facefx_binary.md (см. 1).

## 4. Как продолжить (следующие шаги)

**Первое: прочти `docs/ROADMAP.md` (этот файл).**

Ключевые файлы:
- `docs/ghidra_findings.md` — все Ghidra-находки (структура prp, dispatchers,
  tag semantics, FaceFX).
- `docs/facefx.md`, `docs/facefx_binary.md` — FaceFX-форматы.
- `crates/treovl-core/src/engine/assets/codec.rs` — `entity_fields_from_v2`.
- `crates/treovl-core/src/engine/assets/field_schema.rs` — теги и confidence.

Приоритетные первые шаги:
1. **FaceFX animation blob layouts** — рекомендую начать с этого (§3.1):
   разобрать `facefx_binary.md` — тип-таблицы и поток данных — и написать FXE-парсер.
2. При желании — **v2 GUI save path** (§3.3) или миграция combat_attributes (§3.4).
3. Проверки: `cargo test --workspace` (exit 0), `cargo clippy --workspace --all-targets -- -D warnings` (exit 0).
4. Свипы: `& "C:\Users\Zed\AppData\Local\Temp\opencode\rt_all.ps1"` (перезапустить,
   если нужно) — результаты в `E:\Temp\TREOVL_rt_all` + `rt_all.out` + `rt_all_fails.txt`.
5. Ghidra (FaceFX): проект — `analyzeHeadless "C:\Users\Zed\AppData\Local\Temp\opencode\ghidra_proj" "FaceFX" -process "FaceFXDLL.dll" -postScript ...`
   (см. `tools/ghidra/FXDump.java` — декомпилирует FFX-API).

## 5. Окружение (key paths)

- Игра: `E:\Games\SteamLibrary\.steam?\common\Overlord` (путь без комментариев —
  найти через Python: `glob.glob(r'E:\Games\SteamLibrary\**\Overlord.exe.unpacked.exe', recursive=True)`).
- Свип: `E:\Temp\TREOVL_rt_all` — `chunks/`, `chunks_vanilla/` per archive.
- Скрипты: `C:\Users\Zed\AppData\Local\Temp\opencode\` (cmp_prp, prp_chunk_diff,
  find_uiscreens2, dump_char_json, rt_all.ps1, ghidra_scripts\*.java).

---

Хорошего продолжения! Первым делом прочти этот файл (`docs/ROADMAP.md`).
