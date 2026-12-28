# ProjectJade: the Studio as a Windows application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Windows application: C#, WinUI 3
controls, and Direct2D canvases through Win2D. The goal is everything the Python editor does. Both edit the same
files, and a file saved by either is byte for byte the same.

## What works

| Part of the Studio | State |
|---|---|
| Map editor: painting, layers, attributes, border, palette, map groups, new maps, tilesets, undo, save | first version |
| Tileset tab, map settings, doors, overrides, world validation | not yet |
| Events, objects, locations, encounters, bestiary | not yet |
| Assets, Scripts, Battle, Project and Audio pages, Build buttons | not yet |
| Plugins | not yet |

In the map editor itself, these are still missing: dragging maps between groups (a right click has **Move to**),
plugin tools and overlays, New world, and the recent files list.

## Building

On Windows 10 (1809) or later, with the .NET 10 SDK or Visual Studio 2026:

```
dotnet publish src/Jade.App -c Release -p:Platform=x64 -o app
app/ProjectJade.exe path/to/reference/project.json
```

The result needs no installer and no runtime. On Linux and macOS the core, the command line and the tests build and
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
| `src/Jade.Core/Json` | JSON values that keep key order; reading and writing in the manifests' layout |
| `src/Jade.Core/Documents` | `Document` (one file: data, undo, unsaved state) and `EditGroup` (one step across files) |
| `src/Jade.Core/Worlds` | `World`; a map's layers, cells, dictionary, border and groups |
| `src/Jade.Core/Compilers` | the engine's tileset and map compilers in C#, palettes, PNG files, shapes |
| `src/Jade.Core/Drawing` | pictures of maps and metatiles |
| `src/Jade.Core/Editing` | `MapSession`: the map editor's state and actions without a window; strokes; palette layout |
| `src/Jade.Cli` | the `jade` command |
| `src/Jade.App` | the application: `MainWindow`, `Controls/` (shared), `Maps/` (the map editor) |
| `tests/Jade.Core.Tests` | unit tests |
| `tests/parity` | the comparison with the Python editor |

Rules: nothing in `Jade.Core` knows about windows; the application only shows a session and passes input on, so the
command line and the tests run the same code as a click.

## Staying the same as the Python editor

The compilers exist twice: in the engine (Python, what the build runs) and here. `tests/parity/compare_with_onyx.py`
keeps them the same. On every world of the engine it compares compiled maps field by field, saved files byte for byte
after random edits, and which damaged files are refused:

```
python3 tests/parity/compare_with_onyx.py --engine ../../engine --toolkit .. \
   --jade "dotnet src/Jade.Cli/bin/Release/net10.0/jade.dll"
```

A change to the engine's `map_compiler.py` or to `editor/capsule_studio/core/maps.py` needs the same change here;
the comparison fails until it is made. Two differences are intended: Jade refuses names that aren't text and `{}`
where a list belongs, and it paints a layer whose chunk grid is `null`, where the Python editor stops with an error.
