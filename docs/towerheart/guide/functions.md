# The functions of the game's scripts

The functions the Lua scripts of the game call, in groups, each with what it does, its label (fact or guess), its calls and a call from the game. An entry gives its signature, its parameters and what it returns too.

A reference to the functions that the Lua scripts of the installed game call: what each takes, what it returns and what it does. It is written for someone who wants to write or change a script of this game.

The reference is built from the files of the installation and its executable only. A census reads every Lua 5.0 chunk of the installation with `thcli` (map scripts, cutscene events, template scripts in the packs, purchases, debug commands and quests from `System.psp`), parses its source and counts: who calls a function, how many arguments a call has, what stands in each position and how the result is used. String arguments are checked against what the installation holds: the names of entities of the same map, timers, cutscenes, quests, string table keys, pack templates. Function names are checked against the name tables in `Overlord.exe`. The descriptions and the parameter names are written by hand from these data.

The source of a chunk is the decompiled one (it matches exactly the bytecode the game runs). Examples are quoted from the source that the file itself keeps, where there is one and it holds the same call; otherwise from the decompiled source.

## Numbers

- Lua chunks read: 7477: map scripts (item 25) 4890, scripts of the map itself (items 33, 36, 45, 122, 123, 127) 96, events of cutscenes 1210, templates of packs 1101, buyables of the Tower 90, debug commands 62, quests 28.
- Read from their decompiled source: 7476; from the source a file keeps (no decompiled one): 1; not read: 0.
- 6276 of the chunks read from the decompiled source keep a source of their own; it makes the same sequence of calls in 6276.
- Call sites: 37711. Distinct names of functions: 267: in the name tables of `Overlord.exe` 244, the standard library of Lua 7, at the edge of a table 0, in no table 16.
- Entries labelled fact: 113, guess: 154.
- Names of functions in the tables of `Overlord.exe`: 351; no script of the installation calls 107.
- The copy of the quest scripts in `System_Quests.spf` equals `System.psp` 70/99 in 28 of 28; the census counts them once.

## How to read an entry

Each entry has one label in its first line. "fact": what the entry says the function does is proved by the data: the values its arguments take (for example a timer of the map in 1259 of 1320 calls), a paired function that reads the same name back, or an effect seen in the files; the line "Why the label" says which. "guess": what the entry says rests on the name of the function and on where and with what it is called, and is not proven.

Under the description stand the parameters, each with the values the scripts pass most often ("Seen"), what the function returns or how the scripts use it, how many times and in how many scripts it is called, and one call taken from a script of the game with the file and the script it stands in. These are counts of the census over every script of the installation and are right as counts, whatever the label. In a signature, square brackets mark the parameters some calls leave out; the names of the parameters are made up here, the game does not name them.

## The groups

- [Where the script runs](functions-trigger.md): who started the script, who entered the zone, who dealt the damage, which event came (8: 3 fact, 5 guess)
- [Entities: enabling, states, damage](functions-entities.md): enable, disable, destroy, state of a block, doors and wheels, hit points (24: 15 fact, 9 guess)
- [Characters and groups: modes, behavior, sides](functions-characters.md): modes and behaviors of a character, groups, contact radius, relations of sides, type checks (31: 11 fact, 20 guess)
- [Movement, patrol and teleport within a map](functions-movement.md): send a character or a group to a point, patrol, teleport to an entity, paths of carried items (16: 7 fact, 9 guess)
- [Spawning, clones, dropped items](functions-spawn.md): start a spawn point, create an object, clone for a cutscene, drop an item (7: 4 fact, 3 guess)
- [Maps, domains and transitions](functions-world.md): go to another map, return to the tower, open domains and gates, load packs (15: 7 fact, 8 guess)
- [Quests, corruption, achievements](functions-quests.md): enable and complete a quest, quest counter, corruption titles, achievements (14: 11 fact, 3 guess)
- [Variables: global and story (meta)](functions-variables.md): named numbers, flags and strings shared by scripts (11: 10 fact, 1 guess)
- [Cutscenes, cameras, control](functions-cutscenes.md): start and stop a cutscene, go to a track, camera rail, locking the controls (16: 4 fact, 12 guess)
- [Lines, messages and the interface](functions-messages.md): text of the advisor and the mistress, character lines, tutorial messages, screens (14: 5 fact, 9 guess)
- [The Overlord: health, mana, gold, spells](functions-player.md): the player's hit points and mana, gold, spells, permissions for actions (22: 2 fact, 20 guess)
- [Minions](functions-minions.md): minion stock in the tower, allowed colors, upgrade levels, return and gathering (33: 14 fact, 19 guess)
- [The tower: purchases, forge, dungeon](functions-tower.md): tower purchases and the banner, smelters and the forge, dungeon enemy types (21: 9 fact, 12 guess)
- [Music and sound](functions-sound.md): song, music volume, sound by id (5: 1 fact, 4 guess)
- [Timers, time and random numbers](functions-time.md): enable a map timer, session time, random number (5: 3 fact, 2 guess)
- [Debugging](functions-debug.md): printing to the log and a message on screen (2: 0 fact, 2 guess)
- [The Lua standard library](functions-lua.md): math and table, called through a table field (7: 7 fact, 0 guess)
- [Names absent from the tables of the executable](functions-missing.md): typos and functions that do not exist: the call goes to nil (16: 0 fact, 16 guess)

Pages beside them:

- [How a script runs](functions-running.md): where the scripts lie, what starts them, what a script can ask of the place it runs in
- [What of Lua the scripts use](functions-language.md): the parts of Lua 5.0 and its standard library the scripts of the installation use
- [Names the engine registers and no script calls](functions-uncalled.md): what each name suggests, as a guess

## How to do it

Frequent tasks and the functions for them. The examples are real calls from the scripts of the installation.

### Enable or disable an entity

`Enable(name)` and `Disable(name)`; to check, `IsEnabled(name)`. This is how spawners, lights, effects and path blockers are switched. To remove an entity entirely, `Destroy(name)`.

### Set the state of a block or an item

`SetState(name, number)`: for structures and items with states (doors, banners, tower blocks); to read it, `GetState(name)`. An animated door is moved by `SetAnimationBlockAnimPos(name, fraction)` and `SetAnimationBlockAnimTargetPos(name, fraction, speed)`; the fraction is often taken from `GetWheelTurnRatio(wheel)`.

### Teleport or send a character

Instantly: `TeleportCharacterToEntity(character, point)`, for items `TeleportEntityToEntity(entity, point)`. On foot: `MoveCharacterToTarget(character, point, ...)`, a group with `MoveGroupToTarget(group, point, ...)`; in a loop, `PatrolCharacterToTarget` and `PatrolGroupToTarget`. The point is an entity of the Waypoint Marker template.

### Spawn characters or items

`SpawnCharacterSet(spawner)` starts an entity of the Character Spawner template, `SpawnItemObjectSet(spawner)` one of Item Spawner. To drop an item out of an entity, `Drop(name, template)`. For a cutscene the character and the items are cloned first: `CloneCharacter(name)`, `CloneEntity(name)`.

### Quest

To give it, `SetQuestEnabled(quest)`; to complete it, `SetQuestCompleted(quest)` or, the evil way, `SetQuestCompletedEvil(quest)`; without a message, `SetQuestCompletedSilent(quest)`. The counter: `IncreaseQuestCounter(quest, 1)` and `GetQuestCounter(quest)`. Checks: `GetQuestEnabled`, `GetQuestCompleted`, `GetQuestCompletedEvil`.

### Cutscene

`StartCutScene(body)` starts a cutscene body of the map, `StopCutScene()` stops it. Inside a cutscene `GotoCutSceneEvent(track)` goes to a track of the body by its name, `FinishCutSceneEvent()` finishes the current one. A camera fly-through without a cutscene: `PlaySequence(sequence, "PLAYER1")` or `SetCameraRail(rail, "PLAYER1", target, time)`.

### A message on screen and a spoken line

The advisor's text: `ShowMinionMasterText(key)`, where the key is `TAG@SCENE@TEXT` from the string tables. A character's line: `ForceAnnounceByID(character, number)`, where the number is the id of the line in the list of lines of the entity. A tutorial message: `DisplayTutorialMsg("PLAYER1", id, 0)` and `CloseTutorialMsg`. The debug functions `Print` and `ShowMessage` take any text.

### Timer

A timer is made in the editor (map item 30) and starts a script by its hook. A script enables and disables it: `SetTimerEnabled(name, true)`.

### Variable

Within a map: `SetGlobalInt(name, number)` and `GetGlobalInt(name)`, flags with `SetGlobalBool` and `GetGlobalBool`, strings with `SetGlobalString` and `GetGlobalString`. Between maps and for the story: `SetMetaInt`, `GetMetaInt`, `SetMetaBool`, `GetMetaBool`. The name of a variable is any string; it need not be declared.

## Every function

| function | group | label | calls |
|---|---|---|---|
| [ActivateCorruptionTitle](functions-quests.md#ActivateCorruptionTitle) | Quests, corruption, achievements | fact | 58 |
| [AdjustBlueTowerMinionCount](functions-minions.md#AdjustBlueTowerMinionCount) | Minions | guess | 47 |
| [AdjustBrownTowerMinionCount](functions-minions.md#AdjustBrownTowerMinionCount) | Minions | guess | 84 |
| [AdjustGreenTowerMinionCount](functions-minions.md#AdjustGreenTowerMinionCount) | Minions | guess | 52 |
| [AdjustRedTowerMinionCount](functions-minions.md#AdjustRedTowerMinionCount) | Minions | guess | 63 |
| [AdjustRedWheelSpokeCount](functions-entities.md#AdjustRedWheelSpokeCount) | Entities: enabling, states, damage | guess | 2 |
| [AnnounceByID](functions-missing.md#AnnounceByID) | Names absent from the tables of the executable | guess | 1 |
| [AttackMoveTo](functions-movement.md#AttackMoveTo) | Movement, patrol and teleport within a map | guess | 24 |
| [AwardAchievementToPlayer](functions-quests.md#AwardAchievementToPlayer) | Quests, corruption, achievements | fact | 83 |
| [AwardAchievementToPlayerMultiplayer](functions-quests.md#AwardAchievementToPlayerMultiplayer) | Quests, corruption, achievements | guess | 10 |
| [ChangePlayerScore](functions-player.md#ChangePlayerScore) | The Overlord: health, mana, gold, spells | guess | 52 |
| [CloneCharacter](functions-spawn.md#CloneCharacter) | Spawning, clones, dropped items | guess | 463 |
| [CloneEntity](functions-spawn.md#CloneEntity) | Spawning, clones, dropped items | guess | 246 |
| [CloseTutorialMsg](functions-messages.md#CloseTutorialMsg) | Lines, messages and the interface | fact | 101 |
| [Collapse](functions-entities.md#Collapse) | Entities: enabling, states, damage | fact | 655 |
| [ConcealFrozenEntity](functions-cutscenes.md#ConcealFrozenEntity) | Cutscenes, cameras, control | guess | 8 |
| [ConcealFrozenGroup](functions-cutscenes.md#ConcealFrozenGroup) | Cutscenes, cameras, control | guess | 3 |
| [CorruptionTitleIsActivated](functions-quests.md#CorruptionTitleIsActivated) | Quests, corruption, achievements | guess | 3 |
| [DefeatDungeonEnemyType](functions-tower.md#DefeatDungeonEnemyType) | The tower: purchases, forge, dungeon | guess | 3 |
| [Destroy](functions-entities.md#Destroy) | Entities: enabling, states, damage | fact | 738 |
| [DirectDamage](functions-entities.md#DirectDamage) | Entities: enabling, states, damage | guess | 105 |
| [Disable](functions-entities.md#Disable) | Entities: enabling, states, damage | fact | 1175 |
| [DisableDungeonEnemyType](functions-tower.md#DisableDungeonEnemyType) | The tower: purchases, forge, dungeon | guess | 1 |
| [DisableForceField](functions-characters.md#DisableForceField) | Characters and groups: modes, behavior, sides | guess | 5 |
| [DisableOverlordSkill](functions-player.md#DisableOverlordSkill) | The Overlord: health, mana, gold, spells | guess | 56 |
| [DisplayTutorialMsg](functions-messages.md#DisplayTutorialMsg) | Lines, messages and the interface | fact | 67 |
| [DoAutosave](functions-world.md#DoAutosave) | Maps, domains and transitions | guess | 2 |
| [DoesMetaVarExist](functions-variables.md#DoesMetaVarExist) | Variables: global and story (meta) | guess | 2 |
| [Drop](functions-spawn.md#Drop) | Spawning, clones, dropped items | fact | 1627 |
| [DungeonPortal](functions-tower.md#DungeonPortal) | The tower: purchases, forge, dungeon | guess | 1 |
| [Enable](functions-entities.md#Enable) | Entities: enabling, states, damage | fact | 1343 |
| [EnableArcaniumForgeSmelter](functions-tower.md#EnableArcaniumForgeSmelter) | The tower: purchases, forge, dungeon | guess | 6 |
| [EnableCancelTaskSphere](functions-characters.md#EnableCancelTaskSphere) | Characters and groups: modes, behavior, sides | guess | 4 |
| [EnableDungeonEnemyType](functions-tower.md#EnableDungeonEnemyType) | The tower: purchases, forge, dungeon | fact | 74 |
| [EnableDuriumForgeSmelter](functions-tower.md#EnableDuriumForgeSmelter) | The tower: purchases, forge, dungeon | guess | 7 |
| [EnableOverlordSkill](functions-player.md#EnableOverlordSkill) | The Overlord: health, mana, gold, spells | fact | 176 |
| [EnableSteelForgeSmelter](functions-tower.md#EnableSteelForgeSmelter) | The tower: purchases, forge, dungeon | guess | 9 |
| [ExtractMinionFromGate](functions-minions.md#ExtractMinionFromGate) | Minions | guess | 7 |
| [FadeIn](functions-missing.md#FadeIn) | Names absent from the tables of the executable | guess | 4 |
| [FadeMusicVolume](functions-sound.md#FadeMusicVolume) | Music and sound | guess | 4 |
| [FadeOut](functions-missing.md#FadeOut) | Names absent from the tables of the executable | guess | 4 |
| [FinishCutSceneEvent](functions-cutscenes.md#FinishCutSceneEvent) | Cutscenes, cameras, control | guess | 20 |
| [ForceAnnounce](functions-messages.md#ForceAnnounce) | Lines, messages and the interface | guess | 13 |
| [ForceAnnounceByID](functions-messages.md#ForceAnnounceByID) | Lines, messages and the interface | fact | 330 |
| [ForceBehavior](functions-characters.md#ForceBehavior) | Characters and groups: modes, behavior, sides | fact | 83 |
| [FreezeGame](functions-missing.md#FreezeGame) | Names absent from the tables of the executable | guess | 1 |
| [GetAlias](functions-trigger.md#GetAlias) | Where the script runs | fact | 1625 |
| [GetAnimationBlockAnimPos](functions-entities.md#GetAnimationBlockAnimPos) | Entities: enabling, states, damage | fact | 27 |
| [GetAssignedGroup](functions-characters.md#GetAssignedGroup) | Characters and groups: modes, behavior, sides | guess | 4 |
| [GetBlueMinionUpgradeLevel](functions-minions.md#GetBlueMinionUpgradeLevel) | Minions | fact | 13 |
| [GetBlueTowerMinionCount](functions-minions.md#GetBlueTowerMinionCount) | Minions | guess | 2 |
| [GetBrownMinionUpgradeLevel](functions-minions.md#GetBrownMinionUpgradeLevel) | Minions | fact | 13 |
| [GetBrownTowerMinionCount](functions-minions.md#GetBrownTowerMinionCount) | Minions | guess | 1 |
| [GetBuyableUnlocked](functions-tower.md#GetBuyableUnlocked) | The tower: purchases, forge, dungeon | fact | 11 |
| [GetContactRadius](functions-characters.md#GetContactRadius) | Characters and groups: modes, behavior, sides | guess | 1 |
| [GetCorruption](functions-quests.md#GetCorruption) | Quests, corruption, achievements | guess | 20 |
| [GetCurrentBanner](functions-tower.md#GetCurrentBanner) | The tower: purchases, forge, dungeon | fact | 23 |
| [GetDamagerAlias](functions-trigger.md#GetDamagerAlias) | Where the script runs | guess | 19 |
| [GetDistanceBetween](functions-movement.md#GetDistanceBetween) | Movement, patrol and teleport within a map | guess | 42 |
| [GetDP](functions-entities.md#GetDP) | Entities: enabling, states, damage | guess | 13 |
| [GetDungeonEnemyCount](functions-tower.md#GetDungeonEnemyCount) | The tower: purchases, forge, dungeon | guess | 2 |
| [GetDungeonEnemyTypeAlias](functions-tower.md#GetDungeonEnemyTypeAlias) | The tower: purchases, forge, dungeon | fact | 4 |
| [GetEvent](functions-trigger.md#GetEvent) | Where the script runs | fact | 54 |
| [GetGlobalBool](functions-variables.md#GetGlobalBool) | Variables: global and story (meta) | fact | 718 |
| [GetGlobalInt](functions-variables.md#GetGlobalInt) | Variables: global and story (meta) | fact | 1475 |
| [GetGlobalString](functions-variables.md#GetGlobalString) | Variables: global and story (meta) | fact | 146 |
| [GetGold](functions-player.md#GetGold) | The Overlord: health, mana, gold, spells | guess | 11 |
| [GetGP](functions-missing.md#GetGP) | Names absent from the tables of the executable | guess | 2 |
| [GetGreenMinionUpgradeLevel](functions-minions.md#GetGreenMinionUpgradeLevel) | Minions | fact | 13 |
| [GetGroup](functions-characters.md#GetGroup) | Characters and groups: modes, behavior, sides | fact | 164 |
| [GetGroupAliveCount](functions-characters.md#GetGroupAliveCount) | Characters and groups: modes, behavior, sides | fact | 89 |
| [GetGroupCharacter](functions-characters.md#GetGroupCharacter) | Characters and groups: modes, behavior, sides | fact | 164 |
| [GetGroupCount](functions-characters.md#GetGroupCount) | Characters and groups: modes, behavior, sides | fact | 164 |
| [GetHitPoints](functions-player.md#GetHitPoints) | The Overlord: health, mana, gold, spells | guess | 461 |
| [GetHP](functions-entities.md#GetHP) | Entities: enabling, states, damage | fact | 94 |
| [GetIsGameMultiplayer](functions-trigger.md#GetIsGameMultiplayer) | Where the script runs | guess | 13 |
| [GetItemMaterial](functions-tower.md#GetItemMaterial) | The tower: purchases, forge, dungeon | fact | 3 |
| [GetLastDamagerAlias](functions-trigger.md#GetLastDamagerAlias) | Where the script runs | guess | 128 |
| [GetLivingMembersInAreaAmount](functions-characters.md#GetLivingMembersInAreaAmount) | Characters and groups: modes, behavior, sides | fact | 12 |
| [GetLockOutGroup](functions-trigger.md#GetLockOutGroup) | Where the script runs | guess | 366 |
| [GetMana](functions-player.md#GetMana) | The Overlord: health, mana, gold, spells | guess | 478 |
| [GetMaxHitPoints](functions-player.md#GetMaxHitPoints) | The Overlord: health, mana, gold, spells | guess | 467 |
| [GetMaxMana](functions-player.md#GetMaxMana) | The Overlord: health, mana, gold, spells | guess | 522 |
| [GetMaxMinions](functions-minions.md#GetMaxMinions) | Minions | guess | 49 |
| [GetMetaBool](functions-variables.md#GetMetaBool) | Variables: global and story (meta) | fact | 595 |
| [GetMetaInt](functions-variables.md#GetMetaInt) | Variables: global and story (meta) | fact | 1132 |
| [GetMinionTowerCount](functions-minions.md#GetMinionTowerCount) | Minions | guess | 6 |
| [GetPlayerIdleTime](functions-player.md#GetPlayerIdleTime) | The Overlord: health, mana, gold, spells | guess | 1 |
| [GetQuestCompleted](functions-quests.md#GetQuestCompleted) | Quests, corruption, achievements | fact | 160 |
| [GetQuestCompletedEvil](functions-quests.md#GetQuestCompletedEvil) | Quests, corruption, achievements | fact | 12 |
| [GetQuestCounter](functions-quests.md#GetQuestCounter) | Quests, corruption, achievements | fact | 20 |
| [GetQuestEnabled](functions-quests.md#GetQuestEnabled) | Quests, corruption, achievements | fact | 131 |
| [GetRandomNumber](functions-time.md#GetRandomNumber) | Timers, time and random numbers | fact | 76 |
| [GetRandomNumberRound](functions-time.md#GetRandomNumberRound) | Timers, time and random numbers | fact | 120 |
| [GetRedMinionUpgradeLevel](functions-minions.md#GetRedMinionUpgradeLevel) | Minions | fact | 13 |
| [GetRedTowerMinionCount](functions-minions.md#GetRedTowerMinionCount) | Minions | guess | 2 |
| [GetSelectedForgeMaterialType](functions-tower.md#GetSelectedForgeMaterialType) | The tower: purchases, forge, dungeon | guess | 1 |
| [GetSelectedWorldStoneDomainIndex](functions-world.md#GetSelectedWorldStoneDomainIndex) | Maps, domains and transitions | guess | 1 |
| [GetSessionTime](functions-time.md#GetSessionTime) | Timers, time and random numbers | guess | 12 |
| [GetState](functions-entities.md#GetState) | Entities: enabling, states, damage | fact | 247 |
| [GetTargetAlias](functions-trigger.md#GetTargetAlias) | Where the script runs | fact | 471 |
| [GetTarGetAlias](functions-missing.md#GetTarGetAlias) | Names absent from the tables of the executable | guess | 1 |
| [GetUserData](functions-entities.md#GetUserData) | Entities: enabling, states, damage | fact | 6 |
| [GetWheelTurnRatio](functions-entities.md#GetWheelTurnRatio) | Entities: enabling, states, damage | fact | 97 |
| [GetWorldTime](functions-time.md#GetWorldTime) | Timers, time and random numbers | guess | 4 |
| [GotoCutSceneEvent](functions-cutscenes.md#GotoCutSceneEvent) | Cutscenes, cameras, control | fact | 135 |
| [HasDamageType](functions-trigger.md#HasDamageType) | Where the script runs | guess | 5 |
| [HideControlsScreen](functions-messages.md#HideControlsScreen) | Lines, messages and the interface | guess | 1 |
| [IgniteExplosiveItem](functions-entities.md#IgniteExplosiveItem) | Entities: enabling, states, damage | guess | 3 |
| [IncreaseGold](functions-player.md#IncreaseGold) | The Overlord: health, mana, gold, spells | guess | 20 |
| [IncreaseHitPoints](functions-player.md#IncreaseHitPoints) | The Overlord: health, mana, gold, spells | guess | 39 |
| [IncreaseMana](functions-player.md#IncreaseMana) | The Overlord: health, mana, gold, spells | guess | 49 |
| [IncreaseMaxHitPoints](functions-player.md#IncreaseMaxHitPoints) | The Overlord: health, mana, gold, spells | guess | 37 |
| [IncreaseMaxMana](functions-player.md#IncreaseMaxMana) | The Overlord: health, mana, gold, spells | guess | 53 |
| [IncreaseMaxMinions](functions-minions.md#IncreaseMaxMinions) | Minions | guess | 56 |
| [IncreaseQuestCounter](functions-quests.md#IncreaseQuestCounter) | Quests, corruption, achievements | fact | 26 |
| [IsAliasValid](functions-entities.md#IsAliasValid) | Entities: enabling, states, damage | guess | 1 |
| [IsAnnouncing](functions-messages.md#IsAnnouncing) | Lines, messages and the interface | guess | 19 |
| [IsBlueMinionsAllowed](functions-minions.md#IsBlueMinionsAllowed) | Minions | fact | 6 |
| [IsDomainUnlocked](functions-world.md#IsDomainUnlocked) | Maps, domains and transitions | fact | 4 |
| [IsDungeonEnemyTypeDefeated](functions-tower.md#IsDungeonEnemyTypeDefeated) | The tower: purchases, forge, dungeon | guess | 4 |
| [IsDungeonEnemyTypeEnabled](functions-tower.md#IsDungeonEnemyTypeEnabled) | The tower: purchases, forge, dungeon | fact | 9 |
| [IsEnabled](functions-entities.md#IsEnabled) | Entities: enabling, states, damage | fact | 17 |
| [IsFullyForged](functions-tower.md#IsFullyForged) | The tower: purchases, forge, dungeon | guess | 3 |
| [IsGreenMinionsAllowed](functions-minions.md#IsGreenMinionsAllowed) | Minions | fact | 5 |
| [IsOverlordGateActivated](functions-world.md#IsOverlordGateActivated) | Maps, domains and transitions | fact | 3 |
| [IsOverlordSkillEnabled](functions-player.md#IsOverlordSkillEnabled) | The Overlord: health, mana, gold, spells | fact | 72 |
| [IsPlayerLockedOnTo](functions-player.md#IsPlayerLockedOnTo) | The Overlord: health, mana, gold, spells | guess | 3 |
| [IsRedMinionsAllowed](functions-minions.md#IsRedMinionsAllowed) | Minions | fact | 13 |
| [IsSelectedWorldStoneIndexMainDomain](functions-world.md#IsSelectedWorldStoneIndexMainDomain) | Maps, domains and transitions | guess | 1 |
| [IsSelectedWorldStoneIndexSubDomain](functions-world.md#IsSelectedWorldStoneIndexSubDomain) | Maps, domains and transitions | guess | 1 |
| [IsTypeAvatar](functions-characters.md#IsTypeAvatar) | Characters and groups: modes, behavior, sides | guess | 2 |
| [IsTypeBlueMinion](functions-characters.md#IsTypeBlueMinion) | Characters and groups: modes, behavior, sides | guess | 1 |
| [IsTypeBrownMinion](functions-characters.md#IsTypeBrownMinion) | Characters and groups: modes, behavior, sides | guess | 1 |
| [IsTypeGreenMinion](functions-characters.md#IsTypeGreenMinion) | Characters and groups: modes, behavior, sides | guess | 1 |
| [IsTypeMinion](functions-characters.md#IsTypeMinion) | Characters and groups: modes, behavior, sides | guess | 27 |
| [IsTypeNPC](functions-characters.md#IsTypeNPC) | Characters and groups: modes, behavior, sides | guess | 3 |
| [IsTypeProjectile](functions-characters.md#IsTypeProjectile) | Characters and groups: modes, behavior, sides | guess | 1 |
| [LoadResourcePack](functions-world.md#LoadResourcePack) | Maps, domains and transitions | fact | 84 |
| [LockGameplay](functions-cutscenes.md#LockGameplay) | Cutscenes, cameras, control | guess | 4 |
| [MakePuppet](functions-characters.md#MakePuppet) | Characters and groups: modes, behavior, sides | guess | 7 |
| [math.cos](functions-lua.md#math.cos) | The Lua standard library | fact | 16 |
| [math.floor](functions-lua.md#math.floor) | The Lua standard library | fact | 25 |
| [math.mod](functions-lua.md#math.mod) | The Lua standard library | fact | 4 |
| [math.random](functions-lua.md#math.random) | The Lua standard library | fact | 10 |
| [math.sin](functions-lua.md#math.sin) | The Lua standard library | fact | 16 |
| [MeltMinions](functions-tower.md#MeltMinions) | The tower: purchases, forge, dungeon | guess | 1 |
| [Morph](functions-spawn.md#Morph) | Spawning, clones, dropped items | guess | 9 |
| [MoveCharacterToEntity](functions-movement.md#MoveCharacterToEntity) | Movement, patrol and teleport within a map | guess | 14 |
| [MoveCharacterToTarget](functions-movement.md#MoveCharacterToTarget) | Movement, patrol and teleport within a map | fact | 1045 |
| [MoveGroupToEntity](functions-movement.md#MoveGroupToEntity) | Movement, patrol and teleport within a map | guess | 37 |
| [MoveGroupToTarget](functions-movement.md#MoveGroupToTarget) | Movement, patrol and teleport within a map | fact | 331 |
| [PatrolCharacterToTarget](functions-movement.md#PatrolCharacterToTarget) | Movement, patrol and teleport within a map | fact | 135 |
| [PatrolGroupToTarget](functions-movement.md#PatrolGroupToTarget) | Movement, patrol and teleport within a map | fact | 90 |
| [PatrolGroupToTArget](functions-missing.md#PatrolGroupToTArget) | Names absent from the tables of the executable | guess | 1 |
| [PlayCharacterMultiMedia](functions-sound.md#PlayCharacterMultiMedia) | Music and sound | guess | 6 |
| [PlaySequence](functions-cutscenes.md#PlaySequence) | Cutscenes, cameras, control | fact | 44 |
| [PlaySong](functions-sound.md#PlaySong) | Music and sound | guess | 178 |
| [PlaySound2D](functions-sound.md#PlaySound2D) | Music and sound | fact | 60 |
| [Print](functions-debug.md#Print) | Debugging | guess | 4302 |
| [QueueMinionMasterText](functions-messages.md#QueueMinionMasterText) | Lines, messages and the interface | guess | 20 |
| [ResetCamera](functions-cutscenes.md#ResetCamera) | Cutscenes, cameras, control | guess | 5 |
| [ResetCameraRail](functions-cutscenes.md#ResetCameraRail) | Cutscenes, cameras, control | guess | 33 |
| [ResetLastAccessSavestone](functions-world.md#ResetLastAccessSavestone) | Maps, domains and transitions | guess | 1 |
| [ResetMinions](functions-minions.md#ResetMinions) | Minions | guess | 75 |
| [ResetPlayerFocus](functions-player.md#ResetPlayerFocus) | The Overlord: health, mana, gold, spells | guess | 2 |
| [ResetPuppet](functions-characters.md#ResetPuppet) | Characters and groups: modes, behavior, sides | guess | 19 |
| [ResetWheel](functions-entities.md#ResetWheel) | Entities: enabling, states, damage | guess | 3 |
| [ReturnBrownMinionsToTower](functions-minions.md#ReturnBrownMinionsToTower) | Minions | guess | 3 |
| [ReturnGreenMinionsToTower](functions-minions.md#ReturnGreenMinionsToTower) | Minions | guess | 3 |
| [ReturnRedMinionsToTower](functions-minions.md#ReturnRedMinionsToTower) | Minions | guess | 3 |
| [ReturnToTower](functions-world.md#ReturnToTower) | Maps, domains and transitions | guess | 16 |
| [SetAllowCallback](functions-player.md#SetAllowCallback) | The Overlord: health, mana, gold, spells | guess | 3 |
| [SetAllowSpawnFlag](functions-player.md#SetAllowSpawnFlag) | The Overlord: health, mana, gold, spells | guess | 14 |
| [SetAllowSweep](functions-player.md#SetAllowSweep) | The Overlord: health, mana, gold, spells | guess | 15 |
| [SetAllowTargetLocking](functions-player.md#SetAllowTargetLocking) | The Overlord: health, mana, gold, spells | guess | 3 |
| [SetAnimationBlockAnimPos](functions-entities.md#SetAnimationBlockAnimPos) | Entities: enabling, states, damage | fact | 126 |
| [SetAnimationBlockAnimTargetPos](functions-entities.md#SetAnimationBlockAnimTargetPos) | Entities: enabling, states, damage | fact | 44 |
| [SetBlueMinionsAllowed](functions-minions.md#SetBlueMinionsAllowed) | Minions | fact | 11 |
| [SetBlueMinionsAllowedTemp](functions-minions.md#SetBlueMinionsAllowedTemp) | Minions | guess | 1 |
| [SetBlueMinionUpgradeLevel](functions-minions.md#SetBlueMinionUpgradeLevel) | Minions | fact | 12 |
| [SetBrownMinionUpgradeLevel](functions-minions.md#SetBrownMinionUpgradeLevel) | Minions | fact | 12 |
| [SetBuyableBought](functions-tower.md#SetBuyableBought) | The tower: purchases, forge, dungeon | fact | 38 |
| [SetBuyableUnlocked](functions-tower.md#SetBuyableUnlocked) | The tower: purchases, forge, dungeon | fact | 62 |
| [SetCamera](functions-cutscenes.md#SetCamera) | Cutscenes, cameras, control | guess | 4 |
| [SetCameraRail](functions-cutscenes.md#SetCameraRail) | Cutscenes, cameras, control | fact | 49 |
| [SetCharacterAppearance](functions-characters.md#SetCharacterAppearance) | Characters and groups: modes, behavior, sides | guess | 15 |
| [SetCharacterCombatMode](functions-characters.md#SetCharacterCombatMode) | Characters and groups: modes, behavior, sides | fact | 75 |
| [SetCharacterContactMode](functions-characters.md#SetCharacterContactMode) | Characters and groups: modes, behavior, sides | fact | 60 |
| [SetCharacterIdleMode](functions-characters.md#SetCharacterIdleMode) | Characters and groups: modes, behavior, sides | fact | 53 |
| [SetCharacterMoveSpeedMul](functions-characters.md#SetCharacterMoveSpeedMul) | Characters and groups: modes, behavior, sides | guess | 7 |
| [SetCharacterWalkAway](functions-characters.md#SetCharacterWalkAway) | Characters and groups: modes, behavior, sides | guess | 7 |
| [SetContactRadius](functions-characters.md#SetContactRadius) | Characters and groups: modes, behavior, sides | guess | 159 |
| [SetControlsEnabled](functions-cutscenes.md#SetControlsEnabled) | Cutscenes, cameras, control | guess | 8 |
| [SetCurrentBanner](functions-tower.md#SetCurrentBanner) | The tower: purchases, forge, dungeon | fact | 10 |
| [SetDomainUnlocked](functions-world.md#SetDomainUnlocked) | Maps, domains and transitions | fact | 28 |
| [SetGlobalBoo\0](functions-missing.md#SetGlobalBoo\0) | Names absent from the tables of the executable | guess | 1 |
| [SetGlobalBool](functions-variables.md#SetGlobalBool) | Variables: global and story (meta) | fact | 882 |
| [SetGlobalInt](functions-variables.md#SetGlobalInt) | Variables: global and story (meta) | fact | 926 |
| [SetGlobalString](functions-variables.md#SetGlobalString) | Variables: global and story (meta) | fact | 162 |
| [SetGreenMinionsAllowed](functions-minions.md#SetGreenMinionsAllowed) | Minions | fact | 10 |
| [SetGreenMinionsAllowedTemp](functions-minions.md#SetGreenMinionsAllowedTemp) | Minions | guess | 1 |
| [SetGreenMinionUpgradeLevel](functions-minions.md#SetGreenMinionUpgradeLevel) | Minions | fact | 12 |
| [SetGroupCombatMode](functions-characters.md#SetGroupCombatMode) | Characters and groups: modes, behavior, sides | guess | 16 |
| [SetGroupContactMode](functions-characters.md#SetGroupContactMode) | Characters and groups: modes, behavior, sides | guess | 33 |
| [SetGroupIdleMode](functions-characters.md#SetGroupIdleMode) | Characters and groups: modes, behavior, sides | guess | 40 |
| [SetHP](functions-entities.md#SetHP) | Entities: enabling, states, damage | fact | 24 |
| [SetMetaBool](functions-variables.md#SetMetaBool) | Variables: global and story (meta) | fact | 451 |
| [SetMetaInt](functions-variables.md#SetMetaInt) | Variables: global and story (meta) | fact | 1137 |
| [SetMinionKnockback](functions-minions.md#SetMinionKnockback) | Minions | guess | 4 |
| [SetOpenWayPointIndex](functions-movement.md#SetOpenWayPointIndex) | Movement, patrol and teleport within a map | fact | 210 |
| [SetOverlordGateActivated](functions-world.md#SetOverlordGateActivated) | Maps, domains and transitions | fact | 34 |
| [SetPlayerFocus](functions-player.md#SetPlayerFocus) | The Overlord: health, mana, gold, spells | guess | 1 |
| [SetQuestCompleted](functions-quests.md#SetQuestCompleted) | Quests, corruption, achievements | fact | 77 |
| [SetQuestCompletedEvil](functions-quests.md#SetQuestCompletedEvil) | Quests, corruption, achievements | fact | 155 |
| [SetQuestCompletedSilent](functions-quests.md#SetQuestCompletedSilent) | Quests, corruption, achievements | fact | 9 |
| [SetQuestEnabled](functions-quests.md#SetQuestEnabled) | Quests, corruption, achievements | fact | 96 |
| [SetRedMinionsAllowed](functions-minions.md#SetRedMinionsAllowed) | Minions | fact | 12 |
| [SetRedMinionsAllowedTemp](functions-minions.md#SetRedMinionsAllowedTemp) | Minions | guess | 2 |
| [SetRedMinionUpgradeLevel](functions-minions.md#SetRedMinionUpgradeLevel) | Minions | fact | 12 |
| [SetReturnToTowerEnabled](functions-world.md#SetReturnToTowerEnabled) | Maps, domains and transitions | guess | 19 |
| [SetRichPresence](functions-messages.md#SetRichPresence) | Lines, messages and the interface | guess | 79 |
| [SetSideRelationship](functions-characters.md#SetSideRelationship) | Characters and groups: modes, behavior, sides | fact | 176 |
| [SetSideRelationShip](functions-missing.md#SetSideRelationShip) | Names absent from the tables of the executable | guess | 4 |
| [SetState](functions-entities.md#SetState) | Entities: enabling, states, damage | fact | 2059 |
| [SetTimerEnabled](functions-time.md#SetTimerEnabled) | Timers, time and random numbers | fact | 1331 |
| [SetTransportableStartWayPoint](functions-movement.md#SetTransportableStartWayPoint) | Movement, patrol and teleport within a map | guess | 10 |
| [SetUserData](functions-entities.md#SetUserData) | Entities: enabling, states, damage | fact | 17 |
| [SetVisionBlockSettings](functions-entities.md#SetVisionBlockSettings) | Entities: enabling, states, damage | guess | 3 |
| [SetWayPointLink](functions-movement.md#SetWayPointLink) | Movement, patrol and teleport within a map | guess | 10 |
| [ShowBuyableInterface](functions-tower.md#ShowBuyableInterface) | The tower: purchases, forge, dungeon | guess | 1 |
| [ShowControlsScreen](functions-messages.md#ShowControlsScreen) | Lines, messages and the interface | guess | 2 |
| [ShowMessage](functions-debug.md#ShowMessage) | Debugging | guess | 391 |
| [ShowMinionMasterText](functions-messages.md#ShowMinionMasterText) | Lines, messages and the interface | fact | 576 |
| [ShowMistressText](functions-messages.md#ShowMistressText) | Lines, messages and the interface | fact | 26 |
| [SpawnCharacterSet](functions-spawn.md#SpawnCharacterSet) | Spawning, clones, dropped items | fact | 716 |
| [SpawnItemObjectSet](functions-spawn.md#SpawnItemObjectSet) | Spawning, clones, dropped items | fact | 15 |
| [SpawnObject](functions-spawn.md#SpawnObject) | Spawning, clones, dropped items | fact | 17 |
| [StartCutScene](functions-cutscenes.md#StartCutScene) | Cutscenes, cameras, control | fact | 273 |
| [StartEndingCredits](functions-cutscenes.md#StartEndingCredits) | Cutscenes, cameras, control | guess | 2 |
| [StartSong](functions-missing.md#StartSong) | Names absent from the tables of the executable | guess | 1 |
| [StopCutScene](functions-cutscenes.md#StopCutScene) | Cutscenes, cameras, control | guess | 62 |
| [StopMoveCharacterToTarget](functions-movement.md#StopMoveCharacterToTarget) | Movement, patrol and teleport within a map | guess | 25 |
| [StopMoveGroupToTarget](functions-movement.md#StopMoveGroupToTarget) | Movement, patrol and teleport within a map | guess | 53 |
| [StopMoveToTarget](functions-missing.md#StopMoveToTarget) | Names absent from the tables of the executable | guess | 4 |
| [StopPatrolGroupToTarget](functions-missing.md#StopPatrolGroupToTarget) | Names absent from the tables of the executable | guess | 2 |
| [StopSong](functions-sound.md#StopSong) | Music and sound | guess | 40 |
| [StopVideo](functions-cutscenes.md#StopVideo) | Cutscenes, cameras, control | guess | 2 |
| [SubDomainPortal](functions-world.md#SubDomainPortal) | Maps, domains and transitions | guess | 7 |
| [table.getn](functions-lua.md#table.getn) | The Lua standard library | fact | 138 |
| [table.insert](functions-lua.md#table.insert) | The Lua standard library | fact | 78 |
| [TeleportCharacterEntity](functions-missing.md#TeleportCharacterEntity) | Names absent from the tables of the executable | guess | 1 |
| [TeleportCharacterToEntity](functions-movement.md#TeleportCharacterToEntity) | Movement, patrol and teleport within a map | fact | 500 |
| [TeleportCharacterToTarget](functions-missing.md#TeleportCharacterToTarget) | Names absent from the tables of the executable | guess | 1 |
| [TeleportEntityToEntity](functions-movement.md#TeleportEntityToEntity) | Movement, patrol and teleport within a map | fact | 124 |
| [TeleportToDomain](functions-world.md#TeleportToDomain) | Maps, domains and transitions | fact | 32 |
| [TeleportToSubDomain](functions-world.md#TeleportToSubDomain) | Maps, domains and transitions | fact | 34 |
| [TeleportToTower](functions-missing.md#TeleportToTower) | Names absent from the tables of the executable | guess | 1 |
| [TerminateActiveAnnouncement](functions-messages.md#TerminateActiveAnnouncement) | Lines, messages and the interface | guess | 7 |
| [TerminateActiveSpeech](functions-messages.md#TerminateActiveSpeech) | Lines, messages and the interface | guess | 3 |
| [ToggleInvulnerability](functions-entities.md#ToggleInvulnerability) | Entities: enabling, states, damage | guess | 149 |
| [ToggleNexusWindow](functions-messages.md#ToggleNexusWindow) | Lines, messages and the interface | guess | 2 |
| [Trigger](functions-entities.md#Trigger) | Entities: enabling, states, damage | guess | 12 |
| [TriggerSkill](functions-characters.md#TriggerSkill) | Characters and groups: modes, behavior, sides | fact | 5 |
| [UnfreezeGame](functions-missing.md#UnfreezeGame) | Names absent from the tables of the executable | guess | 2 |
| [UnlockGameplay](functions-cutscenes.md#UnlockGameplay) | Cutscenes, cameras, control | guess | 9 |
| [WhirlwindMoveTo](functions-movement.md#WhirlwindMoveTo) | Movement, patrol and teleport within a map | guess | 1 |
