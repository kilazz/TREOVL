# Cutscenes, cameras, control

16 functions of the game's scripts: start and stop a cutscene, go to a track, camera rail, locking the controls. 4 labelled fact, 12 guess; [the index](functions.md) says how to read an entry.

The body of a cutscene is a record of map item 120, its tracks are named by field 20; camera sequences and rails are records of item 103.

| function | label | calls |
|---|---|---|
| [ConcealFrozenEntity](#ConcealFrozenEntity) | guess | 8 |
| [ConcealFrozenGroup](#ConcealFrozenGroup) | guess | 3 |
| [FinishCutSceneEvent](#FinishCutSceneEvent) | guess | 20 |
| [GotoCutSceneEvent](#GotoCutSceneEvent) | fact | 135 |
| [LockGameplay](#LockGameplay) | guess | 4 |
| [PlaySequence](#PlaySequence) | fact | 44 |
| [ResetCamera](#ResetCamera) | guess | 5 |
| [ResetCameraRail](#ResetCameraRail) | guess | 33 |
| [SetCamera](#SetCamera) | guess | 4 |
| [SetCameraRail](#SetCameraRail) | fact | 49 |
| [SetControlsEnabled](#SetControlsEnabled) | guess | 8 |
| [StartCutScene](#StartCutScene) | fact | 273 |
| [StartEndingCredits](#StartEndingCredits) | guess | 2 |
| [StopCutScene](#StopCutScene) | guess | 62 |
| [StopVideo](#StopVideo) | guess | 2 |
| [UnlockGameplay](#UnlockGameplay) | guess | 9 |

<a id="ConcealFrozenEntity"></a>
### ConcealFrozenEntity

`ConcealFrozenEntity(entity)` · **guess**

Hides, for the time of a cutscene, the real entity whose copy is shown in its place. Why the label: from the name; 7 of 8 calls are in cutscene events.

- `entity`: script name of a map entity. Seen: `"TOWER_OBJECT"` 2, `"TO_BROTHEL"` 1, `"MINIONGATE_RED"` 1, `"MINIONGATE_BLUE"` 1, 6 values in all.

No script uses what it returns. Called 8 times in 8 scripts of 4 files.

A call of the game: `ConcealFrozenEntity("TO_BROTHEL")` (`Red Light Inn.omp`, cutscene `CS_SUCC_KILLED`, event `Script`).

See also: `CloneEntity`, `ConcealFrozenGroup`.

<a id="ConcealFrozenGroup"></a>
### ConcealFrozenGroup

`ConcealFrozenGroup(group)` · **guess**

Hides all characters of a group for the time of a cutscene. Why the label: from the name; three calls in one script.

- `group`: script name of a logic entity: a group of characters. Seen: `"PLAYER1"` 1, `"R2_A"` 1, `"R2_B"` 1.

No script uses what it returns. Called 3 times in 1 script of 1 file.

A call of the game: `ConcealFrozenGroup("R2_A")` (`Citadel.omp`, script `R2_CS2_START`).

See also: `ConcealFrozenEntity`.

<a id="FinishCutSceneEvent"></a>
### FinishCutSceneEvent

`FinishCutSceneEvent([player][, body][, track])` · **guess**

Finishes the current event or track of a cutscene. Almost always called without parameters, from a skip script. Why the label: from the name; 19 of 20 calls have no arguments.

- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.
- `body` (optional): cutscene body. Seen: `"TUT_BOB"` 1.
- `track` (optional): name of the track. Seen: `"BOBTALK"` 1.

No script uses what it returns. Called 20 times in 20 scripts of 11 files.

A call of the game: `FinishCutSceneEvent()` (`Tower.omp`, script `CS Any - Skip Event`).

See also: `GotoCutSceneEvent`, `StopCutScene`.

<a id="GotoCutSceneEvent"></a>
### GotoCutSceneEvent

`GotoCutSceneEvent(track)` · **fact**

Moves the running cutscene to the track with this name. Tower purchase scripts choose the purchase scene this way. Why the label: the name stands in field 20 of a track of a cutscene body (item 120); the buyable scripts of `System.psp` have no map of their own, their names are found on the map of the Tower.

- `track`: name of a track of the cutscene body. Seen: `"BINK_MISTRESS"` 4, `"EVENT_02"` 3, `"BINK_03"` 3, `"BINK_04"` 3, 119 values in all.

No script uses what it returns. Called 135 times in 119 scripts of 4 files.

A call of the game: `GotoCutSceneEvent("ALL")` (`Tower_Spawnpit.omp`, script `TUT_CS_05_ONB`).

See also: `StartCutScene`, `FinishCutSceneEvent`.

<a id="LockGameplay"></a>
### LockGameplay

`LockGameplay(player)` · **guess**

Locks gameplay for the player for the time of a scene. Why the label: from the name; four calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.

No script uses what it returns. Called 4 times in 4 scripts of 3 files.

A call of the game: `LockGameplay("PLAYER1")` (`HellsKitchen.omp`, script `StartCookScene`).

See also: `UnlockGameplay`, `SetControlsEnabled`.

<a id="PlaySequence"></a>
### PlaySequence

`PlaySequence(sequence, player)` · **fact**

Plays a camera sequence of the map to the player (a fly-through without a cutscene). Why the label: the first parameter is a record item 103 of class (49,7,70,0) of the same map in 40 of 44 calls; the second always `PLAYER1`.

- `sequence`: name of the camera sequence. Seen: `"E_CAM_WS"` 2, `"TUT_SPREEINTROS"` 2, `"R2_CS2_SEQ"` 1, `"_006_ROCKY_CAM"` 1, 42 values in all.
- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 44.

No script uses what it returns. Called 44 times in 34 scripts of 15 files.

A call of the game: `PlaySequence("STONESEQ","PLAYER1")` (`HalflingMain.omp`, script `Gnarl_402_10`).

See also: `SetCameraRail`, `StartCutScene`.

<a id="ResetCamera"></a>
### ResetCamera

`ResetCamera(player)` · **guess**

Gives the camera back to the player after `SetCamera`. Why the label: from the name; five calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4, `"PLAYER_1"` 1.

No script uses what it returns. Called 5 times in 5 scripts of 4 files.

A call of the game: `ResetCamera("PLAYER1")` (`HalflingMain.omp`, script `SpreeGuard_Off`).

See also: `SetCamera`.

<a id="ResetCameraRail"></a>
### ResetCameraRail

`ResetCameraRail(player[, seconds])` · **guess**

Takes the camera off the rail and gives it back to the player. Why the label: from the name; the second parameter takes the same values as the time of `SetCameraRail`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 32, `5` 1.
- `seconds` (optional): time of the return. Seen: `0` 9, `3` 8, `5` 7, `7` 3, 7 values in all.

No script uses what it returns. Called 33 times in 33 scripts of 14 files.

A call of the game: `ResetCameraRail(5)` (`PaladinMain.omp`, script `Citadel_CAM_off`).

See also: `SetCameraRail`.

<a id="SetCamera"></a>
### SetCamera

`SetCamera(player, camera)` · **guess**

Switches the player's view to a map camera. Why the label: from the name; four calls, the second parameter is found among the map's cameras and sequences.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.
- `camera`: name of a map camera. Seen: `"C_CAM_NPC"` 2, `"L1_STR_DOOR"` 1, `"L2_DOORCAM"` 1.

No script uses what it returns. Called 4 times in 4 scripts of 3 files.

A call of the game: `SetCamera("PLAYER1", "C_CAM_NPC")` (`BlueCave - Copy.omp`, script `FF_NPC_Blue_CAM`).

See also: `ResetCamera`, `SetCameraRail`.

<a id="SetCameraRail"></a>
### SetCameraRail

`SetCameraRail(rail, player[, target][, seconds])` · **fact**

Puts the player's camera on a map rail; the camera can follow the named entity. Why the label: the first parameter is a record item 103 of class (59,7,70,0) of the same map in 48 of 49 calls.

- `rail`: name of the camera rail. Seen: `"KING_RAIL"` 4, `"WMRAIL"` 4, `"E_RAIL_WS"` 2, `"V_RAIL_WS"` 2, 39 values in all.
- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 49.
- `target` (optional): script name of the entity the camera follows, or an empty string. Seen: `""` 22, `"WM"` 4, `"HALFLINGKING"` 3, `"E_WATERSERPENT_1"` 2, 13 values in all.
- `seconds` (optional): time of the transition. Seen: `3` 29, `0` 7, `6` 6, `5` 2, 7 values in all.

No script uses what it returns. Called 49 times in 49 scripts of 10 files.

A call of the game: `SetCameraRail("D_RAILCAM","PLAYER1","",4)` (`SlaveCamp.omp`, script `d_railcam_start`).

See also: `ResetCameraRail`, `PlaySequence`.

<a id="SetControlsEnabled"></a>
### SetControlsEnabled

`SetControlsEnabled(player, enabled)` · **guess**

Turns the player's controls on or off. Why the label: from the name; eight calls, half `true` and half `false`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 8.
- `enabled`: `true` or `false`. Seen: `false` 4, `true` 4.

No script uses what it returns. Called 8 times in 8 scripts of 2 files.

A call of the game: `SetControlsEnabled("PLAYER1",true)` (`HalflingMain.omp`, script `Gnarl_Destroy`).

See also: `LockGameplay`, `UnlockGameplay`.

<a id="StartCutScene"></a>
### StartCutScene

`StartCutScene(body[, second])` · **fact**

Starts a cutscene of the map by the name of its body. In 14 calls the first parameter is `PLAYER1` and the body name is the second. Why the label: the first parameter is a record item 120 of the same map in 252 of 273 calls.

- `body`: name of the cutscene body. Seen: `"PLAYER1"` 14, `"CHOICE_CS"` 6, `"D5_UNLOCK_CS"` 5, `"INTRO_CS"` 4, 203 values in all.
- `second` (optional): name of the body when `PLAYER1` stands first. Seen: `"E_CAM_WS_CS"` 2, `"CUTSCENE"` 2, `""` 2, `"R2_CS2"` 1, 11 values in all.

No script uses what it returns. Called 273 times in 229 scripts of 30 files.

A call of the game: `StartCutScene("CS1")` (`Tower_Spawnpit.omp`, script of the map, item 127).

See also: `StopCutScene`, `GotoCutSceneEvent`, `PlaySequence`.

<a id="StartEndingCredits"></a>
### StartEndingCredits

`StartEndingCredits()` · **guess**

Starts the end credits. Why the label: from the name; two calls in the wizard's death scene.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `StartEndingCredits()` (`Tower_Spawnpit.omp`, cutscene `WIZARD_DEATH`, event `Script`).

<a id="StopCutScene"></a>
### StopCutScene

`StopCutScene([player])` · **guess**

Stops the running cutscene. Why the label: from the name; called from skip scripts and from the last events of cutscenes.

- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 18.

No script uses what it returns. Called 62 times in 62 scripts of 25 files.

A call of the game: `StopCutScene()` (`Tower.omp`, cutscene `WIZARD_CS`, event `Script`).

See also: `StartCutScene`, `FinishCutSceneEvent`.

<a id="StopVideo"></a>
### StopVideo

`StopVideo()` · **guess**

Stops a video. Why the label: from the name; two calls.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `StopVideo()` (`Tower_Spawnpit.omp`, cutscene `WIZARD_DEATH`, event `ShowScreen`).

<a id="UnlockGameplay"></a>
### UnlockGameplay

`UnlockGameplay(player)` · **guess**

Lifts the gameplay lock. Why the label: from the name; nine calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 9.

No script uses what it returns. Called 9 times in 9 scripts of 6 files.

A call of the game: `UnlockGameplay("PLAYER1")` (`SlaveCamp.omp`, script `c_unlock_gameplay`).

See also: `LockGameplay`.
