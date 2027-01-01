# ProjectCarnelian: the Studio as a GNOME application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Linux application for GNOME. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

| | |
|---|---|
| System | Linux, GNOME (GTK 4, libadwaita 1.7 or later) |
| Interface | Rust with gtk4-rs, GtkSourceView and GStreamer, in `src/` |
| Core | [ProjectLapis](../lapis/README.md)'s `core/`, the same crate |

## Building

```
cd carnelian && cargo build --release
target/release/projectcarnelian [PROJECT.json]
```

It needs Rust 1.93 and the development files of GTK 4, libadwaita, GtkSourceView 5 and GStreamer. Opening a game needs
the engine beside it, or its folder in `CAPSULE_ENGINE`.

Every page is described once in that core; `src/form_view.rs` and the files beside it show it with GNOME's controls.
Where things are, how plugins work and the checks: see ProjectLapis' README.
