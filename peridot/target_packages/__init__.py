"""!Target packages (ProjectPeridot, D-1): one folder per build target, described by a target.json.

- shapes:    the small checker the formats are written in
- manifest:  the capsule.target/1 format and TargetPackage
- limits:    the limit registry (limits.json) and a game's combined profile
- library:   finding packages, `extends`, and the packages a game lists
- imports:   copying packages into the person's own folder, where every editor finds them
- hosts:     what this computer has: toolchain parts and emulators

Standard library only, and nothing here runs a package's own files: a manifest is data, so the native editors can
read the same files without Python (README.md beside this folder is the format's reference).
"""
