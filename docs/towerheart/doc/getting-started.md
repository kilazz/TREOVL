# Getting started

1. **Install.** Unpack the archive (`TowerHeart-<version>-win64.zip`) anywhere you like; there is no
   installer. The window keeps its log and the list of recent projects under `%APPDATA%\TowerHeart`
   and its settings in the registry key of the user (`HKCU\Software\TowerHeart`); the program folder
   stays as it was unpacked. It needs Windows 10 version 1903 or later and a graphics driver
   with OpenGL 4.5. The game has to be installed too: the tool reads its files and ships none of them.
2. **Open a project.** Start `TowerHeart.exe`. In the launcher pick *New project...*, name it, point
   *Game folder* at the installation (the folder that holds `Resources` and `Maps`) and *Project
   folder* at a folder of your own; the project file and its cache are written into a new folder of
   the project's name inside it. Next time the project is in the *Recent projects* list. The window
   opens at once and indexes the installation in the background; a project that has been opened
   before reads the catalog from its cache instead.
3. **Find an asset.** The *Content* tree on the left filters by kind or resource pack, and a map node
   leaves that map file alone; the *Assets* table lists what is left, and the search field matches
   names and chunk keys (`beetle`, `[FIRE_BEETLE]OBJ`). The *All / Base game / Expansion* box narrows
   the table to one half of the installation. A single click selects a row and fills the *Inspector*;
   a double click opens it in the preview tab over the centre, and a sound plays at once (step 11).
4. **Look at it.**
   - A **model** opens in the viewport: drag with the left button to orbit, with the right or middle
     button to pan, wheel to zoom, `F` to frame, `1` `3` `7` for the front, side and top view, `F5` for
     the fly camera. The *Timeline* lists the animations that fit its skeleton; the *Inspector* lists
     its parts and materials. *View* switches the skeleton, bounds, wireframe and shading modes, and
     the fog of a map, which a model without one does not show.
     ![A model in the viewport, one of its clips in the Timeline](../media/viewport-model.png)
     ![The same model drawn as a wireframe](../media/model-wireframe.png)
   - A **texture** opens in a picture view with its mip levels, faces and colour channels.
     ![A texture with its mips and channels](../media/texture-viewer.png)
   - A **map** loads its landscape and every placed object under the sky of its lighting preset. The
     *Map* panel switches families of objects, editor helpers, spawn groups, cutscene cameras, links,
     script calls, point lights and environment zones on and off, picks the lighting preset and the
     object groups, and sets the groups the way one of the map states of the file does. Its *Structure
     states* list draws every structure piece whose template lists states (the rooms of the Tower among
     them) in the state picked, 0 when a map opens. It offers state 0 and every state in which a piece
     links a model other than the one it shows in state 0, each number with the count of the pieces that
     have a model in it, and is left out on a map where that leaves state 0 alone; a piece without a
     model in the state picked
     is left out of the view while the *Outliner* still selects it. Its *Stage* list draws the map at a
     stage of the story: the scripts of the map that set the states of its pieces by numbers their byte
     code holds (no script is run), listed by name, each with a check and the count of the pieces it
     sets. The checked ones give their pieces their states over the *Structure states* number, laid the
     one that sets more pieces first (by name between two that set as many), so a base stage
     (`_S03_Fixed` on the Tower) comes before what is laid over it (a mistress level, the upgrades), and
     picking a map state checks the script of its name with a leading `_` where the map has one. A
     destructible prop whose template lists states keeps the model of its template until a script of the
     stage sets its state (the cage of the jewel at `_S04_Jewel`). Under the list, *Meta ints* takes the
     numbers the scripts read by `GetMetaInt` (`Buy_Throne=3, Buy_Spikes=5`), typed or read from a save
     slot of a profile with *Slot...*: a script that sets a piece to several numbers without them (the
     bought blocks of the Tower) is laid with the tests they decide. Click an object
     to see its fields, the scripts that name it and the calls they make; a zone also shows the preset
     it blends to and its two radii. On a map `F` frames the whole map and `Shift+F` the selection,
     while `1` `3` `7` turn the view to the front, side and top of the point it looks at (the
     selection, else what lies in the middle of the view) and keep the distance to it.
     ![A map with the Map panel, its stages and environment, its zones and script calls drawn](../media/map-panel.png)
   - The **Cutscenes** panel, next to *Map*, lists every cutscene of the open map with its events; a
     click on a row shows, in the *Inspector*, the camera, the line of dialogue as text, the voice
     file and the Lua the event runs; a double click on a script event opens its script.
     ![The cutscenes of a map](../media/cutscenes-panel.png)
   - A **script** opens as source decompiled from the byte code, as a listing or as stored; the
     panel on the right lists the objects that mention it. Every chunk of a map opens so: a record of
     item 25, a script of the map itself, a script event of a cutscene, and the condition of a line of
     a spawner, which shows its source and says that the file keeps no byte code for it.
     ![A script of a map](../media/script-viewer.png)
5. **Export.** Select assets in the table and pick *Export selected...* from the context menu (or
   *File → Export...* for the open one). Choose a folder and a preset; the run shows up in the
   *Jobs* panel with a cancel button. A model goes out as glTF 2.0 with its skeleton, clips and PNG
   textures, a picture as PNG, TGA or DDS, a map as a glTF scene with a CSV of its entities. The
   folder gets a `report.json` that says what was written. *File → Export text...* writes every
   string table and the quests. The same runs are available as `thcli export`, see [Command line](command-line.md#export).
6. **Read a sound.** A sound opens as a waveform with play, loop and volume controls; the table beside
   it gives its codec, rate, channels and length. An export writes a 16 bit PCM `.wav`.
   ![A sound with its waveform and fields](../media/sound-viewer.png)
7. **Edit a field.** In the *Inspector*, the *Structure* rows of a record and the *Fields* of a map
   entity whose type the schema knows (a number, a vector, a rotation, a string, a colour) take a new
   value on a double click or `F2`; an edited row is tinted, a map shows the change once it is read
   again, and the title carries `*` while edits are unsaved. *Edit → Undo* (`Ctrl+Z`) and *Redo*
   (`Ctrl+Y`) name the edit they take back. *File → Save as mod folder...* writes every edited file
   into a folder of your choice in the layout of the game, each with a `.recipe.json` of its edits
   that `thcli mod apply` replays on another installation; a folder inside the game is refused, and
   the files are carried into the game by hand.
8. **Edit a map with the mouse.** Click an object of a map to select it, then drag it with the left
   button: it follows the ground under the pointer (an object standing on a floor above the terrain
   keeps its height), `Shift` changes the height alone and `Ctrl` moves it by whole units; `Esc`
   puts it back. The arrow keys move it by one unit (`Shift`: a tenth) along the axis nearest the
   view, `PgUp` and `PgDown` raise and lower it. `Ctrl+D` copies it one unit along x and selects the
   copy, `Del` takes it out; a right click offers *Copy here*, *Delete...* and *Move to...*. Before
   a removal the window lists the scripts, chunks and entities of the map that name the object and
   still will; for a structure piece it adds that the spot may have no floor left in the game (the
   ground there is the pieces themselves). Every drag, key press, copy and removal is one step of *Edit → Undo*
   ("position of PQ_BLOCKER_01"), and the scene follows it without reading the map again.
   *View → Frame selected entity* (`Shift+F`) brings the camera to the selection.
   The selected object carries a gizmo (*View → Gizmo*, on by default): the red, green and blue arrows
   move it along the world x, y and z axis (`Ctrl`: whole units), the rings of the same colours turn it
   about that axis (`Ctrl`: steps of 15 degrees, `Shift`: 90), and the square in the middle drags it over
   the ground as above; `Esc` puts it back
   and each release is one step of *Edit → Undo* ("rotation of PQ_BLOCKER_01"). An object whose position
   lies more than ten units outside the box of what it draws (the pieces of the Tower, which keep one
   origin for the building) carries the gizmo at the middle of that box: an arrow moves it by the travel
   of the gizmo, a ring turns it about that middle and writes the turn and the position as one step;
   *View → Gizmo at the Position* (`--gizmo position`) keeps the gizmo at the position of every object.
   The helper boxes some models carry (a unit cube about the origin of a model or a bone that names
   collision, a pivot or a dummy) are left out of a model that draws anything else, in the map and in the
   model viewer, neither drawn nor picked; *View → Helper Boxes* (`--helper-boxes show`) draws them. So is the stand-in
   of the Tower, "Dummy Model [DO NOT REMOVE]" (`[OVERLORDTOWER_STATIC_OPTIMIZED]OBJ\0`), the model its invisible walk
   planes and vision block name and the one many of its pieces fall back to in a state: it draws nothing, a selection
   still holds the piece, and the switch draws it. So are the four models of helper boxes alone the maps place (a walk plane
   and the hit volume of the armory on the Tower, a walk plane on Tower_Dungeon, the floor of the arena of the Spawning Pit). The inspector takes the
   rotation as yaw, pitch and roll in degrees (a double click on *Rotation* or *Angles*) and the seed of
   the object (*Seed*, 0 to 255); the scale an object has is not stored in the map, and *Scale* shows the
   one the template's range and the seed are thought to give. An object whose record stores no rotation
   gets the field from the first turn of a ring or the first angles typed, put into the record where the
   game stores it. A structure piece is the exception: the game turns it by its quarter turns about y
   (field 61), about its position, the corner of its block, so it carries the ring about y alone, turns in
   steps of 90 degrees, and a turn is written as field 61 (and as field 21 too where the piece carries one);
   *Quarter turns* in the inspector shows and takes the field.
   ![An object of a map turned by the ring of the gizmo, the edited fields tinted in the Inspector](../media/edit-gizmo.png)

   Several objects are selected at once: `Ctrl`+click adds an object to the selection or takes it out,
   `Shift`+click adds it, a drag of the left button over empty ground (in the Fly camera of a map) draws
   a box and selects every object whose position it holds (`Ctrl` adds them to the selection), a click on
   the ground or `Esc` clears it. Every selected object carries a frame, the current one, which the
   inspector shows ("and 2 more" beneath) and the gizmo stands on, a brighter one; the *Map* panel and
   the status bar say "3 entities selected". A drag of any selected object, the arrow keys and an arrow
   of the gizmo move them all by the same amount, each object on the terrain kept on the ground and any
   other at its height; a ring turns them all about the current one, their positions carried round it
   and their own turns turned with it (a selection that holds a structure piece turns by quarter turns
   about y alone); `Ctrl+D` copies them all, the copies becoming the selection; `Del` removes them after
   one dialog that lists what refers to each; *Move to...* moves the current one to the position typed
   and the others by the same amount. Each of these is one step of *Edit → Undo* ("move of 3 entities",
   "turn of 3 entities", "copy of 3 entities", "removal of 3 entities"). A structure piece turns about
   its position, the corner of its block, as the game turns it; with `Alt` held a ring turns it in place,
   about the centre of its model, its position carried round that centre. The inspector's *Pivot* row
   says how far the position of an object lies from the centre of its model.
9. **Place a new object.** Drag a row of the kind *template* out of the Assets table onto the map: the
   object stands where the pointer meets the ground (the terrain, or the floor of the selected object on
   an interior map), in the group of the selected object or `BASE`, and is selected. *Edit → Add entity...*
   (`Ctrl+Shift+A`) does the same by name: a search over the templates of the installation, the group and
   the position, which starts at the centre of the view on the ground. The record is built from what the
   game's own maps store for the class of the template (`thcli lab add`, [Command line](command-line.md)); a spawner, a logic entity,
   a point light and a few rare classes are refused with the reason in a toast. The step is one *Edit →
   Undo* ("Forge Torch added"), and the scene shows the object at once when the map already draws one of
   that template, else it is read again.
10. **Find an object in the Outliner.** The *Outliner* panel, under *Content*, lists the open map as a tree:
    the object groups in the order of the file, each with its objects (the script name, or the template name
    when there is none, the template beside it, the id in the tool tip), then the spawn groups with their
    units, the cutscene cameras, the cutscenes and rails, the cutscene bodies, the point lights and the
    environment zones. A click on a row selects the object as a click in the viewport does (`Ctrl` toggles,
    `Shift` adds), a group row selects its objects, a double click frames the object, and a right click
    offers *Frame*, *Copy beside*, *Move to...*, *Delete...*, *Hide*, *Hide others* and *Show all*; what is
    selected in the viewport is selected in the tree and its group opened. The check box of a group is the
    switch of the *Map* panel (one setting, shown in both), the check box of an object hides that one from
    the viewport for as long as the window is open; neither is an edit of the map, and a click on a box
    hides or shows without selecting. What is hidden is never selected: hiding a selected object takes it
    out of the selection, and a group row selects only the objects shown. The search field narrows
    the tree to the names, templates and ids that hold the text, *Families* to the families of the *Map*
    panel, *Selected only* to the selection. A copy, a new object and a removal change the rows in place.
11. **Keep several documents open.** Every document opens in a tab of the strip over the centre. What is
    opened by browsing (a double click in *Content*, *Assets* or *Dialogue*, a link of the *Inspector*)
    takes the preview tab, whose title is in italics, and replaces what it showed, so listening through
    thirty sounds leaves one tab. A tab is kept when its title is double-clicked, by *Keep open* of its
    menu, when its file holds unsaved edits, and when it was opened as one: *Open in new tab* in the menu
    of a row, `Ctrl` with the double click, the *View* menu, *Open in Format Lab*, `--open`. Localization,
    Quests, System Tables and the Format Lab have one tab each. A tab that comes back to the front shows
    its document as it was left: a map its camera, selection, group switches, lighting, structure state,
    stage and cutscene, a model its camera, part, clip and time, a picture its level, face, channel, zoom and
    scroll, a sound or a video its place, paused, a script or an XML block its view, search and scroll.
    One viewer of each kind stands behind the tabs. A map or a model whose tab goes out of sight keeps
    its scene, in memory and on the video card, so its tab comes back at once; a model stands still
    until then. The scenes kept are held within a budget of the project (*Project Settings*: *Kept
    scenes, video card* 1024 MB and *Kept scenes, memory* 2048 MB by default, 0 keeps none), the one
    out of sight longest going first; a scene whose file or a pack it drew pictures from was edited
    since is not kept. Any other tab whose document another one of its kind took in between reads it
    again (an edited map from its session), the viewport saying *Reading <name>...* meanwhile; one whose
    document is still in its viewer comes back at once. One sound plays at a time: it goes on under another tab until another
    sound opens or its tab is closed. The cross of a tab, the middle button, `Ctrl+W` and *Close*,
    *Close others*, *Close all* of the menu of a tab close it, after which the tab used before it comes
    back; `Ctrl+Tab` and `Ctrl+Shift+Tab` walk the strip, a tab can be dragged along it. Closing never
    asks: the edits of a file stay in its session, its tab is marked `*` while they are unsaved, and
    *Undo* or *Redo* of an edit of another file brings the tab of that file to the front.

Anything the tool has no viewer for opens in the Format Lab: *Open in Format Lab* in the context
menu of the table shows the bytes of the record, its structure tree, the names of the fields that
are known and a survey of the whole class. See [Running](application.md) for how to open it from the command
line.

![The Format Lab on a model record](../media/format-lab.png)
