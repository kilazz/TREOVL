# The Overlord: health, mana, gold, spells

22 functions of the game's scripts: the player's hit points and mana, gold, spells, permissions for actions. 2 labelled fact, 20 guess; [the index](functions.md) says how to read an entry.

The first parameter is almost always the player's group `PLAYER1` (`PLAYER2` too in a two-player game): the script name of a logic entity of the map.

| function | label | calls |
|---|---|---|
| [ChangePlayerScore](#ChangePlayerScore) | guess | 52 |
| [DisableOverlordSkill](#DisableOverlordSkill) | guess | 56 |
| [EnableOverlordSkill](#EnableOverlordSkill) | fact | 176 |
| [GetGold](#GetGold) | guess | 11 |
| [GetHitPoints](#GetHitPoints) | guess | 461 |
| [GetMana](#GetMana) | guess | 478 |
| [GetMaxHitPoints](#GetMaxHitPoints) | guess | 467 |
| [GetMaxMana](#GetMaxMana) | guess | 522 |
| [GetPlayerIdleTime](#GetPlayerIdleTime) | guess | 1 |
| [IncreaseGold](#IncreaseGold) | guess | 20 |
| [IncreaseHitPoints](#IncreaseHitPoints) | guess | 39 |
| [IncreaseMana](#IncreaseMana) | guess | 49 |
| [IncreaseMaxHitPoints](#IncreaseMaxHitPoints) | guess | 37 |
| [IncreaseMaxMana](#IncreaseMaxMana) | guess | 53 |
| [IsOverlordSkillEnabled](#IsOverlordSkillEnabled) | fact | 72 |
| [IsPlayerLockedOnTo](#IsPlayerLockedOnTo) | guess | 3 |
| [ResetPlayerFocus](#ResetPlayerFocus) | guess | 2 |
| [SetAllowCallback](#SetAllowCallback) | guess | 3 |
| [SetAllowSpawnFlag](#SetAllowSpawnFlag) | guess | 14 |
| [SetAllowSweep](#SetAllowSweep) | guess | 15 |
| [SetAllowTargetLocking](#SetAllowTargetLocking) | guess | 3 |
| [SetPlayerFocus](#SetPlayerFocus) | guess | 1 |

<a id="ChangePlayerScore"></a>
### ChangePlayerScore

`ChangePlayerScore(player, points)` · **guess**

Changes the player's score in a two-player game; called only from the pickup templates of the expansion. Why the label: by the name and by where it is called.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 14, `"PLAYER2"` 12.
- `points`: points. Seen: `75` 30, `50` 22.

No script uses what it returns. Called 52 times in 40 scripts of 4 files.

A call of the game: `ChangePlayerScore("PLAYER1", mp_pointvalue)` (`Exp - MP Env Rocky Race.prp`, template `MP Coop CU5 noprint`, field 94).

<a id="DisableOverlordSkill"></a>
### DisableOverlordSkill

`DisableOverlordSkill(player, skill, level)` · **guess**

Takes a level of a spell away from the player. Why the label: by the name; the same names and levels as for `EnableOverlordSkill`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 44, `"PLAYER2"` 12.
- `skill`: spell: `FIRE`, `SHIELD`, `HOLD`, `MINION`. Seen: `"FIRE"` 14, `"SHIELD"` 14, `"HOLD"` 14, `"MINION"` 12, 5 values in all.
- `level`: level 1–4. Seen: `1` 32, `2` 8, `3` 8, `4` 8.

No script uses what it returns. Called 56 times in 5 scripts of 4 files.

A call of the game: `DisableOverlordSkill("PLAYER1", "FIRE", 1)` (`Tower.omp`, script of the map, item 123).

See also: `EnableOverlordSkill`, `IsOverlordSkillEnabled`.

<a id="EnableOverlordSkill"></a>
### EnableOverlordSkill

`EnableOverlordSkill(player, skill, level)` · **fact**

Gives the player a spell of the given level. Why the label: `IsOverlordSkillEnabled` reads the same names and levels back; the names of the spells, four of them, are found in no data file.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 152, `"PLAYER2"` 16.
- `skill`: spell: `FIRE`, `SHIELD`, `HOLD`, `MINION`. Seen: `"FIRE"` 53, `"HOLD"` 42, `"SHIELD"` 41, `"MINION"` 40.
- `level`: level 1–4. Seen: `1` 83, `2` 32, `3` 31, `4` 30.

No script uses what it returns. Called 176 times in 40 scripts of 12 files.

A call of the game: `EnableOverlordSkill("PLAYER1", "FIRE", 1)` (`2P_RockyRace.omp`, script of the map, item 36).

See also: `DisableOverlordSkill`, `IsOverlordSkillEnabled`.

<a id="GetGold"></a>
### GetGold

`GetGold(player)` · **guess**

Returns the player's gold. Why the label: by the name; the result is printed and compared.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4, `"PLAYER2"` 1.

Returns a number. Called 11 times in 6 scripts of 4 files.

A call of the game: `GetGold("PLAYER1")` (`Tower.omp`, script `Vault - In Tower Update`).

See also: `IncreaseGold`.

<a id="GetHitPoints"></a>
### GetHitPoints

`GetHitPoints(player)` · **guess**

Returns the player's current hit points. Called from chest scripts: the share `GetHitPoints / GetMaxHitPoints` chooses what drops. Why the label: by the name; the result is divided by `GetMaxHitPoints` of the same player.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 453.

Returns a number. Called 461 times in 167 scripts of 12 files.

A call of the game: `GetHitPoints("PLAYER1")` (`Exp - MP Props Dwarf Lite.prp`, template `Treasure Chest 1 Potions`, field 200/13).

See also: `GetMaxHitPoints`, `IncreaseHitPoints`.

<a id="GetMana"></a>
### GetMana

`GetMana(player)` · **guess**

Returns the player's current mana. Why the label: by the name; the result is divided by `GetMaxMana`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 454.

Returns a number. Called 478 times in 175 scripts of 12 files.

A call of the game: `GetMana("PLAYER1")` (`Exp - MP Props Dwarf Lite.prp`, template `Treasure Chest 1 Potions`, field 200/13).

See also: `GetMaxMana`, `IncreaseMana`.

<a id="GetMaxHitPoints"></a>
### GetMaxHitPoints

`GetMaxHitPoints(player)` · **guess**

Returns the player's greatest number of hit points. Why the label: by the name; the result is compared with 500 before an upgrade.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 453.

Returns a number. Called 467 times in 169 scripts of 13 files.

A call of the game: `GetMaxHitPoints("PLAYER1")` (`Exp - MP Props Dwarf Lite.prp`, template `Treasure Chest 1 Potions`, field 200/13).

See also: `IncreaseMaxHitPoints`, `GetHitPoints`.

<a id="GetMaxMana"></a>
### GetMaxMana

`GetMaxMana(player)` · **guess**

Returns the player's greatest mana. Why the label: by the name; the result is compared with 500 before an upgrade (next to it `Overlord mana is capped at 500` is printed).

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 472, `"PLAYER2"` 12.

Returns a number. Called 522 times in 180 scripts of 12 files.

A call of the game: `GetMaxMana("PLAYER1")` (`Exp - MP Props Dwarf Lite.prp`, template `Treasure Chest 1 Potions`, field 200/13).

See also: `IncreaseMaxMana`, `GetMana`.

<a id="GetPlayerIdleTime"></a>
### GetPlayerIdleTime

`GetPlayerIdleTime(player)` · **guess**

Returns how many seconds the player has been idle. Why the label: by the name; one call, the result is compared with 5.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.

Returns a number. Called 1 time in 1 script of 1 file.

A call of the game: `GetPlayerIdleTime("PLAYER1")` (`HalflingMain.omp`, script `__Idletimer`).

<a id="IncreaseGold"></a>
### IncreaseGold

`IncreaseGold(player, amount)` · **guess**

Adds gold to the player. Why the label: by the name; called from the templates of gold sacks and gold carts.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 11, `"PLAYER2"` 1.
- `amount`: how much to change by. Seen: `1000` 4, `35000` 4, `2500` 2, `4000` 2, 7 values in all.

No script uses what it returns. Called 20 times in 19 scripts of 9 files.

A call of the game: `IncreaseGold("PLAYER1",1000)` (`ArcaniumMine.omp`, script `_c_commit_towerobject`).

See also: `GetGold`.

<a id="IncreaseHitPoints"></a>
### IncreaseHitPoints

`IncreaseHitPoints(player, amount)` · **guess**

Adds hit points to the player. Why the label: by the name; called next to `IncreaseMaxHitPoints` in health upgrades.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 32, `"PLAYER2"` 3.
- `amount`: how much to change by. Seen: `50` 33, `100` 4.

No script uses what it returns. Called 39 times in 16 scripts of 5 files.

A call of the game: `IncreaseHitPoints("PLAYER1", 50)` (`Exp - Props MP.prp`, template `MP Coop - Health Upgrade normal`, field 94).

See also: `GetHitPoints`, `IncreaseMaxHitPoints`.

<a id="IncreaseMana"></a>
### IncreaseMana

`IncreaseMana(player, amount)` · **guess**

Adds mana to the player. Why the label: by the name; called next to `IncreaseMaxMana` in mana upgrades.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 34, `"PLAYER2"` 3.
- `amount`: how much to change by. Seen: `50` 41, `100` 4, `150` 1.

No script uses what it returns. Called 49 times in 24 scripts of 7 files.

A call of the game: `IncreaseMana("PLAYER1", 50)` (`Exp - Props MP.prp`, template `MP Coop - Mana Upgrade normal`, field 94).

See also: `GetMana`, `IncreaseMaxMana`.

<a id="IncreaseMaxHitPoints"></a>
### IncreaseMaxHitPoints

`IncreaseMaxHitPoints(player, amount)` · **guess**

Raises the player's greatest number of hit points. Why the label: by the name; before the call scripts check `GetMaxHitPoints(...) < 500`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 31, `"PLAYER2"` 2.
- `amount`: how much to change by. Seen: `50` 33, `100` 4.

No script uses what it returns. Called 37 times in 15 scripts of 4 files.

A call of the game: `IncreaseMaxHitPoints("PLAYER1", 50)` (`Exp - Props MP.prp`, template `MP Coop - Health Upgrade normal`, field 94).

See also: `GetMaxHitPoints`.

<a id="IncreaseMaxMana"></a>
### IncreaseMaxMana

`IncreaseMaxMana(player, amount)` · **guess**

Raises the player's greatest mana. Why the label: by the name; before the call scripts check `GetMaxMana(...) < 500`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 39, `"PLAYER2"` 2.
- `amount`: how much to change by. Seen: `50` 49, `100` 4.

No script uses what it returns. Called 53 times in 25 scripts of 4 files.

A call of the game: `IncreaseMaxMana("PLAYER1", 50)` (`Exp - Props MP.prp`, template `MP Coop - Shield Spell Upgrade`, field 94).

See also: `GetMaxMana`.

<a id="IsOverlordSkillEnabled"></a>
### IsOverlordSkillEnabled

`IsOverlordSkillEnabled(player, skill, level)` · **fact**

Checks whether the player has a spell of the given level. Why the label: `EnableOverlordSkill` sets the same names and levels.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 60, `"PLAYER2"` 4.
- `skill`: spell: `FIRE`, `SHIELD`, `HOLD`, `MINION`. Seen: `"FIRE"` 18, `"HOLD"` 18, `"MINION"` 18, `"SHIELD"` 18.
- `level`: level 1–4. Seen: `1` 40, `2` 16, `3` 8, `4` 8.

Returns true or false. Called 72 times in 22 scripts of 5 files.

A call of the game: `IsOverlordSkillEnabled("PLAYER1", "HOLD", 1)` (`Exp - Props MP.prp`, template `MP Coop - Hold Spell Upgrade`, field 94).

See also: `EnableOverlordSkill`.

<a id="IsPlayerLockedOnTo"></a>
### IsPlayerLockedOnTo

`IsPlayerLockedOnTo(player, character)` · **guess**

Checks whether the player has locked the aim on a character. Why the label: by the name; three calls in the tutorial.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `character`: script name of a map character. Seen: `"JESTER_01"` 2.

Returns true or false. Called 3 times in 2 scripts of 2 files.

A call of the game: `IsPlayerLockedOnTo("PLAYER1", "JESTER_01")` (`Tower_Spawnpit.omp`, script `JESTER_ONHIT`).

See also: `SetAllowTargetLocking`.

<a id="ResetPlayerFocus"></a>
### ResetPlayerFocus

`ResetPlayerFocus(player)` · **guess**

Removes the forced focus set with `SetPlayerFocus`. Why the label: by the name; two calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `ResetPlayerFocus("PLAYER1")` (`Tower_Spawnpit.omp`, cutscene `TUT_CS1`, event `Script`).

See also: `SetPlayerFocus`.

<a id="SetAllowCallback"></a>
### SetAllowCallback

`SetAllowCallback(player, enabled)` · **guess**

Allows or forbids the player to call minions back. Why the label: by the name; three calls in the tutorial.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `enabled`: `true` or `false`. Seen: `true` 2, `false` 1.

No script uses what it returns. Called 3 times in 3 scripts of 1 file.

A call of the game: `SetAllowCallback("PLAYER1", true)` (`Tower_Spawnpit.omp`, script `_FINISH_TUTORIAL`).

See also: `SetAllowSweep`, `SetAllowTargetLocking`.

<a id="SetAllowSpawnFlag"></a>
### SetAllowSpawnFlag

`SetAllowSpawnFlag(player, enabled)` · **guess**

Allows or forbids the player to place the flag that gathers minions. Why the label: by the name; 10 of 14 calls are `false` in the scripts of the map itself.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 14.
- `enabled`: `true` or `false`. Seen: `false` 10, `true` 4.

No script uses what it returns. Called 14 times in 14 scripts of 10 files.

A call of the game: `SetAllowSpawnFlag("PLAYER1", true)` (`Tower_Spawnpit.omp`, script `_FINISH_TUTORIAL`).

See also: `SetAllowSweep`.

<a id="SetAllowSweep"></a>
### SetAllowSweep

`SetAllowSweep(player, enabled)` · **guess**

Allows or forbids the player to steer minions by hand. Why the label: by the name; called around cutscenes and in the tutorial.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 15.
- `enabled`: `true` or `false`. Seen: `true` 8, `false` 7.

No script uses what it returns. Called 15 times in 15 scripts of 6 files.

A call of the game: `SetAllowSweep("PLAYER1", true)` (`Tower_Spawnpit.omp`, script `WIZARD_DEATH_START`).

See also: `SetAllowCallback`.

<a id="SetAllowTargetLocking"></a>
### SetAllowTargetLocking

`SetAllowTargetLocking(player, enabled)` · **guess**

Allows or forbids the player to lock on to a target. Why the label: by the name; three calls in the tutorial.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `enabled`: `true` or `false`. Seen: `true` 2, `false` 1.

No script uses what it returns. Called 3 times in 3 scripts of 1 file.

A call of the game: `SetAllowTargetLocking("PLAYER1", true)` (`Tower_Spawnpit.omp`, script `_FINISH_TUTORIAL`).

See also: `IsPlayerLockedOnTo`.

<a id="SetPlayerFocus"></a>
### SetPlayerFocus

`SetPlayerFocus(player, entity)` · **guess**

Forces the player's attention onto an entity. Why the label: by the name; one call in the tutorial.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.
- `entity`: script name of a map entity. Seen: `"MINIONGATE_BROWN"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `SetPlayerFocus("PLAYER1", "MINIONGATE_BROWN")` (`Tower_Spawnpit.omp`, script `TUT_CS1_ONLT_DOWN`).

See also: `ResetPlayerFocus`.
