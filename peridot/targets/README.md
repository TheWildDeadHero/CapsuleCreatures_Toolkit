# Built-in target packages

Today's targets, one folder each ([format](../README.md)): `gba`, `dreamcast`,
`linux`, `macos`, `windows` and `haiku`; the last four extend `desktop-sdl2`. The
Python editor builds from them (`editor/capsule_studio/core/targets.py`).
ProjectJade and ProjectAgate (`jade/src/Jade.Core/Packages`), and ProjectLapis and
ProjectCarnelian (`lapis/core/src/packages`), take them in when they are built, so a
changed package needs a new build of them. ProjectJasper and ProjectTurquoise still
use their own lists.

The engine still holds each target's toolchain file, presets, input map and
hardware code.
