# Editing text

How `lab set --text` and the `text=` line of a recipe change one string of the string tables, what they write,
and what the game was seen to take. The text of the game lives in spreadsheet XML tables, one column per
language, in item 28 of a pack, in the items 82 to 85 and 90 of `System.psp`, and in the ciphered
`Language\*.8ld` files; a string is named by its key `TAG@SCENE ID@TEXT ID` (the 348 rows of the credits,
`FE_CREDITS`, carry no text id). The tables themselves are told in [texts](texts.md).

## Finding the string

`thcli text` looks a key up in every language, over the installation or over one file (a copy among them):

```powershell
thcli text "$game\Language\D1_MAIN.8ld" --key D1_MAIN@100@10
thcli text $game --key SYSTEM_RPK@MAINMENU@NEW_GAME
```

The line `table` of the answer names the table and the file it lives in (`D1_MAIN (D1_MAIN.8ld)`, `SYSTEM_RPK
(Resources/Interface.prp item 28)`): that file is the one to edit.

## One string: `lab set <pack|file.8ld> --text`

```text
thcli lab set <pack|file.8ld> --text <key> --language <name> --value <text> --out <copy> [--json]
```

```powershell
thcli lab set "$game\Language\D1_MAIN.8ld" --text D1_MAIN@100@10 --language english --value "(TowerHeart) Ah, you made it through the Gate, Sire!" --out "$work\D1_MAIN.8ld"
thcli text "$work\D1_MAIN.8ld" --key D1_MAIN@100@10
thcli lab set "$game\Resources\Interface.prp" --text SYSTEM_RPK@MAINMENU@NEW_GAME --language english --value "New Game (TowerHeart)" --out "$work\Interface.prp"
```

It writes a copy of the file with one cell of one table rewritten, every other byte of the XML kept, and reads
the string back from the copy. The language is one of `english`, `french`, `german`, `spanish`, `italian`.

| file | what the write does |
|---|---|
| a pack | the first table of the pack whose tag is the tag of the key (spaces and case aside) and which has a row with the two ids: item 28, and in `System.psp` the items 82, 83, 84, 85 and 90 in that order; the cell rewritten, then the size field 11 of the block follows (`28/11 519570 -> 519583`) and the lists above and the payload size of the pack are laid out again |
| `Language\*.8ld` | the text deciphered, the one cell rewritten, the text enciphered again with the seed byte of the file (`the text enciphered again from the seed 199 of the file`); such a file takes text edits only |

The cell:

| the cell | what is written |
|---|---|
| a plain String cell | the new text, escaped as the game's writer escapes: `&` `<` `>` `"` as entities, a line feed as `&#10;`, a no-break space as `&#160;`, a hyphen before a hyphen as `&#45;`, the apostrophe as it is |
| absent from its row | a new cell put in where its column falls, with the line break and indent the game writes |
| present without a value, formatted, a number or a boolean | a plain String cell; the change back does not restore the markup |
| an empty text | the value taken out of the cell, as the game writes an empty cell |

Refused: a key whose tag no table of the file carries (the error names the tags it does carry), a row the table
lacks, a table without a column for the language, a key without three parts, a cell holding a formula, a text
that is no UTF-8 or holds a control character other than a line feed or a tab. A change and the change back give
the file back byte for byte on a plain cell.

**Seen in the game:**

- Gate 4 (2026-11-14): `D1_MAIN@100@10` and `D1_MAIN@603@10` of `Language\D1_MAIN.8ld` began with `(TowerHeart)`
  (304 063 to 303 918 bytes, the seed kept; made by `text=` lines of a recipe, the same request). With subtitles
  on and a new game, the first subtitle of the intro of the halfling lands read "(TowerHeart) Ah, you made it
  through the Gate, Sire!". The second line, of Melvin's party, was not reached.
- Gate 1 (2026-10-08): the label `SYSTEM_RPK@MAINMENU@NEW_GAME` of the table of `Interface.prp` made "New Game
  (TowerHeart)", by setting the whole table 28/12 from a file ([edit-records](edit-records.md)): the first
  button of the title screen read so and a new game started. `lab set --text` writes the same field with one
  cell changed.

## A table that lives twice

`Tower_GeneralMessages` lives in item 83 of `System.psp` and in `Language\Tower_GeneralMessages.8ld`, the same
201 rows. `thcli text $game --key` answers with the copy of the pack (its `source` says so); the game builds the
table from the `.8ld`:

```powershell
thcli text $game --key Tower_GeneralMessages@1401@10 --json
thcli text "$game\Language\Tower_GeneralMessages.8ld" --key Tower_GeneralMessages@1400@10
```

**Seen in the game, gate 4 (2026-11-14):** with every row of the table set to one text in the pack and to
another in the `.8ld`, and a save loaded in the Tower, the memory of the running game held the text of the
`.8ld` 202 times as UTF-16 and the text of the pack never as UTF-16 (only as plain bytes, as often as it stands
in the pack file), while the texts of tables that live in a pack alone stood there as UTF-16. This was read from
the memory of the game, not from a subtitle: no line of the table could be brought up at will. So an edit of
this table belongs in the `.8ld`. Not proven: the order in which the game takes a plain XML file on disc, the
`.8ld` and the pack for the other tables the executable names (`System_Quests`, `FE_Credits`, the two tutorial
tables); only `.8ld` over pack is shown.

## In a recipe

The line `text=<key> <language> <text>` of `mod recipe --set` makes the same edit ([mods](mods.md)). The key
runs to the first word that names a language (a tag may hold spaces: `Minion General Speech`), and the text is
the rest of the line after one space, empty too. The recipe keeps the key as typed, the language and the text,
never the table.

```powershell
thcli mod recipe Language/D1_MAIN.8ld --game $game --set "text=D1_MAIN@100@10 english (TowerHeart) Ah, you made it through the Gate, Sire!" --out "$work\mod-text"
```

The mod folder holds `Language\D1_MAIN.8ld` and `Language\D1_MAIN.8ld.recipe.json`.

## What is settled and what is not

- Settled: the game reads a string changed in a `.8ld` (gate 4) and in the table of `Interface.prp` (gate 1); it
  builds `Tower_GeneralMessages` from the `.8ld` (gate 4); every `.8ld` of the installation deciphers and
  enciphers back to its bytes.
- Not played in the game: a string of the tables 82, 84, 85 and 90 of `System.psp` or of `Interface Patch.prp`;
  a language other than English; a text with a line feed.
