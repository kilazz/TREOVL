# The edits

Every form of `thcli` that changes a file of the game, what each one writes, and which of its edits the game was
seen to take. The tool never writes into the installation: an edit is a copy of one file, or a mod folder that
holds the changed file and a recipe of the edits. Carrying either into the game is done by hand
([mods](mods.md)).

## What an edit writes

Each form reads one file of the installation (or a copy written earlier, given by its full path), makes its
change in memory, opens the result again to read the changed part back, and only then writes. It writes one of
two things:

- **A copy of the file** (`--out <copy>`): `lab set`, `lab copy`, `lab remove`, `lab add`, `lab rewrite`,
  `script ... --source-file`, `texture ... --picture` / `--from` / `--cube-face` / `--add` and `material ...
  --slot`. The copy is the whole file with the edit in it, under the name you give. A form refuses an `--out`
  inside the game folder and one on the file it reads. A form that writes a copy does not make folders: name the
  copy in a folder that exists.
- **A mod folder** (`--out <folder>`): `mod recipe` and `mod apply`. The folder takes the layout of the game
  (`<folder>\Maps\Tower\Tower.omp`, `<folder>\Resources\System.psp`), and beside the file its recipe,
  `<file>.recipe.json`: the edits in order, with the size and the first and last 16 bytes of the original, so
  the edits can be replayed on another installation ([mods](mods.md)). A picture a texture edit took goes beside
  it in `<file>.pictures\`. A mod folder inside the game folder is refused.

Every form that writes but `serve` takes `--json`; its document names what it wrote in the member `written`, an
array of objects with `file` (the path) and `bytes` (the size on disk). `thcli help <command>` gives the forms of
a command with each argument and option:

```powershell
thcli help lab set
thcli help mod recipe
```

## The forms that write

Twenty-five forms of the manifest carry `writes: true` (`thcli help --json`, the member `writes` of each form).
Eighteen of them are edits:

| form | what it changes | writes | page |
|---|---|---|---|
| `lab set <root> <file>\|<chunk> --field` | one field of a record of a pack | copy | [edit-records](edit-records.md) |
| `lab set <file> --walk` | the field a walk names from the top list of a pack, map, `.env` or `.spf`: a table of the system pack, a quest, a control of a window | copy | [edit-records](edit-records.md), [edit-interface](edit-interface.md) |
| `lab set <root> <map.omp> --entity` | one field of an entity of a map | copy | [edit-maps](edit-maps.md) |
| `lab set <pack\|file.8ld> --text` | one string of a string table | copy | [edit-text](edit-text.md) |
| `lab copy <root> <file>\|<chunk>` | a record of a pack copied under a new chunk | copy | [edit-records](edit-records.md) |
| `lab copy <root> <map.omp> --entity` | an entity of a map copied | copy | [edit-maps](edit-maps.md) |
| `lab remove <root> <file>\|<chunk>` | a record of a pack taken out | copy | [edit-records](edit-records.md) |
| `lab remove <root> <map.omp> --entity` | an entity of a map taken out | copy | [edit-maps](edit-maps.md) |
| `lab add` | a new entity of a map from a template | copy | [edit-maps](edit-maps.md) |
| `lab rewrite` | nothing: the file written back from what the parser holds, byte for byte (a check) | copy | [edit-records](edit-records.md) |
| `script <file> <name> --source-file` | a Lua script compiled into its place in a map or a pack | copy | [edit-scripts](edit-scripts.md) |
| `texture <pack> <chunk> --picture` | the picture of a texture, cube map or interface picture, from a file | copy | [edit-textures](edit-textures.md) |
| `texture <pack> <chunk> --from` | the same, from another texture of the game | copy | [edit-textures](edit-textures.md) |
| `texture <pack> <chunk> --cube-face` | the six faces of a cube map | copy | [edit-textures](edit-textures.md) |
| `texture <pack> <chunk> --add` | a texture added to a pack with its picture | copy | [edit-textures](edit-textures.md) |
| `material <pack> <chunk> --slot` | a slot of a material pointed at a texture | copy | [edit-textures](edit-textures.md) |
| `mod recipe` | several edits of one file in one session, by lines of `--set` | mod folder | [mods](mods.md) |
| `mod apply` | the edits of a recipe replayed on this installation | mod folder | [mods](mods.md) |

The other seven change nothing of the game; they write files of their own below the folder you name:

| form | what it writes | page |
|---|---|---|
| `extract <pack> <chunk> [<out>]`, `extract <pack> --all` | the raw bytes of records | [records](records.md) |
| `export` | assets of the installation in common formats with a report | [models](models.md), [maps](maps.md) |
| `map <file.omp> --csv` | the entities of a map as CSV | [maps](maps.md) |
| `texture <pack> <chunk> <out.tga>` | one face and level of a texture as a TGA picture | [textures](textures.md) |
| `video <file.bik> --frame N` | one frame of a video as a TGA picture | [sound-video](sound-video.md) |
| `serve <game root> --work` | whatever the calls of a client write into its work folder | [server](server.md) |

## What every edit keeps and recomputes

An edit changes the bytes of its field and what the file needs to stay readable, and copies every other byte as
it was:

- Every list above the changed field is laid out again (its offsets, and the form of its header by the rule the
  game's files follow). A list of more than 127 small entries is refused, since no file of the game shows what
  its writer did past that.
- The payload size in the header of a pack (bytes 12 to 15) is set to the new size of its top list.
- The length in front of a string follows the new text; a string is written in Windows-1252, the string tables
  in UTF-8, and a character Windows-1252 lacks is refused.
- The size field of a string table, 28/11 (and item 11 of 82 to 85 and 90 of `System.psp`), follows the table.
- The navigation cell 22 / 23 of an entity follows a new position, and the cell 60 of a structure piece.
- An edit of the copy of the quest file inside `System.psp` (`70/99/11`) sets its size `70/99/10`.
- The forms of one kind set what that kind keeps beside its bytes: item 19 of a pack on a copy of a record with
  a global id, field 61 on a turn of a structure piece, the size 22 and the lines 21 of a script block, the
  level list of a texture written in another shape.

Every other count or size the game keeps beside a field (the counts of a mesh, the sizes of a sound, the bones
of a model) is left as stored, and `lab set` warns when the field it sets is the source of one.

What makes this safe to rely on: every list based file of the installation (243 files, 3 307 788 748 bytes: the
packs, the 37 maps, the two bare lists) written back from what the parser holds gives the file byte for byte,
the seven console packs as the pack inside (`lab rewrite`); a field set to the value it holds gives the file
back; an edit undone gives the file back where the lists on its way follow the game's rule.

## Looking before and after

The forms that read show a field before the edit and in the copy after it, with the same arguments:

```powershell
thcli lab tree $game "Resources/Env Halfling.prp|[2196]0\0" --depth 1
thcli lab get "$game\Resources\System.psp" --walk "buyables/#7/cost"
thcli text "$game\Language\D1_MAIN.8ld" --key D1_MAIN@100@10
thcli material "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]MAT\7"
```

`lab diff <root> <key A> <key B>` compares two records field by field, a record of the game against the same
record in a copy among them. `script`, `texture`, `layout` and `map` read a copy given by its path as they read
a file of the game.

## The gates: what the game was seen to take

A gate is a file the tool wrote, carried into the game by hand and played, with what was seen. Twelve gates were
set; eleven were played.

| gate | date | what was changed, by which form | what was seen in the game |
|---|---|---|---|
| 1 | 2026-10-08 | the string table of `Interface.prp` (28/12) made longer, `lab set --walk 28/12 --value-file` | the first button of the title screen reads "New Game (TowerHeart)"; a new game starts |
| 1 | 2026-10-08 | the stair rubble of `Tower.omp` moved 4 units, `lab set --entity --field position` | the rubble stands moved on the walkway |
| 1 | 2026-10-08 | the scale range (36, 37) of the oak template `Oak A - Brown` of `Env Halfling.prp` doubled, `lab set` | the brown oaks of the Mellow Hills are larger |
| 2 | 2026-10-25 | the rubble copied 2 units along x, `lab copy --entity` | two piles of rubble stand by the fire statues |
| 2 | 2026-10-25 | the rubble, the throne and its base removed in one recipe, `mod recipe` with `remove` lines | the Tower loads; rubble and throne are gone, though 11 scripts and the chunk of item 36 name the throne pieces |
| 3 | 2026-10-29 | a `Forge Torch` placed from its template, `lab add` | the torch stands on the walkway |
| 3 | 2026-10-29 | the throne, a structure piece, turned by field 61 (once with field 21 put in, once alone) | both times the throne swung out of the room: a piece turns about the corner of its block |
| 4 | 2026-11-14 | two lines of `Language\D1_MAIN.8ld`, `mod recipe` with `text=` lines | the first subtitle of the intro of the halfling lands begins "(TowerHeart)" |
| 4 | 2026-11-14 | the cost of the 44 buyables of the Tower set to 1234, `mod recipe --batch` with 44 walks | the buy menu of the Tower shows 1234 |
| 4 | 2026-11-14 | `defaultHitPoints` (70/85) 150 to 300, a walk | read from the save files, not from the screen: a new game takes 300; a save loaded later keeps its own |
| 4 | 2026-11-14 | the tower messages set to one text in `System.psp` item 83 and another in their `.8ld` | read from the memory of the running game, not from the screen: the game builds the table from the `.8ld` |
| 5 | 2026-11-16 | the script `Msg - Tower Heart - On` of `Tower.omp` (and `- Off`), `script --source-file` | the Tower Heart shows "Press SPACE to Forge Items", and the message goes away and comes back |
| 6 | 2026-11-17 | the torso colour map of the three armours from a picture file, `texture --picture`; the brown minions given the colour map of the blue ones, `texture --from` | the armour in squares; the brown minions blue |
| 7 | not played | the quest texts in `System_Quests.spf` and in its copy inside `System.psp`, `lab set --walk` | |
| 8 | 2026-11-20 | Options in both interface packs, `lab set --walk`: a left, a text key, frames | the patch pack is read; the panel is placed by its percent field, not its pixel field; the frames set did not show |
| 9 | 2026-11-21 | item 36 of `Tower.omp` and the conditions of the lines of the jester, `script --source-file` | the condition's message stands on the screen; the fires lit by item 36 burn when the Tower loads from a save |
| 10 | 2026-11-20 | Options of `Interface Patch.prp`: two moves, a text key, a picture, as walks | every place as the rule gives it, the red ground, "New Game" |
| 11 | 2026-11-20 | a button given a frame, a panel a ground, a text set right, as walks | the frame, the ground and the text where they were set |
| 12 | 2026-11-21 | the armours: a texture at half size, one as BGRA, one with its top level alone, one added with a slot pointed at it; a picture of `Interface.prp`; `mod recipe` | all five show |

Gates 10 and 11 were made by the window document of the application, which writes the same walks a recipe holds
([edit-interface](edit-interface.md)). The pages of each kind of edit tell the gates in full.

## What has not been played in the game

Anything below may work; no gate has shown it.

- Gate 7: which of the two copies of the quest records the game reads, so any quest edit.
- `lab copy` of a record that carries a global id (a template); `lab remove` of a record of a pack.
- A field put into an entity other than field 21 of the throne at gate 3 (a seed, field 41), a turn of an
  object, a copy that keeps its script name, a structure piece placed from a template.
- A string of the tables 82, 84, 85 or 90 of `System.psp`.
- A script of a template, of a buyable or a debug command of `System.psp`, a script event of a cutscene, the
  items 33, 45, 122, 123 and 127 of a map.
- DXT3, DXT5 and BGR pictures, a cube map, a normal map turned, an RGB565 or keyed interface picture, a slot
  pointed at a texture of a system pack.
- The pictures of the selected state of a button (77, 78; gate 11 saw the highlighted state, 64 and 65, not
  drawn); field 63 of a panel, a list or a memo; a window at another resolution than 1920 x 1080.
- `lab rewrite` writes no edit; every gate file passed through the same writer.

## The application

The application `TowerHeart.exe` makes the same edits in its documents (the map, the picture, the string tables,
the system tables, the quests, the window) through one edit session per file, with undo and redo, and *File >
Save as mod folder* writes the folder and the recipe `mod recipe` writes: the file it saves and the file `mod
apply` writes from its recipe are the same bytes.
