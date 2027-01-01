# ProjectLapis: the Studio as a KDE application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Linux application for KDE Plasma. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

**State: not started.** This folder only records what is decided and what is proposed.

| | |
|---|---|
| System | Linux, KDE Plasma |
| Languages | Rust and C++, chosen per component by what the libraries offer |

## Proposed, to confirm

- C++ for the interface, since Qt and KDE Frameworks are C++ libraries.
- Rust for the core (documents, worlds, compilers), joined to the interface with CXX-Qt.
- The core knows nothing about windows, so ProjectCarnelian can use the same one.
