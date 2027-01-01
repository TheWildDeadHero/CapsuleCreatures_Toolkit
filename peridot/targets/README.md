# Built-in target packages

Today's targets, one folder each ([format](../README.md)): `gba`, `dreamcast`,
`linux`, `macos`, `windows` and `haiku`; the last four extend `desktop-sdl2`. The
editors still use their own built-in targets, and
`editor/tests/test_target_packages.py` compares the two.

The engine still holds each target's toolchain file, presets, input map and
hardware code.
