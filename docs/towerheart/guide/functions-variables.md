# Variables: global and story (meta)

11 functions of the game's scripts: named numbers, flags and strings shared by scripts. 10 labelled fact, 1 guess; [the index](functions.md) says how to read an entry.

Two sets of named variables. Global* are the working variables of a map's scripts. Meta* are story variables: the scripts of other maps, debug commands and template scripts read them. Most names are declared in no file: the calls themselves set them; `System.psp` 70/59 names 12 story variables (`META_INT_01`, `META_BOOL_01`, `GOLDMINE01_GATE01`, ...).

| function | label | calls |
|---|---|---|
| [DoesMetaVarExist](#DoesMetaVarExist) | guess | 2 |
| [GetGlobalBool](#GetGlobalBool) | fact | 718 |
| [GetGlobalInt](#GetGlobalInt) | fact | 1475 |
| [GetGlobalString](#GetGlobalString) | fact | 146 |
| [GetMetaBool](#GetMetaBool) | fact | 595 |
| [GetMetaInt](#GetMetaInt) | fact | 1132 |
| [SetGlobalBool](#SetGlobalBool) | fact | 882 |
| [SetGlobalInt](#SetGlobalInt) | fact | 926 |
| [SetGlobalString](#SetGlobalString) | fact | 162 |
| [SetMetaBool](#SetMetaBool) | fact | 451 |
| [SetMetaInt](#SetMetaInt) | fact | 1137 |

<a id="DoesMetaVarExist"></a>
### DoesMetaVarExist

`DoesMetaVarExist(name)` · **guess**

Checks whether a meta variable is set. Why the label: from the name; two calls, the result in a condition.

- `name`: name of the meta variable. Seen: `"ROSE_IS_CHOSEN"` 2.

Returns true or false. Called 2 times in 2 scripts of 1 file.

A call of the game: `DoesMetaVarExist("ROSE_IS_CHOSEN")` (`Tower.omp`, script of the map, item 123).

See also: `GetMetaBool`, `SetMetaBool`.

<a id="GetGlobalBool"></a>
### GetGlobalBool

`GetGlobalBool(name[, value])` · **fact**

Reads a global flag by name. Why the label: `SetGlobalBool` sets the same names.

- `name`: name of the variable. Seen: `"STATE_2"` 18, `"IMMUNE"` 14, `"E_PORTAL_DEAD"` 9, `"R4_BATTLESTART"` 8, 384 values in all.
- `value` (optional): `true` in one call. Seen: `true` 1.

Returns true or false. Called 718 times in 517 scripts of 42 files.

A call of the game: `GetGlobalBool("TL")` (`Tower_Spawnpit.omp`, script `JESTER_EVENT`).

See also: `SetGlobalBool`.

<a id="GetGlobalInt"></a>
### GetGlobalInt

`GetGlobalInt(name)` · **fact**

Reads a global number by name. Why the label: `SetGlobalInt` sets the same names.

- `name`: name of the variable. Seen: `"WS_COUNTER_1"` 54, `"TOMBS_PLUNDERED"` 41, `"SPAWN_BLUES_COUNTER"` 27, `"TOMB4DESTROYED"` 26, 417 values in all.

Returns a number. Called 1475 times in 640 scripts of 33 files.

A call of the game: `GetGlobalInt("HIT")` (`PaladinMain.omp`, script `X _Hit_Anim_Khan`).

See also: `SetGlobalInt`.

<a id="GetGlobalString"></a>
### GetGlobalString

`GetGlobalString(name)` · **fact**

Reads a global string by name. It usually holds a character's script name obtained earlier by `GetTargetAlias`. Why the label: `SetGlobalString` sets the same names; the result goes where a script name is needed.

- `name`: name of the variable. Seen: `"F2_JEWEL_LOCATION"` 37, `"OL"` 21, `"MOTHERSLUG_ALIAS"` 7, `"F2_PLAYER_LOCATION"` 7, 45 values in all.

Returns a string. Called 146 times in 129 scripts of 16 files.

A call of the game: `GetGlobalString("OL")` (`Tower_Spawnpit.omp`, cutscene `TUT_CS6`, event `Startup`).

See also: `SetGlobalString`.

<a id="GetMetaBool"></a>
### GetMetaBool

`GetMetaBool(name)` · **fact**

Reads a meta flag by name. Why the label: `SetMetaBool` sets the same names.

- `name`: name of the meta variable. Seen: `"ROSE_IS_CHOSEN"` 23, `"D5_D3_CONQUERED"` 16, `"D4_SUB5_MAP1_CONQUERED"` 14, `"D5_D1_CONQUERED"` 13, 240 values in all.

Returns true or false. Called 595 times in 191 scripts of 28 files.

A call of the game: `GetMetaBool("TOUR")` (`Tower.omp`, script `VO - PQ Tour - AnnRose 101_10`).

See also: `SetMetaBool`, `DoesMetaVarExist`.

<a id="GetMetaInt"></a>
### GetMetaInt

`GetMetaInt(name[, value])` · **fact**

Reads a meta number by name. Why the label: `SetMetaInt` sets the same names.

- `name`: name of the meta variable. Seen: `"TOWER_OBJECT_COUNT"` 100, `"PEASANT_KILLS_COUNT"` 64, `"TOWER_COMMAND"` 43, `"Buy_Spikes"` 40, 316 values in all.
- `value` (optional): `1` in one call. Seen: `1` 1.

Returns a number; scripts also compare it with `-1`. Called 1132 times in 337 scripts of 52 files.

A call of the game: `GetMetaInt("TO_FIRE")` (`Tower.omp`, script of the map, item 36).

See also: `SetMetaInt`.

<a id="SetGlobalBool"></a>
### SetGlobalBool

`SetGlobalBool(name[, value])` · **fact**

Sets a global flag by name. The name is any string and needs no declaration. Why the label: `GetGlobalBool` reads the same names.

- `name`: name of the variable. Seen: `"F2_JEWEL_GONNA_JUMP"` 39, `"MAYSKIPCS"` 32, `"CARRIED"` 9, `"WHINE2"` 9, 417 values in all.
- `value` (optional): `true` or `false`. Seen: `true` 587, `false` 268.

What it returns is used as: in a condition 1; compared `==` with `false` 1. Called 882 times in 708 scripts of 42 files.

A call of the game: `SetGlobalBool("CARRIED")` (`HellsKitchen.omp`, script `Gnarl_204_10__Reds`).

See also: `GetGlobalBool`.

<a id="SetGlobalInt"></a>
### SetGlobalInt

`SetGlobalInt(name, value)` · **fact**

Sets a global number by name. A counter is raised like this: `SetGlobalInt(name, GetGlobalInt(name) + 1)`. Why the label: `GetGlobalInt` reads the same names.

- `name`: name of the variable. Seen: `"TOMBS_PLUNDERED"` 20, `"WS_COUNTER_1"` 18, `"TRASHSPREEQUEST"` 17, `"TUT_LOOP"` 15, 438 values in all.
- `value`: a number. Seen: `0` 109, `1` 94, `2` 59, `3` 29, 27 values in all.

No script uses what it returns. Called 926 times in 668 scripts of 34 files.

A call of the game: `SetGlobalInt("URGE",0)` (`HalflingMain.omp`, script `Gnarl_Urge`).

See also: `GetGlobalInt`.

<a id="SetGlobalString"></a>
### SetGlobalString

`SetGlobalString(name, value)` · **fact**

Sets a global string by name. A character's script name is usually remembered this way: `SetGlobalString(name, GetTargetAlias())`. Why the label: `GetGlobalString` reads the same names.

- `name`: name of the variable. Seen: `"F2_JEWEL_LOCATION"` 65, `"F2_PLAYER_LOCATION"` 10, `"SPAWN_BLUES_SPAWNER"` 9, `"PLAYING_SONG"` 7, 62 values in all.
- `value`: a string. Seen: `"MOVING"` 57, `"B_BLUE_SPAWNER_2"` 3, `"B_BLUE_SPAWNER_5"` 2, `"B_BLUE_SPAWNER_7"` 2, 26 values in all.

No script uses what it returns. Called 162 times in 124 scripts of 17 files.

A call of the game: `SetGlobalString("OL_ALIAS", OL)` (`HellsKitchen.omp`, script `_GETALIAS_OL`).

See also: `GetGlobalString`, `GetTargetAlias`.

<a id="SetMetaBool"></a>
### SetMetaBool

`SetMetaBool(name[, value])` · **fact**

Sets a meta flag by name. Such flags remember that a map is finished, a scene shown, a choice made. Why the label: `GetMetaBool` reads the same names.

- `name`: name of the meta variable. Seen: `"MM_FreeToAnnounce"` 12, `"ZOMBIE_KILLS_100_JESTER"` 7, `"D4_MAIN_CONQUERED"` 6, `"D5_D3_CONQUERED"` 6, 255 values in all.
- `value` (optional): `true` or `false`. Seen: `true` 369, `false` 40, `1` 5.

No script uses what it returns. Called 451 times in 282 scripts of 32 files.

A call of the game: `SetMetaBool("title", true)` (`Tower.omp`, script of the map, item 122).

See also: `GetMetaBool`, `DoesMetaVarExist`.

<a id="SetMetaInt"></a>
### SetMetaInt

`SetMetaInt(name[, value])` · **fact**

Sets a meta number by name. Kill counters, the number of tower items and the state of tower blocks are kept this way. Why the label: `GetMetaInt` reads the same names; in names of the form `MAP@NAME` the first part is the map identifier.

- `name`: name of the meta variable. Seen: `"TOWER_OBJECT_COUNT"` 50, `"TOWER_COMMAND"` 42, `"TOWER_HEALTH"` 29, `"TOWER_MANA"` 29, 465 values in all.
- `value` (optional): a number. Seen: `1` 732, `2` 58, `0` 48, `3` 33, 10 values in all.

No script uses what it returns. Called 1137 times in 522 scripts of 56 files.

A call of the game: `SetMetaInt("BOBPASSED",1)` (`HalflingMain.omp`, script `CS_Bob_end`).

See also: `GetMetaInt`.
