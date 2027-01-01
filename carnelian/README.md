# ProjectCarnelian: the Studio as a GNOME application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Linux application for GNOME. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

| | |
|---|---|
| System | Linux, GNOME (GTK 4, libadwaita 1.8 or later) |
| Interface | Rust with gtk4-rs, GtkSourceView and GStreamer, in `src/` |
| Core | [ProjectLapis](../lapis/README.md)'s `core/`, the same crate |

## Building

```
cd carnelian && cargo build --release
target/release/projectcarnelian [PROJECT.json]
```

It needs Rust 1.93 and the development files of GTK 4, libadwaita, GtkSourceView 5 and GStreamer, and GLib's
`glib-compile-resources` for the icons. Opening a game needs the engine beside it, or its folder in `CAPSULE_ENGINE`.

As a Flatpak for x86_64 and ARM64 computers: [packaging/flatpak](../packaging/flatpak/README.md).

## Views

The first start asks how the Studio should look and work; *Preferences* (`Ctrl+,`) changes it at any time, and what is
open stays open with its unsaved changes.

- **GNOME** (the usual one) looks and works like GNOME's own applications: the game's pages and their parts in a sidebar
  with a search (`Ctrl+K`, `F8` hides it), the page with its tools above it, panes at its sides that can be dragged
  wider and that `F9` hides, actions of a list below it, in its context menu and on keys, messages that offer to undo a
  removal, and a notification when a build ends while another window is in front.
- **Python editor** is the layout of the Python editor: the pages on the header bar, their parts in tabs.

`Ctrl+?` shows every key.

## Where things are

Every page is described once in the core; what is here shows that description with GNOME's controls.

| | |
|---|---|
| `src/window.rs` | The window: the first start, the view in front, keys, questions, messages |
| `src/onboarding.rs`, `src/preferences.rs`, `src/shortcuts.rs` | The choice of the view at the first start and later, the list of keys |
| `src/native/` | The GNOME view: `sidebar.rs`, `page_view.rs` (a page's panes), `arrange.rs` (controls in boxed lists), `list_actions.rs` (a list's strip, menu and keys) |
| `src/python_view.rs` | The Python editor's layout |
| `src/form_view.rs`, `src/fields.rs`, `src/row_list.rs`, `src/canvas.rs`, `src/code_view.rs` | The controls of both views |
| `icons/` | Icons the icon theme lacks; `build.rs` compiles them in |

How plugins work and the checks: see ProjectLapis' README.
