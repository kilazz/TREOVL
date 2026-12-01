# How a script runs

Where the Lua scripts of the game lie, which records of a map start them, the scripts of the templates, and what a script can ask of the place it runs in.

A script is one Lua chunk without parameters and without functions of its own. It does not choose when to run: the record it lies in, or whose hook it hangs on, starts it. Below are all the ways the files show. The numbers are over the whole installation.

A fact here is where a chunk lies and which record refers to it. The meaning of a slot (entering a zone, a death, a timer tick) is a guess: it is inferred from the owner's template, from the functions the scripts of that slot call, and from the trigger names in `Overlord.exe` (`OnTick`, `OnEnable`, `OnDisable`, `OnEnter`, `OnLeave`, `OnSpawned`, `OnKilled`, `OnKill`, `OnDamage`, `OnDamageFailed`, `OnHeal`, `OnEvent`, `OnPickUp`, `OnPutDown`, `OnCommit`, `OnTurnsCompleted`, `OnPositionChanged`, `OnAbsorb`, `OnActivate`, `OnSpeech`, `OnStart`, `OnFinish`, `OnEnd`). Which name belongs to which slot number, the files do not say.

## Where the scripts lie

| place | chunks | of them with no call |
|---|---|---|
| map scripts (item 25) | 4890 | 102 |
| scripts of the map itself (items 33, 36, 45, 122, 123, 127) | 96 | 14 |
| cutscene events | 1210 | 24 |
| pack templates | 1101 | 95 |
| tower purchases | 90 | 0 |
| debug commands | 62 | 0 |
| quests | 28 | 1 |

The scripts of the map itself by item of the main list: item 33 29, item 36 36, item 45 6, item 122 2, item 123 3, item 127 20. Which event starts each of them, the files do not say. By content: item 33 prints `PRELOAD`, item 36 prints `POST-LOAD` and reads the story variables to set up the map (no script of the installation calls `SetMapState`), item 45 consists of `LoadResourcePack` calls, item 127 most often starts the opening cutscene (guess: 33 runs before the map loads, 36 after it, 45 loads extra packs, 127 runs on the first entry). In gate 9 (2026-11-21) lines the tool added to item 36 of the Tower ran when the Tower loaded from a save; when the other items run is not known.

## Hooks: which record of a map starts a script

A hook is a record of class (156,0,0,4) with the id of a script of item 25 of the same map. The owner of a hook is the record it stands inside; the slot is the path of fields from the owner to the hook.

| item | owner | slot | hooks | maps | scripts | frequent templates | what the slot means |
|---|---|---|---|---|---|---|---|
| 21 | speech of an entity | 20/24/22 | 156 | 13 | 125 |  | the line ended (guess: three slots of a line, in the exe `OnStart`, `OnFinish`, `OnSpeech`) |
| 21 | speech of an entity | 20/24/20 | 26 | 5 | 11 |  | the line started (guess) |
| 21 | speech of an entity | 20/24/21 | 1 | 1 | 1 |  |  |
| 21 | entity: logic | 68/31 | 1 | 1 | 1 |  |  |
| 21 | entity: logic | 68/30 | 1 | 1 | 1 |  |  |
| 21 | entity: object | 71/30 | 1473 | 34 | 1210 | Area Trigger 1302, Transition Area Marker 70, Brown Wheel - Small 29 | on an Area Trigger, entering the zone: the scripts of the slot take the one who entered through `GetTargetAlias` (135 calls); on wheels, the turns are completed (guess) |
| 21 | entity: object | 75/40 | 636 | 31 | 203 | Character Spawner 615, Item Spawner 21 | the spawner spawned a character: `GetTargetAlias` in these scripts (203 calls) gives the name of the one spawned (guess) |
| 21 | entity: object | 71/31 | 209 | 31 | 182 | Area Trigger 152, Brown Wheel - Medium  23, Brown Wheel - Small 15 | on an Area Trigger, leaving the zone; on wheels, the position changed (guess) |
| 21 | entity: object | 81/30 | 183 | 14 | 40 | Character Spawner 183 | second hook block of the character spawner; meaning not known |
| 21 | entity: object | 75/41 | 82 | 13 | 48 | Character Spawner 61, Poison Plant - Absorbable 8, Poison Poppy - Absorbable 7 | the one the spawner spawned is killed (guess by the order of the names `OnSpawned`, `OnKilled` in the exe) |
| 21 | entity: object | 80/30 | 64 | 1 | 1 | Item Spawner 64 |  |
| 21 | entity: object | 75/42 | 45 | 10 | 26 | Poison Plant - Absorbable 18, Item Spawner 8, Absorbable Fire - Broken storagerack 8 | absorbing or picking up (guess: Absorbable templates) |
| 21 | entity: object | 81/31 | 27 | 3 | 3 | Character Spawner 27 |  |
| 21 | entity: object | 61/31 | 8 | 3 | 8 | Tower Heart - Interface Object 3, Banner Rack 2, Dungeon Interface Object 2 |  |
| 21 | entity: object | 61/30 | 6 | 3 | 6 | Banner Rack 2, Tower Heart - Interface Object 2, Dungeon Interface Object 1 |  |
| 21 | entity: object | 72/10/30 | 4 | 1 | 4 | Brown Wheel - Medium  3, Brown Wheel - Small 1 |  |
| 21 | entity: object | 61/32 | 4 | 3 | 4 | Banner Rack 1, Tower Heart - Interface Object 1, Dungeon Interface Object 1 |  |
| 21 | entity: object | 61/33 | 4 | 3 | 4 | Banner Rack 1, Tower Heart - Interface Object 1, Dungeon Interface Object 1 |  |
| 21 | entity: object | 30/31 | 3 | 1 | 3 | Wheat 3 |  |
| 21 | entity: object | 30/30 | 2 | 2 | 2 | Tree Sacred 1, Wheat 1 |  |
| 21 | entity: object | 63/32 | 1 | 1 | 1 | Transportable Magnet Marker 1 |  |
| 21 | entity: object | 51/30 | 1 | 1 | 1 | Minion Gate Brown 1 |  |
| 21 | entity: object | 61/34 | 1 | 1 | 1 | Tower Heart - Interface Object 1 |  |
| 21 | entity: prop | 61/60/30 | 392 | 16 | 121 | Jar - Custom Spree House 116, Toadstool - Large Patch 44, FoodBasket (RATSPAWNER) 27 | the item is destroyed: the same block of health triggers as on characters (guess) |
| 21 | entity: prop | 62/32 | 99 | 24 | 90 | Loose Spoke - Medium 10, Gold Cart - Transportable 9, Small Bag of Gold (+500) 7 | a carried item is delivered: templates Loose Spoke, Gold Cart, gold sack; in the exe `OnPickUp`, `OnPutDown`, `OnCommit` (guess) |
| 21 | entity: prop | 66/30 | 60 | 7 | 47 | Sewer Pushable 20, Tomb_Push 17, Stone - 5/5,Auto-Pushable 15 | a pushed item: in the exe `OnStartCommitting`, `OnCommit`, `OnEndReached`, `OnStartReached` (guess: slots 30–33 in this order) |
| 21 | entity: prop | 62/30 | 29 | 18 | 27 | Blue Minion Hive 4, Tower Heart 3, Green Minion Hive 2 | a carried item is picked up (guess) |
| 21 | entity: prop | 66/31 | 21 | 3 | 21 | Tomb_Push 17, Ancient Ruin Pillar - 10/10, Pushable 2, Stone - 5/5,Auto-Pushable 1 |  |
| 21 | entity: prop | 60/40 | 16 | 5 | 14 | Fire Lever 8, Beer Lever NEW 6, Crude Switch [Swapable Placeholder] 2 | a lever or switch fired; in the exe, `OnActivate` (guess) |
| 21 | entity: prop | 66/32 | 11 | 4 | 6 | Elf Pushable 5/5, Straight 4, Stone - 5/5,Auto-Pushable 3, Stone - 5/5,Auto-Pushable no rope 2 |  |
| 21 | entity: prop | 62/31 | 9 | 7 | 9 | Tower Heart 3, Blue Minion Hive 2, Food Supply 1 | a carried item is put down (guess) |
| 21 | entity: prop | 61/60/34 | 8 | 1 | 1 | Blowupable Bone Barrier 8 |  |
| 21 | entity: prop | 61/60/31 | 5 | 4 | 5 | Corrupted Root Node 2, Breakable big - xtra strong (gold mine) 1, Breakable Barrier Big 1 | the item took damage (guess) |
| 21 | entity: prop | 61/10/30 | 1 | 1 | 1 | Tower Heart 1 |  |
| 21 | entity: prop | 62/10/30 | 1 | 1 | 1 | Ancient Ruin Pillar - 5/5, Pushable 1 |  |
| 21 | entity: prop | 62/10/31 | 1 | 1 | 1 | Ancient Ruin Pillar - 5/5, Pushable 1 |  |
| 21 | entity: prop | 66/33 | 1 | 1 | 1 | Stone - 5/5,Auto-Pushable 1 |  |
| 21 | entity: spawner | 48/60/30 | 755 | 29 | 213 | Halfling Swordman 154, Dwarf Miner 95, Peasant 60 | the character is killed: block 48/60 holds the health triggers, in the exe in the order `OnKill`, `OnDamage`, `OnDamageFailed`, `OnHeal` (guess; the scripts of the slot call `GetLastDamagerAlias`) |
| 21 | entity: spawner | 48/60/31 | 248 | 15 | 60 | Peasant 66, TownFolk Male 53, Female_Unarmed 12 | the character took damage: the scripts of the slot call `GetDamagerAlias` (16 calls) (guess) |
| 21 | entity: spawner | 56/30 | 47 | 11 | 33 | Servant GirlHR - Tower 10, Virgin 9, Peasant 9 | character event: the scripts of the slot compare `GetEvent()` with the constants `CHARACTER_EVENT_*` (42 calls); in the exe, `OnEvent` (guess) |
| 21 | entity: spawner | 48/60/34 | 10 | 2 | 3 | Ghost Elf 8, Peasant_HR_BALD 1, Peasant_HR_HAT 1 | fifth slot of the health block; in the exe `By-pass Immunities Script Override` follows `OnHeal` (guess) |
| 21 | entity: spawner | 48/60/33 | 2 | 2 | 2 | Rock Giant Boss 1, Wizard Main State 2 1 | the character is healed (guess by the order of the names) |
| 21 | entity: structure | 120/60/30 | 14 | 5 | 14 | Oneway - Ruins Wall 02 [Damage Block] 5, Bomb Door 4, DoorSmashable 2 |  |
| 21 | entity: structure | 111/20/30 | 9 | 5 | 9 | Dungeon_Door MIR (DAMAGE) 3, Animated farm 2, DHH_OutWall_Entrance 2 |  |
| 21 | entity: structure | 72/32 | 5 | 3 | 4 | Sub Domain Gate 3, Overlord Gate Platform 2 |  |
| 21 | entity: structure | 71/31 | 4 | 2 | 4 | Forge Interface [Tower Block] 2, Dwarf Surface One Way 1, Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/32 | 4 | 3 | 4 | Dwarf Surface One Way 2, HH One Way 1, Forge Interface [Tower Block] 1 |  |
| 21 | entity: structure | 110/20/31 | 4 | 1 | 4 | DFWall_Gate_State 4 |  |
| 21 | entity: structure | 71/38 | 4 | 1 | 4 | Forge Smelters [Forge Block] 4 |  |
| 21 | entity: structure | 113/20/30 | 3 | 2 | 3 | Animated farm 2, Bomb Door 1 |  |
| 21 | entity: structure | 112/20/30 | 3 | 2 | 3 | Oneway - Ruins Wall 02 [Damage Block] 2, Bomb Door 1 |  |
| 21 | entity: structure | 110/20/30 | 3 | 2 | 3 | DHH_OutWall_Entrance 2, LV_Doorway (STATE) 1 |  |
| 21 | entity: structure | 120/60/31 | 2 | 2 | 2 | D_Tree 1, DoorSmashable 1 |  |
| 21 | entity: structure | 71/33 | 2 | 1 | 2 | Forge Interface [Tower Block] 1, Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 70/34 | 2 | 1 | 2 | Armory_Interface 2 |  |
| 21 | entity: structure | 70/35 | 2 | 1 | 2 | Armory_Interface 2 |  |
| 21 | entity: structure | 70/30 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 70/31 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 70/32 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 70/33 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 70/36 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 70/37 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 70/38 | 1 | 1 | 1 | Armory_Interface 1 |  |
| 21 | entity: structure | 71/35 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/37 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/39 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/40 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/41 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/42 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: structure | 71/43 | 1 | 1 | 1 | Forge Smelters [Forge Block] 1 |  |
| 21 | entity: no family | 75/40 | 5 | 3 | 5 |  |  |
| 21 | entity: no family | 48/60/30 | 5 | 3 | 5 |  |  |
| 21 | entity: no family | 71/30 | 4 | 4 | 4 |  |  |
| 21 | entity: no family | 48/60/31 | 1 | 1 | 1 |  |  |
| 21 | entity: no family | 75/41 | 1 | 1 | 1 |  |  |
| 21 | entity: no family | 81/30 | 1 | 1 | 1 |  |  |
| 30 | timer | 23/30 | 886 | 35 | 785 |  | timer tick; in the exe `OnTick` stands near the names of script control (guess) |
| 31 | start state | 35/30 | 1 | 1 | 1 |  | the state is enabled, `OnEnable` (guess) |
| 100 | unit of a spawn group | 26/30 | 165 | 8 | 21 |  | a unit of the group is killed: five slots 30–34 of the same form as the health block (guess) |
| 100 | unit of a spawn group | 26/31 | 3 | 1 | 2 |  |  |
| 100 | unit of a spawn group | 27/30 | 2 | 1 | 2 |  |  |
| 100 | unit of a spawn group | 26/33 | 2 | 2 | 2 |  |  |
| 103 | camera sequence | 31/31 | 37 | 10 | 31 |  | the sequence ended (guess; in the exe `OnStart`, `OnFinish`) |
| 103 | camera sequence | 31/30 | 1 | 1 | 1 |  | the sequence started (guess) |
| 120 | cutscene body or track | 40/33 | 350 | 27 | 325 |  | the cutscene ends: 350 hooks, almost each with its own script like `..._off`, `..._END` (guess) |
| 120 | cutscene body or track | 40/30 | 203 | 28 | 36 |  | the player skips the cutscene: 203 hooks on 36 scripts like `_CS_stop`, `CS_Skip` (guess) |
| 120 | cutscene body or track | 32/30 | 83 | 7 | 14 |  | track hook; meaning not known |
| 120 | cutscene body or track | 40/32 | 83 | 15 | 77 |  | the cutscene starts (guess) |
| 120 | cutscene body or track | 31/32 | 17 | 4 | 11 |  |  |
| 120 | cutscene body or track | 40/31 | 15 | 3 | 3 |  | the cutscene stops (guess) |
| 120 | cutscene body or track | 31/30 | 5 | 3 | 5 |  |  |
| 120 | cutscene body or track | 31/33 | 3 | 1 | 3 |  |  |
| 120 | cutscene body or track | 31/35 | 3 | 1 | 2 |  |  |
| 120 | cutscene body or track | 31/31 | 2 | 2 | 2 |  |  |
| 120 | cutscene body or track | 31/45 | 2 | 1 | 1 |  |  |
| 120 | cutscene body or track | 31/47 | 2 | 1 | 1 |  |  |

Scripts of item 25 with code: 4890 names by map; 3749 stand on a hook at least, 1141 on none. A script with no hook on a record of the map is started another way: a start by a timer of another script is already counted in the table, the rest is the game's code and the editor (guess: some of these scripts are not used at all; `NOTUSED` occurs in their names).

## Scripts in the templates of packs

The chunk lies right in the template record and runs for each entity of that template; `GetAlias()` in it gives the name of that entity.

| family | field | chunks | empty | frequent calls | what the field means |
|---|---|---|---|---|---|
| prop | 200/13 | 694 | 0 | `Drop` 1399, `GetAlias` 862, `Collapse` 650, `Print` 552 | the item is destroyed: the scripts drop loot (`Drop`) and replace the model with debris (`Collapse`); in the exe, `Global Script OnKill` (guess) |
| spawner | 115/13 | 147 | 24 | `Print` 174, `Drop` 155, `SetQuestCompletedEvil` 120, `GetAlias` 118 | the character is killed: the scripts check `GetGroup(GetLastDamagerAlias())`, drop loot, count kills (guess) |
| prop | 94 | 81 | 7 | `Print` 388, `GetAlias` 385, `GetLockOutGroup` 366, `table.getn` 116 | the item is picked up or delivered: upgrades and bonuses, which take the one who picked it up through `GetLockOutGroup(GetAlias())` (guess) |
| spawner | 115/14 | 57 | 39 | `Print` 25, `GetAlias` 23, `GetHP` 13, `GetDP` 5 | the character took damage: the scripts read `GetHP`, `GetDP` (guess) |
| structure | 200/14 | 24 | 0 | `SetState` 34, `Print` 26, `GetHP` 22, `GetAlias` 20 | the block took damage: the scripts read `GetHP` and change the state (guess) |
| structure | 74 | 24 | 0 | `SetState` 30, `GetAlias` 24, `GetAnimationBlockAnimPos` 24, `Print` 19 | the animation position of the block changed: the scripts read `GetAnimationBlockAnimPos` and set the state; in the exe, `Global Script Changed`, `OnAnimationAtStart`, `OnAnimationAtEnd` (guess) |
| structure | 200/13 | 22 | 15 | `GetAlias` 7, `SetState` 7, `Print` 7 | the block is destroyed (guess) |
| prop | 200 | 13 | 1 | `SetState` 31, `Print` 19, `GetAlias` 12, `GetState` 12 | the state of the item changed: `Global Script OnSetState` (guess) |
| prop | 92 | 10 | 0 | `table.getn` 20, `GetAlias` 10, `GetGlobalBool` 10, `SetGlobalBool` 10 | second script of a pickup item: prints a queue of advisor lines; meaning of the field not known |
| object | 82 | 7 | 4 | `Print` 3 |  |
| item | 39 | 5 | 0 | `SetMetaBool` 24, `AwardAchievementToPlayer` 20, `GetMetaInt` 10, `Print` 9 | the item is picked up: `OnItemPickup` (guess) |
| object | 86 | 4 | 0 | `Collapse` 4, `GetAlias` 4 |  |
| prop | 200/14 | 3 | 2 | `GetAlias` 8, `Print` 6, `HasDamageType` 3, `GetState` 2 | the item took damage: `Global Script OnDamage` (guess) |
| structure | 101/20 | 2 | 1 | `Print` 1 |  |
| prop | 103 | 1 | 0 | `GetAlias` 1, `Print` 1, `Drop` 1 |  |
| structure | 100/20 | 1 | 0 | `Print` 1 |  |
| structure | 102/20 | 1 | 0 | `Print` 1 |  |
| structure | 103/20 | 1 | 0 | `Print` 1 |  |
| structure | 103/24 | 1 | 0 | `SetState` 1, `GetAlias` 1 |  |
| structure | 104/24 | 1 | 0 | `SetState` 1, `GetAlias` 1 |  |
| prop | 200/19 | 1 | 1 |  |  |
| prop | 200/22 | 1 | 1 |  |  |

## What a script can ask of the place it runs in

How many times a function is called and where the calling scripts stand. This shows in which slot the function makes sense.

- `GetAlias`: template prop, field 200/13 862; template prop, field 94 385; template spawner, field 115/13 118; map script: spawner 48/60/31 31; map script: script on no hook 26; template structure, field 74 24; template spawner, field 115/14 23; map script: object 81/30 22.
- `GetTargetAlias`: map script: object 75/40 203; map script: object 71/30 135; map script: script on no hook 109; map script: object 71/31 16; map script:  75/40 5; map script: object 81/30 3; map script: structure 72/32 3; map script: spawn group 26/33 2.
- `GetDamagerAlias`: map script: spawner 48/60/31 16; map script: script on no hook 2; map script: spawn group 26/31 1; map script:  48/60/31 1.
- `GetLastDamagerAlias`: template spawner, field 115/13 111; map script: script on no hook 10; map script: spawner 48/60/30 5; map script:  48/60/30 1; map script: structure 120/60/31 1; map script: spawner 48/60/31 1.
- `GetEvent`: map script: spawner 56/30 42; map script: script on no hook 8; map script: spawn group 27/30 2; map script: logic 68/31 2.
- `GetLockOutGroup`: template prop, field 94 366.
- `GetIsGameMultiplayer`: template spawner, field 115/13 11; template structure, field 74 2.

Other ways of starting that the files show:

- Timer: `SetTimerEnabled("NAME", true)` enables a map timer, and slot 23/30 of the timer starts scripts. This is how scripts call each other with a delay.
- Cutscene: `StartCutScene` starts a body; its events of class 97 are chunks that run at their time on a track; slots 40/30–40/33 of the body start scripts of item 25.
- Tower purchase: fields 42 and 43 of the purchase record (the names `Script OnBought` and `Script OnSelected` stand next to each other in `Overlord.exe`).
- Quest: field 48 of the quest record (`Script OnCompleted`); fields 47 and 49 (`Script OnEnabled`, `Script OnCounterChanged`) are empty in all 82 quests.
- Debug command: field 20 of a record of `System.psp` 70/98 (in the exe: `Script-based cheats, triggered from the QA menu`).
- `Trigger("NAME")` fires an entity by its name (12 calls).
