# Flatpaks of the native Linux editors

ProjectLapis (KDE) and ProjectCarnelian (GNOME) as [Flatpaks](https://docs.flatpak.org/), for x86_64 (Intel and AMD)
and aarch64 (ARM64) computers:

```
python3 packaging/build_flatpak.py lapis --arch all
python3 packaging/build_flatpak.py carnelian --arch all
```

It needs Python 3.11, `flatpak`, `flatpak-builder`, `elfutils`, the engine beside the toolkit (or its folder in
`CAPSULE_ENGINE`) and the SDKs, whose names it prints when they are missing. `build/flatpak/EDITOR/` then holds
`ProjectLapis-<arch>.flatpak` or `ProjectCarnelian-<arch>.flatpak` to hand out, and `repo/`, a repository with every
processor type under one ID. The engine's `docs/FLATPAK.md` tells what each is for, how another processor type than
the computer's own is built, and how to publish; games are packed with `tools/flatpak_game.py` there.

| File | What |
|---|---|
| `org.capsulecreatures.lapis.json`, `org.capsulecreatures.carnelian.json` | the flatpak-builder manifests |
| `*.metainfo.xml` | what software centres show |
| `../build_flatpak.py` | puts the sources beside a manifest and builds it |

## Choices

- **The desktop's SDK is the runtime**, not its smaller Platform (GNOME Builder does the same): it has the compiler,
  CMake, Ninja and Python that building a game for this computer needs, so Build and run works right after the
  install. It costs about 450 MB more of download on GNOME and 950 MB on KDE.
- **The engine and SDL2's source are inside**, so a game builds without a network, and the package asks for none. An
  engine checkout named in the editor or in `CAPSULE_ENGINE` is used instead.
- **Python comes with the package** (the SDK's). KDE's SDK has PySide6 too; for GNOME the manifest adds the version of
  `toolkit/requirements/ui.txt`, which plugins' own panels need.
- **All of the user's files** (`--filesystem=host`): a game's folder can be anywhere and its files name each other by
  relative paths, which a file handed over by the desktop's file chooser alone would break. It also shows the
  editor devkitPro and KallistiOS in `/opt`.

## What works differently from an installed program

- The settings are in `~/.var/app/<ID>/config/capsulecreatures-studio/`, apart from the other editors'.
- Programs of the computer itself can't be started, which leaves out emulators. To allow it, which also lets the
  editor and its plugins run anything as you:
  `flatpak override --user --talk-name=org.freedesktop.Flatpak --env=CAPSULE_GBA_EMULATOR="flatpak-spawn --host mgba-qt" <ID>`
  (`CAPSULE_DC_EMULATOR` for the Dreamcast).
