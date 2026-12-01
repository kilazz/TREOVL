# Exporting

`export` narrows the catalog the way `catalog` does (`--kind`, `--search`, `--expansion`) and
writes every asset it kept. Files land under `<out>/<pack>/<kind>/<name>`, mirroring the
installation, or straight into `<out>` with `--layout flat`; chunk names that no filesystem would
take (back slashes, colons, control bytes) are cleaned up first, and two assets that would
otherwise land on the same path (case-insensitively - `Attack01` and `attack01` are one file on
Windows) are told apart by a suffix on the second. `--dry-run` prints the plan such a run would
follow - every target path and which of them were renamed to avoid a collision - without writing
anything. `--no-overwrite` keeps a file already at the target path instead of replacing it. Every
run leaves a `report.json` next to the files: what was asked for, when it ran, and one entry per
asset with its status, the files written and their size. An asset of a kind no exporter reads yet
is reported as skipped, naming the task that will bring it; the exit code is 1 when any asset
failed.

Pictures go out as PNG, TGA or DDS (`--texture-format`, `--mip`, `--flip`), models as glTF 2.0
with their skeletons and clips (`--model-format`, `--embed-textures`, `--animations`) and the colours of
their vertices as `COLOR_0` - RGBA where the material of the game reads the alpha of the vertex (the
reflective and waterfall classes), RGB elsewhere, with an alpha that is not opaque kept beside it as
`_VERTEX_ALPHA` - sounds as a decoded 16 bit PCM wave file or as the record stores them
(`--audio-format`), and video as a numbered sequence of PNG pictures beside a wave file of the sound track, or as one MP4 where the
build carries encoders for one (`--video-format`). `COLOR_0` holds only what the program of the material
multiplies into the surface: a class whose programs read no vertex colour (*Fill* and the unlit *Default*)
writes none, its alpha going apart as on any other class, and the wind and tree classes light by the
red byte alone and move the vertex
by the others, so there it is the red as a grey, and each byte read as a weight goes beside it as an
attribute of its own - `_WIND_FLUTTER` (the green: a shake of the vertex about its place),
`_WIND_BEND` (the blue: a bend along the wind that grows with the height of the vertex) and
`_WIND_PULSE` (the alpha of *Wind Vertex Lighting*: a push away from a pulse); the extras of the
material name the byte each attribute holds and what the program makes of it. Every attribute of the
tool's own, its name starting with an underscore, is one float per vertex, the stored byte over 255:
the one form a reader takes for a name it does not know. The leaves of a tree are cards around points
of its crown, which the game turns to its camera every frame; a document has no camera, so each card
looks away from the upright line through the middle of its crown, tipped back by 30 degrees, and faces
that way by its normal and by the winding of its triangles: the crown shows from every side and from
above. The extras of the mesh (of the primitive, in a map scene) say so under `cards`: how many, that
the game turns them to its camera, and the layout with its angle. An OBJ (`--model-format obj`) holds the rest pose without a skin and names the material of
every part; a part the record leaves without one (a collision box) names a neutral material, mid grey
and without maps, written once into the `.mtl`, so it never takes the material of the part before it.
Scripts go out as Lua source, rebuilt from the
byte code so that the compiler of the game gives the same bytes back, one file per chunk of a map,
of an entity template or of the quest file; where the record kept the source its editor compiled, a
`<name>.stored.lua` lies beside it, and `--script-listing` adds the byte code listing. A chunk the
decompiler refuses goes out as that listing under a comment naming the reason - a warning of the
run, not a failure.

A map goes out as a glTF 2.0 scene of its landscape and its objects: the height grid as one mesh, and
one node per placed entity over the models it draws, each model written once however many copies
stand on the map. Since glTF carries no per cell texture atlas, the paint of the landscape is baked
into one picture beside the document (`--map-terrain-texture N`, zero for none) and the raw cell data
goes out with it, so a material of your own can be built from the data rather than from the bake. An
entity that draws nothing keeps an empty node with `--map-empty-nodes`. A structure piece goes out
with the model of state 0, or, with `--map-stage "<script>[,<script>]"`, of the state those scripts of
the map give it, laid in that order (the same stage `map --stage` lists and the *Stage* list of the Map
panel draws; a map that lacks one of them fails by its name), with the meta ints of `--map-save-slot <slot>`
and `--map-ints "<name>=<n>[,...]"` its scripts read; `--map-structure-state N` gives the pieces no script
sets state N. The window exports a map that is open as its tab shows it: its Structure state, its stage and
the meta ints of it (`--export` with `--open` takes the ones the switches give). A model, and every model of a
map, goes out without its helper boxes where it has another mesh, and a piece that draws the stand-in of the Tower, or a
model of helper boxes alone, goes out without a model (`drawnModel` empty); `--helper-boxes` keeps both, as an export from the window does while
*View → Helper Boxes* is on, and the table beside the scene then names the stand-in in `drawnModel`. Beside the scene lie the
entities of the map as CSV and JSON - the same table `map --csv` prints - with the lighting of the
map, its water and the counts of the run; the water of a map that stores no level is marked as the
inference it is. Anything no format exporter reads is written as the bytes of its record, exactly
as the pack stores them. The application exports the same way — select assets in the browser and
pick *Export selected...*, or *File → Export...* for the current one; the run shows up in the Jobs
panel with progress and a cancel button, and the status bar names the report when it is done.

The text of the installation belongs to no asset of the catalog: a string table is a field of a
pack or an enciphered file of its own, and the quests are read out of records. `--text` adds it to
whatever the filters selected, `--text-only` writes just it, and *File → Export text...* does the
same from the application. Every table goes out as a `.csv` (UTF-8, the two ids and the five
language columns) and a `.json` of the same shape, a table stored in a pack also as the XML the
editor wrote, and the quests as one `quests.json` with every string resolved in all five languages.
They travel through the same plan as the assets, so they carry the same layout, the same collision
handling and the same lines in `report.json`. A spreadsheet program set to a locale whose list
separator is a semicolon opens such a `.csv` as one column: it takes the file in through *Data > From
Text/CSV* with the comma as the separator, and the `.json` beside it holds the same rows.

A sequence is named `<clip>_0000.png` upwards, wide enough for the frame count, so the files sort
in playing order. The MP4 uses the encoders FFmpeg ships itself (MPEG-4 part 2 pictures, AAC
sound); a build without them reports that it cannot write one instead of leaving a file nobody
could play.
