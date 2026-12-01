# Where the script runs

8 functions of the game's scripts: who started the script, who entered the zone, who dealt the damage, which event came. 3 labelled fact, 5 guess; [the index](functions.md) says how to read an entry.

These functions take no name: they answer about the record whose hook runs the script. Which hook starts what is on the page [How a script runs](functions-running.md).

| function | label | calls |
|---|---|---|
| [GetAlias](#GetAlias) | fact | 1625 |
| [GetDamagerAlias](#GetDamagerAlias) | guess | 19 |
| [GetEvent](#GetEvent) | fact | 54 |
| [GetIsGameMultiplayer](#GetIsGameMultiplayer) | guess | 13 |
| [GetLastDamagerAlias](#GetLastDamagerAlias) | guess | 128 |
| [GetLockOutGroup](#GetLockOutGroup) | guess | 366 |
| [GetTargetAlias](#GetTargetAlias) | fact | 471 |
| [HasDamageType](#HasDamageType) | guess | 5 |

<a id="GetAlias"></a>
### GetAlias

`GetAlias()` · **fact**

Returns the script name of the entity the script runs on. The main use is template scripts: one chunk serves all entities of the template. Why the label: the result goes where other calls pass an entity's script name (`Drop`, `Collapse`, `SetState`, `GetHP`), over 1400 times.

Returns a string: the script name. Called 1625 times in 1011 scripts of 125 files.

A call of the game: `GetAlias()` (`2P_RockyRace.omp`, script `DropSpoke`).

See also: `GetTargetAlias`, `GetLockOutGroup`.

<a id="GetDamagerAlias"></a>
### GetDamagerAlias

`GetDamagerAlias([entity])` · **guess**

Returns the script name of whoever dealt the damage. Without a parameter, for the script's entity; with one, for the named entity. Why the label: from the name; the result is compared with character names; 16 calls sit on a character's damage slot.

- `entity` (optional): script name of a map entity. Seen: `"A_SKULL_RAT_1"` 1, `"C_DWARF_1"` 1, `"C_DWARF_2"` 1, `"C_DWARF_3"` 1, 12 values in all.

Returns a string: the script name. Called 19 times in 19 scripts of 6 files.

A call of the game: `GetDamagerAlias()` (`HalflingMain.omp`, script `Spree_Hit_Count`).

See also: `GetLastDamagerAlias`, `HasDamageType`.

<a id="GetEvent"></a>
### GetEvent

`GetEvent()` · **fact**

Returns the character event that started the script. It is compared with the constants `CHARACTER_EVENT_*` and `PLAYER_TARGETLOCK_*`. Why the label: the result is compared with constants of the name table of `Overlord.exe`; 42 of 54 calls sit on a character's slot 56/30.

Returns the value of an event constant. Called 54 times in 41 scripts of 12 files.

A call of the game: `GetEvent()` (`2P_RockyRace.omp`, script `RockyStatus`).

<a id="GetIsGameMultiplayer"></a>
### GetIsGameMultiplayer

`GetIsGameMultiplayer()` · **guess**

Tells whether a two-player game is running. Why the label: from the name; the result always stands in a condition, all calls are in templates of the packs.

Returns true or false. Called 13 times in 13 scripts of 3 files.

A call of the game: `GetIsGameMultiplayer()` (`Character Beetle.prp`, template `Fire Beetle`, field 115/13).

<a id="GetLastDamagerAlias"></a>
### GetLastDamagerAlias

`GetLastDamagerAlias([entity])` · **guess**

Returns the script name of whoever last damaged the entity. In a death script this is the killer. Why the label: from the name; 111 calls sit in scripts of character templates (field 115/13), the result goes to `GetGroup`.

- `entity` (optional): script name of a map entity. Seen: `"COOKIE"` 1, `"RAIDER6"` 1, `"LASTRAIDER1"` 1, `"LASTRAIDER2"` 1, 10 values in all.

Returns a string: the script name. Called 128 times in 113 scripts of 44 files.

A call of the game: `GetLastDamagerAlias()` (`Exp - Character Reaper.prp`, template `Reaper`, field 115/13).

See also: `GetDamagerAlias`, `GetGroup`.

<a id="GetLockOutGroup"></a>
### GetLockOutGroup

`GetLockOutGroup(entity)` · **guess**

Returns the group of the player who picked up or used the entity. Called only as `GetLockOutGroup(GetAlias())` in templates of pickup items. Why the label: from where it is called: the result goes where other calls write `PLAYER1` or `PLAYER2`.

- `entity`: script name of a map entity.

Returns a string: the player group. Called 366 times in 40 scripts of 4 files.

A call of the game: `GetLockOutGroup(GetAlias())` (`Exp - MP Env Rocky Race.prp`, template `MP Coop CU5 noprint`, field 94).

See also: `GetAlias`.

<a id="GetTargetAlias"></a>
### GetTargetAlias

`GetTargetAlias()` · **fact**

Returns the script name of the second party of the event: whoever entered the zone or whoever the spawner spawned. Why the label: the result goes where a character is needed (`MoveCharacterToTarget` 168 times); 203 calls sit on a spawner's slot 75/40.

Returns a string: the script name. Called 471 times in 340 scripts of 32 files.

A call of the game: `GetTargetAlias()` (`2P_RockyRace.omp`, script `Break2ASetAlias`).

See also: `GetAlias`, `SetGlobalString`.

<a id="HasDamageType"></a>
### HasDamageType

`HasDamageType(entity, type)` · **guess**

In a damage script, checks whether the damage received was of the given kind. Why the label: from the name; the second parameter is `DAMAGE_TYPE_EXPLOSIVE` or `DAMAGE_TYPE_FIRE`, the first always `GetAlias()`.

- `entity`: script name of a map entity.
- `type`: kind of damage: a constant `DAMAGE_TYPE_*`.

Returns true or false. Called 5 times in 3 scripts of 3 files.

A call of the game: `HasDamageType(GetAlias(), DAMAGE_TYPE_FIRE)` (`Structures Halfling Surface.prp`, template `Haystack Explosive`, field 200/14).

See also: `GetDamagerAlias`.
