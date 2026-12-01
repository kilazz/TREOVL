# Maps, domains and transitions

15 functions of the game's scripts: go to another map, return to the tower, open domains and gates, load packs. 7 labelled fact, 8 guess; [the index](functions.md) says how to read an entry.

The domains and their sub-maps are listed in `System.psp` 70/52 and onward; the id of a map is item 34 of its file.

| function | label | calls |
|---|---|---|
| [DoAutosave](#DoAutosave) | guess | 2 |
| [GetSelectedWorldStoneDomainIndex](#GetSelectedWorldStoneDomainIndex) | guess | 1 |
| [IsDomainUnlocked](#IsDomainUnlocked) | fact | 4 |
| [IsOverlordGateActivated](#IsOverlordGateActivated) | fact | 3 |
| [IsSelectedWorldStoneIndexMainDomain](#IsSelectedWorldStoneIndexMainDomain) | guess | 1 |
| [IsSelectedWorldStoneIndexSubDomain](#IsSelectedWorldStoneIndexSubDomain) | guess | 1 |
| [LoadResourcePack](#LoadResourcePack) | fact | 84 |
| [ResetLastAccessSavestone](#ResetLastAccessSavestone) | guess | 1 |
| [ReturnToTower](#ReturnToTower) | guess | 16 |
| [SetDomainUnlocked](#SetDomainUnlocked) | fact | 28 |
| [SetOverlordGateActivated](#SetOverlordGateActivated) | fact | 34 |
| [SetReturnToTowerEnabled](#SetReturnToTowerEnabled) | guess | 19 |
| [SubDomainPortal](#SubDomainPortal) | guess | 7 |
| [TeleportToDomain](#TeleportToDomain) | fact | 32 |
| [TeleportToSubDomain](#TeleportToSubDomain) | fact | 34 |

<a id="DoAutosave"></a>
### DoAutosave

`DoAutosave(entry)` · **guess**

Makes an autosave tied to an entry point. Why the label: from the name; both calls name an entity of the template Overlord Entry Point.

- `entry`: script name of an Overlord entry point. Seen: `"SPAWNINGPIT_OEP_01"` 2.

No script uses what it returns. Called 2 times in 2 scripts of 1 file.

A call of the game: `DoAutosave("SPAWNINGPIT_OEP_01")` (`Tower_Spawnpit.omp`, script `GREENHIVE_RETURN_END`).

<a id="GetSelectedWorldStoneDomainIndex"></a>
### GetSelectedWorldStoneDomainIndex

`GetSelectedWorldStoneDomainIndex()` · **guess**

Returns the number of the domain selected on the Tower Heart. Why the label: from the name; one call, the result is compared with 1–5.

Returns a number 1–5. Called 1 time in 1 script of 1 file.

A call of the game: `GetSelectedWorldStoneDomainIndex()` (`Tower.omp`, script `CS Tower Heart - Set Preview`).

See also: `IsSelectedWorldStoneIndexMainDomain`.

<a id="IsDomainUnlocked"></a>
### IsDomainUnlocked

`IsDomainUnlocked(player, domain)` · **fact**

Checks whether a domain is open to the player. Why the label: `SetDomainUnlocked` sets the flag with the same parameters.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.
- `domain`: number of the domain 1–5. Seen: `5` 4.

Returns true or false. Called 4 times in 3 scripts of 2 files.

A call of the game: `IsDomainUnlocked("PLAYER1", 5)` (`Tower.omp`, script of the map, item 123).

See also: `SetDomainUnlocked`.

<a id="IsOverlordGateActivated"></a>
### IsOverlordGateActivated

`IsOverlordGateActivated(player, domain, gate)` · **fact**

Checks whether a gate of a domain is open to the player. Why the label: `SetOverlordGateActivated` sets the flag with the same parameters; a domain in `System.psp` 70 has a main gate and gates 1–4.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `domain`: number of the domain. Seen: `3` 3.
- `gate`: number of the gate in the domain, from zero. Seen: `0` 1, `1` 1, `2` 1.

Returns true or false. Called 3 times in 1 script of 1 file.

A call of the game: `IsOverlordGateActivated ("PLAYER1", 3, 0)` (`System.psp`, the script at `70/98/1/44/20/23`).

See also: `SetOverlordGateActivated`.

<a id="IsSelectedWorldStoneIndexMainDomain"></a>
### IsSelectedWorldStoneIndexMainDomain

`IsSelectedWorldStoneIndexMainDomain()` · **guess**

Checks whether the main map of a domain is selected on the Tower Heart. Why the label: from the name; one call.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsSelectedWorldStoneIndexMainDomain()` (`Tower.omp`, script `CS Tower Heart - Set Preview`).

See also: `GetSelectedWorldStoneDomainIndex`.

<a id="IsSelectedWorldStoneIndexSubDomain"></a>
### IsSelectedWorldStoneIndexSubDomain

`IsSelectedWorldStoneIndexSubDomain()` · **guess**

Checks whether a sub-map of a domain is selected on the Tower Heart. Why the label: from the name; one call.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsSelectedWorldStoneIndexSubDomain()` (`Tower.omp`, script `CS Tower Heart - Set Preview`).

See also: `GetSelectedWorldStoneDomainIndex`.

<a id="LoadResourcePack"></a>
### LoadResourcePack

`LoadResourcePack(pack)` · **fact**

Loads an additional resource pack. All calls stand in the map script item 45. Why the label: the parameter stands in the map's resource table (item 32) in all 84 calls; the name ends in `.rpk`, the file on disk in `.prp`.

- `pack`: the pack file, as in the map's resource table. Seen: `"Character Beetle.rpk"` 7, `"Character Raider.rpk"` 5, `"Character Halfling.rpk"` 5, `"Character Dwarf.rpk"` 5, 45 values in all.

No script uses what it returns. Called 84 times in 6 scripts of 6 files.

A call of the game: `LoadResourcePack("CS Wizard.rpk")` (`Tower.omp`, script of the map, item 45).

<a id="ResetLastAccessSavestone"></a>
### ResetLastAccessSavestone

`ResetLastAccessSavestone(player)` · **guess**

Resets the player's remembered save stone. Why the label: from the name; one call.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `ResetLastAccessSavestone("PLAYER1")` (`RoyalHalls.omp`, script `_RESET_SAVESTONES`).

<a id="ReturnToTower"></a>
### ReturnToTower

`ReturnToTower([entry][, flag])` · **guess**

Takes the player to the tower; with a parameter, to the named entry point. Why the label: from the name; 10 of 16 calls have no parameters; the named point is an Overlord Entry Point on the tower map in 5 of 6.

- `entry` (optional): script name of an entry point in the tower. Seen: `"TOWER_OEP_01"` 3, `"TOWER01"` 1, `"TOWER_OEP_DUNGEON"` 1, `"TOWER_OEP_SP"` 1.
- `flag` (optional): `true` in three calls. Seen: `true` 3.

No script uses what it returns. Called 16 times in 16 scripts of 6 files.

A call of the game: `ReturnToTower()` (`Citadel.omp`, script `_RETURNTOTOWER`).

See also: `TeleportToDomain`, `SetReturnToTowerEnabled`.

<a id="SetDomainUnlocked"></a>
### SetDomainUnlocked

`SetDomainUnlocked(player, domain, enabled)` · **fact**

Opens a domain to the player. Why the label: `IsDomainUnlocked` reads the flag back; numbers 1–5 are the five story domains of `System.psp` 70/52–56.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 28.
- `domain`: number of the domain 1–5. Seen: `2` 8, `3` 8, `4` 6, `5` 5, 5 values in all.
- `enabled`: `true` or `false`. Seen: `true` 28.

No script uses what it returns. Called 28 times in 12 scripts of 4 files.

A call of the game: `SetDomainUnlocked("PLAYER1", 1, true)` (`Tower.omp`, script of the map, item 127).

See also: `IsDomainUnlocked`, `SetOverlordGateActivated`.

<a id="SetOverlordGateActivated"></a>
### SetOverlordGateActivated

`SetOverlordGateActivated(player, domain, gate, enabled)` · **fact**

Opens or closes a gate of a domain for the player. Why the label: `IsOverlordGateActivated` reads the flag back with the same parameters.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 34.
- `domain`: number of the domain. Seen: `3` 24, `4` 4, `2` 3, `5` 2, 5 values in all.
- `gate`: number of the gate in the domain, from zero. Seen: `0` 16, `1` 10, `2` 8.
- `enabled`: `true` or `false`. Seen: `true` 19, `false` 12.

No script uses what it returns. Called 34 times in 6 scripts of 3 files.

A call of the game: `SetOverlordGateActivated("PLAYER1", 3, 0, true)` (`Tower.omp`, script of the map, item 123).

See also: `IsOverlordGateActivated`, `SetDomainUnlocked`.

<a id="SetReturnToTowerEnabled"></a>
### SetReturnToTowerEnabled

`SetReturnToTowerEnabled(player, enabled)` · **guess**

Allows or forbids the player to return to the tower. Why the label: from the name; 19 calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 19.
- `enabled`: `true` or `false`. Seen: `true` 14, `false` 5.

No script uses what it returns. Called 19 times in 18 scripts of 6 files.

A call of the game: `SetReturnToTowerEnabled("PLAYER1", true)` (`Tower.omp`, script of the map, item 123).

See also: `ReturnToTower`.

<a id="SubDomainPortal"></a>
### SubDomainPortal

`SubDomainPortal(exit)` · **guess**

Takes the player from a sub-map to the main map of the domain through the named exit. Why the label: from the name; in 3 of 7 calls the name is an Overlord Entry Point on another map, the other names are not found.

- `exit`: name of the exit: `D1_EXIT3`, `DOM4_EXIT5`. Seen: `"D3_EXIT1B"` 1, `"D3_EXIT1A"` 1, `"DOM2_EXIT1"` 1, `"D1_EXIT3"` 1, 7 values in all.

No script uses what it returns. Called 7 times in 7 scripts of 5 files.

A call of the game: `SubDomainPortal("D1_EXIT3")` (`HellsKitchen.omp`, script `exit`).

See also: `TeleportToDomain`, `TeleportToSubDomain`.

<a id="TeleportToDomain"></a>
### TeleportToDomain

`TeleportToDomain([domain][, entry])` · **fact**

Takes the player to the main map of a domain, to the named entry point. Why the label: the number and the point name are checked against `System.psp` 70 and the maps.

- `domain` (optional): number of the domain, from one. Seen: `4` 8, `2` 7, `1` 7, `3` 6, 7 values in all.
- `entry` (optional): script name of an entry point on the domain's main map. Seen: `"D4_EXIT5"` 2, `"D4_EXIT4"` 1, `"D3_EXIT1B"` 1, `"D3_EXIT1A"` 1, 30 values in all.

No script uses what it returns. Called 32 times in 32 scripts of 22 files.

A call of the game: `TeleportToDomain()` (`GreenCave.omp`, script `Transition Script`).

See also: `TeleportToSubDomain`, `ReturnToTower`, `SubDomainPortal`.

<a id="TeleportToSubDomain"></a>
### TeleportToSubDomain

`TeleportToSubDomain([index][, entry])` · **fact**

Takes the player to a sub-map of the current domain, to the named entry point. Why the label: the number is checked against the domain's list of sub-maps, the name against Overlord Entry Point entities of the sub-map.

- `index` (optional): number of the sub-map in the domain, from zero. Seen: `1` 9, `2` 8, `0` 5, `4` 4, 6 values in all.
- `entry` (optional): script name of an entry point on the sub-map; often the same as the map identifier. Seen: `"D1_SUB4_MAP1"` 2, `"DOM4_SUB3_MAP2"` 2, `"D4_SUB1_MAP1"` 1, `"D4_SUB2_MAP1"` 1, 31 values in all.

No script uses what it returns. Called 34 times in 34 scripts of 13 files.

A call of the game: `TeleportToSubDomain()` (`GreenCave.omp`, script `Transition Script`).

See also: `TeleportToDomain`, `SubDomainPortal`.
