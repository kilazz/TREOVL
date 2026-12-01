# The interface of the game

The windows of the game (menus, the HUD, the result screens) are layout records in two interface packs, each a tree
of controls with their place, pictures, fonts and texts. This page says what a window and a control hold, how the
game places and draws them, as far as three gates in the game have shown it, and how `thcli layout` reads them.
Changing a window is the page [edit-interface](edit-interface.md).

## The two packs

The windows lie in `Resources/Interface.prp` (the base, 69 windows) and `Resources/Interface Patch.prp` (the patch,
91 records with 90 names; `P2MultiPlayerScore` is written twice). The patch repeats all 69 windows of the base,
each as a whole, and adds 21: `DifficultyWin` and the copies of the split screen for the players 2 to 4
(`P2AnnounceWin`, `P2ConsoleActionsWin`, `P2ConsoleMinionInfo`, `P2ConsolePlayerInfo`, `P2DPadWin`,
`P2MultiPlayerScore`, `P2Timer`, `P2TutMsgWin`, and the same for `P3` and `P4` but `AnnounceWin` and `TutMsgWin`).

**The game reads the copy of the patch** (gate 8, 2026-11-20): the title of Options was set to one key in the base
pack and to another in the patch pack, and the game showed the key of the patch. The two copies of a window differ:
no pair is equal byte for byte; 59 keep the same set of controls, the patch adds 83 controls to 9 windows and takes
5 out of 4, 556 controls differ in their own fields (541 in place or size), and the patch writes many lists in
reverse order. `Options`: 21 controls in the base, 20 in the patch, `OptionsPnl` left 848 against 706.

```powershell
thcli layout $game
thcli layout "$game\Resources\Interface Patch.prp"
thcli catalog $game --kind layout
```

```text
chunk          window                       global id  controls depth roots the game reads
[16281]0\1     AnnounceWin                  532676609  2        2     1     Interface Patch.prp
```

A game root stands for `Interface.prp`. The list gives every window with its chunk, its global id, its count of
controls, its depth, its roots and the copy the game reads.

## A window

A window is a record `(35,0,113,0)` of field 21 of item 39 of its pack:

| field | what it holds |
|---|---|
| 20 | its chunk, `[16281]0\<n>` in the base, `[29081]0\<n>` in the patch |
| 21 | its name: `AnnounceWin`, `Options`, `Forge`, `DomainExitStats` |
| 22 | its global id, `(pack id << 22) \| index` |
| 23 | the byte 1 |
| 19 | -1 |
| 1 | `{30 -> {1 -> [root controls]}}`: the tree, 1 to 4 roots (189 over the 160 windows), 427 to 66 733 bytes |

The windows hold 3 574 controls, down to five levels (189, 951, 1 718, 620 and 96 per level). A control is a record
`(<class>,0,113,0)`, its class the first number; its children stand in field 20 as a list `{1 -> [records]}`, the
pages of a tab control in field 61, the one scroll bar of a memo or a list in field 68. Every control has a name.

| class | control | count | its own fields |
|---|---|---|---|
| 8 | Label | 1 213 | 50 font, 52 text style, 53 alignment of the text, 54 text |
| 4 | Panel | 817 | 50 frame and 51 ground (drawn), 54 and 55 pictures not drawn |
| 10 | Button | 743 | 50 frame, 51 ground (drawn), 54 and 55 not drawn, 64 and 65 the highlighted state, 77 and 78 the selected state, 60 font, 62 style, 63 alignment of the text, 167 text |
| 30 | Image | 332 | 50 the picture |
| 38 | Model (3D) | 185 | 50 an animation `[MINION]ANIM\<n>`, 51 a model `[MINION]OBJ\<n>` or `[INTERFACE]OBJ\<n>`, 54 a scale, 55 three angles in radians |
| 29 | Memo | 75 | 51 and 55 ground, 60 font, 62 style, 67 a picture, 68 its scroll bar |
| 42 | TabControl | 70 | 50, 51, 52, 60 the pictures of the tabs, 54 font, 56 style, 61 pages; always 50 high |
| 21 | ListBox | 40 | 51 and 55 ground, 60 font, 62 style, 66 the step of a row, 67 the picture of a row, 68 its scroll bar |
| 26 | Gauge | 28 | 65, 66, 67 three pictures |
| 25 | Edit | 22 | 51 and 55 ground, 60 font, 61 a sample string, 62 style, 67 the caret `\|` |
| 43 | HScrollBar | 22 | five pictures (the sliders of the settings); always 50 high |
| 23 | VScrollBar | 18 | five pictures |
| 34 | Effect | 9 | 83 an effect `[...]2\<n>`, or a zero byte |

The executable names its control classes `TintPanel`, `TintLabel`, `TintButton`, `TintListBox`, `TintVScrollBar`,
`TintHScrollBar`, `TintEdit`, `TintGuage`, `TintMemo`, `TintImage`, `TintFX`, `Tint3DModelControl` and
`TintTabControl`, and holds a table of their properties (`Top`, `Width`, `Transparent`, `Visible`, `TabOrder`,
`ILTexture`, `ILFont`, `Localized Text`, `AlignWidth`, `AlLeftOffset`, `AlLeftPct`, `Hint`, `PlatformsShow` ...).
The fields were matched to those names by the data; where the order of the strings alone backs a name, the schema
calls it a hypothesis.

## The fields every control has

| field | schema name | what it holds | standing |
|---|---|---|---|
| 22 | `name` | `CmdPnl`, `BackBtn`, `Line_Top` | fact |
| 23, 24 | `left`, `top` | the edge in pixels inside the parent, as the editor last saved it; absent is 0 | fact |
| 25, 26 | `width`, `height` | the size in pixels; absent only on 3D models and two panels | fact |
| 140, 141 | `alignWidth`, `alignHeight` | the mode 1 to 4 by which the game places the control across and down | fact |
| 142 to 145 | `topOffset`, `bottomOffset`, `leftOffset`, `rightOffset` | pixels added to the edge a percent places | 142 fact (gate 8); 143 to 145 not proven |
| 146 to 149 | `topPercent`, `bottomPercent`, `leftPercent`, `rightPercent` | the edge (146, 148) or the gap to the far edge (147, 149), in percent of the parent | fact |
| 150, 151 | `widthPercent`, `heightPercent` | the size in percent of the parent (150 on 1 200 of 1 352, 151 on 1 069 of 1 114) | the bytes; where they differ from the pixels, what the game sizes by is not known |
| 27 | `visible` | the byte 1 on 92 %; missing on controls shown on an event (`SecretsBtn`, `PCBack_Btn`) | hypothesis |
| 28 | `depthOrder` | 100 on labels and buttons, 10 to 10 000 on others | hypothesis |
| 31 | `transparent` | the byte 1 on most panels and tabs | hypothesis |
| 33 | `serial` | a running number of the editor, not unique in 21 windows | hypothesis |
| 153 | `tabOrder` | 1 to 24 through the buttons and tabs of a window, -1 out of the order | hypothesis |
| 154 | `platforms` | 1 the console alone (gamepad hints, vibration, the save device), 2 the PC alone (display mode, refresh rate, detail) | hypothesis; at gate 8 `ControlsBtn` (2) showed on the PC and `SaveDeviceBtn` (1) did not |

The fields no schema names (a panel's 29, 30, 35; a button's 67, 68, 70 to 75, 80; and others) are listed with
their values by `lab unknown`:

```powershell
thcli lab unknown "$game\Resources\Interface.prp" --walk "39/21/1/*/1/30/1/*" --class 4,0,113,0
```

## Where the game places a control

The design space is 1920 x 1080: over the roots of both packs the rightmost edge is x 1920 and the lowest y 1080.
The game places a control by its alignment fields, not by its pixel fields (gate 8, 2026-11-20): `OptionsPnl`
(width 600, mode 2 across, `rightPercent` 7) stood where that percent puts it, x 1 186 to 1 786, `1920 - 7 % - 600`
(its middle was seen at about x 1 485), while its pixel left was 706 as installed and 1 320 in the files of the
gate; the game used neither. Along one axis, in a parent `P` pixels long
(1920 or 1080 for a root, else the size the rule gave the parent):

| mode | start | size |
|---|---|---|
| 1, the near edge | `P * near% / 100 + nearOffset` (148 with 144 across, 146 with 142 down) | the pixel field 25 or 26 |
| 2, the far edge | `P - (P * far% / 100 + farOffset) - size` (149 with 145, 147 with 143) | the pixel field |
| 3, both edges | as mode 1 | the far edge as mode 2 puts it, less the start |
| 4, centred | `(P - size) / 2`, the percents and offsets aside | the pixel field |
| any other value | the pixel field 23 or 24 | the pixel field |

A pixel is the whole part of the edge (`floor`, with a margin of 0.001 for a float), so the column of Options
starts at 1 185 (1 185.6). A 3D model with no size is a point, its middle. The frame of gate 8 showed modes 2, 3
and 4 across, modes 1 and 2 down and the offsets of field 142; gate 10 (2026-11-20) showed controls moved by
mode 1 and 2 where the rule puts them.

The pixel fields are what an editor last saved: 704 of the 3 574 controls, in every one of the 160 windows,
stand elsewhere than their pixel fields say (`MultiplayerUberMenu` the most, `Options` 7). Where the size
percents 150 and 151 are absent the game sizes by the pixel fields (`OptionsPnl` and `Column` were 600 and 550
wide); where they are present and differ from the pixels (677 widths, 25 heights), which the game sizes by is
not known.

Where two siblings overlap (2 277 pairs), field 28 of the later one in the file is never below that of the earlier
one, so the file order and field 28 never disagree; which of them the game draws by is not known (not proven: the
later on top).

## What the game draws of a control

A picture is named by a block in one of three forms:

| form | example | where |
|---|---|---|
| a picture by its chunk and name | `{20 "[MAIN_TEXT]IMG\0", 21 "Text_Black35%.TIF"}` | a record of class 152, 118 or 119 (or a texture, class 61) of an interface pack ([textures](textures.md)) |
| a picture by its name alone | `{21 "Text_Black35%.TIF"}` | the same pictures, found by name, case aside |
| no picture | a zero byte | |

**The rule of the pictures** (gates 8, 10 and 11, 2026-11-20): a panel or a button draws the frame of field 50
and the ground of field 51 where the reference carries its chunk; a reference that names a picture alone draws
nothing; fields 54 and 55 are not drawn. A ground with a frame lies inside the corner pieces of the frame; a
ground with no frame takes the whole rectangle of the control (gate 11: `OptionsPnl`, which drew nothing, drew a
red ground over its whole rectangle once its field 51 carried the chunk). The tool reads a list, a memo and an
edit by the same rule; in the game it was seen on panels and buttons. An Image names its picture in 50 (all 332
carry the chunk); not proven in the game: that it is drawn stretched to the control.

| control at the gates | 50 and 51 | the game drew |
|---|---|---|
| `Column` of Options | a chunk and a name | the frame of 50 and the ground of 51 |
| `DisplayPnl` of the display options | a chunk and a name | its frame and its ground |
| `OptionsPnl` | a name alone | nothing |
| the buttons of Options | a name alone | their texts alone |
| `AudioBtn` given its chunks (gate 11) | a chunk and a name | the frame and the dark ground, in its normal state |

**The states of a button**: the pictures of the highlighted state, 64 and 65, are not drawn (gate 11: the
highlighted *Display*, its 64 and 65 with their chunks, stood bare; one witness): the highlight of a button of
Options is the colour of its text. The selected state, 77 and 78, is not known.

A frame is a picture of eight pieces `[k]` to `[k+7]`: top-left, top, top-right, left, right, bottom-left, bottom,
bottom-right (`Main_Window_Frame.TIF[0]`, `Main_Window_Frame_Dark2.TIF[0]`, `MainInt_ButStretch2.TIF[0]`).
`MainInt_ButStretch2.TIF` holds three states of nine pieces: the eight of the frame and a middle (`[8]`, `[17]`,
`[26]`) that the ground fields name. Other families: `Button_Line.TIF` three pieces a state (tabs, sliders),
`VScrollBar.TIF` twelve, `CheckBox_Stone.BMP` three frames and three middles; how the game lays out the pieces of
tabs, gauges and scroll bars is not known.

**A text** is a block `{20 <key>}` in field 54 of a label or 167 of a button: a key of the string tables
`TAG@SCENE ID@TEXT ID` in 1 231 controls ([texts](texts.md)), or a literal in 87 (`0`, `10000`, `1.` ...; not
proven: places for numbers the game fills). Its font is a block `{20 "Subtitle", 21 "Subtitle"}`: one of the three
names `Overlord`, `Subtitle` and `Title`, the stems of the TrueType files `Language/ENGLISH/Overlord.TTF`,
`Subtitle.ttf` and `Title.TTF`. Its style (52 of a label; 62 of a button, a list, an edit, a memo; 56 of a tab
control) is a list `{20, 21, 22, 23, 28, 29, 31}` (three labels also hold 24 to 27):

- 20 to 23 are four colours as `0x00BBGGRR` (the red in the low byte); that they are the normal, highlighted,
  selected and disabled colours is not proven.
- 31 is the height of the text: the game sets the em of a text at 0.95 of it (Brightness, 38, at 36; the title of
  Options, 80, at 77), and a text whose style holds none at 27, whatever the height of its control (measured on the
  frames of gates 10 and 11).
- **The alignment of a text** is field 53 of a label and field 63 of a button: absent left, 1 centred, 2 right
  (gates 10 and 11: *Accept* at the left, *Back* 8 pixels inside the right edge, *Game* set to 2 at the right).
  Field 28 of the style is not it. What field 63 of a list and a memo does is not seen.

A mark `<I=n>` in a text is an icon: picture `[PCMOUSE_ICONS]IMG\<n>` of `Resources/PC Pack.prp` (10 to 13 the pad
buttons A, B, X, Y, 2 to 4 and 6 to 9 arrows, 5 `ICON_LT.TIF`, 15 to 20 the quest icons). Gate 8 showed `<I=11>`
as the red arrow in front of *Back*.

Over both packs: 7 387 picture references, 7 131 found and 256 that name no record of any pack (among them
`MainInt_Frames.TIF[8]` 56 times and `titlescreen_1280_960_retouched.bmp` 32 times); 246 distinct text keys, 237
found and 9 not, among them `FE_CREDITS@CREDITS@100` and four more of `FE_CREDITS`, whose rows carry no `TEXT ID`,
`SYSTEM_QUESTS_RPK@D1S4_ROSE@DESCRIPTION` (a quest the quest file lacks), `SYSTEM_RPK@MAINMENU@COOP` and
`SYSTEM_RPK@MAINMENU@VERSUS`.

## A window by `thcli layout`

```powershell
thcli layout $game AnnounceWin
thcli layout $game Options
thcli layout "$game\Resources\Interface Patch.prp" Options
thcli layout "$game\Resources\Interface Patch.prp" Options --json
thcli layout "$game\Resources\Interface Patch.prp" DifficultyWin --root $game
```

```text
window     : Options  ([29081]0\19, global id 952107224)
game reads : this copy
Panel       OptionsPnl                     1185,0 600x1080     pixels 706,0 600x1080  50 Main_Window_Frame.TIF[0] (not drawn)  ...
  Panel       Column                       25,-20 550x1130     50 Main_Window_Frame.TIF[0] (drawn)  51 Text_Black35%.TIF (drawn)  ...
```

The form with a window prints its tree: each control with its class, its name, its place inside its parent by
the rule above, `pixels ...` where the pixel fields differ, `hidden` where it is not marked visible, every
picture by its field with `(drawn)`, `(not drawn)` or `(not known)`, its font and its text with the key. The
base copy of a window the patch carries says that the game reads the other. `--json` gives the same tree with
every field by its schema name, `place` (inside the parent) and `screen` (on the 1920 x 1080 screen), each
picture with `resolved`, its target and `drawn`, `gameReads` for each window, and the `walk` of every control.
The string tables are found above the pack or by `--root`.

## The walk of a control

A control is no record of a namespace; it is reached by its walk from the top list of the pack: item 39, field
21 the windows, the window by its name, `1/30` the roots, then per level 20 the children (61 the pages of a tab
control, 68 the scroll bar of a memo or a list) and the control by its name. A name that another control of the
same list carries (186 controls in 73 lists: `Line_Top`, `OverlordLogo`) goes by its place, `#@0` the first. In
a PowerShell line a name is written in single quotes.

```powershell
thcli lab get "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/rightPercent"
thcli lab get "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'BackBtn'/63"
thcli lab get "$game\Resources\Interface Patch.prp" --walk "39/21/#'Options'/1/30/#'OptionsPnl'/20/#'Column'/20/#@0/22"
```

All 3 574 controls and 160 windows read back by their walk; `lab set` changes a field by it
([edit-interface](edit-interface.md)).

## Export

```powershell
thcli export $game --out "$work\layout" --kind layout --search Options
```

The kind `layout` (160 assets) writes `<pack>/layout/<window>.json`, the same document as `thcli layout --json`.
The fonts go out as the kind `font` (the three files as they are), the pictures as the kind `texture`.

## What is not known

- What the alignment rule gives at another resolution than 1920 x 1080 (the parent is the screen, so the percents
  would scale and the offsets stay): not checked in the game.
- Which size the game takes where a size percent is present and differs from the pixel field.
- The selected state of a button (77, 78), and how the pieces of tabs, gauges and scroll bars are laid out.
- Why the game hid `SaveSlotBtn` ("Change Autosave Slot") on the PC at gates 8 and 10: it carries no 154.
- What field 63 of a panel is (1 on the 93 roots of their windows; not what switches its pictures off), and
  field 63 of a list and a memo.
- Whether the game draws overlapping siblings by the file order or by field 28.
- The fields no schema names, and the 256 picture references and 9 keys that name nothing installed.
