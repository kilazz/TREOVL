# Names the engine registers and no script calls

The 107 names of functions in the name tables of `Overlord.exe` that no script of the installation calls, each with what its name suggests: a guess by the name alone.

The names of the functions that scripts call lie in `Overlord.exe` (the file was only read) as plain strings in two places, one name after another. A table here means the part of such a run of strings from the first to the last name that scripts use: everything between two used names belongs to the same table. Constants (names in capitals with underscores) stand in the tables together with the functions.

Below are the function names from the tables that no script of the installation calls. What such a function does cannot be checked: the column holds only what its name suggests. Every note is a guess.

## Table 1: offsets 0x56d4e0 to 0x56d664

Names in the table: 25. Names of functions: 25, of which the scripts call 20 and do not call 5. Constants (a name in capitals): 0.

| name | what the name suggests (a guess) |
|---|---|
| `SetGlobalFloat` | suggests setting a global float by its name |
| `GetGlobalFloat` | suggests reading a global float |
| `ShowLayer` | suggests showing a layer (a group of objects) of the map |
| `HideLayer` | suggests hiding a layer (a group of objects) of the map |
| `Chat` | suggests printing a line to the chat |

Beyond the edge of a table, in the same run of strings, stand names that also look like functions. No used name follows them, so it is not proven that they belong to the table:

- `SetEnabled`: suggests enabling or disabling an entity in one call with a flag

## Table 2: offsets 0x5cbb58 to 0x5cdb9c

Names in the table: 381. Names of functions: 326, of which the scripts call 224 and do not call 102. Constants (a name in capitals): 55.

| name | what the name suggests (a guess) |
|---|---|
| `OpenDoor` | suggests opening a door |
| `CloseDoor` | suggests closing a door |
| `GetRedWheelSpokeCount` | suggests the number of spokes of the red wheel |
| `DropObject` | suggests dropping an object (`Drop` stands nearby) |
| `GetTypeDP` | suggests a number tied to damage, by type (`GetDP` stands nearby) |
| `IsSpawnOf` | suggests checking whether an entity was spawned by the given spawner |
| `MoveCharacter` | suggests moving a character |
| `SetCharacterHome` | suggests setting a home point of a character |
| `SetGroupHome` | suggests setting a home point of a group |
| `SetOverlordHealthTimer` | suggests a health timer of the Overlord |
| `GetAttacherAlias` | suggests the script name of the one that attached to the entity |
| `GetDetacherAlias` | suggests the script name of the one that detached |
| `GetAttacherIndex` | suggests the index of the one that attached |
| `GetDetacherIndex` | suggests the index of the one that detached |
| `SetMapState` | suggests enabling a map state (item 35) |
| `SetMetaString` | suggests setting a story string by its name |
| `GetMetaString` | suggests reading a story string |
| `ShowDungeonInterface` | suggests opening the screen of the tower dungeon |
| `ShowEndDemoInterface` | suggests showing the end screen of the demo |
| `GetReputation` | suggests the player's reputation |
| `IncreaseReputation` | suggests changing the player's reputation |
| `UpgradeBrownMinions` | suggests upgrading the brown minions |
| `UpgradeRedMinions` | suggests upgrading the red minions |
| `UpgradeGreenMinions` | suggests upgrading the green minions |
| `UpgradeBlueMinions` | suggests upgrading the blue minions |
| `UpgradeDurium` | suggests unlocking Durium |
| `ExitDemo` | suggests leaving the demo |
| `UpgradeArcanium` | suggests unlocking Arcanium |
| `IsDuriumUpgraded` | suggests whether Durium is unlocked |
| `IsArcaniumUpgraded` | suggests whether Arcanium is unlocked |
| `IsRedMinionsAllowedTemp` | suggests whether the red minions are unlocked for a time |
| `IsGreenMinionsAllowedTemp` | suggests whether the green minions are unlocked for a time |
| `IsBlueMinionsAllowedTemp` | suggests whether the blue minions are unlocked for a time |
| `IsTowerRoomsOpen` | suggests whether the rooms of the tower are open |
| `SetTowerRoomsOpen` | suggests opening or closing the rooms of the tower |
| `IsTeleportationGateEnabled` | suggests whether the teleportation gate is enabled |
| `SetTeleportationGateEnabled` | suggests enabling or disabling the teleportation gate |
| `IsDungeonLocked` | suggests whether the dungeon is locked |
| `SetDungeonLocked` | suggests locking or unlocking the dungeon |
| `IsReturnToTowerEnabled` | suggests whether the return to the tower is allowed (pair of `SetReturnToTowerEnabled`) |
| `IsGoodMistressJoined` | suggests whether the good mistress has come to the tower |
| `SetGoodMistressJoined` | suggests marking that the good mistress is in the tower |
| `IsDarkMistressJoined` | suggests whether the dark mistress has come to the tower |
| `SetDarkMistressJoined` | suggests marking that the dark mistress is in the tower |
| `GetFireMagicObjectCount` | suggests the number of collected fire magic objects |
| `IncreaseFireMagicObjectCount` | suggests adding a fire magic object |
| `GetMindMagicObjectCount` | suggests the number of collected mind magic objects |
| `IncreaseMindMagicObjectCount` | suggests adding a mind magic object |
| `GetMinionMagicObjectCount` | suggests the number of collected minion magic objects |
| `IncreaseMinionMagicObjectCount` | suggests adding a minion magic object |
| `GetShieldMagicObjectCount` | suggests the number of collected shield magic objects |
| `IncreaseShieldMagicObjectCount` | suggests adding a shield magic object |
| `AddTowerObjectToTowerList` | suggests adding a tower object to the tower list |
| `DumpActiveCorruptionTitles` | suggests printing the corruption titles earned |
| `IsTypeExplosive` | suggests whether this is an explosive item |
| `IsTypeCharacter` | suggests whether this is a character |
| `IsTypeRedMinion` | suggests whether this is a red minion |
| `MoveCamera` | suggests moving the camera |
| `StopSequence` | suggests stopping a camera sequence (pair of `PlaySequence`) |
| `GetTreasureGold` | suggests the gold in a treasure |
| `IsInGroup` | suggests whether a character is in a group |
| `SelectControlMode` | suggests choosing a control mode |
| `DI` | suggests a debug command; the name does not say what the abbreviation means |
| `DIINFO` | suggests a debug command with information; the name does not say what the abbreviation means |
| `GetGreenTowerMinionCount` | suggests the stock of green minions in the tower |
| `ReturnBlueMinionsToTower` | suggests returning the blue minions to the tower |
| `IncreaseHealth` | suggests adding health |
| `GetOpenWayPointIndex` | suggests the index of the open link of a waypoint (pair of `SetOpenWayPointIndex`) |
| `GetContactMode` | suggests the contact mode of a character |
| `SpawnDungeonCharacter` | suggests spawning a dungeon character |
| `ShowPlayerMessage` | suggests showing a message to the player |
| `ConcealFrozenCharacters` | suggests hiding frozen characters for the time of a cutscene |
| `SendCharacterCommand` | suggests sending a command to a character (the table holds the constant `CHARACTER_COMMAND_SLEEP`) |
| `GetPlayerScore` | suggests the player's score (pair of `ChangePlayerScore`) |
| `GetNumTimesPlayerKilledCreature` | suggests how many times the player killed a creature of the given kind |
| `GetPlayerTowerObjectCounter` | suggests the player's counter of tower objects |
| `ChangePlayerTowerObjectCounter` | suggests changing the player's counter of tower objects |
| `GetSelectedForgeBrownMinions` | suggests how many brown minions are selected in the forge |
| `GetSelectedForgeRedMinions` | suggests how many red minions are selected in the forge |
| `GetSelectedForgeGreenMinions` | suggests how many green minions are selected in the forge |
| `GetSelectedForgeBlueMinions` | suggests how many blue minions are selected in the forge |
| `GetSelectedForgeItemType` | suggests the kind of item selected in the forge |
| `ActivateTowerBlockInterface` | suggests opening the interface of a tower block |
| `RecoverEntities` | suggests restoring entities |
| `KillTTY` | suggests closing the debug output |
| `SetCorruptionOverride` | suggests forcing the corruption to a value |
| `SetQuestDisabled` | suggests withdrawing a quest (pair of `SetQuestEnabled`) |
| `SetQuestCompletedEvilSilent` | suggests completing a quest the evil way without a message |
| `SetQuestFailed` | suggests failing a quest |
| `GetQuestFailed` | suggests whether a quest is failed |
| `GetBuyableBought` | suggests whether a tower purchase is bought (pair of `SetBuyableBought`) |
| `SetMuteCharacterAnnouncements` | suggests muting the lines of one character |
| `SetMuteAnnouncements` | suggests muting the lines |
| `IsPlayerTargetLocking` | suggests whether the player holds a target lock |
| `IsCharacterBurning` | suggests whether a character is burning |
| `AddItemAsForgePlan` | suggests adding an item as a forge plan |
| `SelectMinionType` | suggests choosing a kind of minions |
| `GetControlScheme` | suggests the control scheme (the table holds the constants `INPUTCONTROL_MOUSEKEYB`, `INPUTCONTROL_GAMEPAD`) |
| `GetPlatform` | suggests the platform (the table holds the constants `PLATFORM_PC`, `PLATFORM_X360`) |
| `GetSelectedWorldStoneSubDomainIndex` | suggests the index of the sub-map selected at the tower heart |
| `GetImbuedMinions` | suggests the minions put into an item while forging |
| `GetSessionDurationTime` | suggests the duration of the game session |

| constant | reads in the scripts |
|---|---|
| `E_PI` | 19 |
| `MISTRESS_ROSE` | 12 |
| `MISTRESS_VELVET` | 10 |
| `CHARACTER_EVENT_COLLIDE` | 1 |
| `CHARACTER_EVENT_SELFDESTRUCT` | 1 |
| `CHARACTER_EVENT_HURTREACTION` | 0 |
| `CHARACTER_EVENT_ANNOUNCED` | 0 |
| `CHARACTER_EVENT_HIBERNATED` | 7 |
| `CHARACTER_EVENT_CHARGE_BEHAVIOR_STARTED` | 3 |
| `CHARACTER_EVENT_CHARGE_BEHAVIOR_STOPPED` | 1 |
| `CHARACTER_EVENT_ATTACK_MOVE_BEHAVIOR_ACTIVATE` | 3 |
| `CHARACTER_EVENT_ATTACK_MOVE_BEHAVIOR_DEACTIVATE` | 2 |
| `CHARACTER_EVENT_SHOCK_WAVE_BEHAVIOR_ACTIVATE` | 1 |
| `CHARACTER_EVENT_SHOCK_WAVE_BEHAVIOR_DEACTIVATE` | 2 |
| `CHARACTER_EVENT_WHIRLWIND_MOVE_BEHAVIOR_ACTIVATE` | 1 |
| `CHARACTER_EVENT_WHIRLWIND_MOVE_BEHAVIOR_DEACTIVATE` | 1 |
| `CHARACTER_EVENT_TARGETLOCK_ACQUIRED` | 1 |
| `CHARACTER_EVENT_TARGETLOCK_RELEASED` | 0 |
| `CHARACTER_EVENT_CONTACTMODE_CHANGED_TOENEMY` | 19 |
| `CHARACTER_EVENT_CONTACTMODE_CHANGED_TONOCONTACT` | 1 |
| `CHARACTER_EVENT_CONTACTMODE_CHANGED_TOFRIENDLY` | 1 |
| `CHARACTER_EVENT_IS_HAPPY_SLAPPED` | 2 |
| `CHARACTER_EVENT_SHAKE_SKILL_INITIALIZE` | 1 |
| `CHARACTER_EVENT_SHAKE_SKILL_FINALIZE` | 1 |
| `CHARACTER_EVENT_STARTED_BURNING` | 0 |
| `CHARACTER_EVENT_STOPPED_BURNING` | 0 |
| `CHARACTER_EVENT_ANIMATION_BEHAVIOR_ACTIVATE` | 0 |
| `CHARACTER_EVENT_ANIMATION_BEHAVIOR_DEACTIVATE` | 0 |
| `PLAYER_TARGETLOCK_ENGAGED` | 1 |
| `PLAYER_TARGETLOCK_DISENGAGED` | 1 |
| `DAMAGE_TYPE_PHYSICAL` | 0 |
| `DAMAGE_TYPE_FIRE` | 1 |
| `DAMAGE_TYPE_COLD` | 0 |
| `DAMAGE_TYPE_LIGHTNING` | 0 |
| `DAMAGE_TYPE_EXPLOSIVE` | 4 |
| `DAMAGE_TYPE_MAGIC` | 0 |
| `DAMAGE_TYPE_POISON` | 0 |
| `MINION_BROWN` | 7 |
| `MINION_RED` | 1 |
| `MINION_GREEN` | 1 |
| `MINION_BLUE` | 1 |
| `MINION_ALL` | 3 |
| `ITEM_TYPE_SHIELD` | 0 |
| `ITEM_TYPE_WEAPON` | 1 |
| `ITEM_TYPE_ARMOR` | 1 |
| `ITEM_TYPE_HELMET` | 1 |
| `ITEM_MATERIAL_ARCANIUM` | 3 |
| `ITEM_MATERIAL_DURIUM` | 3 |
| `ITEM_MATERIAL_STEEL` | 3 |
| `ITEM_MATERIAL_UNKNOWN` | 0 |
| `CHARACTER_COMMAND_SLEEP` | 0 |
| `INPUTCONTROL_MOUSEKEYB` | 0 |
| `INPUTCONTROL_GAMEPAD` | 0 |
| `PLATFORM_X360` | 0 |
| `PLATFORM_PC` | 0 |

Beyond the edge of a table, in the same run of strings, stand names that also look like functions. No used name follows them, so it is not proven that they belong to the table:

- `TerminateBehavior`: suggests breaking off a character's behavior
- `IncAttachLock`: suggests raising a counter that forbids attaching
- `DecAttachLock`: suggests lowering a counter that forbids attaching
- `CharacterUsesItem`: suggests whether a character uses an item
- `GetDifficultyLevel`: suggests the difficulty level
- `GetCurrentBehaviorAlias`: suggests the name of the current behavior of a character
- `GetCurrentBehaviorType`: suggests the kind of the current behavior of a character
- `SetOrientation`: suggests turning an entity
- `SetPosition`: suggests placing an entity at a point by coordinates
- `GetPositionX`: suggests the x coordinate of an entity
- `GetPositionY`: suggests the y coordinate of an entity
- `GetPositionZ`: suggests the z coordinate of an entity
- `GetForgedPlanCount`: suggests the number of forged plans

## Names the scripts call that stand in no table

The reverse list: scripts call these names (the number of calls in brackets), but they are not in the tables. They are taken apart on the page [Names absent from the tables of the executable](functions-missing.md).

`AnnounceByID` (1), `FadeIn` (4), `FadeOut` (4), `FreezeGame` (1), `GetGP` (2), `GetTarGetAlias` (1), `PatrolGroupToTArget` (1), `SetGlobalBoo\0` (1), `SetSideRelationShip` (4), `StartSong` (1), `StopMoveToTarget` (4), `StopPatrolGroupToTarget` (2), `TeleportCharacterEntity` (1), `TeleportCharacterToTarget` (1), `TeleportToTower` (1), `UnfreezeGame` (2).
