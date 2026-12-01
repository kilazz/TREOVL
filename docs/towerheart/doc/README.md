# Documentation

The pages of this folder describe TowerHeart as a program: how to start it, the window, the command line, the
exports, how it is built and how its code is laid out. What the files of the game are, every edit with a line
that runs it, how a mod reaches the game and the functions the scripts call are in the guide.

| page | what it holds |
|---|---|
| [getting-started.md](getting-started.md) | the archive, a first project, and the window step by step: find, look at, export, edit, place, the Outliner, the tabs |
| [application.md](application.md) | `TowerHeart.exe` and its switches: documents, the Format Lab, the Map panel, the edits of a map and of a texture, the Localization, System tables, Quests and interface documents; the project file |
| [command-line.md](command-line.md) | `thcli`: the help and the manifest, the exit codes and `--json`, every group of commands, the Format Lab, the guide, the server, the options |
| [exporting.md](exporting.md) | what `export` writes for each kind of asset, the layout of the output and its report |
| [limits.md](limits.md) | what the tool does not do, and whose the game is |
| [building.md](building.md) | the layout of the sources, the build, the archive, the CI |
| [architecture.md](architecture.md) | for a reader of the code: the libraries of `src/`, the way a file goes from the disk to the screen and to an edit, where a new format, command form or document is added |

## The guide

The guide is a set of Markdown pages in [guide/](../guide/start.md), baked into `thcli` when it is built and
carried by the archive as a folder. Start with [guide/start.md](../guide/start.md): it says how the pages are
laid out, how their command lines are written (`$game` for the installation, `$work` for a folder of your own)
and what a fact, a guess and a gate mean in them. The tool prints the same pages:

```powershell
thcli guide
thcli guide start
thcli guide --search "mod folder"
```

A client program of the server reads them as resources (`towerheart://guide/<id>`); see
[guide/server.md](../guide/server.md).
