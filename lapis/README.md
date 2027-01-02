# ProjectLapis: the Studio as a KDE application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Linux application for KDE Plasma. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

| | |
|---|---|
| System | Linux, KDE Plasma (Qt 6.5 or later, KDE Frameworks 6) |
| Interface | C++20, in `app/` |
| Core | Rust, in `core/` (documents, worlds, battles, compilers and the pages as data) |
| Joined by | CXX-Qt, in `bridge/` |
| Without a window | `cli/`, the tools' command line |

The core knows nothing about windows: a page is a list of elements with values, and each application shows it with its
own controls. [ProjectCarnelian](../carnelian/README.md) uses the same core.

## Building

```
cmake -S lapis/app -B build/lapis -G Ninja -DCMAKE_BUILD_TYPE=Release
ninja -C build/lapis
build/lapis/bin/projectlapis [PROJECT.json]
```

It needs Rust 1.93, CMake, Extra CMake Modules, Qt 6 (Widgets, Multimedia) and the KDE Frameworks named in
`app/CMakeLists.txt`. Opening a game needs the engine beside it, or its folder in `CAPSULE_ENGINE`.

As a Flatpak for x86_64 and ARM64 computers: [packaging/flatpak](../packaging/flatpak/README.md).

## Views

The first start asks how the Studio should look and work; *Settings > Configure CapsuleCreatures Studio...*
(`Ctrl+Shift+,`) changes it at any time, and what is open stays open with its unsaved changes.

- **KDE Plasma** (the usual one) looks and works like KDE's own applications: every page and part in a sidebar with a
  filter (`Ctrl+K`, `F9` hides it), the page with its tools above it, panels that can be moved, closed and brought back
  (*View > Panels*), menus and tool bars that can be hidden, a list's actions above it, in its context menu and on keys,
  a search for every action (`Ctrl+Alt+I`), and shortcuts that can be changed.
- **Python editor** is the layout of the Python editor: the pages at the left, their parts in tabs.

## Where things are

| Folder | What it holds |
|---|---|
| `core/src/json`, `documents` | JSON that keeps its layout, documents with undo, one document per file |
| `core/src/worlds`, `map_contents`, `editing`, `drawing` | worlds, tilesets, events, objects, encounters, locations, painting on maps |
| `core/src/scripts`, `vm_extensions` | scripts and the script machine's extensions |
| `core/src/assets`, `animation`, `texts`, `screens` | sprites, animations, texts, fonts, text boxes, screens |
| `core/src/battle`, `bestiary` | battle data, its structure and logic, the bestiary |
| `core/src/audio` | songs, instruments, samples, MIDI import, the renderer for previews |
| `core/src/packages` | what a game can be built for: the target packages in `../peridot/targets`, built into the program |
| `core/src/project`, `plugins` | game projects, builds, samples and templates; plugins |
| `core/src/compilers` | the engine's compilers (`tools/*.py` there), for checks and previews |
| `core/src/studio` | the window as data: `form.rs` (controls), `canvas.rs` (pictures), `page.rs` (a page), `window.rs`, and a folder per page |
| `cli/src` | `studio-native`: the same commands as `capsule-studio` |
| `bridge/src`, `app/src` | the window object for Qt, and the KDE controls that show it |
| `core/src/studio/native` | how the native views arrange a page: tools, panels, the main part |
| `app/src/native` | the KDE Plasma view: the sidebar, a page with its panels, menus and tool bars |
| `app/src/python_view.*` | the Python editor's layout |
| `app/src/view_chooser.*`, `settings_dialog.*` | the choice of the view at the first start and later |
| `tests/parity` | the comparisons with the Python editor and the engine |

To add or change an editor, change its page in `core/src/studio`: both applications show it. Only a new kind of
control needs work in `app/src` and in `../carnelian/src`.

## Plugins

A plugin's connector and its data forms work here. Its Python code runs in one Python process beside the window, and
its panels, Bestiary tabs and map tools' settings are part of this window, drawn with its own controls: the process
sends a panel's form and the changes the user's actions make, and the window shows the form and makes each change as one undo
step. That needs Python and the toolkit, beside the program or in `CAPSULE_TOOLKIT`, but no PySide6.

A plugin that builds windows with PySide6 is refused, as in the Python editor. Nothing else needs Python, except
building a game, as the engine's build runs its own tools.

## Checks

```
export CAPSULE_ENGINE=ENGINE CAPSULE_TOOLKIT=TOOLKIT
cd lapis && cargo test && cargo clippy --all-targets
cargo build --release -p studio-cli -p studio-core --bins --example drive_page
python3 tests/parity/run_all.py --engine ENGINE --toolkit TOOLKIT --native target/release/studio-native
```

`run_all.py` gives random commands, wrong values and damaged files to both programs and compares output and files. With
PySide6 it also drives the pages of both editors with the same steps. `record_commands.py` and `replay_commands.py`
record the commands of the Python editor's tests and replay them here. Use Python 3.13 or older: 3.14 words some errors
of a command line differently. `.github/workflows/linux-ports.yml` runs all this but the pages, and keeps pictures of
both applications.
