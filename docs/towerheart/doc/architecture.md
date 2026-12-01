# Architecture

This page is for a reader of the code: the libraries of `src/` and what each holds, the way a file of the game
goes from the disk to the screen and to an edit, and where a new format, a new form of the command line and a
new document of the window are added. The names are those of the code; a path is relative to the root of the
repository.

## The libraries

Every library but two is a static library made by `th_add_library` (`cmake/TowerHeartTarget.cmake`): its
`include/` is public, its `src/` private, and it links the interface target `th::options` (C++20, the warning
flags, the definitions of the build). The two are made by `add_library`: `th_cli_commands`, which links
`th::options` itself, and `lua50`, which keeps flags of its own. Two executables are made by
`th_add_executable`. Only `th_app` links Qt; every other target builds without it, and `th_render` is the one
that links OpenGL.

| target | folder | what it holds | links |
|---|---|---|---|
| `th_core` | `src/core` | the base: `Result`, byte readers and writers, the log, files (`file::readAll`, `writeAll`), read-only file mappings (`MappedFile`), the fence of a run, the folder of an installation and the kinds of its files (`ContentRoot`, `ContentKind`), the pool of workers (`JobSystem`, `CancelToken`), strings, JSON, the kinds of assets (`AssetKind`, `AssetRef`), the version (`version.hpp`, made from `project()` of `CMakeLists.txt`) | nothing |
| `th_container` | `src/container` | the list container every file of the game is made of (`List`), the kind of a file by its first bytes (`FileKind`), the LZX decoder of the console packs, the resource pack (`Pack`, `AssetRecord`), the structure tree, the writer of lists | `th_core` |
| `th_geometry` | `src/formats/geometry` | models, meshes, skeletons, animations and materials (`GeometryLoader`, `PackSource` for a chunk that lives in another pack) | `th_container` |
| `th_image` | `src/formats/image` | textures and their levels (`loadTexture`), DDS, PNG, the encoders of a replaced picture | `th_container` |
| `th_map` | `src/formats/map` | maps (`parseMap`, `loadMap`), the placed entities, their references and script calls, the stages, the templates of every pack (`TemplateIndex`), the terrain set, the environment | `th_container`, `th_script` |
| `th_script` | `src/formats/script` | Lua 5.0 byte code: listing, decompiler, the call sites of a chunk, the compiler of an edited script | `th_container`, `lua50` |
| `th_audio`, `th_video` | `src/formats/audio`, `video` | sounds, voices and music; Bink video (FFmpeg only in a build with `TH_WITH_FFMPEG`) | `th_container`; `th_core` |
| `th_text` | `src/formats/text` | string tables, the quests, the spreadsheet XML of the tables | `th_container` |
| `th_shader`, `th_effect`, `th_interface`, `th_save` | `src/formats/...` | shader programs, particle effects, interface windows, save slots | `th_container` (`th_save` also `th_image`, `th_map`) |
| `th_project` | `src/project` | the project file (`ProjectFile`, `.thproj`), the asset catalog (`Catalog`, `AssetEntry`) and its cache, the open packs (`PackCache`), chunk to file (`ChunkIndex`), the packs of an installation as a `PackSource` (`InstallationPacks`) | `th_container`, `th_geometry`, `th_script` |
| `th_lab` | `src/lab` | the field schema of the record classes (`src/lab/src/schema`), hex with field marks, statistics, diff, search, and the edits: `EditSession`, `EditRequest`, recipes, the mod folder | `th_container`, `th_project`, `th_map`, `th_text`, `th_image`, `th_interface` |
| `th_export` | `src/export` | the exporters (glTF, OBJ, pictures, sound, video, scripts, text, layouts, actions, raw records), presets, the export job and its report | `th_project`, the format libraries, `th_lab` |
| `th_render` | `src/render` | the OpenGL 4.5 renderer: `Renderer`, `Scene`, the camera, the scene of a model and of a map, the objects of a map, picking, the drag and the gizmo, the markers, links, zones and calls; the shaders of `src/render/shaders` baked into a header | `th_geometry`, `th_image`, `th_map`, glm, glad |
| `th_cli_commands` | `src/cli` | the commands of `thcli`, the tables of their forms, the parser, the help and the manifest made from them, the protocol server, the pages of `guide/` baked into a header | every library above but `th_render` |
| `th_cli` | `src/cli/src/main.cpp` | `thcli.exe` | `th_cli_commands` |
| `th_app` | `src/app` | `TowerHeart.exe`: the launcher, the main window, the documents, the panels (`src/app/panels`), the viewport | the libraries above and Qt 6 |
| `lua50` | `src/vendor/lua50` | Lua 5.0.3 as released | nothing |

So the order is: `th_core`, `th_container`, the format libraries, `th_project`, `th_lab`, `th_export`, and on top
of them `th_render`, the command line and the window. `CMakeLists.txt` adds `src/render` only when glm and glad
are found, `src/cli` only with cxxopts, `src/app` only with Qt 6 and the renderer, and `tests` only with Catch2.

## From the disk to the screen

**The installation.** A project names a game folder (`ProjectFile`, `src/project/include/th/project/project.hpp`).
`ContentRoot` lists the files under it with a `ContentKind` each, and `Catalog::build` reads every pack and
loose file into one list of assets: an `AssetEntry` per record, with its `AssetKind` from `classifyRecord`,
`classifyNamespaceRecord` and `classifyContentFile`. `Catalog::buildCached` keeps the list in the cache folder
of the project (`catalog.bin`) and reads a file again only when its size or time changed. The window builds it
in a job of `ProjectPart::open`; `thcli` builds it in `buildCatalog` (`src/cli/src/cli_common.cpp`).

**A pack.** `Pack::open` maps the file read-only (`MappedFile`) and reads its header and top list; the records
are read when asked (`assetRecords`, `recordsOf`, `findRecord` by chunk). A record is named by its chunk key,
`[NAMESPACE]KIND\index`, field 20 of the record, its display name field 21. `PackCache` shares the open packs
between the readers under a byte limit, and `InstallationPacks` finds a chunk that a record refers to in
another pack.

**A decoder.** A model comes from `GeometryLoader` (`loadModel`, `loadSkeleton`, `loadAnimation`,
`loadMaterial`), a texture from `image::loadTexture`, a map from `map::parseMap`. Each takes bytes and gives a
plain structure; none knows of the renderer or the window.

**The renderer.** `render::Renderer` belongs to one OpenGL context and loads OpenGL through glad from a function
its owner gives it. A scene is built in two steps: `loadModelScene` or `buildMapScene` on a worker, with no
OpenGL call, then `uploadModelScene` or `uploadMapScene` with the context current. `MapObjectUploader` uploads the
models a map places in slices of time, so the window stays responsive while a map fills.

**The window.** `AppContext` (`src/app/src/app_context.hpp`) holds the parts of the application: the project,
the jobs, the edits, the model, the map, the media, the sources, the text, the cutscenes, the exports and the
interface windows. `AppContext::readEntry` sends an asset to the part of its kind (a model to `ModelPart`, a
texture to `MediaPart`, a map to `MapPart`, a layout to `WindowPart`...), and the part opens it in a job and hands
the result to its document. `MainWindow::buildDocuments` puts one widget of each document into the centre: the
viewport (`ViewportWidget`, a `QOpenGLWidget` that owns the renderer), the texture, sound, video, interface
window, localization, quest, script, XML, Format Lab and system tables documents. The strip of tabs over the
centre (`DocumentTabs`, `src/app/src/document_tabs.hpp`, without Qt) says which asset or document each tab
holds; one viewer of each kind stands behind the tabs, and a tab that comes to the front fills it again unless
it still holds that tab's asset.

**Jobs.** `JobSystem` is a pool of workers (the count of hardware threads less one, at least one) that runs a
function with a priority and a cancel token. The window runs its work through `JobsPart::runTracked`, which
feeds the *Jobs* panel; the thumbnails and the video player have threads of their own.

## The path of an edit

An edit is a line of text before it is anything else. `parseEditRequest` (`src/lab/include/th/lab/edit_session.hpp`)
reads a line into an `EditRequest`: a locator (`record=<chunk>`, `entity=<id>`, `walk=70/92/#7/44` for a
field reached through lists by their ids, `group=<name>`), a field and a value; or a copy, a removal, an added
entity, a string (`text=<key> <language> <text>`), a script, a picture of a texture, a slot of a material.
The mouse, the Inspector, the documents of the window, the switches of `TowerHeart.exe`, the forms of `thcli` and
a recipe all make such a request.

`EditSession` holds one file: the bytes it was opened with and the bytes after the edits. `apply` makes one step
and keeps the request; `undo` builds the file again from the original with every request but the last, so the
original bytes are never changed in place. In the window `EditsPart` runs every step as a job on a copy of the
session and `EditSessions` (without Qt) keeps one session per file of the game and the history across files that
*Edit → Undo* walks; a document reads its file from the session, so a map shows the moved object without reading
the disk.

`saveAsMod` writes the edited files into a folder in the layout of the game, each with
`<file>.recipe.json`: the path, size and first and last bytes of the file it was made from and the requests in
their order, so that `applyRecipe` (`thcli mod apply`) makes the same file from another installation. It refuses
a mod folder inside the game folder; the window and the commands that write check the same before they start.

**The fence.** `src/core/include/th/core/fence.hpp` holds the folders a run may read (`TH_READ_FOLDERS`) and
the one it may write (`TH_WRITE_FOLDER`). `file::readAll`, `readHead`, `writeAll`, `ensureDirectory`,
`Pack::open` and `ContentRoot` ask it before they touch a file. `thcli` reads the fence from its environment
when it starts, and the server sets both variables for every line it runs.

## Where a new thing is added

**A format.** Its reader goes into a library of `src/formats/<name>` made by `th_add_library` on `th::container`,
added to `CMakeLists.txt`. A new kind of asset is a value of `AssetKind` (`src/core/include/th/core/asset.hpp`)
with its name, the rule in `classifyRecord`, `classifyNamespaceRecord` or `classifyContentFile`
(`src/project/src/catalog.cpp`), and the list of kind names of the command line (`kAssetKindNames`,
`src/cli/src/description.hpp`). The field names of its records go into the schema (`src/lab/src/schema`). The
reader gets a `Suite` in `tests/unit/fuzz_tests.cpp`, so that the fuzz cases throw broken input at it, and cases
over the installation tagged `[game]`.

**A form of the command line.** Each command has a file in `src/cli/src/commands/` with a table of its forms
(`Form`: an id, the usage, the description, the arguments and options with their kinds, whether it writes) and a
`Description` that names them; the commands are listed in `commandTable()` (`src/cli/src/commands.cpp`). The
parser, the check of a line against the forms, the help, the usage of a wrong call and the manifest of
`thcli help --json` are all made from the tables. A command asks which form a line fits with
`args.fits("<id>")` and prints its JSON through `printJson`. The protocol server makes a tool of every form but
those of `help` and `serve` (`src/cli/src/serve_tools.cpp`): the input schema comes from the arguments and
options, a form that writes is a tool only with a work folder, and `serve_line.cpp` turns a call back into the
words of a line, which runs as a child `thcli` within the fence. A change a program driving the tool would notice
raises `kContract` (`src/cli/src/description.hpp`).

**A document of the window.** A document is a widget in `src/app/src/*_document.cpp`, listed in
`src/app/CMakeLists.txt` and added to the centre in `MainWindow::buildDocuments`. An asset kind reaches it through
`AppContext::readEntry` and the part that reads that kind; a document that is not an asset (Localization,
Quests, System tables, the Format Lab) has a `TabKind` of its own and opens by its name through
`MainWindow::showDocument`, which the switch `--document` calls. The switches are a table in
`src/app/src/switches.cpp`, and the panels a preset shows (`--layout-preset`) are in
`src/app/src/layout_state.hpp`.

## The tests

`tests/CMakeLists.txt` builds one executable, `th_tests`, from `tests/unit/*.cpp` with Catch2; it also compiles
the parts of `src/app` that have no Qt (the tabs, the switches, the edit sessions, the layout). The cases tagged
`[game]` read the installation `TH_GAME_ROOT` names (`tests/unit/test_env.hpp`) and are skipped without it; the
censuses of the whole installation are hidden under `[.sweep]`. A case that writes uses a scratch folder of its
own, never the game folder; its input, when it is not the game, is built by the builders of `tests/unit/*_builders.hpp`.
