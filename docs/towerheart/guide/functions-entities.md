# Entities: enabling, states, damage

24 functions of the game's scripts: enable, disable, destroy, state of a block, doors and wheels, hit points. 15 labelled fact, 9 guess; [the index](functions.md) says how to read an entry.

Almost every function takes the script name of a map entity (field 12 of the entity record) as its first parameter. The engine meets a name that is not on the map with the string `Alias: '...' not found!` (the string is in `Overlord.exe`); what happens next, the files do not show.

| function | label | calls |
|---|---|---|
| [AdjustRedWheelSpokeCount](#AdjustRedWheelSpokeCount) | guess | 2 |
| [Collapse](#Collapse) | fact | 655 |
| [Destroy](#Destroy) | fact | 738 |
| [DirectDamage](#DirectDamage) | guess | 105 |
| [Disable](#Disable) | fact | 1175 |
| [Enable](#Enable) | fact | 1343 |
| [GetAnimationBlockAnimPos](#GetAnimationBlockAnimPos) | fact | 27 |
| [GetDP](#GetDP) | guess | 13 |
| [GetHP](#GetHP) | fact | 94 |
| [GetState](#GetState) | fact | 247 |
| [GetUserData](#GetUserData) | fact | 6 |
| [GetWheelTurnRatio](#GetWheelTurnRatio) | fact | 97 |
| [IgniteExplosiveItem](#IgniteExplosiveItem) | guess | 3 |
| [IsAliasValid](#IsAliasValid) | guess | 1 |
| [IsEnabled](#IsEnabled) | fact | 17 |
| [ResetWheel](#ResetWheel) | guess | 3 |
| [SetAnimationBlockAnimPos](#SetAnimationBlockAnimPos) | fact | 126 |
| [SetAnimationBlockAnimTargetPos](#SetAnimationBlockAnimTargetPos) | fact | 44 |
| [SetHP](#SetHP) | fact | 24 |
| [SetState](#SetState) | fact | 2059 |
| [SetUserData](#SetUserData) | fact | 17 |
| [SetVisionBlockSettings](#SetVisionBlockSettings) | guess | 3 |
| [ToggleInvulnerability](#ToggleInvulnerability) | guess | 149 |
| [Trigger](#Trigger) | guess | 12 |

<a id="AdjustRedWheelSpokeCount"></a>
### AdjustRedWheelSpokeCount

`AdjustRedWheelSpokeCount(wheel, amount)` · **guess**

Changes the number of spokes of a red wheel. Why the label: by the name; both calls name an entity of the template Red Wheel - Medium.

- `wheel`: script name of the wheel. Seen: `"WHEEL_MANSIONDOOR"` 2.
- `amount`: how much to change by. Seen: `1` 2.

No script uses what it returns. Called 2 times in 1 script of 1 file.

A call of the game: `AdjustRedWheelSpokeCount("WHEEL_MANSIONDOOR", 1)` (`HalflingMain.omp`, script of the map, item 36).

See also: `GetWheelTurnRatio`, `ResetWheel`.

<a id="Collapse"></a>
### Collapse

`Collapse(entity, model)` · **fact**

Replaces a destroyed entity with a model of debris. Called from the destruction script of an item template, next to `Drop`. Why the label: the second parameter is the address of a model chunk found in the packs in 644 of 655 calls, 654 of them in destruction scripts of templates beside `Drop`; that the model is replaced is from the name.

- `entity`: script name of a map entity.
- `model`: address of a model chunk in a pack: `[NAMESPACE]OBJ\number`. Seen: `"[CRATES]OBJ\\1"` 78, `"[CONTAINERS_DESTRUCTABLE]OBJ\\10"` 65, `"[SHARED_PROP_BARREL]OBJ\\1"` 48, `"[CRATES]OBJ\\4"` 14, 161 values in all.

No script uses what it returns. Called 655 times in 655 scripts of 42 files.

A call of the game: `Collapse(AliasName, "[Inn]OBJ\\2")` (`Structures Halfling Surface.prp`, template `Inn BackDoor - Damage`, field 200/13).

See also: `Drop`, `Destroy`.

<a id="Destroy"></a>
### Destroy

`Destroy(entity[, value])` · **fact**

Removes an entity from the map. Most often used to remove trigger areas, spawners and characters that have done their job. Why the label: the first parameter is the script name of a map entity in 594 of 661 string literals; that the entity disappears is from the name.

- `entity`: script name of a map entity. Seen: `"AREA4TRIGGER"` 17, `"TOMBAREA2"` 6, `"TOMB3TRIGGER"` 6, `"TOMB6TRIGGER"` 6, 459 values in all.
- `value` (optional): `1` in one call. Seen: `1` 1.

No script uses what it returns. Called 738 times in 264 scripts of 29 files.

A call of the game: `Destroy("M1")` (`Tower_Spawnpit.omp`, script `TUT_CS_01_START`).

See also: `Disable`, `Collapse`.

<a id="DirectDamage"></a>
### DirectDamage

`DirectDamage(entity, damage)` · **guess**

Deals the given number of points of damage to an entity. Why the label: by the name; the second parameter is a number, in two calls `GetHP()` of the same entity (a sure kill).

- `entity`: script name of a map entity. Seen: `"Z_ROCK_GIANT_1"` 10, `"NPC_BLUE_MINION_1"` 2, `"NPC_BLUE_MINION_2"` 2, `"NPC_BLUE_MINION_3"` 2, 63 values in all.
- `damage`: damage in hit points. Seen: `200` 30, `500` 12, `1000` 12, `100` 10, 16 values in all.

No script uses what it returns. Called 105 times in 61 scripts of 19 files.

A call of the game: `DirectDamage(CHAR, 200)` (`Citadel.omp`, script `R4_CS3_EVENT2`).

See also: `GetHP`, `SetHP`, `ToggleInvulnerability`.

<a id="Disable"></a>
### Disable

`Disable(entity[, value])` · **fact**

Switches a map entity off: a spawner, a light, an effect, a path blocker. Why the label: the first parameter is the script name of a map entity in 947 of 1145 string literals; `IsEnabled` reads the state back; the other names are not found on their maps.

- `entity`: script name of a map entity. Seen: `"ENV_CORRUPTED_7"` 12, `"ENV_CORRUPTED_5"` 12, `"ENV_CORRUPTED_4"` 12, `"ENV_CORRUPTED_3"` 12, 760 values in all.
- `value` (optional): `1` in 12 calls; meaning not known. Seen: `1` 12.

No script uses what it returns. Called 1175 times in 482 scripts of 34 files.

A call of the game: `Disable("FF1")` (`GreenCave.omp`, script `FF_Disable_1`).

See also: `Enable`, `IsEnabled`, `Destroy`.

<a id="Enable"></a>
### Enable

`Enable(entity)` · **fact**

Switches a map entity on: a spawner, a light, an effect, a path blocker. Why the label: the first parameter is the script name of a map entity in 1049 of 1306 string literals; `IsEnabled` reads the state back.

- `entity`: script name of a map entity. Seen: `"Y_GEYSER_1A"` 8, `"Y_GEYSER_1B"` 6, `"Q_GEYSER_6B"` 6, `"Q_GEYSER_7B"` 6, 952 values in all.

No script uses what it returns. Called 1343 times in 654 scripts of 34 files.

A call of the game: `Enable("")` (`HellsKitchen.omp`, script of the map, item 36).

See also: `Disable`, `IsEnabled`.

<a id="GetAnimationBlockAnimPos"></a>
### GetAnimationBlockAnimPos

`GetAnimationBlockAnimPos(entity)` · **fact**

Returns the animation position of a door block: a number from 0 to 1. Why the label: the result is compared with numbers 0.5–1; `SetAnimationBlockAnimPos` sets the same value for the same blocks.

- `entity`: script name of a map entity. Seen: `"GATE_D1"` 2, `"DOOR2"` 1.

Returns a number 0–1. Called 27 times in 27 scripts of 17 files.

A call of the game: `GetAnimationBlockAnimPos("DOOR2")` (`2P_TombRobber.omp`, script `Open_door_2`).

See also: `SetAnimationBlockAnimPos`, `SetAnimationBlockAnimTargetPos`.

<a id="GetDP"></a>
### GetDP

`GetDP(entity)` · **guess**

Returns a number tied to the damage of an entity; called in damage scripts. The data do not say what exactly the number is. Why the label: by the name and by where it is called; the result is printed, added and compared with 50 and 60.

- `entity`: script name of a map entity.

Returns a number. Called 13 times in 11 scripts of 10 files.

A call of the game: `GetDP(x)` (`Exp - MP Rock Giant Boss.prp`, template `Rock Giant Boss`, field 115/14).

See also: `GetHP`.

<a id="GetHP"></a>
### GetHP

`GetHP(entity)` · **fact**

Returns the hit points of an entity. Why the label: the result is compared with numbers and passed to `SetHP` and `DirectDamage`; the first parameter is a map entity or `GetAlias()`.

- `entity`: script name of a map entity. Seen: `"WATERSERPENT_1"` 14, `"_OBERON"` 5, `"KHAN"` 4, `"WIZARD_02"` 4, 7 values in all.

Returns a number. Called 94 times in 65 scripts of 28 files.

A call of the game: `GetHP(x)` (`Exp - MP Rock Giant Boss.prp`, template `Rock Giant Boss`, field 115/14).

See also: `SetHP`, `DirectDamage`, `GetDP`.

<a id="GetState"></a>
### GetState

`GetState(entity)` · **fact**

Returns the state number of a block or an item. Why the label: the parameter is a building block or a map item; `SetState` sets the state of the same entities.

- `entity`: script name of a map entity. Seen: `"L2_SWITCH_02"` 6, `"PQ_R2_01"` 5, `"L2_SWITCH_04"` 4, `"L2_SWITCH_01"` 4, 90 values in all.

Returns a number. Called 247 times in 69 scripts of 21 files.

A call of the game: `GetState("WALK")` (`Tower.omp`, script of the map, item 36).

See also: `SetState`.

<a id="GetUserData"></a>
### GetUserData

`GetUserData(entity)` · **fact**

Reads the number the script itself attached to an entity with `SetUserData`. Why the label: the same entities get the value through `SetUserData`.

- `entity`: script name of a map entity. Seen: `"HALFLINGKING"` 3, `"WIZARD_02"` 2, `"WM"` 1.

Returns a number. Called 6 times in 6 scripts of 3 files.

A call of the game: `GetUserData("WM")` (`RoyalHalls.omp`, script of the map, item 36).

See also: `SetUserData`.

<a id="GetWheelTurnRatio"></a>
### GetWheelTurnRatio

`GetWheelTurnRatio(wheel)` · **fact**

Returns how far a wheel is turned: a number from 0 to 1. It is passed as the position of the door the wheel opens. Why the label: the parameter is a wheel template entity in 81 of 95 calls; the result is compared with 0.95 and passed to `SetAnimationBlockAnimPos`.

- `wheel`: script name of the wheel. Seen: `"WHEEL2"` 7, `"WHEEL1"` 6, `"WHEELBRIDGE"` 4, `"F_WHEEL"` 4, 47 values in all.

Returns a number 0–1. Called 97 times in 63 scripts of 24 files.

A call of the game: `GetWheelTurnRatio("WHEEL")` (`2P_RockyRace.omp`, script `Bridge2Wheel`).

See also: `SetAnimationBlockAnimPos`, `ResetWheel`.

<a id="IgniteExplosiveItem"></a>
### IgniteExplosiveItem

`IgniteExplosiveItem(entity)` · **guess**

Sets an explosive item alight. Why the label: by the name; three calls, the parameter is always `GetTargetAlias()`.

- `entity`: script name of a map entity.

No script uses what it returns. Called 3 times in 3 scripts of 2 files.

A call of the game: `IgniteExplosiveItem(GetTargetAlias())` (`HalflingMain.omp`, script `Spree_Haystack01`).

<a id="IsAliasValid"></a>
### IsAliasValid

`IsAliasValid(entity)` · **guess**

Checks whether the map has an entity with this name. Why the label: by the name; one call; `Overlord.exe` holds the string `Alias: '...' not found!` next to it.

- `entity`: script name of a map entity.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsAliasValid(spawner)` (`2P_RockyRace.omp`, script `SpawnAll`).

<a id="IsEnabled"></a>
### IsEnabled

`IsEnabled(entity)` · **fact**

Checks whether an entity is switched on. Why the label: the parameter is a map entity in 15 of 17 calls; `Enable` switches on the same entities.

- `entity`: script name of a map entity. Seen: `"ENV_CS"` 4, `"HEAL_FX"` 2, `"LF_FX"` 2, `"MANA_FX"` 2, 11 values in all.

Returns scripts both compare the result with `1`/`0` and put it straight into a condition. Called 17 times in 15 scripts of 5 files.

A call of the game: `IsEnabled("S3B")` (`TrollTemple.omp`, script `_Tomb21_KEY_4`).

See also: `Enable`, `Disable`.

<a id="ResetWheel"></a>
### ResetWheel

`ResetWheel(wheel)` · **guess**

Returns a wheel to its starting position. Why the label: by the name; three calls, the parameter is an entity of the template Brown Wheel.

- `wheel`: script name of the wheel. Seen: `"WHEEL_SPREEGATE2"` 1, `"FORGERESETWHEEL"` 1, `"FORGERESETWHEEL_POST"` 1.

No script uses what it returns. Called 3 times in 1 script of 1 file.

A call of the game: `ResetWheel("FORGERESETWHEEL")` (`HalflingMain.omp`, script `CS_Forge_End`).

See also: `GetWheelTurnRatio`.

<a id="SetAnimationBlockAnimPos"></a>
### SetAnimationBlockAnimPos

`SetAnimationBlockAnimPos(block, position)` · **fact**

Sets the animation of a block to the given position at once: `1` is fully open. The position is often taken from `GetWheelTurnRatio`, and then the door follows the wheel. Why the label: the first parameter is a map building block in 113 of 126 calls; `GetAnimationBlockAnimPos` reads the value back.

- `block`: script name of a block with an animation: a door, a portcullis, a bridge. Seen: `"F_GATE_1"` 6, `"HEAVENGATE"` 5, `"DOOR2"` 3, `"ONEWAY_GOLDMINE"` 3, 64 values in all.
- `position`: position from 0 to 1. Seen: `1` 67, `0` 6, `100` 3, `0.95` 1.

No script uses what it returns. Called 126 times in 74 scripts of 24 files.

A call of the game: `SetAnimationBlockAnimPos("DOOR5",1)` (`TrollTemple.omp`, script `CS_Maindoor_off`).

See also: `SetAnimationBlockAnimTargetPos`, `GetAnimationBlockAnimPos`, `GetWheelTurnRatio`.

<a id="SetAnimationBlockAnimTargetPos"></a>
### SetAnimationBlockAnimTargetPos

`SetAnimationBlockAnimTargetPos(block, position, speed)` · **fact**

Moves the animation of a block smoothly to the given position. Why the label: the first parameter is a map building block in all 44 calls; that the movement is smooth comes from the name and the third parameter.

- `block`: script name of a block with an animation. Seen: `"GATE1"` 4, `"GATE2"` 4, `"GATE3"` 4, `"GATE4"` 4, 24 values in all.
- `position`: target position from 0 to 1. Seen: `1` 18, `0` 13.
- `speed`: a number 0.2–1: the speed (a guess). Seen: `1` 18, `0.5` 9, `0.75` 8, `0.25` 4, 7 values in all.

No script uses what it returns. Called 44 times in 43 scripts of 13 files.

A call of the game: `SetAnimationBlockAnimTargetPos("DOOR2", x, 1)` (`2P_TombRobber.omp`, script `Open_door_2`).

See also: `SetAnimationBlockAnimPos`.

<a id="SetHP"></a>
### SetHP

`SetHP(entity, hp)` · **fact**

Sets the hit points of an entity. Why the label: `GetHP` reads the value back; once the second parameter is `GetMaxHitPoints`.

- `entity`: script name of a map entity. Seen: `"WATERSERPENT_1"` 6, `"KHAN"` 1, `"OVERLORD"` 1, `"RAIDER6"` 1, 12 values in all.
- `hp`: hit points. Seen: `100` 5, `500` 3, `450` 3, `2500` 2, 7 values in all.

No script uses what it returns. Called 24 times in 20 scripts of 9 files.

A call of the game: `SetHP(AliasName, HP)` (`Structures Fort.prp`, template `Bomb Door`, field 200/14).

See also: `GetHP`, `DirectDamage`.

<a id="SetState"></a>
### SetState

`SetState(entity, state[, flag])` · **fact**

Puts a building block or an item into the state with the given number. The entity's template defines the states: open and closed for a door, the look of a banner, a stage of destruction. Why the label: the first parameter is a building block or a map item in 1640 of 1778 string literals; `GetState` reads the state back.

- `entity`: script name of a map entity. Seen: `"_OBERON"` 24, `"BLOCK_092"` 18, `"BLOCK_010"` 16, `"BLOCK_014"` 16, 548 values in all.
- `state`: state number, from `-1` to `7`. Seen: `0` 845, `1` 840, `2` 160, `4` 130, 9 values in all.
- `flag` (optional): `true` or `false` in 142 calls; meaning not known. Seen: `false` 123, `true` 19.

No script uses what it returns. Called 2059 times in 640 scripts of 70 files.

A call of the game: `SetState("B1", y)` (`Tower.omp`, cutscene `WIZARD_CS`, event `Script`).

See also: `GetState`, `CloneEntity`.

<a id="SetUserData"></a>
### SetUserData

`SetUserData(entity, value)` · **fact**

Attaches to an entity a number of the script's own choosing: the stage of a boss fight, a variant of behavior. Why the label: `GetUserData` reads the value back for the same entities.

- `entity`: script name of a map entity. Seen: `"WIZARD_02"` 3, `"HALFLINGKING"` 2, `"WM"` 2, `"KING2"` 1, 8 values in all.
- `value`: a number 0–5. Seen: `1` 7, `3` 3, `2` 3, `0` 2, 6 values in all.

No script uses what it returns. Called 17 times in 11 scripts of 5 files.

A call of the game: `SetUserData("WM", 3)` (`RoyalHalls.omp`, script `WM_STARTCHARGE`).

See also: `GetUserData`.

<a id="SetVisionBlockSettings"></a>
### SetVisionBlockSettings

`SetVisionBlockSettings(block, texture, value)` · **guess**

Changes the picture of a screen block: on the tower map this shows the chosen domain. Why the label: by the name and the place: three calls on the tower map; the second parameter has the form of a texture chunk address.

- `block`: script name of a block of the template Vision Block. Seen: `"VISIONBLOCK"` 2.
- `texture`: address of a texture chunk in a pack. Seen: `"[TELEPORTATIONPIT_EFFECT]TX\\6"` 1, `"[TELEPORTATIONPIT_EFFECT]TX\\0"` 1.
- `value`: `1` or `3`. Seen: `1` 2, `3` 1.

No script uses what it returns. Called 3 times in 3 scripts of 1 file.

A call of the game: `SetVisionBlockSettings("VISIONBLOCK", "[TELEPORTATIONPIT_EFFECT]TX\\6",  1)` (`Tower.omp`, script `CS Tower Heart - OnEnd CS`).

<a id="ToggleInvulnerability"></a>
### ToggleInvulnerability

`ToggleInvulnerability(character, enabled)` · **guess**

Switches the invulnerability of a character on or off. Why the label: by the name; the first parameter is a map character in all 96 calls with a literal.

- `character`: script name of a map character. Seen: `"JESTER_01"` 7, `"MALE_PEASANT_1_WARRIOR"` 3, `"MALE_PEASANT_2_WARRIOR"` 3, `"MALE_PEASANT_3_WARRIOR"` 3, 51 values in all.
- `enabled`: `true` or `false`. Seen: `true` 74, `false` 70.

No script uses what it returns. Called 149 times in 88 scripts of 11 files.

A call of the game: `ToggleInvulnerability("BOB",true)` (`HalflingMain.omp`, script `CS_Bob_end`).

See also: `DirectDamage`.

<a id="Trigger"></a>
### Trigger

`Trigger(entity)` · **guess**

Makes an entity fire as if it had been set off: a lever, a pressure plate. Why the label: by the name; 12 calls, half of the names are not found on their maps.

- `entity`: script name of a map entity. Seen: `"D_LEVER1"` 1, `"D_LEVER2"` 1, `"PP_1"` 1, `"PP_2"` 1, 12 values in all.

No script uses what it returns. Called 12 times in 12 scripts of 2 files.

A call of the game: `Trigger("PS_2")` (`GreenCave.omp`, script `PS_Trigger_2a`).
