# Lines, messages and the interface

14 functions of the game's scripts: text of the advisor and the mistress, character lines, tutorial messages, screens. 5 labelled fact, 9 guess; [the index](functions.md) says how to read an entry.

A text is given by a string table key `TAG@SCENE@TEXT`; a character's line by its number in the list of lines of its entity.

| function | label | calls |
|---|---|---|
| [CloseTutorialMsg](#CloseTutorialMsg) | fact | 101 |
| [DisplayTutorialMsg](#DisplayTutorialMsg) | fact | 67 |
| [ForceAnnounce](#ForceAnnounce) | guess | 13 |
| [ForceAnnounceByID](#ForceAnnounceByID) | fact | 330 |
| [HideControlsScreen](#HideControlsScreen) | guess | 1 |
| [IsAnnouncing](#IsAnnouncing) | guess | 19 |
| [QueueMinionMasterText](#QueueMinionMasterText) | guess | 20 |
| [SetRichPresence](#SetRichPresence) | guess | 79 |
| [ShowControlsScreen](#ShowControlsScreen) | guess | 2 |
| [ShowMinionMasterText](#ShowMinionMasterText) | fact | 576 |
| [ShowMistressText](#ShowMistressText) | fact | 26 |
| [TerminateActiveAnnouncement](#TerminateActiveAnnouncement) | guess | 7 |
| [TerminateActiveSpeech](#TerminateActiveSpeech) | guess | 3 |
| [ToggleNexusWindow](#ToggleNexusWindow) | guess | 2 |

<a id="CloseTutorialMsg"></a>
### CloseTutorialMsg

`CloseTutorialMsg(player, id, flag)` · **fact**

Closes a tutorial message opened by `DisplayTutorialMsg`. Why the label: the second parameter takes the same identifiers as `DisplayTutorialMsg`: global identifiers of templates of `TutorialMessages.prp`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 101.
- `id`: global identifier of the tutorial message. Seen: `574619673` 6, `574619676` 6, `574619675` 5, `574619674` 5, 47 values in all.
- `flag`: `true` or `false`; meaning not known. Seen: `false` 61, `true` 40.

No script uses what it returns. Called 101 times in 83 scripts of 7 files.

A call of the game: `CloseTutorialMsg("PLAYER1", 925, true)` (`HalflingMain.omp`, script `TUTMSG_KILLHALF_RES`).

See also: `DisplayTutorialMsg`.

<a id="DisplayTutorialMsg"></a>
### DisplayTutorialMsg

`DisplayTutorialMsg(player, id, value)` · **fact**

Shows the player a tutorial message. Why the label: the second parameter is a global identifier of a tutorial message template of `TutorialMessages.prp`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 67.
- `id`: global identifier of the tutorial message template. Seen: `574619674` 5, `574619673` 3, `574619652` 3, `574619675` 2, 49 values in all.
- `value`: `0` in 62 of 67 calls. Seen: `0` 62, `true` 2, `false` 1, `8` 1, 5 values in all.

No script uses what it returns. Called 67 times in 62 scripts of 7 files.

A call of the game: `DisplayTutorialMsg("PLAYER1", 925, 0)` (`HalflingMain.omp`, script `TUTMSG_KILLHALF_ON`).

See also: `CloseTutorialMsg`.

<a id="ForceAnnounce"></a>
### ForceAnnounce

`ForceAnnounce(character)` · **guess**

Makes a character speak a line. Why the label: from the name; 10 of 11 names are not found on their maps.

- `character`: script name of a map character. Seen: `"P3"` 4, `"SHEEPHERDER2"` 2, `"ELF"` 2, `"A1_ELF1"` 1, 6 values in all.

No script uses what it returns. Called 13 times in 13 scripts of 5 files.

A call of the game: `ForceAnnounce("P3")` (`HalflingHomes2of2.omp`, script `PeasantScene`).

See also: `ForceAnnounceByID`.

<a id="ForceAnnounceByID"></a>
### ForceAnnounceByID

`ForceAnnounceByID(character, id)` · **fact**

Makes a character speak the line with the given identifier from the list of lines of its entity. Why the label: the number matches a line identifier (field 21) in the list of lines of the named entity.

- `character`: script name of a map character. Seen: `"MINION_MASTER"` 50, `"MINIONMASTER"` 33, `"ROSY"` 11, `"PQ_ROSE"` 11, 109 values in all.
- `id`: identifier of the character's line. Seen: `10` 5, `5` 4, `3` 4, `8` 4, 208 values in all.

No script uses what it returns. Called 330 times in 273 scripts of 17 files.

A call of the game: `ForceAnnounceByID("MM", 0)` (`Tower_Dungeon.omp`, script of the map, item 127).

See also: `IsAnnouncing`, `TerminateActiveAnnouncement`, `ShowMinionMasterText`.

<a id="HideControlsScreen"></a>
### HideControlsScreen

`HideControlsScreen()` · **guess**

Removes the screen with the controls layout. Why the label: from the name; one call.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `HideControlsScreen()` (`Tower_Spawnpit.omp`, script `_DEMO_START`).

See also: `ShowControlsScreen`.

<a id="IsAnnouncing"></a>
### IsAnnouncing

`IsAnnouncing(character)` · **guess**

Checks whether a character is speaking a line right now. Why the label: from the name; the parameter is a map character in all 19 calls; scripts wait for `== false` before the next line.

- `character`: script name of a map character. Seen: `"MINIONMASTER"` 7, `"BOB"` 3, `"PQ_ROSE"` 3, `"SPREE_CS_GUARD_LEFT"` 2, 6 values in all.

Returns true or false. Called 19 times in 12 scripts of 3 files.

A call of the game: `IsAnnouncing("MM")` (`Tower_Dungeon.omp`, script `VO - Jester - OnKill Enemy [12-19]`).

See also: `ForceAnnounceByID`.

<a id="QueueMinionMasterText"></a>
### QueueMinionMasterText

`QueueMinionMasterText(key)` · **guess**

Queues a line of the minion master. Why the label: from the name; all 20 calls take the key from a table in the script of the forge template.

- `key`: key of the string table.

No script uses what it returns. Called 20 times in 20 scripts of 4 files.

A call of the game: `QueueMinionMasterText(TAG[i])` (`Props - Forge.prp`, template `Forge 03 - Arcadium`, field 92).

See also: `ShowMinionMasterText`.

<a id="SetRichPresence"></a>
### SetRichPresence

`SetRichPresence(field, value)` · **guess**

Sets a field of the player's status that others see online. Almost all calls stand in the map script item 36. Why the label: from the name; the field names are not found in the data files, what the numbers mean is not known.

- `field`: status field: `MAIN_STRING`, `MAP_NAME`, `TOWER_AREA`, `STATUS`. Seen: `"MAIN_STRING"` 38, `"MAP_NAME"` 31, `"TOWER_AREA"` 7, `"STATUS"` 3.
- `value`: number of the value. Seen: `2` 33, `3` 10, `4` 4, `1` 4, 27 values in all.

No script uses what it returns. Called 79 times in 36 scripts of 30 files.

A call of the game: `SetRichPresence("STATUS", 3)` (`GreenCave.omp`, script of the map, item 36).

<a id="ShowControlsScreen"></a>
### ShowControlsScreen

`ShowControlsScreen()` · **guess**

Shows the screen with the controls layout. Why the label: from the name; two calls.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `ShowControlsScreen()` (`Tower_Spawnpit.omp`, cutscene `FMV_INTRO`, event `ShowScreen`).

See also: `HideControlsScreen`.

<a id="ShowMinionMasterText"></a>
### ShowMinionMasterText

`ShowMinionMasterText(key[, player])` · **fact**

Shows a line of the minion master: the text by a key of the string table; the sound lies in `Language/ENGLISH/<tag>/<key>.mp3`. Why the label: the first parameter is a key of the installation's string table in 449 of 455 literal strings; the sound file is named by the key.

- `key`: key of the string table `TAG@SCENE@TEXT`. Seen: `"D2_SD3_MotherGoddessTemple@201@70"` 10, `"D2_SD3_MotherGoddessTemple@201@10"` 10, `"D2_SD3_MotherGoddessTemple@201@20"` 7, `"D2_SD3_MotherGoddessTemple@201@40"` 7, 368 values in all.
- `player` (optional): the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 21, `"PLAYER2"` 20.

No script uses what it returns. Called 576 times in 460 scripts of 36 files.

A call of the game: `ShowMinionMasterText(TAG)` (`Tower_Spawnpit.omp`, script `WIZARD_VO`).

See also: `QueueMinionMasterText`, `ShowMistressText`, `ForceAnnounceByID`.

<a id="ShowMistressText"></a>
### ShowMistressText

`ShowMistressText(key[, mistress])` · **fact**

Shows a line of the mistress: the text by a key of the string table. Why the label: the first parameter is a key of the string table in 25 of 26 calls; the second a constant of the name table of `Overlord.exe`.

- `key`: key of the string table. Seen: `"D4_SD4_TheArcanium Mine@103@10"` 1, `"D4_SD4_TheArcanium Mine@104@10"` 1, `"D4_MAIN@101@20"` 1, `"D4_MAIN@102@10"` 1, 26 values in all.
- `mistress` (optional): the constant `MISTRESS_ROSE` or `MISTRESS_VELVET`. Seen: `"MISTRESS_ROSE"` 2, `"MISTRESS_VELVET"` 1.

No script uses what it returns. Called 26 times in 17 scripts of 10 files.

A call of the game: `ShowMistressText("D3_MAIN@802@20")` (`PaladinMain.omp`, script `Announce_802_20`).

See also: `ShowMinionMasterText`.

<a id="TerminateActiveAnnouncement"></a>
### TerminateActiveAnnouncement

`TerminateActiveAnnouncement()` · **guess**

Cuts off the line that is playing now. Why the label: from the name; called from skip scripts.

No script uses what it returns. Called 7 times in 7 scripts of 5 files.

A call of the game: `TerminateActiveAnnouncement()` (`HalflingMain.omp`, script `Skipcutscene`).

See also: `ForceAnnounceByID`.

<a id="TerminateActiveSpeech"></a>
### TerminateActiveSpeech

`TerminateActiveSpeech()` · **guess**

Cuts off the speech that is playing now. Why the label: from the name; three calls.

No script uses what it returns. Called 3 times in 2 scripts of 1 file.

A call of the game: `TerminateActiveSpeech()` (`Tower_Spawnpit.omp`, script `WIZARD_FINALSTRIKE_START`).

See also: `TerminateActiveAnnouncement`.

<a id="ToggleNexusWindow"></a>
### ToggleNexusWindow

`ToggleNexusWindow()` · **guess**

Opens or closes the window the function is named after. Why the label: from the name; two calls in the final scene.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `ToggleNexusWindow()` (`Tower_Spawnpit.omp`, cutscene `WIZARD_DEATH`, event `ShowScreen`).
