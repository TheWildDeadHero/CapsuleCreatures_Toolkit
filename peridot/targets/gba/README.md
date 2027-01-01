# Game Boy Advance

A ROM for the GBA. Every system can build it once devkitARM is there.

## Installing the toolchain
devkitPro's `gba-dev` group; the toolkit's installers do it. `DEVKITPRO`,
`DEVKITARM` and `LIBGBA` name other folders than the usual ones.

## Running
mGBA, else No$GBA (in Wine off Windows). `CAPSULE_GBA_EMULATOR` names another
emulator's command. The package doesn't carry an emulator yet: mGBA's licence
(MPL-2.0) allows it, No$GBA's has to be checked first. On the device, the ROM
runs from a flash cart.

## Limits
The strictest of all targets, and the defaults of `limits.json`: they follow
from its 256 KB + 32 KB of memory and the cartridge's 64 KB of flash.

## Licences
A game has to name devkitPro; see `licenses` in `target.json`.
