# Building

## Layout

```
src/core        foundation: binary reader/writer, results, log, files, jobs, json
src/container   the list/record container shared by every game file; packs; structure tree
src/formats     geometry · image · map · audio · video · script · text · shader · effect · interface · save
src/render      OpenGL 4.5 renderer (no Qt)
src/export      exporters (glTF, images, media, tables)
src/project     project files and the asset catalog
src/lab         format research bench: field schema, class statistics, hex with field marks,
                record diff, value search, and the Qt-free half of the Format Lab window
src/app         Qt 6 application (launcher, main window, panels, viewport)
src/cli         thcli — the command line tool, one command per reader (see command-line.md)
tests           Catch2 unit tests and tests over a real installation
guide           the pages of the guide, baked into thcli
doc             this documentation
media           the pictures its pages show
scripts         environment setup (setup_env.ps1, install_qt.py)
```

## Build

Requirements: CMake 4.1+ (for the Visual Studio 2026 generator), Visual Studio 2026 with the
*Desktop development with C++* workload, and for the application Qt 6.12 plus vcpkg.
`scripts/setup_env.ps1` installs all of it (Visual Studio and CMake through winget, Qt through
`scripts/install_qt.py` — no Qt account needed — and vcpkg into `D:\vcpkg`); it sets `TH_QT_DIR`
and `VCPKG_ROOT` for the current user.

```powershell
cmake --preset vs2026-vcpkg          # everything: Qt application, renderer, CLI, tests
cmake --build --preset vs2026-vcpkg-release
ctest --preset vs2026-vcpkg-release  # set TH_GAME_ROOT=<game folder> for the tests over a real installation

cmake --preset vs2026                # core libraries and thcli only, no third-party packages
```

Older presets (`vs2022*`, `vs2019*`) exist for machines without Visual Studio 2026. Output:
`build/<preset>/bin/<Config>/TowerHeart.exe` (Qt deployed next to it), `thcli.exe`, `th_tests.exe`.

### Archive

`scripts/package.ps1` builds the distribution archive from a built tree (`-BuildDir build/vs2026-vcpkg` by
default, `-OutDir dist`): `dist/TowerHeart-<git describe>-win64.zip` with `TowerHeart.exe` and `thcli.exe`, the
Qt runtime put in place by `windeployqt`, the Microsoft C++ runtime, `LICENSE`, `THIRD_PARTY.md`, `README.md`, the pages of `doc/` with
the pictures of `media/` they show, the pages of `guide/` and a `licenses/` folder. The install rules are in `cmake/TowerHeartPackage.cmake`; `cmake --install` gives the
same folder. After packing, the script unpacks the archive and starts `thcli.exe --help` and `TowerHeart.exe`
with an empty `PATH` (`-SkipApp` leaves the window out, `-NoSmoke` the whole test). The archive needs
Windows 10 version 1903 or later; the `package` job of the CI workflow builds one and keeps it as an
artifact.

### CI

`.github/workflows/ci.yml` runs once per change: on a pull request to `main` and on the push of a merge into
`main`; a push of a branch alone starts nothing, and a new push to a pull request cancels the run it
supersedes. `format` checks the tree with clang-format and `build` builds with warnings as errors and runs
`th_tests`; `package` builds the archive on `main` only, or when the workflow is started by hand.
