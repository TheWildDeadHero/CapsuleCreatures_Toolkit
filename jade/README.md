# ProjectJade: the Studio as a Windows application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Windows application: C#, WinUI 3
controls, and Direct2D canvases through Win2D. The goal is everything the Python editor does. Both edit the same
files, and a file saved by either is byte for byte the same.

## What works

Every page of the Python editor is here: World (maps, tilesets, regions, doors, events, objects, encounters, locations,
field rules, bestiary), Assets, Scripts, Battle, Project and Audio, with the Build buttons, new games, samples, upgrades
and plugins. Sound is rendered by the program itself, without the engine's build tools.

### Two views

The first start asks how the program should look; Settings (Ctrl+,) changes it at any time, without closing the game:

- **Windows** (the default): the pages and their parts at the left, a search for them in the title bar (Ctrl+E), back
  and forward, the builds as buttons above the page, and panes that can be closed and resized. A list's actions are
  icons above it, and are in its context menu and on keys (Delete, F2, Alt+Up and Alt+Down).
- **Python editor**: the layout and the buttons of the Python editor, for those who use both.

Both show the same pages and change the same files. The choice and the panes' sizes are kept in
`%LOCALAPPDATA%/CapsuleCreatures/studio.json`.

### Differences

What works in another way, or not yet:

| Part | State |
|---|---|
| Plugins | their data, commands, checks and importers work here; a plugin's own panels, map tools and overlays open in the Python editor, which must be installed |
| Reports of the command line | `jade` has the commands below; the Python editor's many others are not ported |
| Record performance | times by panel, not by function |
| Colors | typed or picked in fields, not in a dialog |
| Battle lists | reordered with Up and Down, not by dragging; values change in place, without an Apply button |
| Target packages of a game's own | only the built-in ones are read; a game whose `"targets"` names its own needs the Python editor |
| Effect items of a build | sorted with a choice above the table, not by its headings |
| Very large game blocks of a test save | above 64 KiB the form shows the bytes the save states, not the zeros after them |

## Building

On Windows 10 (1809) or later, with the .NET 10 SDK or Visual Studio 2026:

```
dotnet publish src/Jade.App -c Release -p:Platform=x64 -o app
app/ProjectJade.exe path/to/reference/project.json
```

The result needs no installer and no runtime. Plugins and game builds run Python code; this puts a Python of its own,
that code and the engine beside the program, so its users install no Python (`../packaging/complete_editor.py`; for
ARM64, `windows-arm64`):

```
python ../packaging/complete_editor.py windows-x64 app
```

Without that it uses the Python installed on the computer. On Linux and macOS the core, the command line and the tests build and
run, and the application's code can be checked, but not linked or started:

```
dotnet test tests/Jade.Core.Tests
dotnet build src/Jade.App -t:Compile
```

## Command line

`jade` does the editor's work without a window, on any system:

```
jade check FILE                    compile every map of a world
jade render FILE MAP OUT.png       draw a map, border included
jade edit FILE MAP ACTIONS.json    run the map editor's actions and save
jade dump FILE                     print every map's compiled data as JSON
```

## Where things are

| Folder | Holds |
|---|---|
| `src/Jade.Core/Panels` | what a page consists of: nodes (fields, lists, tables, pictures) and the panels that return them; a host for tests |
| `src/Jade.Core/Pages` | the Studio, its pages and their panels, by page |
| `src/Jade.Core/Pages/Native` | how the Windows view arranges those same panels: places, panes, the actions of lists |
| `src/Jade.Core/Json`, `Documents`, `Text` | JSON values and file layouts; files with undo, shared by all pages; code pages and texts |
| `src/Jade.Core/Compilers` | the engine's compilers in C#: maps, worlds, assets, scripts, battles, effects, sequences, audio |
| `src/Jade.Core/Worlds`, `Editing`, `Drawing`, `Fields`, `Bestiaries` | what the World page edits; `MapSession`, the map editor without a window |
| `src/Jade.Core/Assets`, `Audio`, `Battles`, `Scripts` | what those pages edit; `Audio/Playback` is the engine's mixer |
| `src/Jade.Core/Packages` | what a game can be built for: the target packages in `../peridot/targets`, built into the program |
| `src/Jade.Core/Projects`, `Games`, `Builds`, `Saves`, `Plugins`, `Engine` | the project file, new games, builds, test saves, plugins, the engine's folder and programs that are started |
| `src/Jade.Cli` | the `jade` command, and the functions the comparison calls (`Probes`) |
| `src/Jade.App` | the application: `MainWindow`, `Views/` (the choice, the Python editor's layout), `Native/` (the Windows layout), `Panels/` (a control for each kind of node), `Maps/` (the map editor), `Controls/` |
| `tests/Jade.Core.Tests` | unit tests; those that need the engine look for it in `CAPSULE_ENGINE` |
| `tests/parity` | the comparisons with the Python editor and the engine's tools |

Rules: nothing in `Jade.Core` knows about windows; the application only shows nodes and passes input on, so the command
line and the tests run the same code as a click. `PORTING.md` says how a part is written and checked.

## Staying the same as the Python editor

The compilers and the editing exist twice: in Python and here. Each `tests/parity/compare_*.py` keeps one part the same.
It gives both sides the engine's sample games, random edits and damaged files, and compares what they compile, write
(byte for byte) and refuse (word for word):

```
python3 tests/parity/run_all.py --engine ../../engine --toolkit .. \
   --jade "dotnet src/Jade.Cli/bin/Release/net10.0/jade.dll"
```

A change to one of the engine's tools or to `editor/capsule_studio/core` needs the same change here; the comparison fails
until it is made.
Where Python stops with an internal error on a damaged file, Jade refuses it with a message; the comparisons leave
those files out, and a comment there says so.

Both sides compile a map as the game's build does: in a world with a `worlds` tree, with the rules of the map's
subregion, region and world filled in. A map's `flight_menu`, `transition`, `fade_rules` and `rule_modules` need such
a tree.
