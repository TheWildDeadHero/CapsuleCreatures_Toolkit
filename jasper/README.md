# ProjectJasper: the Studio as a Haiku application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native Haiku application. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

**State: not started.** This folder only records what is decided and what is proposed.

| | |
|---|---|
| System | Haiku |
| Language | C++, the language of Haiku's own interface (the Interface Kit) |

## Proposed, to confirm

- The Interface Kit for windows and controls, with no Qt or GTK.
- The core kept apart from the windows, as in ProjectJade, so it can be built and tested on Linux.
