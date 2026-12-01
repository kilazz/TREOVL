# Mods: recipes and carrying them into the game

How `mod recipe` and `mod apply` write a mod folder with a recipe, and how a mod folder is carried into the game
by hand. `mod recipe` makes several edits of one file in one session; `mod apply` replays a recipe on an
installation. The tool never writes into the installation; the files of a mod reach the game only when you copy
them there yourself.

## A mod folder

A mod folder holds the changed files in the layout of the game, each with its recipe beside it, and the picture
files of its texture edits:

```text
<folder>\Maps\Tower\Tower.omp
<folder>\Maps\Tower\Tower.omp.recipe.json
<folder>\Resources\Overlord - Armor - 01.prp
<folder>\Resources\Overlord - Armor - 01.prp.recipe.json
<folder>\Resources\Overlord - Armor - 01.prp.pictures\hip.tga
<folder>\Language\D1_MAIN.8ld
<folder>\Language\D1_MAIN.8ld.recipe.json
```

One run of `mod recipe` edits one file; several runs with the same `--out` gather several files in one folder. A
folder inside the game folder, or one whose file would land there, is refused (paths compared absolute, links
followed, case aside).

## Edits by lines: `mod recipe`

```text
thcli mod recipe <file> --game <root> --set "<locator> <field> <value>" [--set ...] [--batch "<label>"] --out <folder> [--json]
```

```powershell
thcli texture "$game\Resources\Overlord - Armor - 01.prp" "[OVERLORD_MINION]TX\13" "$work\hip.tga"
thcli mod recipe Maps/Tower/Tower.omp --game $game --set "entity=33554756 20 308.541779,168.083282,255.352905" --set "copy entity=33554756 position=306.541779,168.083282,255.352905" --set "add template=163579186 position=310.5,168,262" --out "$work\mod"
thcli mod recipe "Resources/Overlord - Armor - 01.prp" --game $game --set "texture=[OVERLORD_MINION]TX\19 size=picture @$work\hip.tga" --out "$work\mod"
thcli mod recipe Language/D1_MAIN.8ld --game $game --set "text=D1_MAIN@100@10 english (TowerHeart) Ah, you made it through the Gate, Sire!" --out "$work\mod"
```

(The first line writes a picture to give the armour, a level of the hip colour map as a TGA file.) `<file>` is
the path below the game root, forward slashes. Each `--set` is one edit, applied in order on the bytes the edits
before it left, so a record an edit moved is found again by its chunk, id, name or walk. The command prints each
edit as it went (old and new value, the lists laid out, what it recomputed) and writes the file and its recipe.
A refused line refuses the command, and nothing is written.

The lines:

| line | edit | page |
|---|---|---|
| `record=<chunk> <field> <value>` | a field of a record of a pack | [edit-records](edit-records.md) |
| `entity=<id> <field> <value>` | a field of an entity of a map | [edit-maps](edit-maps.md) |
| `walk=<path> <value>` | the field a walk names; `walk=70/92/#7/44 1234`, `walk=70/48:int32 5` | [edit-records](edit-records.md), [edit-interface](edit-interface.md) |
| `copy entity=<id> [position=<x,y,z>] [id=<id>] [keep-name]` | a copy of an entity | [edit-maps](edit-maps.md) |
| `copy record=<chunk> [chunk=<chunk>] [name=<name>] [id=<id>]` | a copy of a record of a pack | [edit-records](edit-records.md) |
| `remove entity=<id>`, `remove record=<chunk>` | an entity or a record taken out | [edit-maps](edit-maps.md), [edit-records](edit-records.md) |
| `add template=<global id> position=<x,y,z> [group=<name>] [id=<id>] [rotation=<x,y,z,w>] [seed=<n>]` | a new entity from a template | [edit-maps](edit-maps.md) |
| `text=<key> <language> <text>` | a string of a pack or a `Language/*.8ld` | [edit-text](edit-text.md) |
| `script=<name> @<file.lua>`, `script=<name> <source>` | a script compiled into its place | [edit-scripts](edit-scripts.md) |
| `texture=<chunk> [form words] @<picture>`, `... <pack>\|<chunk>`, `... faces=@<file>\|...` | the picture of a texture | [edit-textures](edit-textures.md) |
| `slot=<material> <field or role> <chunk>` | a slot of a material | [edit-textures](edit-textures.md) |

A value `@<path>` is the bytes of a file. A field the record lacks is put in at its place. A name quoted behind
`#` in a walk (`#'SlaveCamp - Halfling'`) stays one word of the line; a quote anywhere else is a character of
its word.

**A batch.** `--batch "<label>"` makes every `--set` line one edit of the session: the parts run in order, a
refused part refuses them all, and the recipe keeps them as one batch, replayed as one.

```powershell
thcli mod recipe Maps/Tower/Tower.omp --game $game --set "remove entity=33554756" --set "remove entity=33554446" --set "remove entity=33554445" --batch "rubble and throne out" --out "$work\mod-removed"
```

## The recipe

```json
{
  "version": 1,
  "file": "Maps/Tower/Tower.omp",
  "size": 2165278,
  "head": "4f4d5000240000000000000023000000",
  "tail": "efbeaddeafdeedfed21ef56317b7aa00",
  "edits": [
    {"entity": 33554756, "field": "20", "value": "308.541779,168.083282,255.352905"},
    {"copy": {"entity": 33554756}, "to": {"id": 33560316, "position": "306.541779,168.083282,255.352905"}},
    {"add": {"template": 163579186}, "to": {"group": "BASE", "position": "310.5,168,262", "id": 33560317}}
  ]
}
```

| key | meaning |
|---|---|
| `version` | 1 |
| `file` | the path below the game root, forward slashes; a path with a root, a `..`, or bytes that are no UTF-8 is refused |
| `size`, `head`, `tail` | the size of the original file and its first and last 16 bytes as hex: a replay on a file of another size or other ends is refused |
| `edits` | in order, each with `record`, `entity` or `walk`, the `field` (none for a walk) and the `value` (a file's bytes as `"file": "text"` or `"file": "hex"`); a copy `{"copy", "to"}` with the id and chunk it took; a removal `{"remove"}`; a new entity `{"add", "to"}` with its id; a string `{"text", "language", "value"}`; a script `{"script", "source"}` with the whole source; a picture `{"texture", "picture" \| "from" \| "faces", "form"}`; a slot `{"slot", "field", "texture"}`; a batch `{"batch": "<label>", "edits": [...]}` |

A recipe keeps the ids and chunks its copies and new entities took, so a replay gives the same ones. The reader
refuses text nested deeper than 256 levels.

## A recipe replayed: `mod apply`

```text
thcli mod apply <recipe.json> --game <root> --out <folder> [--json]
```

```powershell
thcli mod apply "$work\mod\Maps\Tower\Tower.omp.recipe.json" --game $game --out "$work\mod-again"
thcli mod apply "$work\mod\Resources\Overlord - Armor - 01.prp.recipe.json" --game $game --out "$work\mod-again"
```

It reads the file the recipe names from the installation of `--game`, checks its size and its first and last
bytes against the recipe, replays the edits and writes the file and its recipe into the folder, as `mod recipe`
wrote them: the same bytes. Refused: a file whose size or ends differ (another version of the game, or a file a
mod already changed), a recipe of another version, an edit that names no place or two, an edit that does not
apply (named by its number). A recipe is a way to hand a mod on without the files of the game: the receiver
makes the files from their own installation.

## Carrying a mod into the game by hand

The tool writes nothing into the installation; you copy the files. With the game closed:

1. Keep a copy of every original the mod replaces, outside the game folder: for each game file of the mod
   folder, the file of the same path below the installation.
2. Copy each game file of the mod folder over the file of the same path below the installation: `Maps\...`,
   `Resources\...`, `Language\...`. Leave out the `.recipe.json` files and the `.pictures` folders: they are for
   the tool, and whether the game passes by files it does not know is not known.
3. Start the game and look where the edit shows.
4. To take the mod out, close the game and copy the originals back.

For the folder of the lines above (the paths of an installation stand for yours):

```text
Copy-Item "$game\Maps\Tower\Tower.omp" "$work\originals\Tower.omp"
Copy-Item "$game\Resources\Overlord - Armor - 01.prp" "$work\originals\Overlord - Armor - 01.prp"
Copy-Item "$game\Language\D1_MAIN.8ld" "$work\originals\D1_MAIN.8ld"
Copy-Item "$work\mod\Maps\Tower\Tower.omp" "$game\Maps\Tower\Tower.omp"
Copy-Item "$work\mod\Resources\Overlord - Armor - 01.prp" "$game\Resources\Overlord - Armor - 01.prp"
Copy-Item "$work\mod\Language\D1_MAIN.8ld" "$game\Language\D1_MAIN.8ld"
```

What the gates taught about where an edit shows:

- Each edit seen on the screen was seen where its file is used: the title screen of `Interface.prp` at the
  start, the oaks of `Env Halfling.prp` on the Mellow Hills, the Tower on a new game or on a save loaded
  in it.
- A save keeps some values of its own: a new game took the hit points of `defaultHitPoints` from the table, a
  save made earlier kept its own (gate 4). The map edits of gates 1 to 3 were seen on a new game; the scripts of
  gates 5 and 9 on a save loaded in the Tower.
- A window both interface packs carry is read from `Interface Patch.prp` (gate 8), and the tower messages from
  their `.8ld`, not from `System.psp` (gate 4): a change in the other copy shows nothing.
- A recipe replays only on the original file. Put the originals back before making or applying a recipe for a
  file a mod has changed, or make one recipe that holds every edit of that file.

## What the gates carried

Every gate played was a set of files the tool wrote, carried in by hand with the game closed, the originals put
back after. Gate 2 removed three entities by the `remove` lines of one recipe; gate 4 was made by `mod recipe`
(`text=` lines, a batch of 44 walks, a walk) and its sets built again by `mod apply` from copies of the
originals; gate 12 by `mod recipe` with texture, copy and slot lines; gates 10 and 11 were mod folders saved by
the window document of the application. Each is told on the page of its kind: [edits](edits.md) has the list.

## What is settled and what is not

- Settled: the file `mod recipe` writes and the file `mod apply` writes from its recipe are the same bytes, and
  so is the file the application saves; the game took the files of gates 2, 4, 10, 11 and 12, made so.
- Not known: whether the game reads the tail of a pack or a map (the writer copies it); whether files the game
  does not know, left in its folders, are passed by (leave the recipes out).
