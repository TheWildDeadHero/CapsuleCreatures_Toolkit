# Dreamcast

A disc image for the Dreamcast, or only the program (`.elf`) when `mkdcdisc` isn't
installed. Not on Windows, as the engine's presets say.

## Installing the toolchain
KallistiOS, with the engine's `tools/setup/setup_kallistios.sh`. `KOS_ENVIRON`
names another `environ.sh` than the usual one.

## Running
Flycast, else Redream or lxdream. `CAPSULE_DC_EMULATOR` names another emulator's
command. The package doesn't carry an emulator yet: Flycast's licence (GPL-2.0)
allows it.

## Limits
The engine's shared values for everything but the GBA, until they are measured
on hardware. It has no Select button.
