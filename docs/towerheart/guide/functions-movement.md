# Movement, patrol and teleport within a map

16 functions of the game's scripts: send a character or a group to a point, patrol, teleport to an entity, paths of carried items. 7 labelled fact, 9 guess; [the index](functions.md) says how to read an entry.

The target of a move is almost always an entity of the Waypoint Marker template. The files do not name the numeric parameters after the target of the Move* and Patrol* functions: their values are given below, and their names are guesses.

| function | label | calls |
|---|---|---|
| [AttackMoveTo](#AttackMoveTo) | guess | 24 |
| [GetDistanceBetween](#GetDistanceBetween) | guess | 42 |
| [MoveCharacterToEntity](#MoveCharacterToEntity) | guess | 14 |
| [MoveCharacterToTarget](#MoveCharacterToTarget) | fact | 1045 |
| [MoveGroupToEntity](#MoveGroupToEntity) | guess | 37 |
| [MoveGroupToTarget](#MoveGroupToTarget) | fact | 331 |
| [PatrolCharacterToTarget](#PatrolCharacterToTarget) | fact | 135 |
| [PatrolGroupToTarget](#PatrolGroupToTarget) | fact | 90 |
| [SetOpenWayPointIndex](#SetOpenWayPointIndex) | fact | 210 |
| [SetTransportableStartWayPoint](#SetTransportableStartWayPoint) | guess | 10 |
| [SetWayPointLink](#SetWayPointLink) | guess | 10 |
| [StopMoveCharacterToTarget](#StopMoveCharacterToTarget) | guess | 25 |
| [StopMoveGroupToTarget](#StopMoveGroupToTarget) | guess | 53 |
| [TeleportCharacterToEntity](#TeleportCharacterToEntity) | fact | 500 |
| [TeleportEntityToEntity](#TeleportEntityToEntity) | fact | 124 |
| [WhirlwindMoveTo](#WhirlwindMoveTo) | guess | 1 |

<a id="AttackMoveTo"></a>
### AttackMoveTo

`AttackMoveTo(character[, waypoint][, value])` · **guess**

Sends a character to a point, attacking on the way. Why the label: from the name; the first parameter is a map character, the second a Waypoint Marker point in every call with literals.

- `character`: script name of a map character. Seen: `"F2_JEWEL"` 16, `"WIZARD_02"` 3, `"A1_CS2_JEWEL"` 1.
- `waypoint` (optional): script name of a map point (template Waypoint Marker). Seen: `"F2_JEWEL_MID1"` 8, `"F2_JEWEL_RIGHT1B"` 2, `"F2_JEWEL_LEFT1B"` 2, `"F2_JEWEL_LEFT_ROOF"` 2, 12 values in all.
- `value` (optional): a number 0.5–5; the data do not say what it means. Seen: `0.5` 15, `1` 3, `2` 1, `5` 1.

No script uses what it returns. Called 24 times in 22 scripts of 3 files.

A call of the game: `AttackMoveTo("WIZARD_02")` (`Tower_Spawnpit.omp`, script `WIZARD_02_EVENT`).

See also: `MoveCharacterToTarget`, `WhirlwindMoveTo`.

<a id="GetDistanceBetween"></a>
### GetDistanceBetween

`GetDistanceBetween(first, second)` · **guess**

Returns the distance between two map entities. Why the label: from the name; both parameters are map entities, the result is compared with numbers 0–8.

- `first`: script name of the first entity. Seen: `"F2_JEWEL"` 18, `"REDGATE_W"` 2, `"GREENGATE_W"` 2, `"BLUEGATE_W"` 2, 5 values in all.
- `second`: script name of the second entity. Seen: `"OVERLORD"` 18, `"WP_ROCKY_LAST"` 1, `"ROCKY"` 1.

Returns a number. Called 42 times in 35 scripts of 4 files.

A call of the game: `GetDistanceBetween(GATE, CHAR)` (`Tower_Spawnpit.omp`, script `FIX_REDGATE_CS`).

<a id="MoveCharacterToEntity"></a>
### MoveCharacterToEntity

`MoveCharacterToEntity(character, waypoint, value1, value2, flag)` · **guess**

Sends a character to an entity. Why the label: from the name; the first parameter is a character, the second a Waypoint Marker point where the name is found.

- `character`: script name of a map character. Seen: `"MOLLY"` 2, `"L1_GUARD_02"` 1, `"E5_WARRIOR"` 1, `"HOMEYDWARF_01"` 1, 7 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"F_MOTHERSLUG2_WAY1"` 1, `"L1_P2BW"` 1, `"EXTRA_5_W"` 1, `"BEERSWITCH_01_W"` 1, 14 values in all.
- `value1`: `0` or `1`. Seen: `0` 13, `1` 1.
- `value2`: `0` or `2`. Seen: `0` 13, `2` 1.
- `flag`: `true` or `false`. Seen: `true` 8, `false` 5, `2` 1.

No script uses what it returns. Called 14 times in 11 scripts of 7 files.

A call of the game: `MoveCharacterToEntity("WM", "WM_W", 0, 0, true)` (`RoyalHalls.omp`, script `WM_CAM_EVENT1`).

See also: `MoveCharacterToTarget`.

<a id="MoveCharacterToTarget"></a>
### MoveCharacterToTarget

`MoveCharacterToTarget(character, waypoint[, value1][, value2][, value3][, flag])` · **fact**

Sends a character on foot to a map point. The files do not say what the three numbers and the flag after the point mean (guess: the way of moving, the behavior on the way, the tolerance to the target, whether to wait). Why the label: the first parameter is a map character's script name in 605 of 843 literal strings, the second a Waypoint Marker entity in 939 of 1033; that the character walks is from the name alone.

- `character`: script name of a map character. Seen: `"F2_JEWEL"` 61, `"OVERLORD"` 33, `"JESTER_01"` 23, `"NPC_GREEN_MINIONS_1"` 21, 404 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"WP_C1"` 13, `"EATEN"` 13, `"VELVRUN3"` 12, `"WP_C2"` 10, 654 values in all.
- `value1` (optional): `0`, `1`, `2` or `4`. Seen: `0` 720, `1` 246, `4` 46, `2` 31.
- `value2` (optional): `0`, `1` or `2`. Seen: `2` 730, `0` 159, `1` 154.
- `value3` (optional): a number 0–3, most often `1` and `0.1`. Seen: `1` 196, `0.1` 169, `2` 121, `0.5` 96, 20 values in all.
- `flag` (optional): `true` or `false`. Seen: `true` 476, `false` 164.

No script uses what it returns. Called 1045 times in 716 scripts of 30 files.

A call of the game: `MoveCharacterToTarget("ELF", "M6",0,0)` (`TrollTemple.omp`, script `Elf_Move3`).

See also: `MoveGroupToTarget`, `PatrolCharacterToTarget`, `StopMoveCharacterToTarget`, `TeleportCharacterToEntity`.

<a id="MoveGroupToEntity"></a>
### MoveGroupToEntity

`MoveGroupToEntity(group, waypoint, value1, value2[, flag])` · **guess**

Sends a group of characters to an entity. Why the label: from the name; the first parameter is the group's logic entity, the second a point where the name is found.

- `group`: script name of a logic entity: a group of characters. Seen: `"ELFPATROL1"` 5, `"HALFLINGCHARGERS01"` 2, `"FAKE_CS"` 2, `"L2_DWARFS_3"` 2, 30 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"ELFWARNING"` 3, `"ATTACKPOINT2"` 2, `"SPOKETARGET"` 2, `"C_SLAVES_WAY1"` 2, 31 values in all.
- `value1`: `0` or `1`. Seen: `0` 31, `1` 6.
- `value2`: `0` or `2`. Seen: `0` 33, `2` 4.
- `flag` (optional): `true` or `false`. Seen: `true` 12, `false` 10.

No script uses what it returns. Called 37 times in 30 scripts of 10 files.

A call of the game: `MoveGroupToEntity("FAKE_CS", "HFKING_W", 1, 2)` (`HellsKitchen.omp`, script `HF_KINGSTATE_EVENT2`).

See also: `MoveGroupToTarget`.

<a id="MoveGroupToTarget"></a>
### MoveGroupToTarget

`MoveGroupToTarget(group[, waypoint][, value1][, value2][, value3][, flag][, flag2])` · **fact**

Sends a group of characters on foot to a map point. The numbers after the point mean the same as for `MoveCharacterToTarget`, and the files do not name them either. Why the label: the first parameter is a logic entity's script name in 306 of 329 strings, the second a Waypoint Marker point in 241 of 321; that the group walks is from the name alone.

- `group`: script name of a logic entity: a group of characters. Seen: `"ELFPATROL3"` 20, `"ELFPATROL2"` 18, `"ELFPATROL4"` 13, `"PLAYER1"` 8, 193 values in all.
- `waypoint` (optional): script name of a map point (template Waypoint Marker). Seen: `"MOURN1"` 12, `"SERVANT_WP"` 10, `"TOMB3"` 8, `"TOMB6"` 8, 205 values in all.
- `value1` (optional): `0`, `1`, `2` or `4`. Seen: `0` 280, `1` 20, `4` 16, `2` 7.
- `value2` (optional): `0`, `1` or `2`. Seen: `0` 174, `2` 112, `1` 37.
- `value3` (optional): a number, most often `2` and `1`. Seen: `2` 83, `1` 39, `4` 18, `3` 14, 15 values in all.
- `flag` (optional): `true` or `false`. Seen: `false` 50, `true` 37.
- `flag2` (optional): `true` in two calls. Seen: `true` 2.

No script uses what it returns. Called 331 times in 232 scripts of 28 files.

A call of the game: `MoveGroupToTarget("TOMB5_2")` (`TrollTemple.omp`, script `Room2_elfenter`).

See also: `MoveCharacterToTarget`, `PatrolGroupToTarget`, `StopMoveGroupToTarget`.

<a id="PatrolCharacterToTarget"></a>
### PatrolCharacterToTarget

`PatrolCharacterToTarget(character, waypoint, value1, value2[, value3][, flag][, flag2])` · **fact**

Sends a character to patrol from a point along a chain of points. Why the label: the first parameter is a map character in 89 of 107 strings, the second a Waypoint Marker point in 123 of 135; map points refer to each other (field 70 of the point entity); that it is a patrol is from the name.

- `character`: script name of a map character. Seen: `"F2_JEWEL"` 20, `"MINIONMASTER"` 6, `"PQ_ROSE"` 5, `"X1_OVERSEER"` 3, 58 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"F2_JEWEL_RIGHT_ROOF_A"` 8, `"WP_NPC_1"` 6, `"WP_ANI_1A"` 2, `"G_WP_1"` 2, 109 values in all.
- `value1`: `0`–`4`. Seen: `0` 83, `1` 25, `2` 14, `4` 8, 5 values in all.
- `value2`: `0`, `1` or `2`. Seen: `2` 60, `0` 50, `1` 25.
- `value3` (optional): a number, most often `1` and `0.1`. Seen: `1` 43, `0.1` 27, `0` 11, `3` 8, 13 values in all.
- `flag` (optional): `true` or `false`. Seen: `false` 43, `true` 13.
- `flag2` (optional): `true` or `false`. Seen: `true` 27, `false` 1.

No script uses what it returns. Called 135 times in 108 scripts of 21 files.

A call of the game: `PatrolCharacterToTarget("R11", "R11_1",0,2,1)` (`TrollTemple.omp`, script `Raider11_12Run`).

See also: `PatrolGroupToTarget`, `MoveCharacterToTarget`, `SetOpenWayPointIndex`.

<a id="PatrolGroupToTarget"></a>
### PatrolGroupToTarget

`PatrolGroupToTarget(group, waypoint, value1, value2[, value3][, flag][, flag2])` · **fact**

Sends a group to patrol from a point along a chain of points. Why the label: the first parameter is the group's logic entity in 89 of 90 strings, the second a Waypoint Marker point in 86 of 90; that it is a patrol is from the name.

- `group`: script name of a logic entity: a group of characters. Seen: `"ELFPATROL3"` 10, `"ELFPATROL2"` 10, `"ELFPATROL1"` 5, `"ELFPATROL5"` 5, 45 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"TOTOMBS1A"` 6, `"TOTOMBS1B"` 6, `"PATROL1POINT1"` 4, `"PATROL2POINT6"` 4, 57 values in all.
- `value1`: `0`, `1`, `2` or `4`. Seen: `0` 59, `1` 27, `2` 3, `4` 1.
- `value2`: `0`, `1` or `2`. Seen: `0` 59, `2` 24, `1` 7.
- `value3` (optional): a number, most often `2`. Seen: `2` 43, `1` 14, `6` 6, `4` 5, 9 values in all.
- `flag` (optional): `true` or `false`. Seen: `false` 30, `true` 9.
- `flag2` (optional): `true` or `false`. Seen: `true` 17, `false` 2.

No script uses what it returns. Called 90 times in 64 scripts of 19 files.

A call of the game: `PatrolGroupToTarget("G_SLAVE","PPP1",4,2,2)` (`SpreeDungeon.omp`, script `g_panicpeasants`).

See also: `PatrolCharacterToTarget`, `MoveGroupToTarget`.

<a id="SetOpenWayPointIndex"></a>
### SetOpenWayPointIndex

`SetOpenWayPointIndex(waypoint, index[, flag])` · **fact**

Chooses which outgoing link of a waypoint is open: whoever follows the chain of points takes it. `-1` occurs 13 times (guess: close all). Why the label: the first parameter is a Waypoint Marker entity in 182 of 202 strings; the meaning of the number is from the name.

- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"WP_TO_D3"` 6, `"WP_TO_D2C"` 6, `"WP_GOLD_7"` 6, `"WP_TO_F7"` 5, 85 values in all.
- `index`: a number from `-1` to `3`. Seen: `1` 125, `0` 50, `2` 16, `-1` 13, 5 values in all.
- `flag` (optional): `true` in one call. Seen: `true` 1.

No script uses what it returns. Called 210 times in 132 scripts of 23 files.

A call of the game: `SetOpenWayPointIndex("T6", 0)` (`TrollTemple.omp`, script `Door5_Open`).

See also: `SetWayPointLink`, `SetTransportableStartWayPoint`.

<a id="SetTransportableStartWayPoint"></a>
### SetTransportableStartWayPoint

`SetTransportableStartWayPoint(entity, waypoint)` · **guess**

Sets the point where the path of a transportable item starts. Why the label: from the name; the second parameter is a Waypoint Marker point in all 8 calls with a literal.

- `entity`: script name of a map entity. Seen: `"SMELTER"` 2, `"TOWER_OBJECT"` 2.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"B3_TO_WAY10"` 2, `"TO_WAY5"` 1, `"TO_WAY9"` 1, `"WP_TO_E3"` 1, 7 values in all.

No script uses what it returns. Called 10 times in 9 scripts of 7 files.

A call of the game: `SetTransportableStartWayPoint(cart_alias, "WW4")` (`GoldMine.omp`, script `b_slug_spawn_cart_2`).

See also: `SetOpenWayPointIndex`.

<a id="SetWayPointLink"></a>
### SetWayPointLink

`SetWayPointLink(character, index, waypoint)` · **guess**

Sets a character's waypoint under a number: a set of points it chooses between. Why the label: from the name; the third parameter is a Waypoint Marker point, the first always `GetTargetAlias()` or `GetAlias()`.

- `character`: script name of a map character.
- `index`: number of the link 0–3. Seen: `2` 3, `3` 3, `0` 2, `1` 2.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"SUCC_W1"` 1, `"SUCC_W3"` 1, `"SUCC_W2"` 1, `"SUCC_W4"` 1, 10 values in all.

No script uses what it returns. Called 10 times in 4 scripts of 2 files.

A call of the game: `SetWayPointLink(GetTargetAlias(), 0, "A")` (`Citadel.omp`, script `PAL04_ONSPAWN`).

See also: `SetOpenWayPointIndex`.

<a id="StopMoveCharacterToTarget"></a>
### StopMoveCharacterToTarget

`StopMoveCharacterToTarget(character)` · **guess**

Cancels the movement of a character started by `MoveCharacterToTarget`. Why the label: from the name; the parameter is a map character in 21 of 22 calls.

- `character`: script name of a map character. Seen: `"JESTER_01"` 6, `"F2_JEWEL"` 2, `"OL"` 1, `"MINIONMASTER"` 1, 16 values in all.

No script uses what it returns. Called 25 times in 22 scripts of 7 files.

A call of the game: `StopMoveCharacterToTarget ("MM")` (`Tower_Spawnpit.omp`, script `TUT_CS_02_END`).

See also: `MoveCharacterToTarget`.

<a id="StopMoveGroupToTarget"></a>
### StopMoveGroupToTarget

`StopMoveGroupToTarget(group)` · **guess**

Cancels the movement of a group. Why the label: from the name; the parameter is the group's logic entity.

- `group`: script name of a logic entity: a group of characters. Seen: `"ELFPATROL4"` 14, `"ELFPATROL5"` 13, `"ELFPATROL3"` 9, `"ELFPATROL2"` 7, 8 values in all.

No script uses what it returns. Called 53 times in 33 scripts of 3 files.

A call of the game: `StopMoveGroupToTarget("ELFGUARD2")` (`TrollTemple.omp`, script `ElfPatrol3Stop`).

See also: `MoveGroupToTarget`, `PatrolGroupToTarget`.

<a id="TeleportCharacterToEntity"></a>
### TeleportCharacterToEntity

`TeleportCharacterToEntity(character, waypoint)` · **fact**

Moves a character to a map entity instantly. Why the label: the first parameter is a map character in 407 of 458 literal strings, the second a Waypoint Marker point in 446 of 489; that the move is instant is from the name.

- `character`: script name of a map character. Seen: `"OVERLORD"` 107, `"OL"` 19, `"JESTER_01"` 15, `"WATERSERPENT_1"` 14, 172 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"CHASE"` 10, `"OL_TUTROOM_CS"` 8, `"INTRO_OL_WP1"` 7, `"WP_A3"` 6, 366 values in all.

No script uses what it returns. Called 500 times in 324 scripts of 25 files.

A call of the game: `TeleportCharacterToEntity("W1","WP1")` (`PaladinMain.omp`, cutscene `CS_SURRENDER`, event `Init`).

See also: `TeleportEntityToEntity`, `MoveCharacterToTarget`.

<a id="TeleportEntityToEntity"></a>
### TeleportEntityToEntity

`TeleportEntityToEntity(entity, waypoint)` · **fact**

Moves an entity (an object, an item, a character) to another entity instantly. Why the label: the first parameter is a map entity, the second a Waypoint Marker point in 89 of 118 calls; that the move is instant is from the name.

- `entity`: script name of a map entity. Seen: `"X_TP_BARRIER_B1"` 4, `"SMELTER"` 3, `"_009_CAVEIN1"` 3, `"_009_CAVEIN2"` 3, 77 values in all.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"D_WP_TP"` 12, `"HORDE01"` 5, `"OVERLORD1"` 4, `"HIVES_AWAY_SPOT"` 4, 71 values in all.

No script uses what it returns. Called 124 times in 67 scripts of 16 files.

A call of the game: `TeleportEntityToEntity("P1", "P1POINT")` (`HalflingHomes2of2.omp`, script `SpawnPeasants`).

See also: `TeleportCharacterToEntity`.

<a id="WhirlwindMoveTo"></a>
### WhirlwindMoveTo

`WhirlwindMoveTo(character, waypoint)` · **guess**

Sends a character to a point as a whirlwind; one call, for the wizard. Why the label: from the name.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 1.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"WHIRL_01"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `WhirlwindMoveTo("WIZARD_02", "WHIRL_01")` (`Tower_Spawnpit.omp`, script `WIZARD_02_PRESTATE`).

See also: `AttackMoveTo`.
