# The tower: purchases, forge, dungeon

21 functions of the game's scripts: tower purchases and the banner, smelters and the forge, dungeon enemy types. 9 labelled fact, 12 guess; [the index](functions.md) says how to read an entry.

Purchases are 45 records of `System.psp` 70/92; dungeon enemy types are 34 records of `System.psp` 70/87.

| function | label | calls |
|---|---|---|
| [DefeatDungeonEnemyType](#DefeatDungeonEnemyType) | guess | 3 |
| [DisableDungeonEnemyType](#DisableDungeonEnemyType) | guess | 1 |
| [DungeonPortal](#DungeonPortal) | guess | 1 |
| [EnableArcaniumForgeSmelter](#EnableArcaniumForgeSmelter) | guess | 6 |
| [EnableDungeonEnemyType](#EnableDungeonEnemyType) | fact | 74 |
| [EnableDuriumForgeSmelter](#EnableDuriumForgeSmelter) | guess | 7 |
| [EnableSteelForgeSmelter](#EnableSteelForgeSmelter) | guess | 9 |
| [GetBuyableUnlocked](#GetBuyableUnlocked) | fact | 11 |
| [GetCurrentBanner](#GetCurrentBanner) | fact | 23 |
| [GetDungeonEnemyCount](#GetDungeonEnemyCount) | guess | 2 |
| [GetDungeonEnemyTypeAlias](#GetDungeonEnemyTypeAlias) | fact | 4 |
| [GetItemMaterial](#GetItemMaterial) | fact | 3 |
| [GetSelectedForgeMaterialType](#GetSelectedForgeMaterialType) | guess | 1 |
| [IsDungeonEnemyTypeDefeated](#IsDungeonEnemyTypeDefeated) | guess | 4 |
| [IsDungeonEnemyTypeEnabled](#IsDungeonEnemyTypeEnabled) | fact | 9 |
| [IsFullyForged](#IsFullyForged) | guess | 3 |
| [MeltMinions](#MeltMinions) | guess | 1 |
| [SetBuyableBought](#SetBuyableBought) | fact | 38 |
| [SetBuyableUnlocked](#SetBuyableUnlocked) | fact | 62 |
| [SetCurrentBanner](#SetCurrentBanner) | fact | 10 |
| [ShowBuyableInterface](#ShowBuyableInterface) | guess | 1 |

<a id="DefeatDungeonEnemyType"></a>
### DefeatDungeonEnemyType

`DefeatDungeonEnemyType(player, type)` · **guess**

Marks an enemy type of the dungeon as defeated. Why the label: by the name; three calls in one script of the tower dungeon.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `type`: display name of a dungeon enemy type. Seen: `"RAIDER02"` 1, `"RAIDER01"` 1.

No script uses what it returns. Called 3 times in 1 script of 1 file.

A call of the game: `DefeatDungeonEnemyType("PLAYER1", a)` (`Tower_Dungeon.omp`, script `Achievement - OnKill Enemy`).

See also: `IsDungeonEnemyTypeDefeated`, `EnableDungeonEnemyType`.

<a id="DisableDungeonEnemyType"></a>
### DisableDungeonEnemyType

`DisableDungeonEnemyType(player, type)` · **guess**

Closes an enemy type for the tower dungeon. Why the label: by the name; one call.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 1.
- `type`: display name of a dungeon enemy type. Seen: `"RAIDER01"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `DisableDungeonEnemyType("PLAYER1", "RAIDER01")` (`Tower_Dungeon.omp`, script of the map, item 36).

See also: `EnableDungeonEnemyType`.

<a id="DungeonPortal"></a>
### DungeonPortal

`DungeonPortal(value)` · **guess**

Opens a portal of the tower dungeon. Why the label: by the name; one call, the meaning of the number is not known.

- `value`: `6`; one call. Seen: `6` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `DungeonPortal(6)` (`Tower_Dungeon.omp`, script `Spawn Interface - Enable `).

See also: `SubDomainPortal`.

<a id="EnableArcaniumForgeSmelter"></a>
### EnableArcaniumForgeSmelter

`EnableArcaniumForgeSmelter()` · **guess**

Opens the arcanium smelter in the tower forge. Why the label: by the name; called from the template "Forge 03 - Arcadium" and from debug commands.

No script uses what it returns. Called 6 times in 6 scripts of 2 files.

A call of the game: `EnableArcaniumForgeSmelter()` (`Props - Forge.prp`, template `Forge 03 - Arcadium`, field 94).

See also: `EnableSteelForgeSmelter`, `EnableDuriumForgeSmelter`.

<a id="EnableDungeonEnemyType"></a>
### EnableDungeonEnemyType

`EnableDungeonEnemyType(player, type)` · **fact**

Opens an enemy type for the tower dungeon. Called from the death script of a character template when the player kills such an enemy for the first time. Why the label: the second parameter is an enemy type's display name from `System.psp` 70/87 (field 20) in 53 of 74 calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 74.
- `type`: display name of a dungeon enemy type. Seen: `"PEASANT"` 6, `"ZOMBIE"` 5, `"REDCLOAK"` 4, `"ROCKGIANT"` 3, 45 values in all.

No script uses what it returns. Called 74 times in 74 scripts of 30 files.

A call of the game: `EnableDungeonEnemyType("PLAYER1", DET)` (`Exp - Character Reaper.prp`, template `Reaper`, field 115/13).

See also: `IsDungeonEnemyTypeEnabled`, `DisableDungeonEnemyType`.

<a id="EnableDuriumForgeSmelter"></a>
### EnableDuriumForgeSmelter

`EnableDuriumForgeSmelter()` · **guess**

Opens the durium smelter in the tower forge. Why the label: by the name; called from the template "Forge 02 - Durium" and from debug commands.

No script uses what it returns. Called 7 times in 7 scripts of 2 files.

A call of the game: `EnableDuriumForgeSmelter()` (`Props Sewers.prp`, template `Forge 02 - Durium`, field 94).

See also: `EnableSteelForgeSmelter`.

<a id="EnableSteelForgeSmelter"></a>
### EnableSteelForgeSmelter

`EnableSteelForgeSmelter()` · **guess**

Opens the steel smelter in the tower forge. Why the label: by the name; called from the template "Forge 01 - Steel" and from debug commands.

No script uses what it returns. Called 9 times in 9 scripts of 2 files.

A call of the game: `EnableSteelForgeSmelter()` (`Props Halfling.prp`, template `Forge 01 - Steel`, field 94).

See also: `EnableDuriumForgeSmelter`, `EnableArcaniumForgeSmelter`.

<a id="GetBuyableUnlocked"></a>
### GetBuyableUnlocked

`GetBuyableUnlocked(buyable)` · **fact**

Checks whether a tower buyable is unlocked. Why the label: the parameter is a buyable name from `System.psp` 70/92 in all 11 calls; `SetBuyableUnlocked` sets the same names.

- `buyable`: name of a tower buyable. Seen: `"Banner 05 V 01"` 2, `"Banner 02 R 01"` 1, `"Banner 03 R 02"` 1, `"Banner 04 R 03"` 1, 10 values in all.

Returns true or false. Called 11 times in 1 script of 1 file.

A call of the game: `GetBuyableUnlocked("Block 87 - R1")` (`Tower.omp`, script of the map, item 36).

See also: `SetBuyableUnlocked`, `SetBuyableBought`.

<a id="GetCurrentBanner"></a>
### GetCurrentBanner

`GetCurrentBanner()` · **fact**

Returns the name of the banner that hangs in the tower now. Why the label: the result is compared with banner buyable names (`Banner 01 Broken` ... `Banner 07 V 03`); `SetCurrentBanner` sets the same names.

Returns a string: the name of a buyable, or nil. Called 23 times in 16 scripts of 6 files.

A call of the game: `GetCurrentBanner()` (`Tower.omp`, cutscene `BUYABLE_CS`, event `Script - SetCurrentBanner()`).

See also: `SetCurrentBanner`.

<a id="GetDungeonEnemyCount"></a>
### GetDungeonEnemyCount

`GetDungeonEnemyCount(player)` · **guess**

Returns the number of enemies in the tower dungeon. Why the label: by the name; two calls.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 2.

Returns a number. Called 2 times in 2 scripts of 1 file.

A call of the game: `GetDungeonEnemyCount("PLAYER1")` (`Tower_Dungeon.omp`, script `Achievement - OnKill Enemy`).

See also: `GetDungeonEnemyTypeAlias`.

<a id="GetDungeonEnemyTypeAlias"></a>
### GetDungeonEnemyTypeAlias

`GetDungeonEnemyTypeAlias(player)` · **fact**

Returns the display name of the enemy type chosen for the fight in the tower dungeon. Why the label: the result is compared with `RAIDER01`, `BROWNBEETLE`, `WHITEPRIEST` and others, enemy type display names from `System.psp` 70/87.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.

Returns a string. Called 4 times in 4 scripts of 1 file.

A call of the game: `GetDungeonEnemyTypeAlias("PLAYER1")` (`Tower_Dungeon.omp`, script `Achievement - OnKill Enemy`).

See also: `EnableDungeonEnemyType`.

<a id="GetItemMaterial"></a>
### GetItemMaterial

`GetItemMaterial(player, type)` · **fact**

Returns the material of the player's forged item. Why the label: the result is compared with `ITEM_MATERIAL_STEEL`, `ITEM_MATERIAL_DURIUM`, `ITEM_MATERIAL_ARCANIUM` from the name table of `Overlord.exe`.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `type`: kind of item.

Returns the value of a material constant. Called 3 times in 1 script of 1 file.

A call of the game: `GetItemMaterial("PLAYER1", type)` (`Tower.omp`, script `CS Forge 5 - After Forging - Achievements`).

See also: `IsFullyForged`.

<a id="GetSelectedForgeMaterialType"></a>
### GetSelectedForgeMaterialType

`GetSelectedForgeMaterialType()` · **guess**

Returns the material chosen in the forge interface. Why the label: by the name; one call.

Returns a number. Called 1 time in 1 script of 1 file.

A call of the game: `GetSelectedForgeMaterialType()` (`Tower.omp`, script `CS Forge 0 - Initialize`).

See also: `GetItemMaterial`.

<a id="IsDungeonEnemyTypeDefeated"></a>
### IsDungeonEnemyTypeDefeated

`IsDungeonEnemyTypeDefeated(player, type)` · **guess**

Checks whether an enemy type is defeated in the tower dungeon. Why the label: by the name; four calls in one script.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 4.
- `type`: display name of a dungeon enemy type. Seen: `"RAIDER01"` 1, `"RAIDER02"` 1.

Returns true or false. Called 4 times in 1 script of 1 file.

A call of the game: `IsDungeonEnemyTypeDefeated("PLAYER1", a)` (`Tower_Dungeon.omp`, script `Achievement - OnKill Enemy`).

See also: `DefeatDungeonEnemyType`.

<a id="IsDungeonEnemyTypeEnabled"></a>
### IsDungeonEnemyTypeEnabled

`IsDungeonEnemyTypeEnabled(player, type)` · **fact**

Checks whether an enemy type is open for the tower dungeon. Why the label: `EnableDungeonEnemyType` opens the same names.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 9.
- `type`: display name of a dungeon enemy type. Seen: `"REAPER"` 3, `"RAIDER01"` 2, `"RAIDER02"` 2, `"PEASANT"` 2.

Returns true or false. Called 9 times in 7 scripts of 3 files.

A call of the game: `IsDungeonEnemyTypeEnabled("PLAYER1", DET)` (`Exp - Character Reaper.prp`, template `Reaper`, field 115/13).

See also: `EnableDungeonEnemyType`.

<a id="IsFullyForged"></a>
### IsFullyForged

`IsFullyForged(player, color, type)` · **guess**

Checks whether an item is fully forged. Why the label: by the name; three calls in one forge script.

- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 3.
- `color`: color of the minions: `MINION_ALL`.
- `type`: kind of item.

Returns true or false. Called 3 times in 1 script of 1 file.

A call of the game: `IsFullyForged("PLAYER1", MINION_ALL, type)` (`Tower.omp`, script `CS Forge 5 - After Forging - Achievements`).

See also: `GetItemMaterial`.

<a id="MeltMinions"></a>
### MeltMinions

`MeltMinions(forge)` · **guess**

Starts melting the chosen minions in the forge. Why the label: by the name; one call, the parameter is a block of the template Forge Smelters.

- `forge`: script name of the forge block. Seen: `"FORGE"` 1.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `MeltMinions("FORGE")` (`Tower.omp`, script `CS Forge 0 - Initialize`).

<a id="SetBuyableBought"></a>
### SetBuyableBought

`SetBuyableBought(buyable, enabled)` · **fact**

Marks a tower buyable as bought. Why the label: the first parameter is a buyable name from `System.psp` 70/92 in all 38 calls, all in the buying cutscene of the tower map.

- `buyable`: name of a tower buyable. Seen: `"Block 002/003 - R"` 1, `"Block 002/003 - V"` 1, `"Block 010 - R1"` 1, `"Block 010 - R2"` 1, 38 values in all.
- `enabled`: `true` or `false`. Seen: `true` 38.

No script uses what it returns. Called 38 times in 38 scripts of 1 file.

A call of the game: `SetBuyableBought("PQ - R1", true)` (`Tower.omp`, cutscene `BUYABLE_CS`, event `Script - SetBuyableBought`).

See also: `SetBuyableUnlocked`, `GetBuyableUnlocked`.

<a id="SetBuyableUnlocked"></a>
### SetBuyableUnlocked

`SetBuyableUnlocked(buyable, enabled)` · **fact**

Opens or closes a tower buyable for sale. Why the label: the first parameter is a buyable name from `System.psp` 70/92 in all 62 calls; `GetBuyableUnlocked` reads the flag.

- `buyable`: name of a tower buyable. Seen: `"Banner 02 R 01"` 2, `"Banner 03 R 02"` 2, `"Banner 04 R 03"` 2, `"Banner 05 V 01"` 2, 45 values in all.
- `enabled`: `true` or `false`. Seen: `true` 51, `false` 11.

No script uses what it returns. Called 62 times in 13 scripts of 1 file.

A call of the game: `SetBuyableUnlocked("PQ - R1", true)` (`Tower.omp`, script of the map, item 36).

See also: `GetBuyableUnlocked`, `SetBuyableBought`.

<a id="SetCurrentBanner"></a>
### SetCurrentBanner

`SetCurrentBanner(banner)` · **fact**

Hangs a banner in the tower. Why the label: the parameter is a buyable name from `System.psp` 70/92 in all 10 calls; `GetCurrentBanner` reads the name back.

- `banner`: name of a banner buyable. Seen: `"Banner 01 Broken"` 4, `"Banner 02 R 01"` 1, `"Banner 03 R 02"` 1, `"Banner 04 R 03"` 1, 7 values in all.

No script uses what it returns. Called 10 times in 10 scripts of 1 file.

A call of the game: `SetCurrentBanner("Banner 06 V 02")` (`Tower.omp`, cutscene `BUYABLE_CS`, event `Script - SetCurrentBanner()`).

See also: `GetCurrentBanner`.

<a id="ShowBuyableInterface"></a>
### ShowBuyableInterface

`ShowBuyableInterface()` · **guess**

Opens the tower's buyables screen. Why the label: by the name; one call at the start of the buying cutscene.

No script uses what it returns. Called 1 time in 1 script of 1 file.

A call of the game: `ShowBuyableInterface()` (`Tower.omp`, script `CS Buyable - OnStart CS`).
