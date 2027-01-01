# ProjectTurquoise: the Studio as a macOS application

A port of the Studio (the Python editor in `editor/`, ProjectOnyx) to a native macOS application. The goal
is the same as [ProjectJade](../jade/README.md)'s: everything the Python editor does, on the same files, with a file
saved by either byte for byte the same.

**State: not started.** This folder only records what is decided and what is proposed.

| | |
|---|---|
| System | macOS, on Intel and on Apple processors |
| Languages | Apple's own |

## Proposed, to confirm

- Swift, with Objective-C only where a system interface needs it.
- SwiftUI for the windows and forms, AppKit where the map canvas needs finer control.
- One universal application for both processors. macOS 26 is the last version that runs on Intel, so the oldest
  supported version has to be 26 or earlier.
