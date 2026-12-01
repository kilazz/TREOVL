# What of Lua the scripts use

The parts of Lua 5.0 the scripts of the installation use and how often, the functions of its standard library they call, and the global names they read that nothing sets.

The scripts of the installation are simple linear code: calls, conditions, now and then loops. The numbers below are how many times each feature occurs in the decompiled sources of all 7477 chunks.

## Parts of the language

| part | times |
|---|---|
| read of a global name | 40172 |
| string literal | 37202 |
| call as a statement | 26653 |
| number literal | 16219 |
| true or false | 4957 |
| read of a local | 4668 |
| if | 3617 |
| `==` | 2437 |
| local | 1666 |
| concatenation `..` | 1551 |
| elseif | 1384 |
| assignment | 1325 |
| `<` | 1180 |
| assignment to a global | 1123 |
| `/` | 930 |
| `+` | 749 |
| and | 625 |
| not | 577 |
| else | 557 |
| numeric for | 447 |
| access to a table field or element | 424 |
| `-` | 347 |
| `<=` | 269 |
| unary minus | 258 |
| `>` | 234 |
| or | 207 |
| assignment to a local | 204 |
| `>=` | 180 |
| `~=` | 158 |
| table constructor | 120 |
| `*` | 114 |
| nil | 50 |
| return | 17 |
| while | 11 |
| repeat ... until | 3 |

What the scripts do not have at all: function definitions (the bytecode holds 7477 functions, all of them main functions of chunks), methods, metatables, coroutines. So every name a script calls must be registered by the engine.

## Functions of the standard library

| function | calls | scripts | in `Overlord.exe` |
|---|---|---|---|
| `math.cos` | 16 | 13 | among 24 names of the library `math` (from offset 0x5cff84) |
| `math.floor` | 25 | 17 | among 24 names of the library `math` (from offset 0x5cff84) |
| `math.mod` | 4 | 2 | among 24 names of the library `math` (from offset 0x5cff84) |
| `math.random` | 10 | 10 | among 24 names of the library `math` (from offset 0x5cff84) |
| `math.sin` | 16 | 13 | among 24 names of the library `math` (from offset 0x5cff84) |
| `table.getn` | 138 | 53 | among 8 names of the library `table` (from offset 0x5d0048) |
| `table.insert` | 78 | 1 | among 8 names of the library `table` (from offset 0x5d0048) |

Library names in `Overlord.exe` (where the most names of the library stand nearby):

- `base`: 0 of the 26 names of Lua 5.0 stand together: .
- `string`: 12 of the 12 names of Lua 5.0 stand together: `byte`, `char`, `dump`, `find`, `format`, `gfind`, `gsub`, `len`, `lower`, `rep`, `sub`, `upper`.
- `table`: 8 of the 8 names of Lua 5.0 stand together: `concat`, `foreach`, `foreachi`, `getn`, `insert`, `remove`, `setn`, `sort`.
- `math`: 24 of the 24 names of Lua 5.0 stand together: `abs`, `acos`, `asin`, `atan`, `atan2`, `ceil`, `cos`, `deg`, `exp`, `floor`, `frexp`, `ldexp`, `log`, `log10`, `max`, `min`, `mod`, `pow`, `rad`, `random`, `randomseed`, `sin`, `sqrt`, `tan`.

## Global names the scripts read and nothing sets

The constants of the engine stand in the same name table as the functions. A name that is not there and that nobody assigns is `nil`: `FALSE`, `TRUE` and `tue` are typos for `false` and `true`.

| name | reads | where it stands |
|---|---|---|
| `CHARACTER_EVENT_CONTACTMODE_CHANGED_TOENEMY` | 19 | a name table of `Overlord.exe` (a constant) |
| `E_PI` | 19 | a name table of `Overlord.exe` (a constant) |
| `MISTRESS_ROSE` | 12 | a name table of `Overlord.exe` (a constant) |
| `MISTRESS_VELVET` | 10 | a name table of `Overlord.exe` (a constant) |
| `FALSE` | 9 | nowhere: its value is `nil` |
| `CHARACTER_EVENT_HIBERNATED` | 7 | a name table of `Overlord.exe` (a constant) |
| `MINION_BROWN` | 7 | a name table of `Overlord.exe` (a constant) |
| `TitleAlias` | 6 | nowhere: its value is `nil` |
| `DAMAGE_TYPE_EXPLOSIVE` | 4 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_ATTACK_MOVE_BEHAVIOR_ACTIVATE` | 3 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_CHARGE_BEHAVIOR_STARTED` | 3 | a name table of `Overlord.exe` (a constant) |
| `ITEM_MATERIAL_ARCANIUM` | 3 | a name table of `Overlord.exe` (a constant) |
| `ITEM_MATERIAL_DURIUM` | 3 | a name table of `Overlord.exe` (a constant) |
| `ITEM_MATERIAL_STEEL` | 3 | a name table of `Overlord.exe` (a constant) |
| `MINION_ALL` | 3 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_ATTACK_MOVE_BEHAVIOR_DEACTIVATE` | 2 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_IS_HAPPY_SLAPPED` | 2 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_SHOCK_WAVE_BEHAVIOR_DEACTIVATE` | 2 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_CHARGE_BEHAVIOR_STOPPED` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_COLLIDE` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_CONTACTMODE_CHANGED_TOFRIENDLY` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_CONTACTMODE_CHANGED_TONOCONTACT` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_COULD_NOT_BE_HAPPY_SLAPPED` | 1 | nowhere: its value is `nil` |
| `CHARACTER_EVENT_SELFDESTRUCT` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_SHAKE_SKILL_FINALIZE` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_SHAKE_SKILL_INITIALIZE` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_SHOCK_WAVE_BEHAVIOR_ACTIVATE` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_TARGETLOCK_ACQUIRED` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_WHIRLWIND_MOVE_BEHAVIOR_ACTIVATE` | 1 | a name table of `Overlord.exe` (a constant) |
| `CHARACTER_EVENT_WHIRLWIND_MOVE_BEHAVIOR_DEACTIVATE` | 1 | a name table of `Overlord.exe` (a constant) |
| `DAMAGE_TYPE_FIRE` | 1 | a name table of `Overlord.exe` (a constant) |
| `ITEM_TYPE_ARMOR` | 1 | a name table of `Overlord.exe` (a constant) |
| `ITEM_TYPE_HELMET` | 1 | a name table of `Overlord.exe` (a constant) |
| `ITEM_TYPE_WEAPON` | 1 | a name table of `Overlord.exe` (a constant) |
| `MINION_BLUE` | 1 | a name table of `Overlord.exe` (a constant) |
| `MINION_GREEN` | 1 | a name table of `Overlord.exe` (a constant) |
| `MINION_RED` | 1 | a name table of `Overlord.exe` (a constant) |
| `PLAYER_TARGETLOCK_DISENGAGED` | 1 | a name table of `Overlord.exe` (a constant) |
| `PLAYER_TARGETLOCK_ENGAGED` | 1 | a name table of `Overlord.exe` (a constant) |
| `S_END` | 1 | nowhere: its value is `nil` |
| `TRUE` | 1 | nowhere: its value is `nil` |
| `j` | 1 | nowhere: its value is `nil` |
| `tue` | 1 | nowhere: its value is `nil` |

## Calls by other than a global name

Every call goes by a global name, except the standard library:

- by a global name 37424; through a table field (`math.floor`) 287.
