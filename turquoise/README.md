# ProjectTurquoise: the Studio as a macOS application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native macOS application: Swift, with SwiftUI
for the windows and AppKit for tables, text and the map canvas. The goal is the same as
[ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file saved by either
byte for byte the same.

**State:** every page of the Python editor is ported and compared with it. The application has not been used for real
work on a Mac yet.

| | |
|---|---|
| Processors | Intel and Apple, in one universal application |
| Oldest system | macOS 13 (macOS 26 is the last version that runs on Intel) |
| Language | Swift |
| Needs besides itself | nothing for plugins: a Python of its own is inside; the same programs as the Python editor for building games |

## What works

| Part of the Studio | Pages |
|---|---|
| World | the map editor and its tabs: tilesets, map settings, overrides, doors, draw order, field, events, objects, regions, encounters, validation; new worlds and maps |
| Assets | pictures, palettes, sprites, fonts, screens, animations and the other asset editors |
| Scripts | the scripts and their checks, and the opcode extensions |
| Battle | Content, Structure and Logic, with previews, the presenter and the test bench |
| Bestiary | dexes, entries, areas, research tasks, rules and values |
| Audio | songs, instruments, samples and sound effects, with listening |
| Project | settings, code page, builds, test saves, upgrades, new games from templates, import |
| Plugins | which plugins a game uses, their data, commands, checks and windows |

## Two layouts

The first start asks how the program should look; Settings (Cmd+,) changes it at any time, without closing the game:

- **Mac** (the default): every page and its parts in a sidebar with a search, back and forward, the builds as buttons
  in the toolbar, what belongs to the chosen thing in an inspector at the right (Ctrl+Cmd+I), and a page's explanation
  behind a help button. A list's actions are below it as + and -, in its context menu and on keys (Delete, Option+Up
  and Option+Down).
- **Python editor**: the layout and the buttons of the Python editor, for those who use both.

Both show the same pages and change the same files. The choice and the panes' sizes are kept in
`~/Library/Application Support/CapsuleCreatures/studio.json`. `--view native`, `--view python` or `--view ask` on the
command line shows one this time only.

What differs from the Python editor:

- A plugin's own panel opens in the Python editor: the native panels of plugin API 4 aren't drawn here yet, and a plugin
  that brings Qt windows of its own is refused. Map tools, map overlays and bestiary tabs of plugins are there only, too.
- "Record performance" in the Help menu is left out: it measures the Python program.
- `turquoise` has the commands of `jade`, not every command of `capsule-studio`.
- A whole number written as `true` is refused. Python reads it as 1.

## Building

On macOS with Xcode 16 or later:

```
packaging/make_app.sh dist
open "dist/CapsuleCreatures Studio.app"
```

The application holds a Python of its own (`../packaging/complete_editor.py` downloads it and joins its builds for both
processors), the toolkit's Python package, which runs plugins, and the engine that `CAPSULE_ENGINE` names or that lies
beside the toolkit. Started without them, it uses the Python installed on the computer. On Linux everything but the windows builds and runs, with Swift 6.2:

```
swift test                                        the unit tests
TURQUOISE_TEST_ENGINE=ENGINE_FOLDER swift test    with those that use the engine's samples
```

## Command line

`turquoise` does the editor's work without a window, on macOS and Linux:

```
turquoise check FILE                    compile every map of a world
turquoise render FILE MAP OUT.png       draw a map, border included
turquoise edit FILE MAP ACTIONS.json    run the map editor's actions and save
turquoise dump FILE                     print every map's compiled data as JSON
```

## Where things are

Everything but the controls is in `Sources/TurquoiseCore`, which knows no Apple system and is tested on Linux. A page
returns what it shows as a tree of nodes (`Panels/Node.swift`), and the application draws each node with a native
control. So the tests use a page as a person does, without a window.

| Folder | Holds |
|---|---|
| `Sources/TurquoiseCore/Json`, `Text` | JSON values that keep key order, read and written in the manifests' layout |
| `Sources/TurquoiseCore/Documents` | `Document` (one file: data, undo, unsaved state), steps across files, the shared `Workspace` |
| `Sources/TurquoiseCore/Worlds`, `Tilesets`, `Editing`, `Drawing` | the world's data, the map editor's actions, pictures of maps |
| `Sources/TurquoiseCore/Compilers` | the engine's compilers as far as the editor uses them: maps, events, scripts, battles, bestiary |
| `Sources/TurquoiseCore/Assets`, `Audio`, `Battle`, `Bestiary`, `Project`, `Plugins`, `Scripts` | what each page edits, without the page |
| `Sources/TurquoiseCore/Panels` | the nodes, questions to the user, and `SilentHost`, which answers them in tests |
| `Sources/TurquoiseCore/Pages`, `WorldPanels` | `Studio` (the open game), its pages, and the World page's tabs |
| `Sources/TurquoiseCore/Pages/Native` | how the Mac layout arranges those same pages: places, panes, the actions of lists |
| `Sources/TurquoiseApp` | the application: `Panels/` draws the nodes, `Maps/` is the map editor, `Controls/` what both share, `Native/` the Mac layout, `Views/` the choice between the layouts |
| `Sources/TurquoiseCli` | the `turquoise` command |
| `Sources/TurquoiseProbe` | answers the comparisons' questions; not part of the application |
| `python/plugin_host.py` | runs plugins in a program of their own |
| `Tests/TurquoiseCoreTests` | the unit tests |
| `Tests/parity` | the comparisons with the Python editor and the engine's tools |
| `packaging` | makes the application, and starts each of its pages on the sample games |

## Comparing with the Python editor

Each `Tests/parity/compare_*.py` gives the same random or damaged data to the port and to Python, and compares the
results, the messages and the saved files. They need an engine checkout and the probe:

```
swift build --product TurquoiseProbe
python3 Tests/parity/compare_battle.py --engine ENGINE_FOLDER --probe .build/debug/TurquoiseProbe
python3 ../jade/tests/parity/compare_with_onyx.py --engine ENGINE_FOLDER --toolkit .. --jade .build/debug/turquoise
```
