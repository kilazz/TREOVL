# Running

`TowerHeart.exe` opens the launcher: pick a recent project, create one from a game installation
folder (the one with `Resources/` and `Maps/`) or open a `.thproj` file.
`TowerHeart.exe <project.thproj>` skips the launcher.

`--open "<file>|<chunk>"` opens that asset in a tab of its own; given several times it opens a tab for
each in their order, the last one in front (the others are read when they come to the front), and the
switches that act on a document act on the last one. `--tab N` brings the Nth tab of the strip to the
front once the documents of the switches have opened and their edits have landed:

```powershell
TowerHeart.exe <project.thproj> --open "Maps/Tower/Tower.omp" --open "Maps/domain_01/Main Domain/HalflingMain.omp" --tab 1
```

The Format Lab document opens from the context menu of the asset browser or the content tree, from
*View → Format Lab*, or from a switch of its own:

```powershell
TowerHeart.exe <project.thproj> --lab "Resources/Character Beetle.prp|[FIRE_BEETLE]OBJ\10,select=34"
TowerHeart.exe <project.thproj> --lab "Maps/domain_01/Sub 01 - Slave Camp/SlaveCamp.omp,find=f32:16:16,view=find"
```

The asset key comes first; the fields behind it are `view=hex|tree|stats|find`, `select=<field path>`,
`find=f32:lo[:hi]|i32:N|bytes:<hex digits>|text:<string>` and `offset=N`. A key with no chunk opens the
whole file: the top list of a pack, the main list of a map.

A map opens the same way, and the switches of the *Map* panel can be set before it shows:

```powershell
TowerHeart.exe <project.thproj> --open "Maps/domain_01/Main Domain/HalflingMain.omp" --layout-preset map --map-show "zones,no-helpers"
```

`--map-show` takes the labels of the families and `helpers`, `spawns`, `cameras`, `links`, `calls`, `lights`
and `zones`, each with `no-` in front to switch it off; `--map-env "<part of a preset name>"` picks the
lighting preset, `--map-structure-state <n>` draws the structure pieces in state n and `--map-stage
"<script>[,<script>]"` at the stage those scripts set, with the meta ints of `--map-save-slot <slot>` and
`--map-ints "<name>=<n>[,...]"` over them, and `--map-select "<name|id>"` selects one object; `--view top,selected` frames it from
above, and `--view scene,top` shows the whole map from above (`scene` frames it as `F` does).
`--select "<id>,<id>,..."` selects several objects (the first the current one) and `--box
"x0,y0,x1,y1"` the ones whose position a box of the viewport holds (logical pixels), the way the mouse
does; a `--drag`, `--nudge`, `--rotate` or `--move-axis` of an object of the selection then takes the whole
selection. `--outliner` runs steps of the Outliner in order: `search=<text>`, `select=<id>`, `ctrl=<id>`,
`shift=<id>`, `group=<name>`, `frame=<id>` (or `frame` alone for the current object), `expand=<group>`,
`hide=<group>`, `show=<group>`, `hide-entity=<id>`, `show-entity=<id>`, `hide-others`, `show-all` and
`selected-only=on|off`:

```powershell
TowerHeart.exe <project.thproj> --open "Maps/Tower/Tower.omp" --layout-preset map --outliner "select=33554861,ctrl=33554862,ctrl=33554863,frame"
```

The edits can be made from the command line as well, once the asset of `--open` is open: `--edit
"<locator> <field> <value>"` (the lines of `thcli mod recipe --set`), `--add "template=<global id>
position=<x,y,z> [group=<name>]"` (a new entity from a template, the add line of a recipe), `--drag "<id>
dx,dz"` (a drag of the entity over the ground, through the code of the mouse), `--nudge "<id> dx,dy,dz"` (a
move of the arrow keys), `--rotate "<id> x|y|z degrees"` (a turn by a ring of the gizmo), `--move-axis "<id>
x|y|z units"` (a move along an arrow), `--undo`, `--hover "<id> move-x|...|rotate-z|centre"` (the pointer
over a handle of the gizmo; the log names where each handle is) and `--save-mod "<folder>"`, each repeatable
and run in that order (the drags, nudges, turns and moves in the order given):

```powershell
TowerHeart.exe <project.thproj> --open "Maps/Tower/Tower.omp" --map-select 33554756 --drag "33554756 2,0" --undo
TowerHeart.exe <project.thproj> --open "Maps/Tower/Tower.omp" --rotate "33554756 y 90" --move-axis "33554756 x 2"
```

The text of the game is edited in the *Localization* document (*View → Localization*, or `--document text`): every string
table of the installation with the file it lives in on the left, its rows on the right with one column per
language. A double click or F2 on a cell of a language column opens it (Esc leaves it, an empty text is a
value), and Enter hands the string to the edit session of the file of the table, a pack or a
`Language/*.8ld` file, as one step of *Edit > Undo* ("text SYSTEM_RPK@MAINMENU@NEW_GAME english"). The cell
is rewritten in the XML of the table with every other byte kept, the size of the block follows, and a
`.8ld` is enciphered again; *File > Save as mod folder* writes the edited files with their recipes. A line
break of a cell shows as `\n`. `--edit "text=<key> <language> <text>"` needs no `--open`:

```powershell
TowerHeart.exe <project.thproj> --document text --edit "text=SYSTEM_RPK@MAINMENU@NEW_GAME english New Game (TowerHeart)" --save-mod "$env:TEMP\mod"
```

The picture of a texture is replaced in its document: *Replace from a file...* takes a PNG, TGA or DDS file,
and a texture row of the Assets panel dropped on the picture takes that texture of the game. A question says
what will be written first and what the record keeps: it keeps its size, format and levels unless asked, and
offers the size of the picture, another format, the whole chain or the top level alone where the game holds
such a texture for its use (the materials, the terrain set and the windows of the pack say the use); a picture
that looks like a normal map of the blue kind going into a texture read as a normal map is named, with a switch
that turns it into the layout of the game (x in the alpha, y in the green). A cube map takes a DDS cube map or
six pictures whose names end `_posx`, `_negx`, `_posy`, `_negy`, `_posz` and `_negz`, as the export writes them;
an interface picture takes a picture, and the window document shows it from the session at once. *Add a
texture...* adds a copy of the open texture under a name of its own, given a picture, and opens it. The step
goes to the edit session of the pack (*Edit > Undo* "picture of Green_Beetle_Color copy.DDS"); the document, the
slot thumbnails of the Inspector and every model or map read after it show the new picture, and *File > Save
as mod folder* writes the pack with its recipe and the picture file. *Set a slot...* under the material in the
Inspector points a slot at a texture of its pack or of a system pack, and the models drawn after the step show
it. `--texture "replace=@<file>"` or `"replace=<file>|<chunk>"` offers a picture once the texture of `--open`
shows (`size=picture`, `format=dxt5`, `levels=top`, `normal=turn` ask a form, `add=<name>` a texture added, six
`@<file>` joined by `|` the faces of a cube map, `confirm=1` makes the step without the question), `--material
"slot=<field|role>,texture=<chunk|pack|chunk>"` asks a slot of the material `--open` names, and `--edit
"texture=<chunk> @<file>"` is the line of a recipe:

```powershell
TowerHeart.exe <project.thproj> --open "Resources/Character Beetle.prp|[FIRE_BEETLE]TX\9" --texture "replace=@brick.png"
TowerHeart.exe <project.thproj> --open "Resources/Character Beetle.prp|[FIRE_BEETLE]TX\9" --edit "texture=[FIRE_BEETLE]TX\9 @brick.png" --save-mod "$env:TEMP\mod"
TowerHeart.exe <project.thproj> --open "Resources/Character Beetle.prp|[FIRE_BEETLE]TX\0" --texture "replace=@brick.png,add=Brick,size=picture"
TowerHeart.exe <project.thproj> --open "Resources/Character Beetle.prp|[FIRE_BEETLE]MAT\0" --material "slot=colour,texture=[FIRE_BEETLE]TX\2"
```

The data tables of `System.psp` are edited in the *System tables* document (*View → System Tables*, *Open
System tables* on `System.psp` in the Content panel, the button of the Format Lab on the whole pack, or
`--document tables[:<item or name>]`): the items 60 to 91 on the left with the lists of records inside them,
the chosen one on the right. An item is a property grid, one row per field with the name, type, value and
confidence the schema gives it (a field it does not name by the type its bytes suggest); a list of records
(the buyables of the tower, the corruption titles, the dungeon enemy types, the target priority sets, the sub
maps of the domains, the debug commands) is a grid with a row per record and a column per field. A cell of a
value opens on a double click or F2 and Enter sends one walk request through the edit session of
`System.psp`; a record is named by its id, `walk=70/92/#7/44` the cost of the buyable with id 7, so the
request finds it wherever an edit in front of it moved it ("cost of Banner 07 V 03" in *Edit → Undo*):

```powershell
TowerHeart.exe <project.thproj> --document tables:buyables --open "Resources/System.psp" --edit "walk=70/92/#7/44 1234" --save-mod "$env:TEMP\mod"
```

The quests of the campaign are shown in the *Quests* document (*View → Quests*, `--document quests[:<search>]`
or `--quest "<quest>"`) as a tree: the five domains, the sub maps of a domain, the quests, and the quests
without a domain under a node of their own. Under a quest stand its three text keys with their strings in the
language picked, its properties, and what ties it: the call sites of the nine quest functions that enable,
complete, count and read it, and every call of its own OnCompleted chunk. The sites are read off the byte code
of every chunk of the installation in a job when the document opens, and the status line says how long that
took. A double click on a site opens its script with the line of the call tinted, every chunk of a map by the
walk to its block as `thcli script` lists it; a site in the condition of a line of a spawner, Lua the map keeps
as source alone, opens that condition the same way, and the row *the spawner* under it opens the map with that
spawner selected and framed; a double click on a row that names another quest goes to that quest. A site says that a chunk makes the call, never under which condition. The
search shows the quests whose name, key or string holds the text with the domains above them open, and the
rows opened and shut by hand are kept across searches: a cleared search gives the tree as it was.

The plain properties of a quest are edited in place: a double click or F2 on the value of *Description*,
*Done*, *Done evil* (the keys), *Domain* and *Subdomain* (picked from the domains of `System.psp`, or none),
*CounterMax*, *ShowCorruption*, *Redemption* and *Field 51*. Enter sends one walk request through the edit
session of `Resources/System_Quests.spf` (`walk=1/#27/50`, CounterMax of the quest with id 27), so *Edit →
Undo*, *Redo* and *File → Save as mod folder* take it as any step; a property the record does not carry is put
in where the file keeps it and an empty key, domain or sub map leaves the zero byte the file writes for a
property that is not set. A sub map past the last of its domain is refused, and so is a domain that has no sub
map at the place the quest names. The name of a quest is not edited: the scripts call a quest by its name, so a
rename is refused with the count of the call sites that name it. The copy of the quest file inside `System.psp` (item
70/99) is not written by these edits.

```powershell
TowerHeart.exe <project.thproj> --quest "D1_FOOD,expand=completed,open=completed:1"     # a site, then its script at the line
TowerHeart.exe <project.thproj> --quest "D1_SERVANTS,set=CounterMax:12,undo,redo,save=$env:TEMP\mod"
```

![The quests of the campaign as a tree, a quest opened with its properties and call sites](../media/quest-tree.png)

A window of the game's interface (an asset of the kind *layout*, from `Interface.prp` or `Interface Patch.prp`)
opens in a document of its own: the 1920 x 1080 design space scaled to fit (the wheel zooms, a drag pans) on a grey
ground, its controls placed as the game places them, by their alignment fields (the percent of the edge each mode
keeps plus its offset, or centred), whatever their pixel fields say, and drawn in file order with what the game
draws of them: of a panel, a button, a list, a memo and an edit the frame of field 50 (from its eight pieces, the
corners at their size and the edges stretched) and the ground of field 51 inside it, each where its reference
carries the chunk beside the name, and nothing of a reference that names a picture alone nor of fields 54 and 55;
the picture of an image stretched over it; their texts in the language picked and in the fonts of the game, at the
left, the middle or the right as field 53 of a label and 63 of a button say, an icon `<I=n>` of a text as a small
numbered mark, a 3D model or an effect as a labelled box about its middle. *Backdrop...* lays a picture file behind
the window over the design space, a frame of the game to compare it with. *Hidden controls* draws, faded, the
controls whose record does not mark them visible and those field 154 keeps to the console. A click selects the
topmost control under the pointer; the tree of the controls beside the canvas follows and leads, and the fields of
the control selected are listed by their schema names, fact or hypothesis, with what each reference resolves to,
whether the game draws each picture, where the game places it when a pixel field is not what it uses, and its walk.

![The Options window of the interface, a button selected with its fields](../media/interface-window.png)

The document edits the copy of a window the game reads (that of `Interface Patch.prp` where the patch carries the
window again; the other copy is shown and takes no edit). A drag of the selected control moves it, a drag of one of
its eight handles sizes it, a number typed in the field list (a double click on its value) sets that field (a left,
top, width or height moves or sizes the control), a picture of the interface picked in *Pictures* goes into the
picture field chosen and no other (into field 50 or 51 with its chunk, so the game draws it; *Take off* leaves the
field at the zero byte the game writes where a control has none), and a key of the string tables picked or
typed in *Text keys* becomes the text of a label or a button (a text that is no key is written as a literal). A
place is written as the game reads it: the percent of the edge the alignment mode keeps, the offsets as they are,
so that the control lands on the pixel asked for at 1920 x 1080, the pixel fields following. Each edit is one step
of the edit session of the pack: *Edit > Undo*, *Redo* and *Save as mod folder* as for any edit, the tab marked `*`
while its pack holds a step; the window is read again from the session after every step.

```powershell
TowerHeart.exe <project.thproj> --open "Resources/Interface Patch.prp|[29081]0\19" --window "select=AudioBtn,language=french,hidden=on,backdrop=D:\Shots\options.jpg"
TowerHeart.exe <project.thproj> --open "Resources/Interface Patch.prp|[29081]0\19" --window "select=OptionsPnl,move=40:0,select=Options,key=SYSTEM_RPK@MAINMENU@EXTRAS,select=Column,picture=51:Text_Red35%.TIF,select=AudioBtn,picture=54:,field=63:2,undo,redo,save=$env:TEMP\mod"
```

## Project file

`<name>.thproj` is a small JSON file: `gameRoot` (the installation), `outputDir` (exports) and
`cacheDir`, relative paths resolved against the project folder. Recent projects are kept in
`%APPDATA%\TowerHeart\recent.json`.
