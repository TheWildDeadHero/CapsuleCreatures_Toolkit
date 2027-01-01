# ProjectCarnelian: the Studio as a GNOME application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Linux application for GNOME. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

**State: not started.** This folder only records what is decided and what is proposed.

| | |
|---|---|
| System | Linux, GNOME |
| Languages | Rust and C++, chosen per component by what the libraries offer |

## Proposed, to confirm

- Rust for the interface, with the GTK 4 and libadwaita bindings (gtk4-rs).
- The same Rust core as [ProjectLapis](../lapis/README.md), instead of a second one.
- C++ only for a component that has no usable Rust binding.
