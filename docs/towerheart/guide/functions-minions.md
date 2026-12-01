# Minions

33 functions of the game's scripts: minion stock in the tower, allowed colors, upgrade levels, return and gathering. 14 labelled fact, 19 guess; [the index](functions.md) says how to read an entry.

The functions with a color in the name (Brown, Red, Green, Blue) have the same form; a color as a parameter is given by the constants `MINION_BROWN`, `MINION_RED`, `MINION_GREEN`, `MINION_BLUE`, `MINION_ALL`.

| function | label | calls |
|---|---|---|
| [AdjustBlueTowerMinionCount](#AdjustBlueTowerMinionCount) | guess | 47 |
| [AdjustBrownTowerMinionCount](#AdjustBrownTowerMinionCount) | guess | 84 |
| [AdjustGreenTowerMinionCount](#AdjustGreenTowerMinionCount) | guess | 52 |
| [AdjustRedTowerMinionCount](#AdjustRedTowerMinionCount) | guess | 63 |
| [ExtractMinionFromGate](#ExtractMinionFromGate) | guess | 7 |
| [GetBlueMinionUpgradeLevel](#GetBlueMinionUpgradeLevel) | fact | 13 |
| [GetBlueTowerMinionCount](#GetBlueTowerMinionCount) | guess | 2 |
| [GetBrownMinionUpgradeLevel](#GetBrownMinionUpgradeLevel) | fact | 13 |
| [GetBrownTowerMinionCount](#GetBrownTowerMinionCount) | guess | 1 |
| [GetGreenMinionUpgradeLevel](#GetGreenMinionUpgradeLevel) | fact | 13 |
| [GetMaxMinions](#GetMaxMinions) | guess | 49 |
| [GetMinionTowerCount](#GetMinionTowerCount) | guess | 6 |
| [GetRedMinionUpgradeLevel](#GetRedMinionUpgradeLevel) | fact | 13 |
| [GetRedTowerMinionCount](#GetRedTowerMinionCount) | guess | 2 |
| [IncreaseMaxMinions](#IncreaseMaxMinions) | guess | 56 |
| [IsBlueMinionsAllowed](#IsBlueMinionsAllowed) | fact | 6 |
| [IsGreenMinionsAllowed](#IsGreenMinionsAllowed) | fact | 5 |
| [IsRedMinionsAllowed](#IsRedMinionsAllowed) | fact | 13 |
| [ResetMinions](#ResetMinions) | guess | 75 |
| [ReturnBrownMinionsToTower](#ReturnBrownMinionsToTower) | guess | 3 |
| [ReturnGreenMinionsToTower](#ReturnGreenMinionsToTower) | guess | 3 |
| [ReturnRedMinionsToTower](#ReturnRedMinionsToTower) | guess | 3 |
| [SetBlueMinionsAllowed](#SetBlueMinionsAllowed) | fact | 11 |
| [SetBlueMinionsAllowedTemp](#SetBlueMinionsAllowedTemp) | guess | 1 |
| [SetBlueMinionUpgradeLevel](#SetBlueMinionUpgradeLevel) | fact | 12 |
| [SetBrownMinionUpgradeLevel](#SetBrownMinionUpgradeLevel) | fact | 12 |
| [SetGreenMinionsAllowed](#SetGreenMinionsAllowed) | fact | 10 |
| [SetGreenMinionsAllowedTemp](#SetGreenMinionsAllowedTemp) | guess | 1 |
| [SetGreenMinionUpgradeLevel](#SetGreenMinionUpgradeLevel) | fact | 12 |
| [SetMinionKnockback](#SetMinionKnockback) | guess | 4 |
| [SetRedMinionsAllowed](#SetRedMinionsAllowed) | fact | 12 |
| [SetRedMinionsAllowedTemp](#SetRedMinionsAllowedTemp) | guess | 2 |
| [SetRedMinionUpgradeLevel](#SetRedMinionUpgradeLevel) | fact | 12 |

<a id="AdjustBlueTowerMinionCount"></a>
### AdjustBlueTowerMinionCount

`AdjustBlueTowerMinionCount(player, amount)` · **guess**

Changes the player's reserve of blue minions in the tower by the given number. Why the label: by the name; the first parameter is the player group, the second always a number.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 21, `"PLAYER2"` 4.
- `amount`: how much to change by. Seen: `10` 24, `15` 10, `25` 9, `3` 2, 5 values in all.

No script uses what it returns. Called 47 times in 39 scripts of 6 files.

A call of the game: `AdjustBlueTowerMinionCount("PLAYER1", 3)` (`BlueCave - Copy.omp`, script `B_add_3_lifeforce`).

See also: `GetBlueTowerMinionCount`, `AdjustBrownTowerMinionCount`.

<a id="AdjustBrownTowerMinionCount"></a>
### AdjustBrownTowerMinionCount

`AdjustBrownTowerMinionCount(player, amount)` · **guess**

Changes the player's reserve of brown minions in the tower by the given number; the number can be negative (`-1` in 7 calls). Why the label: by the name; the first parameter is the player group, the second a number.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 57, `"PLAYER2"` 5.
- `amount`: how much to change by. Seen: `50` 25, `10` 24, `15` 10, `-1` 7, 8 values in all.

No script uses what it returns. Called 84 times in 51 scripts of 7 files.

A call of the game: `AdjustBrownTowerMinionCount("PLAYER1", 1)` (`Tower_Spawnpit.omp`, cutscene `TUT_CS1`, event `++AdjustBrown`).

See also: `GetBrownTowerMinionCount`, `GetMinionTowerCount`.

<a id="AdjustGreenTowerMinionCount"></a>
### AdjustGreenTowerMinionCount

`AdjustGreenTowerMinionCount(player, amount)` · **guess**

Changes the player's reserve of green minions in the tower by the given number. Why the label: by the name; the first parameter is the player group, the second a number.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 25, `"PLAYER2"` 5.
- `amount`: how much to change by. Seen: `10` 24, `25` 14, `15` 10, `5` 1, 5 values in all.

No script uses what it returns. Called 52 times in 38 scripts of 6 files.

A call of the game: `AdjustGreenTowerMinionCount("PLAYER1",5)` (`GreenCave.omp`, script `F_Destroy_Green_NPC's`).

See also: `AdjustBrownTowerMinionCount`.

<a id="AdjustRedTowerMinionCount"></a>
### AdjustRedTowerMinionCount

`AdjustRedTowerMinionCount(player, amount)` · **guess**

Changes the player's reserve of red minions in the tower by the given number. Why the label: by the name; the first parameter is the player group, the second a number.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 36, `"PLAYER2"` 5.
- `amount`: how much to change by. Seen: `10` 24, `25` 21, `15` 10, `1` 5.

No script uses what it returns. Called 63 times in 44 scripts of 6 files.

A call of the game: `AdjustRedTowerMinionCount("PLAYER1", 1)` (`HellsKitchen.omp`, cutscene `CS_MINION_2`, event `++AdjustRed`).

See also: `GetRedTowerMinionCount`, `AdjustBrownTowerMinionCount`.

<a id="ExtractMinionFromGate"></a>
### ExtractMinionFromGate

`ExtractMinionFromGate(gate, player)` · **guess**

Lets one minion out of a gate for the player. Why the label: by the name; all 7 calls name an entity of the template Minion Gate Brown in the tutorial.

- `gate`: script name of the minion gate. Seen: `"MINIONGATE_BROWN"` 7.
- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 7.

No script uses what it returns. Called 7 times in 4 scripts of 1 file.

A call of the game: `ExtractMinionFromGate("MINIONGATE_BROWN", "PLAYER1")` (`Tower_Spawnpit.omp`, cutscene `TUT_CS1`, event `Script`).

<a id="GetBlueMinionUpgradeLevel"></a>
### GetBlueMinionUpgradeLevel

`GetBlueMinionUpgradeLevel(player)` · **fact**

Returns the upgrade level of the player's blue minions. Why the label: the result is increased by 1 and passed to `SetBlueMinionUpgradeLevel`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 13.

Returns a number. Called 13 times in 9 scripts of 6 files.

A call of the game: `GetBlueMinionUpgradeLevel("PLAYER1")` (`Tower.omp`, script `CS Buyable - OnEnd CS`).

See also: `SetBlueMinionUpgradeLevel`.

<a id="GetBlueTowerMinionCount"></a>
### GetBlueTowerMinionCount

`GetBlueTowerMinionCount(player)` · **guess**

Returns the player's reserve of blue minions in the tower. Why the label: by the name; the result is compared with 10.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

Returns a number. Called 2 times in 2 scripts of 2 files.

A call of the game: `GetBlueTowerMinionCount("PLAYER1")` (`BlueCave - Copy.omp`, script `_spawn_lifeforce_ifneeded`).

See also: `AdjustBlueTowerMinionCount`.

<a id="GetBrownMinionUpgradeLevel"></a>
### GetBrownMinionUpgradeLevel

`GetBrownMinionUpgradeLevel(player)` · **fact**

Returns the upgrade level of the player's brown minions. Why the label: the result is increased by 1 and passed to `SetBrownMinionUpgradeLevel`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 13.

Returns a number. Called 13 times in 9 scripts of 6 files.

A call of the game: `GetBrownMinionUpgradeLevel("PLAYER1")` (`Tower.omp`, script of the map, item 36).

See also: `SetBrownMinionUpgradeLevel`.

<a id="GetBrownTowerMinionCount"></a>
### GetBrownTowerMinionCount

`GetBrownTowerMinionCount(player)` · **guess**

Returns the player's reserve of brown minions in the tower. Why the label: by the name; one call.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.

Returns a number. Called 1 time in 1 script of 1 file.

A call of the game: `GetBrownTowerMinionCount("PLAYER1")` (`HalflingMain.omp`, script `CS_Moreminions_on`).

See also: `AdjustBrownTowerMinionCount`.

<a id="GetGreenMinionUpgradeLevel"></a>
### GetGreenMinionUpgradeLevel

`GetGreenMinionUpgradeLevel(player)` · **fact**

Returns the upgrade level of the player's green minions. Why the label: the result is increased by 1 and passed to `SetGreenMinionUpgradeLevel`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 13.

Returns a number. Called 13 times in 9 scripts of 6 files.

A call of the game: `GetGreenMinionUpgradeLevel("PLAYER1")` (`Tower.omp`, script `CS Buyable - OnEnd CS`).

See also: `SetGreenMinionUpgradeLevel`.

<a id="GetMaxMinions"></a>
### GetMaxMinions

`GetMaxMinions(player)` · **guess**

Returns the greatest number of minions the player can command. Why the label: by the name; the result is compared with 31, 36, 40 before an upgrade.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.

Returns a number. Called 49 times in 9 scripts of 5 files.

A call of the game: `GetMaxMinions("PLAYER1")` (`Tower.omp`, script `CS Heart - OnEnd - D1_CRANE`).

See also: `IncreaseMaxMinions`.

<a id="GetMinionTowerCount"></a>
### GetMinionTowerCount

`GetMinionTowerCount(player, color)` · **guess**

Returns the reserve of minions of the given color in the tower. Why the label: by the name; the second parameter is a color constant from the name table of `Overlord.exe`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 6.
- `color`: color of the minions: a constant `MINION_BROWN`, `MINION_RED`, `MINION_GREEN`, `MINION_BLUE`.

Returns a number. Called 6 times in 3 scripts of 1 file.

A call of the game: `GetMinionTowerCount("PLAYER1", MINION_RED)` (`Tower_Dungeon.omp`, script of the map, item 36).

See also: `AdjustBrownTowerMinionCount`.

<a id="GetRedMinionUpgradeLevel"></a>
### GetRedMinionUpgradeLevel

`GetRedMinionUpgradeLevel(player)` · **fact**

Returns the upgrade level of the player's red minions. Why the label: the result is increased by 1 and passed to `SetRedMinionUpgradeLevel`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 13.

Returns a number. Called 13 times in 9 scripts of 6 files.

A call of the game: `GetRedMinionUpgradeLevel("PLAYER1")` (`Tower.omp`, script `CS Buyable - OnEnd CS`).

See also: `SetRedMinionUpgradeLevel`.

<a id="GetRedTowerMinionCount"></a>
### GetRedTowerMinionCount

`GetRedTowerMinionCount(player)` · **guess**

Returns the player's reserve of red minions in the tower. Why the label: by the name; two calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

Returns a number. Called 2 times in 2 scripts of 1 file.

A call of the game: `GetRedTowerMinionCount("PLAYER1")` (`HellsKitchen.omp`, script `D_BeetleSpawn_Timer_1b`).

See also: `AdjustRedTowerMinionCount`.

<a id="IncreaseMaxMinions"></a>
### IncreaseMaxMinions

`IncreaseMaxMinions(player, amount)` · **guess**

Raises the number of minions the player can command. Why the label: by the name; before the call scripts check `GetMaxMinions`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 40, `"PLAYER2"` 8.
- `amount`: how much to change by. Seen: `5` 38, `10` 6.

No script uses what it returns. Called 56 times in 21 scripts of 7 files.

A call of the game: `IncreaseMaxMinions("PLAYER1", 5)` (`Exp - MP Env Rocky Race.prp`, template `MP Coop CU5 noprint`, field 94).

See also: `GetMaxMinions`.

<a id="IsBlueMinionsAllowed"></a>
### IsBlueMinionsAllowed

`IsBlueMinionsAllowed(player)` · **fact**

Checks whether blue minions are open to the player. Why the label: `SetBlueMinionsAllowed` sets the flag for the same player group.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 5.

Returns true or false. Called 6 times in 6 scripts of 5 files.

A call of the game: `IsBlueMinionsAllowed("PLAYER1")` (`Tower_Dungeon.omp`, script of the map, item 36).

See also: `SetBlueMinionsAllowed`.

<a id="IsGreenMinionsAllowed"></a>
### IsGreenMinionsAllowed

`IsGreenMinionsAllowed(player)` · **fact**

Checks whether green minions are open to the player. Why the label: `SetGreenMinionsAllowed` sets the flag for the same player group.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 5.

Returns true or false. Called 5 times in 4 scripts of 2 files.

A call of the game: `IsGreenMinionsAllowed("PLAYER1")` (`Tower_Dungeon.omp`, script of the map, item 36).

See also: `SetGreenMinionsAllowed`.

<a id="IsRedMinionsAllowed"></a>
### IsRedMinionsAllowed

`IsRedMinionsAllowed(player)` · **fact**

Checks whether red minions are open to the player. Why the label: `SetRedMinionsAllowed` sets the flag for the same player group.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 13.

Returns true or false. Called 13 times in 13 scripts of 10 files.

A call of the game: `IsRedMinionsAllowed("PLAYER1")` (`Tower.omp`, script of the map, item 127).

See also: `SetRedMinionsAllowed`.

<a id="ResetMinions"></a>
### ResetMinions

`ResetMinions([player][, waypoint][, value])` · **guess**

Gathers the player's minions; with the second parameter, to the named point. Why the label: by the name; the second parameter is a Waypoint Marker point in 43 of 49 calls, or an empty string.

- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 74.
- `waypoint` (optional): script name of a map point (template Waypoint Marker). Seen: `""` 6, `"OL_TUTROOM"` 6, `"TEL_OL"` 5, `"F1_PLAYER_W"` 4, 29 values in all.
- `value` (optional): `0` or `1`. Seen: `0` 42, `1` 6.

No script uses what it returns. Called 75 times in 75 scripts of 14 files.

A call of the game: `ResetMinions()` (`Quarry.omp`, script `Z_rocky_dies_post_cs`).

See also: `ReturnBrownMinionsToTower`.

<a id="ReturnBrownMinionsToTower"></a>
### ReturnBrownMinionsToTower

`ReturnBrownMinionsToTower([player])` · **guess**

Sends the player's brown minions back to the tower. Why the label: by the name; three calls before moving to another map.

- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

No script uses what it returns. Called 3 times in 3 scripts of 2 files.

A call of the game: `ReturnBrownMinionsToTower()` (`PaladinMain.omp`, script `T_SUB1B`).

See also: `ReturnRedMinionsToTower`, `ReturnGreenMinionsToTower`.

<a id="ReturnGreenMinionsToTower"></a>
### ReturnGreenMinionsToTower

`ReturnGreenMinionsToTower([player])` · **guess**

Sends the player's green minions back to the tower. Why the label: by the name; three calls before moving to another map.

- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

No script uses what it returns. Called 3 times in 3 scripts of 2 files.

A call of the game: `ReturnGreenMinionsToTower()` (`PaladinMain.omp`, script `T_SUB1B`).

See also: `ReturnBrownMinionsToTower`.

<a id="ReturnRedMinionsToTower"></a>
### ReturnRedMinionsToTower

`ReturnRedMinionsToTower([player])` · **guess**

Sends the player's red minions back to the tower. Why the label: by the name; three calls before moving to another map.

- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

No script uses what it returns. Called 3 times in 3 scripts of 2 files.

A call of the game: `ReturnRedMinionsToTower()` (`PaladinMain.omp`, script `T_SUB1B`).

See also: `ReturnBrownMinionsToTower`.

<a id="SetBlueMinionsAllowed"></a>
### SetBlueMinionsAllowed

`SetBlueMinionsAllowed(player, enabled)` · **fact**

Opens blue minions to the player. Why the label: `IsBlueMinionsAllowed` reads the flag back; called from the template "MP - Blue Minion Unlock" and debug commands.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 9.
- `enabled`: `true` or `false`. Seen: `true` 11.

No script uses what it returns. Called 11 times in 11 scripts of 6 files.

A call of the game: `SetBlueMinionsAllowed("PLAYER1", true)` (`PaladinMain.omp`, script `_Cheat_SUB1_Bluecave`).

See also: `IsBlueMinionsAllowed`, `SetBlueMinionsAllowedTemp`.

<a id="SetBlueMinionsAllowedTemp"></a>
### SetBlueMinionsAllowedTemp

`SetBlueMinionsAllowedTemp(player, enabled)` · **guess**

Opens blue minions to the player for a time: on the map of their hive, before the hive is brought to the tower. Why the label: by the name and the place: one call in a script of the map BlueCave.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.
- `enabled`: `true` or `false`. Seen: `true` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `SetBlueMinionsAllowedTemp("PLAYER1", true)` (`BlueCave.omp`, script of the map, item 36).

See also: `SetBlueMinionsAllowed`.

<a id="SetBlueMinionUpgradeLevel"></a>
### SetBlueMinionUpgradeLevel

`SetBlueMinionUpgradeLevel(player, level)` · **fact**

Sets the upgrade level of the player's blue minions. Why the label: the value is `GetBlueMinionUpgradeLevel(...) + 1` in 11 of 12 calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 12.
- `level`: the new level.

No script uses what it returns. Called 12 times in 9 scripts of 6 files.

A call of the game: `SetBlueMinionUpgradeLevel("PLAYER1", x)` (`Tower.omp`, script `CS Buyable - OnEnd CS`).

See also: `GetBlueMinionUpgradeLevel`.

<a id="SetBrownMinionUpgradeLevel"></a>
### SetBrownMinionUpgradeLevel

`SetBrownMinionUpgradeLevel(player, level)` · **fact**

Sets the upgrade level of the player's brown minions. Why the label: the value is `GetBrownMinionUpgradeLevel(...) + 1` in 11 of 12 calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 12.
- `level`: the new level.

No script uses what it returns. Called 12 times in 9 scripts of 6 files.

A call of the game: `SetBrownMinionUpgradeLevel("PLAYER1", x)` (`Tower.omp`, script of the map, item 36).

See also: `GetBrownMinionUpgradeLevel`.

<a id="SetGreenMinionsAllowed"></a>
### SetGreenMinionsAllowed

`SetGreenMinionsAllowed(player, enabled)` · **fact**

Opens green minions to the player. Why the label: `IsGreenMinionsAllowed` reads the flag back.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 8.
- `enabled`: `true` or `false`. Seen: `true` 10.

No script uses what it returns. Called 10 times in 10 scripts of 5 files.

A call of the game: `SetGreenMinionsAllowed("PLAYER1", true)` (`2P_TombRobber.omp`, script of the map, item 36).

See also: `IsGreenMinionsAllowed`, `SetGreenMinionsAllowedTemp`.

<a id="SetGreenMinionsAllowedTemp"></a>
### SetGreenMinionsAllowedTemp

`SetGreenMinionsAllowedTemp(player, enabled)` · **guess**

Opens green minions to the player for a time, on the map of their hive. Why the label: by the name and the place: one call on the map GreenCave.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.
- `enabled`: `true` or `false`. Seen: `true` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `SetGreenMinionsAllowedTemp("PLAYER1",true)` (`GreenCave.omp`, script `cs_join_setStart`).

See also: `SetGreenMinionsAllowed`.

<a id="SetGreenMinionUpgradeLevel"></a>
### SetGreenMinionUpgradeLevel

`SetGreenMinionUpgradeLevel(player, level)` · **fact**

Sets the upgrade level of the player's green minions. Why the label: the value is `GetGreenMinionUpgradeLevel(...) + 1` in 11 of 12 calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 12.
- `level`: the new level.

No script uses what it returns. Called 12 times in 9 scripts of 6 files.

A call of the game: `SetGreenMinionUpgradeLevel("PLAYER1", x)` (`Tower.omp`, script `CS Buyable - OnEnd CS`).

See also: `GetGreenMinionUpgradeLevel`.

<a id="SetMinionKnockback"></a>
### SetMinionKnockback

`SetMinionKnockback(player, color, value)` · **guess**

Sets how far a blow knocks back minions of the given color. Why the label: by the name; four calls in the fight with the wizard.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.
- `color`: color of the minions: a constant `MINION_BROWN`.
- `value`: `0.3` or `-1`. Seen: `0.3` 3, `-1` 1.

No script uses what it returns. Called 4 times in 4 scripts of 1 file.

A call of the game: `SetMinionKnockback("PLAYER1", MINION_BROWN, -1)` (`Tower_Spawnpit.omp`, script `WIZARD_02_STATECHANGE`).

<a id="SetRedMinionsAllowed"></a>
### SetRedMinionsAllowed

`SetRedMinionsAllowed(player, enabled)` · **fact**

Opens red minions to the player. Why the label: `IsRedMinionsAllowed` reads the flag back.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 10.
- `enabled`: `true` or `false`. Seen: `true` 12.

No script uses what it returns. Called 12 times in 12 scripts of 5 files.

A call of the game: `SetRedMinionsAllowed("PLAYER1", true)` (`2P_TombRobber.omp`, script of the map, item 36).

See also: `IsRedMinionsAllowed`, `SetRedMinionsAllowedTemp`.

<a id="SetRedMinionsAllowedTemp"></a>
### SetRedMinionsAllowedTemp

`SetRedMinionsAllowedTemp(player, enabled)` · **guess**

Opens red minions to the player for a time, on the map of their hive. Why the label: by the name and the place: two calls on the map HellsKitchen.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.
- `enabled`: `true` or `false`. Seen: `true` 2.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `SetRedMinionsAllowedTemp("PLAYER1",true)` (`HellsKitchen.omp`, script `C_Enable_Red_Minions`).

See also: `SetRedMinionsAllowed`.

<a id="SetRedMinionUpgradeLevel"></a>
### SetRedMinionUpgradeLevel

`SetRedMinionUpgradeLevel(player, level)` · **fact**

Sets the upgrade level of the player's red minions. Why the label: the value is `GetRedMinionUpgradeLevel(...) + 1` in 11 of 12 calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 12.
- `level`: the new level.

No script uses what it returns. Called 12 times in 9 scripts of 6 files.

A call of the game: `SetRedMinionUpgradeLevel("PLAYER1", x)` (`Tower.omp`, script `CS Buyable - OnEnd CS`).

See also: `GetRedMinionUpgradeLevel`.
