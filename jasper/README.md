# ProjectJasper: the Studio as a Haiku application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Haiku application, in C++ with Haiku's
own Interface Kit: no Qt, no GTK. It does everything the Python editor does, on the same files, and a file saved by
either is byte for byte the same. Everything it needs to check or compile a game's data is C++ too, including the
engine's compilers.

## What works

All of it was tried on Haiku (a nightly build of the 64-bit version).

| Part of the Studio | State |
|---|---|
| World: map editor, tilesets, events, objects, encounters, levels, movement modes, behaviors, doors, interactions, field, locations, regions, override sets, bestiary | done |
| Assets: sprites, animation scripts and scenes, affine animations, scanline effects, doors, texts, credits, fonts, text boxes, menu styles, screen graphics, screen plans, scripting extensions | done |
| Scripts: source editor, problems, declaring and renaming, placeholders, terms | done |
| Battle: structure, content, logic, formulas, test bench, calculator, saves | done |
| Audio: songs, MIDI, instruments, samples, rendering and listening | done |
| Project: settings, code page, field frame, texts, what a build uses | done |
| Build bar, new games and samples, imports, upgrades, override sets, recorder of slow moments | done |
| Plugins: connectors, commands, data forms, export and import; panels of their own open in the Python editor | done |

Differences that are meant:

- A plugin's own panel, map tool or Bestiary tab opens in the Python editor. On Haiku its windows need the package
  `pyside6_python3.14` (or the one for your Python) from HaikuPorts, because PyPI has no PySide6 for Haiku.
- Commands that the Python editor has only on its command line (`capsule-studio ...`) stay there.
- GIF and JPEG pictures are read by Haiku's Translation Kit.
- The Code page does not show the Unicode names of characters.
- Names that aren't text and `{}` where a list belongs are refused, as in ProjectJade.

## Building

On 64-bit Haiku with `pkgman install cmake ninja zlib_devel gcc`:

```
cmake -S . -B build -G Ninja
ninja -C build
build/ProjectJasper path/to/reference/project.json
```

The folder `data` beside the program holds the templates of new games; it has to stay there. The program finds the
engine the way the Python editor does: near the game, near the program, or through `CAPSULE_ENGINE`.

On Linux and macOS (CMake, a C++20 compiler and zlib) the same commands build everything but the application: the
command line program, the unit tests and the helper of the comparisons.

### The application from another system

A Haiku cross-compiler builds the application on Linux. `build/scripts/build_cross_tools_gcc4` of Haiku's own source
makes one; `HAIKU_CROSS` is its folder, with Haiku's headers and libraries (`/boot/system/develop` and
`/boot/system/lib`) under `sysroot`:

```
cmake -S . -B build-haiku -G Ninja --toolchain cmake/haiku-x86_64.cmake -DHAIKU_CROSS=path/to/cross-tools
ninja -C build-haiku
```

A cross-compiler that was built without the shared libgcc needs
`-DCMAKE_EXE_LINKER_FLAGS="-Wl,--no-as-needed -lgcc_s"`. Without it the first C++ exception ends the program.

Close the program before you copy a new one over it: Haiku loads parts of a running program from its file.

## Command line

`jasper` does some of the editor's work without a window, on any system. `jasper` alone lists every command.

```
jasper check FILE                    compile every map of a world
jasper render FILE MAP OUT.png       draw a map, border included
jasper edit FILE MAP ACTIONS.json    run the map editor's actions and save
jasper dump FILE                     print every map's compiled data as JSON
jasper regions COMMAND FILE ...      show and change the worlds tree and its rules
```

## Where things are

| Folder | Holds |
|---|---|
| `src/core/json` | JSON values that keep key order; reading and writing in the manifests' layout |
| `src/core/documents` | `Document` (one file: data, undo, unsaved state), `EditGroup` (one step across files), `Workspace` (the open files, which the pages share) |
| `src/core/compilers` | the engine's compilers in C++: maps, tilesets, scripts' world data, battles, effects, rulesets, assets, animations, audio, bestiaries |
| `src/core/scripts`, `sequences`, `game_text` | the script language, sequences, code pages and text markup |
| `src/core/worlds`, `world_edits`, `tilesets` | `World` and every change the World page can make |
| `src/core/assets`, `audio`, `battles`, `bestiaries`, `project`, `games`, `builds`, `plugins`, `saves` | what the other pages read and change |
| `src/core/panels` | `Node`, `Panel` and what goes with them (see below) |
| `src/core/pages` and `*_panels` | the pages and their panels, as nodes |
| `src/core/editing`, `drawing` | `MapSession`, the map editor without a window; pictures of maps |
| `src/core/programs` | starting other programs and reading what they print |
| `src/cli` | the `jasper` command |
| `src/app` | the application: `StudioWindow`, `panels/` (a Haiku control for each node), `maps/` (the map editor), sound |
| `tests/core` | unit tests |
| `tests/probe`, `tests/parity` | the comparisons with the Python editor: a helper program, and the scripts that ask it |
| `tools` | `make_unicode_tables.py`, which writes `src/core/unicode_tables.inc` from Python's Unicode data; `draw_icons.py`, which draws the icons into `src/app/icons.rdef` |

`../CODE_MAP.md` lists every class and function.

### Pages are nodes

A page is written once, without Haiku: it gives a tree of nodes (`src/core/panels/node.h`: a button, a list, a table,
a picture, ...), and `src/app/panels` turns each into a control of the Interface Kit and keeps it up to date when the
page gives a new tree. The unit tests press the nodes of the same tree. A page asks the window for everything else (a
file, a question, a sound) through `PanelHost`; the tests answer those with `SilentHost`.

The Battle page is 43 panels in `battle_panels`, a file each or so; they share their fields, lists and tables through
`battle_panels/fields.h` and the `*_part` files.

### Two views

The user chooses how the application is arranged before it opens for the first time (`ViewChoiceWindow`), and can change
it in the View menu (`src/core/settings/view_setting.h` keeps the choice).

- **A window for each page**, the default, made for Haiku: `StudioWindow` is a small main window with the build buttons
  and a button for each page, and a `PageWindow` shows a page. Haiku's Stack and Tile joins them as the user likes. The
  windows come back where they stood.
- **Python editor's layout**: `StudioWindow` holds the list of pages and the page in front.

Both show the same pages and controls.

### Icons

Buttons show an icon beside their words, in the style of the toolbars of Haiku's own applications. A panel does not
choose it: `src/core/panels/icon_names.cpp` lists which first words stand for which icon, so that "Remove" looks the same
on every page. The icons are vector pictures described in `tools/draw_icons.py`; run it after a change there.

### Rules

- Nothing in `src/core` knows about Haiku.
- Every Haiku window runs in a thread of its own. The open files belong to the main window: a dialog never touches them,
  it sends the main window a task to run (`src/app/tasks.h`).
- The main window and the pages' windows share one lock. Each holds it while it handles a message, and takes it after its
  own window's lock. So whoever holds it never waits for another window: it sends that one a message.
- Work that takes long runs beside the window on copies, and its result comes back as a task.
- Functions that Haiku calls (`Draw`, `MessageReceived`, ...) keep its names; everything else is `snake_case`.
- Tabs are `PageTabs`, not `BTabView`: Haiku does not lay out a hidden tab again when the window's size changes.

## Staying the same as the Python editor

`tests/parity` gives the Python editor and the engine's tools the same work as Jasper, on the engine's own games and on
random changes of them, and compares what comes out: compiled data, saved files, messages, pictures and sounds.

```
JASPER_TEST_ENGINE=path/to/engine ctest --test-dir build
python3 tests/parity/run_all.py --engine path/to/engine --toolkit .. --build build
python3 ../jade/tests/parity/compare_with_onyx.py --engine path/to/engine --toolkit .. --jade build/jasper
```

`run_all.py` takes names of comparisons to run only those, `--rounds` for more random cases and `--seed` for others.
`try_pages.py` presses a page's controls at random to find what ends the program.

A change to the engine's compilers in `tools/` or to `editor/capsule_studio/core` needs the same change here; the
comparisons fail until it is made. They also run on GitHub (`.github/workflows/jasper.yml`), against the engine's
main branch. GitHub has no Haiku machines, so the application itself is only built by hand.
