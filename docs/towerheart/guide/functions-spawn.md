# Spawning, clones, dropped items

7 functions of the game's scripts: start a spawn point, create an object, clone for a cutscene, drop an item. 4 labelled fact, 3 guess; [the index](functions.md) says how to read an entry.

Characters and items appear through the spawner entities of the map (templates Character Spawner and Item Spawner) or by the name of a template from the packs.

| function | label | calls |
|---|---|---|
| [CloneCharacter](#CloneCharacter) | guess | 463 |
| [CloneEntity](#CloneEntity) | guess | 246 |
| [Drop](#Drop) | fact | 1627 |
| [Morph](#Morph) | guess | 9 |
| [SpawnCharacterSet](#SpawnCharacterSet) | fact | 716 |
| [SpawnItemObjectSet](#SpawnItemObjectSet) | fact | 15 |
| [SpawnObject](#SpawnObject) | fact | 17 |

<a id="CloneCharacter"></a>
### CloneCharacter

`CloneCharacter(character[, flag])` · **guess**

Makes a copy of a map character for a cutscene; called only from cutscene events, usually as the first event of a track. Why the label: from the name and the place: all 463 calls are in cutscene events; the first parameter is a map character in 367 of 387 strings.

- `character`: script name of a map character. Seen: `"OL"` 42, `"OVERLORD"` 34, `"VELVET"` 7, `"KHAN"` 7, 238 values in all.
- `flag` (optional): `true` in 6 calls; meaning not known. Seen: `true` 6.

Returns the name of the copy: once the result is passed to `ForceAnnounceByID`. Called 463 times in 164 scripts of 27 files.

A call of the game: `CloneCharacter("MM")` (`Tower_Dungeon.omp`, cutscene `CLOSE_DOOR_CS`, event `Script`).

See also: `CloneEntity`, `GetGroupCharacter`.

<a id="CloneEntity"></a>
### CloneEntity

`CloneEntity(entity[, value])` · **guess**

Makes a copy of a map entity (a block, an object, an item) for a cutscene. Why the label: from the name; the first parameter is a map entity in nearly every call; the result goes straight into `SetState` in 117 calls.

- `entity`: script name of a map entity. Seen: `"BANNER_PQ"` 7, `"THRONE_BANNER"` 7, `"OVERLORD"` 5, `"SFXSTART01"` 4, 137 values in all.
- `value` (optional): `1` in one call. Seen: `1` 1.

Returns the name of the copy (a string): it is passed as the first parameter to `SetState`. Called 246 times in 69 scripts of 21 files.

A call of the game: `CloneEntity("ROSE")` (`Tower.omp`, script `CS Title - OnStart`).

See also: `CloneCharacter`, `SetState`.

<a id="Drop"></a>
### Drop

`Drop(entity, template)` · **fact**

Drops an item or a character out of an entity by template name. The main use is loot from a destroyed item: the template's script calls `Drop(GetAlias(), ...)`. Why the label: the second parameter is a template name in the packs in 1549 of 1627 calls; the first is the entity itself (`GetAlias()`) in 1597.

- `entity`: script name of a map entity. Seen: `"KING_DROPS"` 3, `"TOMB20"` 2, `"R4_CENTER"` 1, `"PLATTER1"` 1, 24 values in all.
- `template`: name of a template in the packs. Seen: `"Dwarf Health High"` 61, `"Dwarf Health Med"` 61, `"Dwarf Health Low"` 61, `"Dwarf Mana High"` 61, 173 values in all.

No script uses what it returns. Called 1627 times in 544 scripts of 69 files.

A call of the game: `Drop(AliasName, "Kahn")` (`Props Halfling.prp`, template `Basket Small Round - Kahn`, field 200/13).

See also: `Collapse`, `SpawnItemObjectSet`, `GetAlias`.

<a id="Morph"></a>
### Morph

`Morph(character, template, value, group)` · **guess**

Turns a character into a character of another template and puts it into a group. Why the label: the second parameter is the global identifier of the template "Zombie" in all 9 calls; the rest is from the name.

- `character`: script name of a map character. Seen: `"TBMORPH001"` 1, `"TBMORPH002"` 1, `"TBMORPH003"` 1, `"TBMORPH004"` 1, 9 values in all.
- `template`: global identifier of a template. Seen: `251658240` 9.
- `value`: `2` in all calls. Seen: `2` 9.
- `group`: script name of a logic entity: a group of characters. Seen: `"H_TBROTHEL_ZOMBIE"` 9.

No script uses what it returns. Called 9 times in 1 script of 1 file.

A call of the game: `Morph("TBMORPH001", 251658240, 2, "H_TBROTHEL_ZOMBIE")` (`PaladinMain.omp`, script `ToBrothel3_Morph`).

<a id="SpawnCharacterSet"></a>
### SpawnCharacterSet

`SpawnCharacterSet(spawner[, flag])` · **fact**

Starts a character spawner of the map: the characters of its spawn group appear. Why the label: the parameter is an entity of the template Character Spawner in 568 of 660 literal strings.

- `spawner`: script name of the character spawner. Seen: `"RATSPAWN3"` 4, `"SP4_EXPLOSIVE"` 3, `"SP2_MINER"` 3, `"SP3_MINER"` 3, 558 values in all.
- `flag` (optional): `true` or `false` in 79 calls; meaning not known. Seen: `false` 65, `true` 14.

No script uses what it returns. Called 716 times in 329 scripts of 28 files.

A call of the game: `SpawnCharacterSet("R14")` (`TrollTemple.omp`, cutscene `CS_TOMB2`, event `Script`).

See also: `SpawnItemObjectSet`, `SpawnObject`, `Enable`.

<a id="SpawnItemObjectSet"></a>
### SpawnItemObjectSet

`SpawnItemObjectSet(spawner[, flag])` · **fact**

Starts an item spawner of the map. Why the label: the parameter is an entity of the template Item Spawner in all 14 calls with a literal.

- `spawner`: script name of the item spawner. Seen: `"B3_TO_SHIELD_SPAWNER"` 2, `"B_SLUG_CART_SPAWNER"` 2, `"SP_SPOKE"` 1, `"D3_SPOKE_SPAWNER"` 1, 12 values in all.
- `flag` (optional): `true` or `false`; meaning not known. Seen: `true` 5, `false` 1.

No script uses what it returns. Called 15 times in 13 scripts of 7 files.

A call of the game: `SpawnItemObjectSet("SP_SPOKE", true)` (`2P_RockyRace.omp`, script `DropSpoke`).

See also: `SpawnCharacterSet`, `Drop`.

<a id="SpawnObject"></a>
### SpawnObject

`SpawnObject(template, origin, x, y, z, lookat, alias)` · **fact**

Creates an object from a template at an offset from the named entity and gives it a script name. Scripts place points in a circle this way. Why the label: the first parameter is a global template identifier (277 is Waypoint Marker), the second a map point.

- `template`: global identifier of the template. Seen: `277` 16, `171966528` 1.
- `origin`: script name of the entity that is the origin of coordinates. Seen: `"F2_CENTER_CS"` 4, `"F2_CENTER"` 3, `"R4_CENTER_CS"` 2, `"CIRCLE_CENTER"` 2, 7 values in all.
- `x`: offset along x. Seen: `0` 1.
- `y`: offset along y. Seen: `0` 14, `1.6` 5, `3` 1.
- `z`: offset along z. Seen: `0` 1.
- `lookat`: where to turn it: a script name. Seen: `"PLAYER1"` 1.
- `alias`: script name of the new object.

No script uses what it returns. Called 17 times in 14 scripts of 3 files.

A call of the game: `SpawnObject(RESOURCEID, ORIGIN, X, Y, Z, LOOKAT, Alias)` (`Tower_Spawnpit.omp`, cutscene `F2_STATE`, event `Circle_01`).

See also: `SpawnCharacterSet`, `math.cos`.
