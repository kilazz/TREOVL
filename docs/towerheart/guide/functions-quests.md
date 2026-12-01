# Quests, corruption, achievements

14 functions of the game's scripts: enable and complete a quest, quest counter, corruption titles, achievements. 11 labelled fact, 3 guess; [the index](functions.md) says how to read an entry.

Quest names are field 2 of the records of `System_Quests.spf` (82 quests); corruption titles are `System.psp` 70/84.

| function | label | calls |
|---|---|---|
| [ActivateCorruptionTitle](#ActivateCorruptionTitle) | fact | 58 |
| [AwardAchievementToPlayer](#AwardAchievementToPlayer) | fact | 83 |
| [AwardAchievementToPlayerMultiplayer](#AwardAchievementToPlayerMultiplayer) | guess | 10 |
| [CorruptionTitleIsActivated](#CorruptionTitleIsActivated) | guess | 3 |
| [GetCorruption](#GetCorruption) | guess | 20 |
| [GetQuestCompleted](#GetQuestCompleted) | fact | 160 |
| [GetQuestCompletedEvil](#GetQuestCompletedEvil) | fact | 12 |
| [GetQuestCounter](#GetQuestCounter) | fact | 20 |
| [GetQuestEnabled](#GetQuestEnabled) | fact | 131 |
| [IncreaseQuestCounter](#IncreaseQuestCounter) | fact | 26 |
| [SetQuestCompleted](#SetQuestCompleted) | fact | 77 |
| [SetQuestCompletedEvil](#SetQuestCompletedEvil) | fact | 155 |
| [SetQuestCompletedSilent](#SetQuestCompletedSilent) | fact | 9 |
| [SetQuestEnabled](#SetQuestEnabled) | fact | 96 |

<a id="ActivateCorruptionTitle"></a>
### ActivateCorruptionTitle

`ActivateCorruptionTitle(player, title)` · **fact**

Grants the player a corruption title: a deed that changes the player's corruption by the number of points in the title's record. Why the label: the second parameter is a corruption title of `System.psp` 70/84 in 35 of 58 calls; the other names (`StealFood`, `Mistress2`, `DwarfGold`) are not found among the titles.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 58.
- `title`: name of the corruption title. Seen: `"StealFood"` 8, `"Mistress2"` 7, `"DwarfGold"` 5, `"PEASANT_KILLS_ONE"` 1, 41 values in all.

No script uses what it returns. Called 58 times in 41 scripts of 5 files.

A call of the game: `ActivateCorruptionTitle("PLAYER1", "CORR_01")` (`System.psp`, debug command `Set Corruption Lvl1`).

See also: `CorruptionTitleIsActivated`, `GetCorruption`.

<a id="AwardAchievementToPlayer"></a>
### AwardAchievementToPlayer

`AwardAchievementToPlayer(id)` · **fact**

Awards the player the achievement with this number. Why the label: `Overlord.exe` holds the log line `Awarding Achievement with ID %d to player %d!`; no list of the achievements with their names stands in the files of the installation.

- `id`: number of the achievement. Seen: `5` 25, `34` 5, `33` 5, `32` 5, 33 values in all.

No script uses what it returns. Called 83 times in 49 scripts of 20 files.

A call of the game: `AwardAchievementToPlayer(5)` (`Tower.omp`, script `CS Choice - OnEnd - Achievement`).

See also: `AwardAchievementToPlayerMultiplayer`.

<a id="AwardAchievementToPlayerMultiplayer"></a>
### AwardAchievementToPlayerMultiplayer

`AwardAchievementToPlayerMultiplayer(id)` · **guess**

Awards an achievement in a two-player game; called only on maps for two players (numbers 39, 40, 41, 53). Why the label: from the name and from where it is called.

- `id`: number of the achievement. Seen: `39` 3, `40` 3, `41` 3, `53` 1.

No script uses what it returns. Called 10 times in 10 scripts of 3 files.

A call of the game: `AwardAchievementToPlayerMultiplayer(41)` (`2P_RockyRace.omp`, script `30minAchieve`).

See also: `AwardAchievementToPlayer`.

<a id="CorruptionTitleIsActivated"></a>
### CorruptionTitleIsActivated

`CorruptionTitleIsActivated(player, title)` · **guess**

Checks whether the player has been granted a corruption title. Why the label: from the name; the result always stands in a condition; the names of its three calls are not found among the titles.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `title`: name of the corruption title. Seen: `"StealFood"` 2, `"Mistress2"` 1.

Returns true or false. Called 3 times in 3 scripts of 2 files.

A call of the game: `CorruptionTitleIsActivated ("PLAYER1", "Mistress2")` (`Citadel.omp`, script `CS_Velvet_off`).

See also: `ActivateCorruptionTitle`.

<a id="GetCorruption"></a>
### GetCorruption

`GetCorruption(player)` · **guess**

Returns the player's corruption as a number; scripts compare it with thresholds from 0 to 100. Why the label: from the name; the result is compared with 0, 11.5, 28.5, 52.5, 73.5, 90.5, 100.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 20.

Returns a number. Called 20 times in 15 scripts of 3 files.

A call of the game: `GetCorruption("PLAYER1")` (`Tower.omp`, cutscene `TITLE_CS`, event `Script - Play Song`).

See also: `ActivateCorruptionTitle`.

<a id="GetQuestCompleted"></a>
### GetQuestCompleted

`GetQuestCompleted(quest)` · **fact**

Checks whether a quest is completed. Why the label: the parameter is a quest name in 155 of 160 calls; `SetQuestCompleted` sets the same names.

- `quest`: quest name. Seen: `"TRASH_HOMES"` 17, `"D4_QUARRY"` 13, `"D4_GOLDO"` 8, `"D1_KAHN"` 8, 55 values in all.

Returns true or false. Called 160 times in 113 scripts of 18 files.

A call of the game: `GetQuestCompleted("D1_KAHN")` (`Tower.omp`, script of the map, item 123).

See also: `SetQuestCompleted`, `GetQuestCompletedEvil`.

<a id="GetQuestCompletedEvil"></a>
### GetQuestCompletedEvil

`GetQuestCompletedEvil(quest)` · **fact**

Checks whether a quest was completed the evil way. Quest scripts choose a corruption title by the answer: `..._EVIL` or `..._GOOD`. Why the label: the parameter is a quest name in all 12 calls; `SetQuestCompletedEvil` sets the same names.

- `quest`: quest name. Seen: `"D1_TRAITORS_FATE"` 3, `"D2_GROVE"` 2, `"D1_FOOD"` 2, `"BAR_FIGHT"` 2, 7 values in all.

Returns true or false. Called 12 times in 12 scripts of 5 files.

A call of the game: `GetQuestCompletedEvil("D1_FOOD")` (`HalflingHomes2of2.omp`, script `D_Teleport_peasants`).

See also: `SetQuestCompletedEvil`, `ActivateCorruptionTitle`.

<a id="GetQuestCounter"></a>
### GetQuestCounter

`GetQuestCounter(quest)` · **fact**

Returns the counter of a quest. Why the label: the parameter is a quest name in all 20 calls; `IncreaseQuestCounter` raises the counter.

- `quest`: quest name. Seen: `"D2S3_KEYS"` 12, `"D2_UNICORN"` 4, `"D1_SERVANTS"` 2, `"D4S1_MINECARTS"` 1, 5 values in all.

Returns a number. Called 20 times in 11 scripts of 5 files.

A call of the game: `GetQuestCounter("D2S3_KEYS")` (`TrollTemple.omp`, script `_Tomb21_KEY_4`).

See also: `IncreaseQuestCounter`.

<a id="GetQuestEnabled"></a>
### GetQuestEnabled

`GetQuestEnabled(quest)` · **fact**

Checks whether a quest has been given. Why the label: the parameter is a quest name in 123 of 131 calls; `SetQuestEnabled` sets the same names.

- `quest`: quest name. Seen: `"D4_ARCANIUM"` 7, `"D4_QUARRY"` 7, `"D4_BREWERY"` 6, `"D4_MINE"` 6, 47 values in all.

Returns true or false. Called 131 times in 100 scripts of 19 files.

A call of the game: `GetQuestEnabled("D1_KAHN")` (`Tower.omp`, script of the map, item 123).

See also: `SetQuestEnabled`.

<a id="IncreaseQuestCounter"></a>
### IncreaseQuestCounter

`IncreaseQuestCounter(quest[, amount])` · **fact**

Increases the counter of a quest. Why the label: the parameter is a quest name in 25 of 26 calls; `GetQuestCounter` reads the value.

- `quest`: quest name. Seen: `"D2_ROOTNODES"` 6, `"D2S3_KEYS"` 5, `"TOWER_MINIONS"` 4, `"D4S1_MINECARTS"` 3, 9 values in all.
- `amount` (optional): how much to change by. Seen: `1` 18, `true` 1.

No script uses what it returns. Called 26 times in 26 scripts of 9 files.

A call of the game: `IncreaseQuestCounter("D2S3_KEYS",1)` (`TrollTemple.omp`, script `_Tomb21_KEY_4`).

See also: `GetQuestCounter`.

<a id="SetQuestCompleted"></a>
### SetQuestCompleted

`SetQuestCompleted(quest[, flag])` · **fact**

Completes a quest. Why the label: the parameter is a quest name in 74 of 77 calls; `GetQuestCompleted` reads the flag; 28 quests hold a script in field 48, which `Overlord.exe` names `Script OnCompleted`: that this function runs it rests on the name of the field alone.

- `quest`: quest name. Seen: `"D3_KAHN"` 4, `"D3_WILLIAM"` 3, `"D4_OPEN_BREWERY"` 3, `"D4_QUARRY"` 3, 57 values in all.
- `flag` (optional): `true` in five calls. Seen: `true` 5.

What it returns is used as: compared `==` with `false` 1. Called 77 times in 70 scripts of 23 files.

A call of the game: `SetQuestCompleted("D3_KAHN")` (`Tower.omp`, script of the map, item 123).

See also: `GetQuestCompleted`, `SetQuestCompletedEvil`, `SetQuestCompletedSilent`, `SetQuestEnabled`.

<a id="SetQuestCompletedEvil"></a>
### SetQuestCompletedEvil

`SetQuestCompletedEvil(quest)` · **fact**

Completes a quest the evil way. Why the label: the parameter is a quest name in all 155 calls; such quests have the text field 52 (DescriptionDoneEvil).

- `quest`: quest name. Seen: `"PEASANT_KILLS_500"` 27, `"PEASANT_KILLS_100"` 27, `"PEASANT_KILLS_20"` 27, `"PEASANT_KILLS_1"` 27, 20 values in all.

No script uses what it returns. Called 155 times in 63 scripts of 17 files.

A call of the game: `SetQuestCompletedEvil("D1_FOOD")` (`HalflingHomes2of2.omp`, script `_meta_conquered`).

See also: `GetQuestCompletedEvil`, `SetQuestCompleted`.

<a id="SetQuestCompletedSilent"></a>
### SetQuestCompletedSilent

`SetQuestCompletedSilent(quest)` · **fact**

Completes a quest without a message to the player. Why the label: the parameter is a quest name in all 9 calls; that there is no message is from the name.

- `quest`: quest name. Seen: `"D5_SPEAKJEWEL"` 2, `"D4_LOCATESTATUE"` 1, `"D2_ROOTSOURCE"` 1, `"D4_MINE"` 1, 8 values in all.

No script uses what it returns. Called 9 times in 9 scripts of 7 files.

A call of the game: `SetQuestCompletedSilent("D4_MINE")` (`GoldMine.omp`, script `Qmain_start`).

See also: `SetQuestCompleted`.

<a id="SetQuestEnabled"></a>
### SetQuestEnabled

`SetQuestEnabled(quest[, flag])` · **fact**

Gives the player a quest. Why the label: the parameter is a quest name in 94 of 96 calls; `GetQuestEnabled` reads the flag.

- `quest`: quest name. Seen: `"D4_QUARRY"` 4, `"D1_WORLDSTONE"` 4, `"TOWER_MINIONS"` 3, `"TOWER_SPELLS"` 3, 69 values in all.
- `flag` (optional): `true` in four calls. Seen: `true` 4.

No script uses what it returns. Called 96 times in 86 scripts of 21 files.

A call of the game: `SetQuestEnabled("D3_KAHN")` (`Tower.omp`, script of the map, item 123).

See also: `GetQuestEnabled`, `SetQuestCompleted`.
