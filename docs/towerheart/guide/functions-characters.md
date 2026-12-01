# Characters and groups: modes, behavior, sides

31 functions of the game's scripts: modes and behaviors of a character, groups, contact radius, relations of sides, type checks. 11 labelled fact, 20 guess; [the index](functions.md) says how to read an entry.

A character of a map is an entity of the spawner family with a script name; a group and a side are logic entities without a position. The names of modes and behaviors stand in the record of the character's template in the pack (lists 112/20 and 112/21).

| function | label | calls |
|---|---|---|
| [DisableForceField](#DisableForceField) | guess | 5 |
| [EnableCancelTaskSphere](#EnableCancelTaskSphere) | guess | 4 |
| [ForceBehavior](#ForceBehavior) | fact | 83 |
| [GetAssignedGroup](#GetAssignedGroup) | guess | 4 |
| [GetContactRadius](#GetContactRadius) | guess | 1 |
| [GetGroup](#GetGroup) | fact | 164 |
| [GetGroupAliveCount](#GetGroupAliveCount) | fact | 89 |
| [GetGroupCharacter](#GetGroupCharacter) | fact | 164 |
| [GetGroupCount](#GetGroupCount) | fact | 164 |
| [GetLivingMembersInAreaAmount](#GetLivingMembersInAreaAmount) | fact | 12 |
| [IsTypeAvatar](#IsTypeAvatar) | guess | 2 |
| [IsTypeBlueMinion](#IsTypeBlueMinion) | guess | 1 |
| [IsTypeBrownMinion](#IsTypeBrownMinion) | guess | 1 |
| [IsTypeGreenMinion](#IsTypeGreenMinion) | guess | 1 |
| [IsTypeMinion](#IsTypeMinion) | guess | 27 |
| [IsTypeNPC](#IsTypeNPC) | guess | 3 |
| [IsTypeProjectile](#IsTypeProjectile) | guess | 1 |
| [MakePuppet](#MakePuppet) | guess | 7 |
| [ResetPuppet](#ResetPuppet) | guess | 19 |
| [SetCharacterAppearance](#SetCharacterAppearance) | guess | 15 |
| [SetCharacterCombatMode](#SetCharacterCombatMode) | fact | 75 |
| [SetCharacterContactMode](#SetCharacterContactMode) | fact | 60 |
| [SetCharacterIdleMode](#SetCharacterIdleMode) | fact | 53 |
| [SetCharacterMoveSpeedMul](#SetCharacterMoveSpeedMul) | guess | 7 |
| [SetCharacterWalkAway](#SetCharacterWalkAway) | guess | 7 |
| [SetContactRadius](#SetContactRadius) | guess | 159 |
| [SetGroupCombatMode](#SetGroupCombatMode) | guess | 16 |
| [SetGroupContactMode](#SetGroupContactMode) | guess | 33 |
| [SetGroupIdleMode](#SetGroupIdleMode) | guess | 40 |
| [SetSideRelationship](#SetSideRelationship) | fact | 176 |
| [TriggerSkill](#TriggerSkill) | fact | 5 |

<a id="DisableForceField"></a>
### DisableForceField

`DisableForceField(character)` · **guess**

Removes the force field from a character; called only for the wizard `WIZARD_02`. Why the label: by the name; 5 calls, one character.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 5.

No script uses what it returns. Called 5 times in 3 scripts of 1 file.

A call of the game: `DisableForceField ("WIZARD_02")` (`Tower_Spawnpit.omp`, script `F2_STATE_END`).

See also: `TriggerSkill`.

<a id="EnableCancelTaskSphere"></a>
### EnableCancelTaskSphere

`EnableCancelTaskSphere(character, enabled)` · **guess**

Switches a character's cancel task sphere on or off; called only for the wizard `WIZARD_02`. Why the label: by the name; the data do not say what the sphere is.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 4.
- `enabled`: `true` or `false`. Seen: `false` 3, `true` 1.

No script uses what it returns. Called 4 times in 4 scripts of 1 file.

A call of the game: `EnableCancelTaskSphere ("WIZARD_02", true)` (`Tower_Spawnpit.omp`, script `WIZARD_02_EVENT`).

<a id="ForceBehavior"></a>
### ForceBehavior

`ForceBehavior(character[, behavior])` · **fact**

Starts the named behavior of a character: an animation, a strike, sleep. Why the label: the name is in the behavior list (112/20) of the character template's record.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 6, `"Z_ROCK_GIANT_1"` 4, `"WIZARD_01"` 4, `"Anim - Dance Static"` 3, 41 values in all.
- `behavior` (optional): name of a behavior from the character template. Seen: `"SUMMONANIM"` 15, `"Sleep"` 13, `"HITANIM"` 11, `"Hurt"` 5, 30 values in all.

No script uses what it returns. Called 83 times in 67 scripts of 17 files.

A call of the game: `ForceBehavior("R23","Bow1")` (`TrollTemple.omp`, cutscene `CS1`, event `Script`).

See also: `SetCharacterIdleMode`, `TriggerSkill`.

<a id="GetAssignedGroup"></a>
### GetAssignedGroup

`GetAssignedGroup(character)` · **guess**

Returns the group the character is assigned to. Why the label: by the name; the result is passed to `GetGroupAliveCount`.

- `character`: script name of a map character.

Returns name of the group. Called 4 times in 2 scripts of 1 file.

A call of the game: `GetAssignedGroup( GetAlias() )` (`Tower_Dungeon.omp`, script `VO - Jester - OnKill Enemy [12-19]`).

See also: `GetGroup`, `GetGroupAliveCount`.

<a id="GetContactRadius"></a>
### GetContactRadius

`GetContactRadius(character)` · **guess**

Returns the contact radius of a character. Why the label: by the name; one call, the result is doubled and passed to `SetContactRadius`.

- `character`: script name of a map character.

Returns a number. Called 1 time in 1 script of 1 file.

A call of the game: `GetContactRadius(GetTargetAlias())` (`2P_Gates.omp`, script `DoubleContactRadius`).

See also: `SetContactRadius`.

<a id="GetGroup"></a>
### GetGroup

`GetGroup(character)` · **fact**

Returns the name of a character's group. Its main use is to learn whether the player killed or entered: `GetGroup(GetLastDamagerAlias()) == "PLAYER1"`. Why the label: the result is compared with `PLAYER1`, `PLAYER2` and other group names, the script names of logic entities.

- `character`: script name of a map character.

Returns a string: the script name of the group. Called 164 times in 125 scripts of 44 files.

A call of the game: `GetGroup(GetAlias())` (`2P_Plunder.omp`, script `Overlord_Dies`).

See also: `GetLastDamagerAlias`, `GetAssignedGroup`.

<a id="GetGroupAliveCount"></a>
### GetGroupAliveCount

`GetGroupAliveCount(group)` · **fact**

Returns the number of living characters of a group. Why the label: the parameter is the script name of a logic entity in all 85 calls with a literal; the result is compared with numbers.

- `group`: script name of a logic entity: a group of characters. Seen: `"ELFPATROL5"` 18, `"ELFPATROL4"` 16, `"PLAYER1"` 11, `"ELFPATROL2"` 7, 30 values in all.

Returns a number. Called 89 times in 65 scripts of 8 files.

A call of the game: `GetGroupAliveCount("PLAYER1")` (`Tower_Dungeon.omp`, script `VO - MM - Tut 03`).

See also: `GetGroupCount`.

<a id="GetGroupCharacter"></a>
### GetGroupCharacter

`GetGroupCharacter(group, index)` · **fact**

Returns the script name of a group's character by its index. Called in a loop from 0 to `GetGroupCount(group) - 1`. Why the label: the first parameter is a logic entity's script name in 195 of 198 lines; the second is always the loop counter.

- `group`: script name of a logic entity: a group of characters. Seen: `"PLAYER1"` 72, `"CLOAKS_01B"` 9, `"R4_CS"` 5, `"E_CIRCLE3"` 5, 52 values in all.
- `index`: index of the character in the group, from zero.

Returns a string: a script name. Called 164 times in 113 scripts of 24 files.

A call of the game: `GetGroupCharacter("ENEMY", i)` (`Tower_Dungeon.omp`, cutscene `CLOSE_DOOR_CS`, event `Script`).

See also: `GetGroupCount`, `CloneCharacter`.

<a id="GetGroupCount"></a>
### GetGroupCount

`GetGroupCount(group)` · **fact**

Returns the number of characters of a group; serves as the bound of a loop over the group. Why the label: the parameter is a logic entity's script name in 195 of 198 lines; 1 is subtracted from the result to bound a for loop.

- `group`: script name of a logic entity: a group of characters. Seen: `"PLAYER1"` 72, `"R4_CS"` 5, `"E_CIRCLE3"` 5, `"CLOAKS_01B"` 4, 54 values in all.

Returns a number. Called 164 times in 113 scripts of 24 files.

A call of the game: `GetGroupCount("R4_A")` (`Citadel.omp`, cutscene `R4_CS1`, event `Startup`).

See also: `GetGroupCharacter`, `GetGroupAliveCount`.

<a id="GetLivingMembersInAreaAmount"></a>
### GetLivingMembersInAreaAmount

`GetLivingMembersInAreaAmount(area, player)` · **fact**

Returns the number of living members of a group inside an area. Why the label: the first parameter is an Area Trigger entity in all 12 calls, the second the player group; the result is compared with 0.

- `area`: script name of the area. Seen: `"HEAL_AREA"` 4, `"LF_AREA"` 4, `"MANA_AREA"` 4.
- `player`: the player's group: `PLAYER1`, and `PLAYER2` too in a two-player game. Seen: `"PLAYER1"` 6, `"PLAYER2"` 6.

Returns a number. Called 12 times in 3 scripts of 1 file.

A call of the game: `GetLivingMembersInAreaAmount("LF_AREA", "PLAYER1")` (`2P_Deathtrap.omp`, script `SpawnLF`).

<a id="IsTypeAvatar"></a>
### IsTypeAvatar

`IsTypeAvatar(character)` · **guess**

Checks whether a character is the player's Overlord. Why the label: by the name; two calls.

- `character`: script name of a map character.

Returns true or false. Called 2 times in 2 scripts of 2 files.

A call of the game: `IsTypeAvatar(GetTargetAlias())` (`WarriorMain.omp`, script `_mm_108_10`).

See also: `IsTypeMinion`.

<a id="IsTypeBlueMinion"></a>
### IsTypeBlueMinion

`IsTypeBlueMinion(character)` · **guess**

Checks whether a character is a blue minion. Why the label: by the name; one call.

- `character`: script name of a map character.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsTypeBlueMinion(DAMAGER)` (`Tower_Spawnpit.omp`, script `WIZARD_02_IMMUNE`).

See also: `IsTypeMinion`.

<a id="IsTypeBrownMinion"></a>
### IsTypeBrownMinion

`IsTypeBrownMinion(character)` · **guess**

Checks whether a character is a brown minion. Why the label: by the name; one call.

- `character`: script name of a map character.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsTypeBrownMinion(DAMAGER)` (`Tower_Spawnpit.omp`, script `WIZARD_02_IMMUNE`).

See also: `IsTypeMinion`.

<a id="IsTypeGreenMinion"></a>
### IsTypeGreenMinion

`IsTypeGreenMinion(character)` · **guess**

Checks whether a character is a green minion. Why the label: by the name; one call.

- `character`: script name of a map character.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsTypeGreenMinion(DAMAGER)` (`Tower_Spawnpit.omp`, script `WIZARD_02_IMMUNE`).

See also: `IsTypeMinion`.

<a id="IsTypeMinion"></a>
### IsTypeMinion

`IsTypeMinion(character)` · **guess**

Checks whether a character is a minion. Called in a loop over the player group to tell the minions from the Overlord. Why the label: by the name; the parameter is always the result of `GetGroupCharacter`.

- `character`: script name of a map character.

Returns true or false. Called 27 times in 27 scripts of 7 files.

A call of the game: `IsTypeMinion(CHAR)` (`Tower_Spawnpit.omp`, script `WIZARD_FINALSTRIKE_END`).

See also: `GetGroupCharacter`, `IsTypeAvatar`.

<a id="IsTypeNPC"></a>
### IsTypeNPC

`IsTypeNPC(character)` · **guess**

Checks whether a character is a non-player character. Why the label: by the name; three calls.

- `character`: script name of a map character.

Returns true or false. Called 3 times in 3 scripts of 2 files.

A call of the game: `IsTypeNPC(attacker)` (`DwarfMain.omp`, script `003_Slaves_Kill`).

<a id="IsTypeProjectile"></a>
### IsTypeProjectile

`IsTypeProjectile(entity)` · **guess**

Checks whether an entity is a projectile. Why the label: by the name; one call.

- `entity`: script name of a map entity.

Returns true or false. Called 1 time in 1 script of 1 file.

A call of the game: `IsTypeProjectile(DAMAGER)` (`Tower_Spawnpit.omp`, script `WIZARD_02_IMMUNE`).

<a id="MakePuppet"></a>
### MakePuppet

`MakePuppet(character)` · **guess**

Makes a character a puppet: it stops acting on its own and obeys only the script. Why the label: by the name; 5 of 7 calls are in cutscene events.

- `character`: script name of a map character. Seen: `"F2_JEWEL"` 1.

No script uses what it returns. Called 7 times in 7 scripts of 4 files.

A call of the game: `MakePuppet(Candidate)` (`Citadel.omp`, cutscene `R4_CS2`, event `Circle`).

See also: `ResetPuppet`.

<a id="ResetPuppet"></a>
### ResetPuppet

`ResetPuppet(character)` · **guess**

Gives a puppet its independence back. Why the label: by the name; all 19 calls are in cutscene events.

- `character`: script name of a map character. Seen: `"CS_003_SLUG"` 2, `"FORGE_PEASANT02"` 1, `"FORGE_PEASANT04"` 1, `"GUARDWEST01"` 1, 18 values in all.

No script uses what it returns. Called 19 times in 9 scripts of 5 files.

A call of the game: `ResetPuppet("AA")` (`WarriorMain.omp`, cutscene `B2_CS1_SANDWORM`, event `Script`).

See also: `MakePuppet`.

<a id="SetCharacterAppearance"></a>
### SetCharacterAppearance

`SetCharacterAppearance(character, index)` · **guess**

Changes the look of a character by its number; called only for the wizard. Why the label: by the name; 15 calls, two characters.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 9, `"WIZARD_01"` 5.
- `index`: number of the look 0–4. Seen: `0` 7, `1` 5, `2` 1, `3` 1, 5 values in all.

No script uses what it returns. Called 15 times in 10 scripts of 2 files.

A call of the game: `SetCharacterAppearance("WIZARD_01", 1)` (`Tower_Spawnpit.omp`, cutscene `CS1`, event `ForceField`).

<a id="SetCharacterCombatMode"></a>
### SetCharacterCombatMode

`SetCharacterCombatMode(character, mode)` · **fact**

Sets the combat mode of a character: how it behaves when it sees an enemy. An empty string restores the default mode (not proven). Why the label: the name is in the mode list (112/21) of the character template's record.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 6, `"JESTER_01"` 3, `"Z_TROLL_1"` 2, `"COOKIE"` 2, 16 values in all.
- `mode`: name of a mode from the character template, or an empty string. Seen: `""` 14, `"Chase"` 11, `"Encourage"` 10, `"Custom Rick - Attack End Battle (Charge Curve - Attack)"` 5, 25 values in all.

No script uses what it returns. Called 75 times in 65 scripts of 11 files.

A call of the game: `SetCharacterCombatMode(CHAR, "")` (`Tower_Spawnpit.omp`, script `WIZARD_DEATH_START`).

See also: `SetCharacterContactMode`, `SetCharacterIdleMode`, `SetGroupCombatMode`.

<a id="SetCharacterContactMode"></a>
### SetCharacterContactMode

`SetCharacterContactMode(character, mode)` · **fact**

Sets the contact mode of a character: how it behaves when the player is near. Why the label: the name is in the mode list (112/21) of the character template's record.

- `character`: script name of a map character. Seen: `"MINIONMASTER"` 17, `"JESTER_MINION"` 6, `"MALE_PEASANT_3_WARRIOR"` 2, `"MALE_PEASANT_4_WARRIOR"` 2, 9 values in all.
- `mode`: name of a mode from the character template, or an empty string. Seen: `""` 13, `"Encourage"` 10, `"Follow Announce"` 10, `"Announce"` 10, 13 values in all.

No script uses what it returns. Called 60 times in 51 scripts of 8 files.

A call of the game: `SetCharacterContactMode(CHAR, "")` (`Tower_Spawnpit.omp`, script `WIZARD_DEATH_START`).

See also: `SetCharacterCombatMode`, `SetCharacterIdleMode`, `SetContactRadius`.

<a id="SetCharacterIdleMode"></a>
### SetCharacterIdleMode

`SetCharacterIdleMode(character, mode)` · **fact**

Sets the idle mode of a character: what it does when nobody is near. Why the label: the name is in the mode list (112/21) of the character template's record.

- `character`: script name of a map character. Seen: `"D_ELF_1"` 2, `"D_ELF_2"` 2, `"D_ELF_3"` 2, `"D_ELF_4"` 2, 16 values in all.
- `mode`: name of a mode from the character template, or an empty string. Seen: `"Stroll"` 17, `""` 12, `"Encourage"` 10, `"Panic Only"` 7, 10 values in all.

No script uses what it returns. Called 53 times in 38 scripts of 12 files.

A call of the game: `SetCharacterIdleMode(CHAR, "")` (`Tower_Spawnpit.omp`, script `WIZARD_DEATH_START`).

See also: `SetCharacterCombatMode`, `SetCharacterContactMode`, `SetGroupIdleMode`.

<a id="SetCharacterMoveSpeedMul"></a>
### SetCharacterMoveSpeedMul

`SetCharacterMoveSpeedMul(character, factor)` · **guess**

Multiplies the movement speed of a character. Why the label: by the name; values near 1.

- `character`: script name of a map character. Seen: `"ROCKY"` 5, `"KHAN"` 2.
- `factor`: factor 0.9–1.8. Seen: `0.9` 1, `0.95` 1, `1` 1, `1.05` 1, 7 values in all.

No script uses what it returns. Called 7 times in 3 scripts of 2 files.

A call of the game: `SetCharacterMoveSpeedMul ("KHAN", 1.5)` (`PaladinMain.omp`, script `X _SetSpeed_Khan_>4.5`).

<a id="SetCharacterWalkAway"></a>
### SetCharacterWalkAway

`SetCharacterWalkAway(character, enabled)` · **guess**

Allows or forbids a character to move away from its place. Why the label: by the name; seven calls.

- `character`: script name of a map character. Seen: `"VELVET"` 2, `"A1_ELF1"` 1, `"A1_ELF2"` 1, `"ROSE"` 1, 6 values in all.
- `enabled`: `true` or `false`. Seen: `false` 5, `true` 2.

No script uses what it returns. Called 7 times in 4 scripts of 3 files.

A call of the game: `SetCharacterWalkAway("MM", false)` (`Tower_Spawnpit.omp`, script `TUT_CS_02_END`).

<a id="SetContactRadius"></a>
### SetContactRadius

`SetContactRadius(who, radius)` · **guess**

Sets the radius at which a character or a group notices others. `-1` occurs 33 times (not proven: it restores the default value). Why the label: by the name; the first parameter is a character or a logic entity of the map.

- `who`: script name of a character or a group. Seen: `"WATERSERPENT_1"` 26, `"KHAN"` 5, `"E_WATERSERPENT_1"` 4, `"A_HALFLINGS_1"` 3, 64 values in all.
- `radius`: radius; `-1` and `0` occur too. Seen: `-1` 33, `0` 24, `25` 24, `30` 14, 17 values in all.

No script uses what it returns. Called 159 times in 121 scripts of 19 files.

A call of the game: `SetContactRadius(CHAR,18)` (`ElfMain.omp`, script `c_deer3_set_radius`).

See also: `GetContactRadius`, `SetCharacterContactMode`.

<a id="SetGroupCombatMode"></a>
### SetGroupCombatMode

`SetGroupCombatMode(group, mode)` · **guess**

Sets the combat mode of all characters of a group. Why the label: from the name; the first parameter is the group's logic entity; the names of the modes are those of `SetCharacterCombatMode`, not checked in the packs for groups.

- `group`: script name of a logic entity: a group of characters. Seen: `"R2_A"` 2, `"R2_B"` 2, `"R4_A"` 2, `"CLOAKS_A2"` 2, 10 values in all.
- `mode`: name of a mode. Seen: `"Attack"` 5, `"Chase"` 5, `"Circle"` 2, `"Panic Only"` 1, 7 values in all.

No script uses what it returns. Called 16 times in 11 scripts of 5 files.

A call of the game: `SetGroupCombatMode("R4_A", "Chase")` (`Citadel.omp`, script `R4_BATTLE`).

See also: `SetCharacterCombatMode`.

<a id="SetGroupContactMode"></a>
### SetGroupContactMode

`SetGroupContactMode(group, mode)` · **guess**

Sets the contact mode of all characters of a group. Why the label: by the name; the first parameter is the group's logic entity.

- `group`: script name of a logic entity: a group of characters. Seen: `"PARTYWAITRESS"` 4, `"CLOAKS_A1"` 3, `"SPREE_VILLAGERS_M"` 3, `"GUARDGRP"` 3, 18 values in all.
- `mode`: name of a mode. Seen: `"Stroll"` 11, `"AfraidAfterHit"` 11, `"Static"` 4, `"Panic"` 4, 6 values in all.

No script uses what it returns. Called 33 times in 20 scripts of 4 files.

A call of the game: `SetGroupContactMode("R2_A", "Static")` (`Citadel.omp`, script `PAL02_ONDAMAGE`).

See also: `SetCharacterContactMode`.

<a id="SetGroupIdleMode"></a>
### SetGroupIdleMode

`SetGroupIdleMode(group, mode)` · **guess**

Sets the idle mode of all characters of a group. Why the label: by the name; the first parameter is the group's logic entity.

- `group`: script name of a logic entity: a group of characters. Seen: `"PARTYWAITRESS"` 4, `"CLOAKS_A1"` 3, `"PALADIN"` 2, `"CLOAKS_A2"` 2, 24 values in all.
- `mode`: name of a mode. Seen: `"Stroll"` 17, `"STROLL"` 10, `"Static"` 6, `"Panic"` 4, 6 values in all.

No script uses what it returns. Called 40 times in 27 scripts of 7 files.

A call of the game: `SetGroupIdleMode("R2_A", "Static")` (`Citadel.omp`, script `PAL02_ONDAMAGE`).

See also: `SetCharacterIdleMode`.

<a id="SetSideRelationship"></a>
### SetSideRelationship

`SetSideRelationship(side, other, relation)` · **fact**

Sets the relation of one side to another. The files do not name what each number means (not proven: 2 is enemies, 1 neutral, 0 friends). Why the label: both parameters are script names of map logic entities in 171 of 175 and 157 of 176 calls; what the numbers mean is from the context (scripts named `..._hostile` set 2).

- `side`: script name of a logic entity: the side. Seen: `"PLAYER_1"` 50, `"OVERLORD"` 22, `"PLAYERSIDE"` 18, `"ENEMY"` 6, 45 values in all.
- `other`: script name of the other side. Seen: `"PATROL2SIDE"` 25, `"PLAYERSIDE"` 17, `"PATROL1SIDE"` 15, `"NEUTRALS2"` 6, 74 values in all.
- `relation`: `2` in 140 calls, `1` in 35, `0` in one. Seen: `2` 140, `1` 35, `0` 1.

No script uses what it returns. Called 176 times in 134 scripts of 20 files.

A call of the game: `SetSideRelationship("NEUTRALS", "ENEMY", 1)` (`HalflingHomes1of2.omp`, script `L1_AMBUSH1`).

<a id="TriggerSkill"></a>
### TriggerSkill

`TriggerSkill(character, skill, index)` · **fact**

Makes a character use a skill; called only for the wizard. Why the label: the name is in the skill list (88) of the character template's record.

- `character`: script name of a map character. Seen: `"WIZARD_02"` 4, `"WIZARD_01"` 1.
- `skill`: name of a skill from the character template. Seen: `"FF Fight01"` 1, `"FF Brown"` 1, `"FF Red"` 1, `"FF Green"` 1, 5 values in all.
- `index`: number 1–4. Seen: `1` 2, `2` 1, `3` 1, `4` 1.

No script uses what it returns. Called 5 times in 2 scripts of 1 file.

A call of the game: `TriggerSkill ("WIZARD_02", "FF Red", 2)` (`Tower_Spawnpit.omp`, script `WIZARD_02_EVENT`).

See also: `ForceBehavior`.
