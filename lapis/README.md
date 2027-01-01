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

## Where things are

| Folder | What it holds |
|---|---|
| `core/src/json`, `documents` | JSON that keeps its layout, documents with undo, one document per file |
| `core/src/worlds`, `map_contents`, `editing`, `drawing` | worlds, tilesets, events, objects, encounters, locations, painting on maps |
| `core/src/scripts`, `vm_extensions` | scripts and the script machine's extensions |
| `core/src/assets`, `animation`, `texts`, `screens` | sprites, animations, texts, fonts, text boxes, screens |
| `core/src/battle`, `bestiary` | battle data, its structure and logic, the bestiary |
| `core/src/audio` | songs, instruments, samples, MIDI import, the renderer for previews |
| `core/src/project`, `plugins` | game projects, builds, samples and templates; plugins |
| `core/src/compilers` | the engine's compilers (`tools/*.py` there), for checks and previews |
| `core/src/studio` | the window as data: `form.rs` (controls), `canvas.rs` (pictures), `page.rs` (a page), `window.rs`, and a folder per page |
| `cli/src` | `studio-native`: the same commands as `capsule-studio` |
| `bridge/src`, `app/src` | the window object for Qt, and the KDE controls that show it |
| `tests/parity` | the comparisons with the Python editor and the engine |

To add or change an editor, change its page in `core/src/studio`: both applications show it. Only a new kind of
control needs work in `app/src` and in `../carnelian/src`.

## Plugins

A plugin's connector and its data forms work here. Its Python code runs in one Python process beside the window, and
its own panels open in a window of the Python editor on the same game. Both need Python with the packages in
`toolkit/requirements/`, and the toolkit beside the program or in `CAPSULE_TOOLKIT`. Nothing else needs Python, except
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
