# Debugging

2 functions of the game's scripts: printing to the log and a message on screen. 0 labelled fact, 2 guess; [the index](functions.md) says how to read an entry.

The most frequent calls of the installation: the developers printed almost every step.

| function | label | calls |
|---|---|---|
| [Print](#Print) | guess | 4302 |
| [ShowMessage](#ShowMessage) | guess | 391 |

<a id="Print"></a>
### Print

`Print(text[, value])` · **guess**

Prints a debug string. The files do not show where it goes in the game. Why the label: from the name and the contents: the texts are the developers' working notes.

- `text`: text. Seen: `"Overlord Low Health: High change to drop potion"` 144, `"Overlord Med Health: Med change to drop potion"` 144, `"Overlord Enough Health: Low change to drop potion"` 144, `"Minion Master Announcement!!"` 88, 1780 values in all.
- `value` (optional): a second value in 24 calls.

No script uses what it returns. Called 4302 times in 1727 scripts of 125 files.

A call of the game: `Print(T)` (`HalflingMain.omp`, script `Spree_Kill_Count`).

See also: `ShowMessage`.

<a id="ShowMessage"></a>
### ShowMessage

`ShowMessage(text)` · **guess**

Shows a debug message. The texts are working notes (`Contact radius = 25`, `Behaviour 1`), not from the string tables. Why the label: from the name and the texts; none of them is a key of a string table.

- `text`: text. Seen: `"Dramatic Cutscene Exit Waterserpent"` 10, `"Contact radius = 25"` 8, `"Behaviour 1"` 6, `"Behaviour 2"` 6, 233 values in all.

No script uses what it returns. Called 391 times in 268 scripts of 24 files.

A call of the game: `ShowMessage("A")` (`BlueCave - Copy.omp`, script `V_Geyser_1a`).

See also: `Print`, `ShowMinionMasterText`.
