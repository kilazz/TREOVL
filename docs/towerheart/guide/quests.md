# The quests

The 82 quests of the campaign are records of `Resources/System_Quests.spf`, copied into `System.psp`. This page
says what a record holds, how the quests are tied to each other by the scripts and not by the records, and how
`thcli quests` shows both. Changing a property of a quest is the page [edit-records](edit-records.md); the texts of
the quests are rows of a string table ([texts](texts.md)).

## The quest file and its copy

`System_Quests.spf` is one list, `{10 i32 99, 1 -> [82 records]}`, each record of the class `(92,0,70,0)`. The same
bytes stand a second time inside `System.psp`: item 70/99 holds the size of the copy in field 10 (24 706) and the
copy in field 11, byte for byte the quest file.

Which of the two copies the game reads is not known. The executable names `Resources\System_Quests.spf` and nothing
of item 99; no gate has shown it in the game. Until one does, the tool writes no quest script, and the *Quests*
document of the application edits the quest file alone (the walks into the copy, `70/99/11/...`, are ready, and a
walk edit there sets the size in 70/99/10 too).

```powershell
thcli lab get "$game\Resources\System_Quests.spf" --walk "1/#9/43/20"
thcli lab get "$game\Resources\System.psp" --walk "70/99/11/1/#9/43/20"
thcli lab get "$game\Resources\System.psp" --walk "70/99/10"
```

A walk names a quest by its id, `#9`, wherever it stands in the list.

## The fields of a quest

The names come from the property table `TQuestSettings` of the executable, matched to the fields by the data.

| field | schema name | what it holds |
|---|---|---|
| 1 | `id` | the id, unique, 8 to 98 |
| 2 | `name` | the name, `D1_WORLDSTONE`; the scene part of its string keys on 156 of 158 keys (the keys of `D4_OPEN_ROYALHALLS` carry the typo `ROYALLHALLS`, in the table too) |
| 43 | `description` | a block `{20 key}`, the key `SYSTEM_QUESTS_RPK@<name>@DESCRIPTION`, on 69 quests |
| 44 | `descriptionDone` | the key `...@DONE`, on 68 |
| 52 | `descriptionDoneEvil` | the key `...@DONE_EVIL` of the evil ending, on 20; on a 21st, `D1_SERVANTS`, the `...@DONE` key its 44 lacks |
| 45 | `domain` | `{20 i32}`, the domain 1 to 5, on 65 quests; always the `D<n>` the name starts with |
| 46 | `subdomain` | `{20 i32}`, the place of a sub map in the list of its domain, from 0, on 13 quests |
| 47 | `scriptOnEnabled` | empty on all 82; not proven, by its place and shape alone: that it is a script, and the name |
| 48 | `scriptOnCompleted` | the Lua chunk of the property `Script OnCompleted`, on 28: `48/21` its source, `48/22` the size, `48/23` the byte code; that the game runs it when the quest completes is the name alone |
| 49 | `scriptOnCounterChanged` | empty on all 82; not proven, by its place and shape alone: that it is a script, and the name |
| 50 | `counterMax` | the CounterMax, on 8 quests, the number the text of the quest names (10 servants, 4 hidden keys ...) |
| 51 | `value51` | 1 on 11 quests; what it is is not known (`Priority` and `Type of quest` are the two properties left for it) |
| 54 | `showCorruption` | 1 on exactly the 20 quests whose OnCompleted script calls `ActivateCorruptionTitle` |
| 55 | `redemption` | 1 on exactly the 6 quests whose OnCompleted script has a `_GOOD` branch |

A field a record does not carry is read by the tool as 0; a block with no value is a zero byte (392 of them over
the 82 records).

```powershell
thcli quests $game
thcli quests $game --lang french
thcli quests $game --json
thcli text $game --table SYSTEM_QUESTS_RPK
```

```text
19   D1_FOOD                  Retrieve Spree's stolen food supply
     done      : You selflessly returned the food to the fat peasants.
     done evil : You kept the peasants' food. Your Minions are happy, the peasants are not.
     Domain 1, Script OnCompleted 595 bytes of byte code, ShowCorruption 1, Redemption 1
```

`thcli quests` prints each quest by its id and name with its three texts in the language of `--lang` and the
fields it carries; `--json` gives every field with its id, name and value, and the three keys beside their texts.

## The domains and the sub maps

Domain `n` is item `51 + n` of item 70 of `System.psp` (52 to 56); its name is its field 2 (`Mellow Hills`, `The
Evernight Forest`, `Heaven's Peak`, `The Golden Halls`, `Nuberia`), the key of its name its field 49,
`SYSTEM_RPK@DOMAIN_NAMES@D<n>`. The 17 quests without a domain are the four quests of the Tower, the twelve
corruption quests (`PEASANT_KILLS_1` to `BAR_FIGHT`) and `D2_GROVE_BETRAYER`.

Field 46 is the place of a sub map among the records of field 42 of the domain, from 0 (the five domains hold 6, 3,
6, 6 and 0 sub maps): `D1S4_ENDRAID` 4 is `CastleSpreeDungeon - Halfling`, `D3_SUCCUBUS` 4 is `Red Light Inn -
Paladin`, `D4S1_SLUG` 0 is `GoldMine - Dwarf`. The `S<m>` in a name does not give field 46: `D4S1_SLUG` holds 0,
`D1S4_ENDRAID` 4.

The records stand by domain, 1 to 5 (23, 10, 13, 15 and 5 records: the second run holds the 9 quests of domain 2
and `D2_GROVE_BETRAYER`, which carries no domain; `thcli quests $game --json` lists them in the order of the file,
field 45 the domain), then the
quests of the Tower and the corruption quests; inside a domain in what reads as the order of the story, not the
order of the ids (9, 8, 44, 29, 45, 19 ...). Whether the game lists the quests in that order is not known.

## What ties the quests

Nothing in a record says which quest follows which: the order is in the scripts. A quest is enabled, completed,
counted and read by the calls of nine functions of the scripts: `SetQuestEnabled`, `SetQuestCompleted`,
`SetQuestCompletedEvil`, `SetQuestCompletedSilent`, `IncreaseQuestCounter`, `GetQuestEnabled`, `GetQuestCompleted`,
`GetQuestCompletedEvil` and `GetQuestCounter` ([functions](functions.md)). A link is one call site: the chunk, the
function, the quest and the line.

```powershell
thcli quests $game --links
thcli quests $game --links --json
```

```text
9    D1_WORLDSTONE            Mellow Hills
     enabled by    SetQuestEnabled          Maps/Tower/Tower.omp  map script CS Intro - OnEnd - D1_WORLDSTONE  line 2
     completed by  SetQuestCompleted        Maps/domain_01/Main Domain/HalflingMain.omp  map script TUT_Worldstone_Oncommit  line 2
```

`--links` reads the calls off the byte code of the chunks of the installation, and compiles first the conditions
a map keeps as source alone ([scripts](scripts.md)): 7 867 chunks, the 7 477 chunks of byte code of the maps, the
packs and the quest file (the copy in `System.psp` and the loose `.luac` left out) and the 390 conditions. Per
quest it prints the sites that enable, complete, count and read it and every call of its own OnCompleted chunk;
then the totals. No script is run and no flow of control is followed: a site says that a chunk makes the call,
never under which condition. With `--json` the document holds `quests` (each with `enabledBy`, `completedBy`,
`countedBy` and `readBy` as indices into `sites`), `chunks` (each with the `selector` that `thcli script` takes),
`sites`, `edges` and `totals`; `thcli quests $game --links --json` prints about 350 KB.

The numbers over the installation:

| function | sites | in byte code | in conditions |
|---|---|---|---|
| `SetQuestEnabled` | 96 | 96 | 0 |
| `SetQuestCompleted` | 77 | 77 | 0 |
| `SetQuestCompletedEvil` | 155 | 155 | 0 |
| `SetQuestCompletedSilent` | 9 | 9 | 0 |
| `IncreaseQuestCounter` | 26 | 26 | 0 |
| `GetQuestEnabled` | 137 | 131 | 6 |
| `GetQuestCompleted` | 269 | 160 | 109 |
| `GetQuestCompletedEvil` | 51 | 12 | 39 |
| `GetQuestCounter` | 20 | 20 | 0 |

- 840 sites in 413 chunks of 36 files, every one naming its quest by a string constant (the `chunks` of the
  document are 435: these and the 22 OnCompleted chunks that hold no site). By where the chunk lies: 436 in map
  scripts of item 25, 154 in conditions of spawners, 128 in templates of packs, 84 in the scripts of a map
  itself (items 33, 36, 123, 127), 18 in debug commands, 14 in cutscene events, 6 in OnCompleted chunks, none in
  the buyables. Every site lies in a chunk `thcli script` can open by its selector.
- 19 sites name no record: `D3S1_GEYSER` 7 and `D3S1_SERPENT` 7 (quests of the Blue Cave that are not in the file;
  10 of the 14 in `BlueCave - Copy.omp`), `D4_OPEN_ROYALLHALLS` 4 (the typo of the table; the record is
  `D4_OPEN_ROYALHALLS`) and `D4_ROYAL` 1. A name is compared as it is spelled.
- Every one of the 82 quests is named by a site. No site enables 15 of them: `D1_WORKSHOP`, `D2_GROVE_BETRAYER`,
  `D4_FREE_ELVES` and the twelve corruption quests; what enables them is not known. No site
  completes 6: `D1S2_WHEELSPOKES`, `D2S3_KEYS`, `D4S1_MINECARTS`, `D4S3_SPOKES`, `TOWER_MINIONS` (they carry a
  CounterMax and are counted) and `D4_FREE_ELVES`. No site reads 9.
- The 28 OnCompleted chunks make 60 calls. Six of them are quest functions, each `GetQuestCompletedEvil` of the
  quest of its own chunk (the six quests with Redemption). No OnCompleted chunk enables, completes or counts a
  quest: 0 edges, so the records form no chain and no loop. Of the 96 sites that enable a quest, 90 lie in the
  chunks of the maps (79 in script records of item 25, 8 in the scripts of a map itself, 3 in cutscene events),
  5 in debug commands and 1 in a template (the `kind` of each chunk of the document).
- One condition is no Lua (`SLAVE1 / line 0` of `SlaveCamp.omp`): it is named in the totals and not read.

The Lua of the executable also calls quest functions (it enables `TOWER_WIZARD2`, `TOWER_SPELLS` and
`TOWER_MINIONS` and reads others); it lies outside the files and outside these numbers.

## The OnCompleted scripts

```powershell
thcli script "$game\Resources\System_Quests.spf"
thcli script "$game\Resources\System_Quests.spf" 1 --source
thcli script "$game\Resources\System.psp" D1_FOOD --source
```

The quest file lists its 28 chunks by number, from 0; the copy in `System.psp` lists the same chunks by the name of
their quest with their stored source. On the 20 quests with ShowCorruption the OnCompleted script calls
`ActivateCorruptionTitle` (`ActivateCorruptionTitle("PLAYER1", "D1_FOOD_EVIL")`, or with the `_GOOD` title in the
branch of a quest with Redemption). Writing a quest script is refused while the copy the game reads is not known.

## Changing a quest

`thcli lab set` changes a field of a record by its walk, for example the CounterMax of the quest with id 27:

```powershell
thcli lab set "$game\Resources\System_Quests.spf" --walk "1/#27/50" --value 12 --out "$work\System_Quests.spf"
thcli lab get "$work\System_Quests.spf" --walk "1/#27/50"
```

A field the record lacks is put in where the file keeps it. In the application the *Quests* document edits nine
properties the same way, and refuses a rename (the scripts call a quest by its name). Not proven in the game: that
a property changed so changes what the game shows, which waits on the copy it reads. See
[edit-records](edit-records.md).

## What is not known

- Which copy of the quest records the game reads, the quest file or item 70/99 of `System.psp`.
- Whether the game lists the quests in the order of the file.
- What enables the 15 quests no site enables, past the Lua of the executable.
- What field 51 is, and the names of the empty script fields 47 and 49.
