# Built-in target packages

Today's targets, one folder each ([format](../README.md)): `gba`, `dreamcast`,
`linux`, `macos`, `windows` and `haiku`; the last four extend `desktop-sdl2`. The
Python editor builds from them (`editor/capsule_studio/core/targets.py`).
ProjectJade and ProjectAgate take them in when they are built
(`jade/src/Jade.Core/Packages`), so a changed package needs a new build of them.
The other native editors still use their own lists.

The engine still holds each target's toolchain file, presets, input map and
hardware code.
