# The texts of the game

The texts the game shows or speaks are rows of string tables, spreadsheets in XML with one column per
language, kept in the packs or in the enciphered `.8ld` files of the `Language` folder. This page says where the
tables lie, how a row is keyed, how the `.8ld` files are enciphered, which copy of a table the game reads, and how
`thcli text` shows them. Changing a string is the page [edit-text](edit-text.md).

## The tables and where they lie

A string table is a workbook in the XML spreadsheet form (`urn:schemas-microsoft-com:office:spreadsheet`). One
table carries all five languages as columns: `TEXT / SPEECH` is English, then `FRENCH`, `GERMAN`, `SPANISH` and
`ITALIAN`. There are no files per language. The tables lie in two places:

| place | tables | rows with a key |
|---|---|---|
| item 28 of a pack, a block `{10 source path, 11 size, 12 text}`, in 118 of the 192 packs; and the items 82 to 85 and 90 of `System.psp` | 123 | 1 363 |
| `Language/*.8ld` and `Language/Apps/*.8ld`, enciphered, one table a file | 42 | 2 310 |

So the installation holds 165 tables and 3 673 rows with a key. Field 11 of a block is the length of the text with
its closing NUL, on all 123. 116 of the 123 blocks of the packs are the same empty template (12 rows, "THIS IS A
TEMPLATE"); the seven that hold strings:

| table (its tag) | where | rows with a key |
|---|---|---|
| `SYSTEM_RPK` | `Interface.prp` item 28 | 503 |
| `SYSTEM_RPK` | `System.psp` item 28 | 307 |
| `INTERFACE_PATCH` | `Interface Patch.prp` item 28 | 39 |
| `SYSTEM_QUESTS_RPK` | `System.psp` item 82: the texts of the quests ([quests](quests.md)) | 158 |
| `Tower_GeneralMessages` | `System.psp` item 83, and again in `Language/Tower_GeneralMessages.8ld` | 201 |
| `TUTORIALMESSAGES_RPK` | `System.psp` item 84 (the mouse) and item 85 (the gamepad): the same keys, other texts | 78 and 77 |
| `FE_CREDITS` | `System.psp` item 90: the credits, 348 rows with no `TEXT ID` | none |

The `.8ld` files are the 39 scene tables (`D1_MAIN` 199 rows, `D2_MAIN` 127, `D3_MAIN` 91, `D4_MAIN` 72,
`D5_MAIN` 51, `End_Tower_Battle_Narrative` 105, `Tower_Titles` 87, `Tower_GeneralMessages`, and 31 more of 3 to
93 rows, which `thcli text $game` lists), `Minion - General Speech` (143 rows, the lines of the minions and of
Gnarl, the `TEXT ID` the name of a voice record of a `MinionVoiceData_*.pvp` pack, which 118 of the rows find)
and the two tables of `Language/Apps`, the strings of `Config.exe` (196) and `launcher.exe` (7).

Beside them: `Language.dat` holds the name of the language alone (`ENGLISH` and a line end, 9 bytes, in the root;
one more in each `Expansion/SplitScreenPack/CONFIG_FILES/<LANG>/` with the name of its language, 8 or 9 bytes).
`lang.ini` is a UTF-16 file of the launcher (`LANGUAGE=0x09`), not a table. `dfe` in the root (160 258 bytes) is no
XML and no `.8ld`; what it is is not known.

```powershell
thcli text $game
thcli text $game --table SYSTEM_QUESTS_RPK
thcli text "$game\Resources\System.psp" --table TUTORIALMESSAGES_RPK
thcli text "$game\Language\Tower_GeneralMessages.8ld" --lang german
```

The first line lists every table with its tag, its rows with a key and the file and item it lies in; `--table`
prints the rows of one table; the form with a file reads the tables of that one pack or `.8ld` file (an edited copy
too).

## A row and its key

A row is named by its key, `TAG@SCENE ID@TEXT ID`: the tag of the table, then the cells of the columns `SCENE ID`
and `TEXT ID`. `D1_MAIN@100@10` is scene 100, text 10 of the table `D1_MAIN`: the first subtitle of the intro of
the Mellow Hills, a line of Gnarl.

```powershell
thcli text $game --key D1_MAIN@100@10
thcli text $game --key d1_main@100@10 --json
thcli text $game --search "Tower Heart" --lang english
```

```text
key        : D1_MAIN@100@10
table      : D1_MAIN  (Language/D1_MAIN.8ld)
row        : scene 100, text id 10, actor GNARL
ENGLISH    : Ah, you made it through the Gate, Sire!
GERMAN     : Ah, Ihr habt das Tor durchschritten, Herr!
```

`--key` prints the row in every language; `--search` the rows whose text in the language of `--lang` holds the
words, case aside (English unless `--lang` names another). The rules of a key:

- A key is compared with the case aside, and the spaces of the tag taken out: `D1_SD4_Castle Spree@304@10` finds
  the table whose tag is `D1_SD4_CastleSpree`.
- The tables are joined by their tag into one dictionary. `SYSTEM_RPK` is two tables (the one of `Interface.prp`
  and the one of `System.psp`, 810 rows), `TUTORIALMESSAGES_RPK` two (mouse and gamepad), `Tower_GeneralMessages`
  two (the pack and the `.8ld`). Where two tables hold the same key, the tool takes the one it reads first: the
  packs by their path, then the `.8ld` files, so `--key` answers a row of `Tower_GeneralMessages` from `System.psp`
  (the `table` line names the file).
- `TEXT ID` is a name (`GOLD`, `DESCRIPTION`) or a number in steps of 10. `ORDER` is a formula `=ROW()`, no key.
- A data row carries both a `SCENE ID` and a `TEXT ID`. The credits have no `TEXT ID`; that they are found by
  `ORDER` is not proven.

## Who names a key

A key is written into the records and scripts that show a text:

| who | where the key is | count |
|---|---|---|
| a quest of `System_Quests.spf` | fields 43, 44 and 52 of the record, each a block `{20 key}` | 158 keys of 82 quests |
| a Lua script | a string constant of `ShowMinionMasterText("D1_MAIN@603@10")` (576 calls, 455 with a key) and of `ShowMistressText` (26) | 394 keys, 388 found |
| the line a spawner of a map says | field 49 of the entity, each line a record `(8,17,70,0)` with its key in `20/33/20` | 994 lines, 987 with a key |
| a dialogue of a cutscene | a record `(99,6,70,0)`, field 40 `{20 key}`, the actor in 43 | 455 dialogues, 451 found |
| a face of a cutscene | a record `(93,6,70,0)`, field 30 `{31 key}` | 226, 193 found |
| a tutorial message | `TutorialMessages.prp` item 40, a record `(141,0,70,0)`, field 32 `{20 key}`; a script shows it by `DisplayTutorialMsg("PLAYER1", <global id>, 0)` | 64 |
| a window of the interface | field 54 of a label, field 167 of a button, a block `{20 key}` ([interface](interface.md)) | 246 keys, 237 found |
| `System.psp` items 69 and 70 | `SYSTEM_RPK@ARMORY_DESCRIPTIONS@...`, `SYSTEM_RPK@DOMAIN_NAMES@...` | all found |
| an animation `(5,0,65,0)` | the name of the record is the key (`MinionmasterIntro@200@20`) | 16 |

How many keys find their row: 140 of 141 in the executable, 3 262 of 3 285 in the records of the packs, all 158 of
the quests, 388 of 394 in the scripts, 451 of the 455 dialogues of the cutscenes (the four others name
`D0_TUT_MM` and `ELF_TEMP`, tables that do not exist), 237 of 246 in the windows. How many of the 987 keys of
the lines of spawners find their row is not counted.

The spoken lines are MP3 files named by their key: `Language/ENGLISH/<tag>/<key>.mp3`, English alone. The 1 964
files are the 1 964 rows of the 39 scene tables, none left over. For example the map script `Gnarl_Party2` of
`HalflingMain.omp` calls `ShowMinionMasterText` with `D1_MAIN@603@10`, which is row 603 / 10 of `D1_MAIN.8ld`
(actor `GNARL`) and `Language/ENGLISH/D1_MAIN/D1_MAIN@603@10.mp3`. See [sound-video](sound-video.md).

## The XML of a table

What a reader or a writer of a table has to know, over all 165 tables:

- One worksheet, `Script` (`Sheet1` in the credits); `D3_MAIN.8ld` has two more worksheets with no table.
- Cell A1 of row 1 is the tag. In a template of a pack it is made from the title of the pack (`Character Beetle` ->
  `CHARACTER_BEETLE_RPK`, on 89 of 118); the tag of a `.8ld` is its file name on 38 of 42 (the other four differ in
  case or spaces, as `Tower_Titles` / `TOWER_TITLES` and `Minion - General Speech` / `Minion General Speech`).
- The header row is the first row with a cell `SCENE ID` (row 3 to 5). The columns are found by their header, not
  their place. Scene tables: `ORDER, SCENE ID, TEXT ID, SCENE CONTEXT, TRIGGER, DIRECTION, ACTOR, TEXT / SPEECH,
  TIMING, MODE, DEV TEAM / MISC NOTES, LOCALISATION NOTES, FRENCH, GERMAN, SPANISH, ITALIAN`; the tables of the
  interface, the quests, the tutorial and the credits have `ORDER, SCENE ID, TEXT ID, DIRECTION, ACTOR, TEXT /
  SPEECH, INTERACTIVE` and more columns (the templates add empty `CHINESE` and `JAPANESE`).
- A cell stands by `ss:Index` where cells before it are empty: a reader that ignores it moves text into another
  column. Rows carry `ss:Index` too (704 times; a template ends with a row of index 65536). `ss:MergeAcross` and
  `ss:MergeDown` are on no sheet.
- Cell types: `String`, `Number`, `Boolean` (1 668 boolean cells, results of `=EXACT(...)`). A formatted cell holds
  `<ss:Data>` with HTML `<B>` and `<Font>`; header cells carry `<Comment>`, notes of the authors, no values.
- A text is UTF-8. The writer of the sheets wrote `&`, `<`, `>` and `"` as entities, a line feed as `&#10;`, a
  no-break space as `&#160;`, a hyphen in front of another hyphen as `&#45;`, every other character raw; an empty
  cell has no `Data`. The file is UTF-8 without a byte order mark, with CR LF; a copy in a pack ends with a NUL,
  a `.8ld` text does not.
- `&lt;I=11&gt;`, that is `<I=11>`, is an icon in the text: it names picture 11 of the icons of `PC Pack.prp`
  (`[PCMOUSE_ICONS]IMG\11`, the pad button B), which gate 8 (2026-11-20) saw as the red arrow in front of *Back*
  ([interface](interface.md)). 449 strings of the five languages hold such a mark.

## The cipher of an `.8ld` file

An `.8ld` file is `M8LD`, one byte, the seed, then the text with each byte `i` XOR `KEY[(seed + i) mod 7]`, where
`KEY` is `4f 4e e2 99 a5 4d 38`. All 110 `.8ld` files of the installation take this cipher: the 42 of `Language`,
each `<?xml version="1.0"?>` ... `</Workbook>` and valid UTF-8, and 68 under `amBXData`, which hold `<amBX>` XML
for lighting peripherals (two of them have an empty payload). The seed is not the same in every file (40 values
over the 42 of `Language`). A file
deciphered and enciphered again with its own seed is the same file, byte for byte, on all 110, so a changed table
can be written back in the form the game stores. `thcli text` reads an `.8ld` straight; nothing has to be
deciphered by hand.

## Which copy the game reads

`Tower_GeneralMessages` lives twice: item 83 of `System.psp` and `Language/Tower_GeneralMessages.8ld` hold the
same 201 rows. Gate 4 (2026-11-14) wrote different texts into every row of the two copies and read the memory of
the running game with a save loaded in the Tower: the text of the `.8ld` stood there 202 times as UTF-16, the
text of the pack never (no line of the table could be brought up on the screen at will). So the game built the
table from the `.8ld`, a change of that table goes into the `.8ld`, and the copy in the pack is not what the
game shows.

The same gate changed `D1_MAIN@100@10` and `D1_MAIN@603@10` in `D1_MAIN.8ld`; with subtitles on and a new game, the
first subtitle of the intro read the changed text (the second line was not reached): the game reads a string
changed in an `.8ld` file.

The executable names three ways a table is loaded, in this order of its error strings: an XML file on disc, an
enciphered file, packed XML. It names five tables by path, the five extra tables of `System.psp`
(`Language\Resources\System_Quests.xml`, `Language\Tower_GeneralMessages.xml`, `Language\Resources\FE_Credits.xml`,
`Language\Resources\TutorialMessages_Gamepad.xml`, `Language\Resources\TutorialMessages_Mouse.xml`). Not proven:
that a table named so is read from a plain XML file when there is one, else from the enciphered file beside it,
else from the pack; that would read the four tables other than the tower messages from `System.psp`.

## Export

```powershell
thcli export $game --out "$work\text" --text-only
```

The text goes out with `--text-only` (or beside other assets with `--text`): every table as a `.csv` (UTF-8 with a
byte order mark, CR LF; the columns `SCENE ID`, `TEXT ID`, `TEXT / SPEECH`, `FRENCH`, `GERMAN`, `SPANISH`,
`ITALIAN`) and a `.json` of the same rows, a table of a pack also as the XML its block holds (without the NUL), and
the quests as one `quests.json` with every string in the five languages. A file is named after the source path the
block gives itself, since a tag is not unique (items 84 and 85 are both `TUTORIALMESSAGES_RPK`). The whole
installation is 166 assets, 454 files, about 4.9 MB (the last lines of the run say so).

## A string changed and read back

```powershell
thcli lab set "$game\Language\D1_MAIN.8ld" --text D1_MAIN@100@10 --language english --value "Ah, there you are, Sire!" --out "$work\D1_MAIN.8ld"
thcli text "$work\D1_MAIN.8ld" --key D1_MAIN@100@10
```

`lab set --text` rewrites one cell of the XML, keeps every other byte, sets the size of the block of a pack and
enciphers an `.8ld` again with its seed. The copy goes into the game by hand. The rest is the page
[edit-text](edit-text.md).

## What is not known

- Which column the game shows: that it follows the name in `Language.dat` (`ENGLISH` = `TEXT / SPEECH`) is not
  proven; only English is installed.
- Whether the game picks the mouse or the gamepad table of the tutorial by the device in use: not proven.
- The order in which the game tries the three sources of a table (above): not proven, past the tower messages.
- What `dfe` is, and the facial animation blobs of the speech templates, which hold keys as clip names: not read.
