# Names absent from the tables of the executable

16 functions of the game's scripts: typos and functions that do not exist: the call goes to nil. 0 labelled fact, 16 guess; [the index](functions.md) says how to read an entry.

These names are not in the name tables of `Overlord.exe`, and no script of the installation defines them (the installation has no functions defined in scripts at all). So the global variable with such a name is `nil`, and the call breaks off the script at that line. The conclusion follows from the data; the files do not show the failure itself, so the entries are marked "guess".

| function | label | calls |
|---|---|---|
| [AnnounceByID](#AnnounceByID) | guess | 1 |
| [FadeIn](#FadeIn) | guess | 4 |
| [FadeOut](#FadeOut) | guess | 4 |
| [FreezeGame](#FreezeGame) | guess | 1 |
| [GetGP](#GetGP) | guess | 2 |
| [GetTarGetAlias](#GetTarGetAlias) | guess | 1 |
| [PatrolGroupToTArget](#PatrolGroupToTArget) | guess | 1 |
| [SetGlobalBoo\0](#SetGlobalBoo\0) | guess | 1 |
| [SetSideRelationShip](#SetSideRelationShip) | guess | 4 |
| [StartSong](#StartSong) | guess | 1 |
| [StopMoveToTarget](#StopMoveToTarget) | guess | 4 |
| [StopPatrolGroupToTarget](#StopPatrolGroupToTarget) | guess | 2 |
| [TeleportCharacterEntity](#TeleportCharacterEntity) | guess | 1 |
| [TeleportCharacterToTarget](#TeleportCharacterToTarget) | guess | 1 |
| [TeleportToTower](#TeleportToTower) | guess | 1 |
| [UnfreezeGame](#UnfreezeGame) | guess | 2 |

<a id="AnnounceByID"></a>
### AnnounceByID

`AnnounceByID(character, id)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; judging by the parameters, `ForceAnnounceByID` was meant. Why the label: the name is not in the name tables of `Overlord.exe`.

- `character`: script name of a map character. Seen: `"ELF2"` 1.
- `id`: identifier of the line. Seen: `29` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `AnnounceByID("ELF2",29)` (`TrollTemple.omp`, script `Patrol1Hostile`).

See also: `ForceAnnounceByID`.

<a id="FadeIn"></a>
### FadeIn

`FadeIn(player, seconds)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables. By the name, a fade back in; in cutscenes the fade is made by the cutscene's own FadeIn and FadeOut events, not by a script. Why the label: the name is not in the name tables of `Overlord.exe`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.
- `seconds`: time. Seen: `0.3` 2, `1.5` 1, `3` 1.

No script uses what it returns. Called 4 times in 4 scripts of 2 files.

A call of the game: `FadeIn("PLAYER1",3)` (`ElfMain.omp`, cutscene `B2_CS1_OBERON_INTRO`, event `Script: fade in`).

See also: `FadeOut`.

<a id="FadeOut"></a>
### FadeOut

`FadeOut(player, seconds, r, g, b)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables. By the name, a fade to the given color. Why the label: the name is not in the name tables of `Overlord.exe`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.
- `seconds`: time. Seen: `0.25` 1, `1.5` 1, `1` 1, `0.05` 1.
- `r`: red 0–255. Seen: `255` 3, `0` 1.
- `g`: green 0–255. Seen: `255` 3, `0` 1.
- `b`: blue 0–255. Seen: `255` 3, `0` 1.

No script uses what it returns. Called 4 times in 4 scripts of 3 files.

A call of the game: `FadeOut("PLAYER1",1,255,255,255)` (`ElfMain.omp`, cutscene `B2_CS1_OBERON_INTRO`, event `Script: fade out`).

See also: `FadeIn`.

<a id="FreezeGame"></a>
### FreezeGame

`FreezeGame(seconds)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables. By the name, stops the game for a time. Why the label: the name is not in the name tables of `Overlord.exe`.

- `seconds`: time. Seen: `4` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `FreezeGame(4)` (`Citadel.omp`, script `R2_CS2_START`).

See also: `UnfreezeGame`.

<a id="GetGP"></a>
### GetGP

`GetGP(entity)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; `GetDP` stands next to it in the same script. Why the label: the name is not in the name tables of `Overlord.exe`.

- `entity`: script name of a map entity.

What it returns is used as: in arithmetic 2. Called 2 times in 2 scripts of 1 file.

A call of the game: `GetGP(me)` (`DwarfMain.omp`, script `Q_Arcanium_immunity`).

See also: `GetDP`, `GetHP`.

<a id="GetTarGetAlias"></a>
### GetTarGetAlias

`GetTarGetAlias()` · **guess** · in no name table of `Overlord.exe`

A misspelling of `GetTargetAlias`: one letter in a different case. Why the label: the name is not in the name tables of `Overlord.exe`; Lua is case-sensitive.

What it returns is used as: parameter 1 of `Destroy` 1. Called 1 time in 1 script of 1 file.

A call of the game: `GetTarGetAlias()` (`BlueCave.omp`, script `A_remove_start_blues`).

See also: `GetTargetAlias`.

<a id="PatrolGroupToTArget"></a>
### PatrolGroupToTArget

`PatrolGroupToTArget(group, waypoint, value1, value2, value3, flag, flag2)` · **guess** · in no name table of `Overlord.exe`

A misspelling of `PatrolGroupToTarget`. Why the label: the name is not in the name tables of `Overlord.exe`; Lua is case-sensitive.

- `group`: script name of a logic entity: a group of characters. Seen: `"D3_RAIDERS1"` 1.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"D3_RAIDERS1_WAY1"` 1.
- `value1`: a number. Seen: `1` 1.
- `value2`: a number. Seen: `0` 1.
- `value3`: a number. Seen: `0.1` 1.
- `flag`: a flag. Seen: `false` 1.
- `flag2`: a flag. Seen: `true` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `PatrolGroupToTArget("D3_RAIDERS1","D3_RAIDERS1_WAY1",1,0,0.1,false,true)` (`WarriorMain.omp`, script `d3_raiders1_patrol`).

See also: `PatrolGroupToTarget`.

<a id="SetGlobalBoo\0"></a>
### SetGlobalBoo\0

`SetGlobalBoo\0(name, value)` · **guess** · in no name table of `Overlord.exe`

A damaged name of `SetGlobalBool`: in the bytecode of the script `EVIL_MINIONS_05_B` the last letter of the name is replaced by a zero byte. The source text the file keeps writes `SetGlobalBool`; the game runs the bytecode. Why the label: the name with a zero byte is not in the name tables of `Overlord.exe`.

- `name`: name of the variable. Seen: `"EVILREDS_01_SPAWNED"` 1.
- `value`: a flag. Seen: `true` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `SetGlobalBool("EVILREDS_01_SPAWNED", true)` (`Tower_Spawnpit.omp`, script `EVIL_MINIONS_05_B`).

See also: `SetGlobalBool`.

<a id="SetSideRelationShip"></a>
### SetSideRelationShip

`SetSideRelationShip(side, other, relation)` · **guess** · in no name table of `Overlord.exe`

A misspelling of `SetSideRelationship`. Why the label: the name is not in the name tables of `Overlord.exe`; Lua is case-sensitive.

- `side`: side. Seen: `"PLAYER_1"` 4.
- `other`: other side. Seen: `"PATROL5SIDE"` 4.
- `relation`: a number. Seen: `1` 4.

No script uses what it returns. Called 4 times in 4 scripts of 1 file.

A call of the game: `SetSideRelationShip("PLAYER_1", "PATROL5SIDE", 1)` (`TrollTemple.omp`, script `Room2_elfenter`).

See also: `SetSideRelationship`.

<a id="StartSong"></a>
### StartSong

`StartSong(song, seconds, flag)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; the parameters are those of `PlaySong`. Why the label: the name is not in the name tables of `Overlord.exe`.

- `song`: song name. Seen: `"Demosong_Fifth.mp3"` 1.
- `seconds`: time. Seen: `0` 1.
- `flag`: a flag. Seen: `false` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `StartSong("Demosong_Fifth.mp3",0,false)` (`ArcaniumMine.omp`, script `_start_song_tension`).

See also: `PlaySong`.

<a id="StopMoveToTarget"></a>
### StopMoveToTarget

`StopMoveToTarget(group)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; the parameter is a group, as for `StopMoveGroupToTarget`. Why the label: the name is not in the name tables of `Overlord.exe`.

- `group`: script name of a logic entity: a group of characters. Seen: `"ELFPATROL5"` 4.

No script uses what it returns. Called 4 times in 4 scripts of 1 file.

A call of the game: `StopMoveToTarget("ELFPATROL5")` (`TrollTemple.omp`, script `Room2_elfenter`).

See also: `StopMoveGroupToTarget`.

<a id="StopPatrolGroupToTarget"></a>
### StopPatrolGroupToTarget

`StopPatrolGroupToTarget(group)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; a group patrol is stopped by `StopMoveGroupToTarget`. Why the label: the name is not in the name tables of `Overlord.exe`.

- `group`: script name of a logic entity: a group of characters. Seen: `"F_BEETLES_2"` 2.

No script uses what it returns. Called 2 times in 2 scripts of 2 files.

A call of the game: `StopPatrolGroupToTarget ("F_BEETLES_2")` (`BlueCave - Copy.omp`, script `F_Stop_Move_Beetles`).

See also: `StopMoveGroupToTarget`.

<a id="TeleportCharacterEntity"></a>
### TeleportCharacterEntity

`TeleportCharacterEntity(character, waypoint)` · **guess** · in no name table of `Overlord.exe`

A misspelling of `TeleportCharacterToEntity`: `To` is left out. Why the label: the name is not in the name tables of `Overlord.exe`.

- `character`: script name of a map character. Seen: `"JEWEL"` 1.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"D_JEWEL_WAY8"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `TeleportCharacterEntity("JEWEL","D_JEWEL_WAY8")` (`WarriorMain.omp`, script `d_jewel_move8 (teleport)`).

See also: `TeleportCharacterToEntity`.

<a id="TeleportCharacterToTarget"></a>
### TeleportCharacterToTarget

`TeleportCharacterToTarget(character, waypoint)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; the parameters are those of `TeleportCharacterToEntity`. Why the label: the name is not in the name tables of `Overlord.exe`.

- `character`: script name of a map character. Seen: `"CS_PAL"` 1.
- `waypoint`: script name of a map point (template Waypoint Marker). Seen: `"PALPOINT"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `TeleportCharacterToTarget("CS_PAL","PALPOINT")` (`PaladinMain.omp`, cutscene `CS_PALADINQUEST`, event `Init`).

See also: `TeleportCharacterToEntity`.

<a id="TeleportToTower"></a>
### TeleportToTower

`TeleportToTower()` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables; `ReturnToTower` takes the player to the tower. Why the label: the name is not in the name tables of `Overlord.exe`.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `TeleportToTower()` (`GreenCave.omp`, script `Transition Script`).

See also: `ReturnToTower`.

<a id="UnfreezeGame"></a>
### UnfreezeGame

`UnfreezeGame(script)` · **guess** · in no name table of `Overlord.exe`

The name is not in the name tables. Both calls pass the name of a script of the same map. Why the label: the name is not in the name tables of `Overlord.exe`.

- `script`: name of a map script. Seen: `"ENTRANCE_HALL_UNFREEZE"` 1, `"R2_CS2_END2"` 1.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `UnfreezeGame("R2_CS2_END2")` (`Citadel.omp`, script `R2_CS2_END`).

See also: `FreezeGame`.
