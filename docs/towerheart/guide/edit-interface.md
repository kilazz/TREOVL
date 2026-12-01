# Editing the interface

How the controls of the game's windows are edited by walks, what the edits write, and what the game was seen to
take. Every edit is a walk to a field of a control, written by `lab set --walk` or a `walk=` line of a recipe. A
window lies in item 39 of `Interface.prp` or `Interface Patch.prp`; its controls (panels, buttons, labels,
images, lists) are records nested inside it, not records of a namespace. Reading the windows is told in
[interface](interface.md).

## A control and its walk

The walk of a control runs from the top list of the pack: item 39, field 21 the windows, the window by its name,
1/30 its root controls, then per level 20 the controls inside (61 the pages of a tab control, 68 the scroll bar
of a memo or a list), each by its name, `#@<n>` by its place where two controls of one list share a name. `thcli
layout --json` gives the walk of every control; `lab get` reads a field:

```powershell
thcli layout "$game\Resources\Interface Patch.prp" Options
thcli lab get "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/23"
thcli lab get "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'Options'/54/20"
thcli lab get "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'ControlsBtn'/63"
```

In Windows PowerShell 5.1 write a name in a walk as `#'NAME'`: a double quote inside an argument is lost. A
field a control lacks (a left or a top of 0 is left out of the record) is put in where every control of its
class in the windows of the pack keeps it.

## The copy the game reads

A window both packs carry is read from `Interface Patch.prp`; `thcli layout` names the copy the game reads
(`game reads : this copy`). Edit that copy.

**Seen in the game, gate 8 (2026-11-20):** the title of Options keyed to "Multiplayer" in `Interface.prp` and to
"Credits" in `Interface Patch.prp`, both by `lab set --walk`: Options opened from the main menu showed
"Credits".

## The place of a control

The game places a control by its alignment fields, not by its pixel fields. The mode of each axis (140
`alignWidth` across, 141 `alignHeight` down) says what the control keeps: 1 the near edge, 2 the far edge, 3
both, 4 centred (another value, on 6 controls across and 14 down, keeps the pixel field). The percent of that
edge, a share of the parent (148 left, 149 right, 146 top, 147 bottom), plus its offset gives the edge (142 for
the top, shown by gate 8; not proven: 144, 145 and 143 for the left, the right and the bottom). The pixel left
and top 23 and 24 are not read for the place: 704 of the 3 574 controls of the two packs stand elsewhere than
their pixel fields say. To move a control, set the percent its mode keeps, and the pixel field beside it:

```powershell
thcli mod recipe "Resources/Interface Patch.prp" --game $game --set "walk=39/21/#'Options'/1/30/#'OptionsPnl'/23 20" --set "walk=39/21/#'Options'/1/30/#'OptionsPnl'/149 67.708336" --batch "place of OptionsPnl" --out "$work\mod-window"
thcli layout "$work\mod-window\Resources\Interface Patch.prp" Options
```

The column of Options keeps its right edge (mode 2): a right gap of 67.708336 % of 1 920 with its width of 600
puts its left edge on pixel 20, and the layout of the copy reads `OptionsPnl 20,0 600x1080`. A float is written
in the shortest text that reads back to it.

**Seen in the game:**

- Gate 8 (2026-11-20), 1920 x 1080: the left pixel field of `OptionsPnl` set to 1 320 (706 installed): the
  column stood with its middle at about x 1 485, as its percent field gives (7 % from the right edge: 1 186 to
  1 786), at neither pixel value.
- Gate 10 (2026-11-20), 1920 x 1080: `OptionsPnl` moved to the left (23 and 149, the walks above) and
  `DisplayBtn` moved down (24 and 146): the column stood at the left, the inside of its frame at 45 to 595,
  *Display* at y 637 to 678 under *Game*, every place as the rule gives it.

Not known: what the rule gives at another resolution than 1920 x 1080 (the percents scale, the offsets stay; not
seen); which of the size percents 150 / 151 and the pixel sizes the game sizes a control by where they differ.

## The text of a label or a button

The text of a label is field 54, of a button 167: a reference whose key, field 20, is a key of the string tables
(`TAG@SCENE@ID`) or a literal text.

```powershell
thcli lab set "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'Options'/54/20" --value SYSTEM_RPK@MAINMENU@EXTRAS --out "$work\patch-1.prp"
```

**Seen in the game:** gate 8 (the title read "Credits", `SYSTEM_RPK@MAINMENU@EXTRAS`) and gate 10 (the title
read "New Game", centred).

## The alignment of a text

Field 63 of a button and 53 of a label place the text across the control: absent at the left, 1 centred, 2 at
the right.

```powershell
thcli lab set "$work\patch-1.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'ControlsBtn'/63" --value 2 --out "$work\patch-2.prp"
```

**Seen in the game:** gate 10 (2026-11-20), the installed windows: *Accept* (no 63) at the left, *Back* (63 = 2)
at the right, the titles (53 = 1) centred, the labels with 53 = 2 at the right. Gate 11 (2026-11-20): *Game*
(`ControlsBtn`) set to 63 = 2 ended at x 1 783 of its 1 785. **Not known:** field 63 of a panel, a list and a
memo.

## Pictures

A picture field is a reference `{20 chunk, 21 name}`. What the game draws, as the gates showed:

| field | of | drawn |
|---|---|---|
| 50, the frame | a panel, a button (a list, a memo, an edit: not seen) | where the reference carries the chunk |
| 51, the ground inside the frame | the same | where the reference carries the chunk; without a frame the ground takes the whole control |
| 50 | an image | not seen at a gate; not proven: stretched over the control |
| 54, 55 | a panel, a button | not drawn where seen: 54 of a button with its chunk (gate 8), 55 of `Column` (gate 8); beyond that not proven |
| a reference that names a picture alone, without its chunk | a panel, a button | not drawn |
| 64, 65, the highlighted state | a button | not drawn |
| 77, 78, the selected state | a button | not known |

So a picture is set by its chunk in field 20 and its name in field 21 (a typed walk, `:string`); a reference
that named a picture alone takes its chunk in front of the name. An empty key takes a picture off: the block
goes back to the zero byte the game writes where a control has none.

```powershell
thcli lab set "$work\patch-2.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'AudioBtn'/50" --value "[MAIN_BTNSTRETCH]IMG\0" --out "$work\patch-3.prp"
thcli lab set "$work\patch-3.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'AudioBtn'/50/21:string" --value "MainInt_ButStretch2.TIF[0]" --out "$work\patch-4.prp"
thcli lab set "$work\patch-4.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'Column'/55/20" --value= --out "$work\patch-5.prp"
```

The second line writes the name the reference holds already; it shows the typed walk to the name. The picture
must be one of the interface packs (`thcli catalog $game --kind texture --search MAIN_` lists them).

**Seen in the game:**

- Gate 8 (2026-11-20): a frame set in field 54 of `DisplayBtn` (with its chunk) and in field 50 of `AudioBtn` (a
  name alone): neither showed.
- Gate 10 (2026-11-20): the ground 51 of `Column` given `Text_Red35%.TIF` with its chunk: a red ground at x 101
  to 539, y 30 to 1 060, inside the frame of the column. The root panel `DisplayPnl` of the display options,
  installed, was drawn with the frame of its 50 and the ground of its 51.
- Gate 11 (2026-11-20): `AudioBtn` given the chunks of its frame 50 and ground 51 (`[MAIN_BTNSTRETCH]IMG\0` and
  `\8`): *Audio*, not highlighted, stood framed on its dark ground across the column; `OptionsPnl` given
  `Text_Red35%.TIF` with its chunk in 51: a red ground over its whole rectangle, x 1 185 to 1 786, y 0 to 1 080;
  the highlighted *Display*, whose 64 and 65 carry chunks, showed no frame.

## Other fields

A number is written as the schema types the field (int, float, flag, byte). A field the schema does not name is
typed by the walk (`/<id>:int32`). Two buttons of Options, *Change Autosave Slot* and *Change Save Device*, did
not show on the PC at gate 8 (*Change Autosave Slot* again at gate 10); field 154 is 1 on the gamepad controls
(*Change Save Device* among them), and why the game hides *Change Autosave Slot* is not known.

## The window document of the application

The application opens a window in a document of its own, places its controls by the rule, draws their pictures by
the table above (it shows *Change Autosave Slot*, which the game hides), and makes these edits by the mouse: a
drag moves a control (the percent its mode keeps, then the pixel fields), a picture goes into the field chosen
with its chunk, a key becomes a text, a number sets a field. Each
edit is one batch of walks of the edit session of the pack, and *Save as mod folder* writes the pack with a
recipe of walk lines that `mod apply` replays. The sets of gates 10 and 11 were made by that document. It edits
the copy the game reads and refuses the other.

## What is settled and what is not

- Settled (gates 8, 10, 11, at 1920 x 1080): the patch copy is read; controls are placed by their alignment
  fields; a text key, the alignment of a button's text, and a frame or ground given with its chunk show.
- Not known: the pictures of the selected state; field 63 of a panel, a list, a memo; another resolution; the
  size percents; why *Change Autosave Slot* is hidden.
