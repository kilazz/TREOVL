# Start here

How to read this guide of TowerHeart: what its pages hold, how the command lines in them are written, and
what a fact, a guess and a gate mean in them.

The guide is for someone who has Overlord installed and the tool beside it. It says what the files of the game
are, how to look at each with `thcli`, every edit the tool makes and what the game was seen to take of it, and
the functions the scripts of the game call. It is baked into `thcli`: the pages need no file beside the tool.

## Reading the guide

```powershell
thcli guide
thcli guide start
thcli guide --search "cube map"
```

`thcli guide` lists the pages: the id, the size, the title and one line of what each holds. `thcli guide <page>`
prints a page as it is written, in Markdown. `thcli guide --search <text>` prints every line that holds the
text, case aside, with its page, the heading it stands under and its line; `--limit` says how many lines (100
unless given, 0 for all) and the output says when it cut. Each takes `--json`.

A client program of `thcli serve` reads the same pages as the resources `towerheart://guide/<id>`, or through
the tools `guide`, `guide_page` and `guide_search` (see [server](server.md)).

## The pages

| subject | pages |
|---|---|
| the files of the game | [installation](installation.md), [records](records.md), [maps](maps.md), [models](models.md), [textures](textures.md), [sound-video](sound-video.md), [effects-actions](effects-actions.md), [texts](texts.md), [scripts](scripts.md), [quests](quests.md), [interface](interface.md), [system-pack](system-pack.md), [saves](saves.md) |
| the edits | [edits](edits.md) (every edit in one table), [edit-records](edit-records.md), [edit-maps](edit-maps.md), [edit-text](edit-text.md), [edit-scripts](edit-scripts.md), [edit-textures](edit-textures.md), [edit-interface](edit-interface.md), [mods](mods.md) (a mod folder and how it is carried into the game) |
| the scripts of the game | [functions](functions.md) (the index and a page for each group), [functions-running](functions-running.md), [functions-language](functions-language.md), [functions-uncalled](functions-uncalled.md) |
| a client program | [server](server.md) |

## The command lines

The lines of the pages are written for Windows PowerShell and run as they stand once two variables are set:
`$game`, the folder of the installation (the one that holds `Resources` and `Maps`), and `$work`, a folder of
your own that the lines that write put their files in.

```text
$game = "C:\Program Files (x86)\Steam\steamapps\common\Overlord"
$work = "$env:USERPROFILE\Documents\Overlord work"
New-Item -ItemType Directory -Force $work
Set-Alias thcli "<the folder of the tool>\thcli.exe"
```

The paths of the game hold blanks, so a path is quoted: `"$game\Resources\Character Beetle.prp"`. A record of
a pack is the file and its chunk behind a bar: `"$game\Resources\Character Beetle.prp|[FIRE_BEETLE]MAT\0"`.
`thcli help` lists every command, `thcli help <command>` its forms, and `thcli help --json` the same as a
manifest for a program.

The tool never writes into the game. A line that edits writes a copy of the file, or a mod folder with the
files and the recipe of the edit, below the folder it is given; a mod reaches the game only when you copy its
files there yourself ([mods](mods.md)).

## Facts, guesses and gates

A page says a thing as a fact when it is proven: by a count over every file of the installation it applies to,
by a round trip (every file of a kind read and written back byte for byte), or by a gate. Anything else is said
as a guess ("not proven: ...") or left out, and what nobody knows is "not known".

A gate is a file the tool wrote, played in the game: the change, what was seen in the game and the date. The
pages of the edits name the gate behind each edit and say what has not been played.
