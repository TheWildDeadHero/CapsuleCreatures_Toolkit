#!/usr/bin/env python3
"""!Packs the native Linux editors as Flatpaks: one `.flatpak` file per editor and processor type (README.md).

    python3 build_flatpak.py EDITOR [--arch ARCH ...] [--out FOLDER] [--sources-only]

EDITOR is lapis (ProjectLapis, for KDE) or carnelian (ProjectCarnelian, for GNOME). ARCH is x86_64 or aarch64 (ARM64),
or `all`; this computer's own when none is given. Another processor type than this computer's own is built under
QEMU's user mode emulation, which is slow; a computer of that type is far quicker.

The manifests are flatpak/<ID>.json. What they read is put beside a copy of them in FOLDER (build/flatpak/EDITOR):
the files git tracks of the editor, the Python editor and the engine (stage/), and the lists of what flatpak-builder
downloads and checks by its hash (cargo-sources.json from the editor's Cargo.lock, sdl2-source.json from the engine's
pin). The same folder then holds a Flatpak repository with every processor type (repo/) and the files to hand out.

The engine is found as for the prebuilt bundle (build_bundle.py): ../engine, or the folder in CAPSULE_ENGINE. Its
tools/flatpak_game.py, which packs games the same way, does the building.
"""
from __future__ import annotations

import argparse
import json
import shutil
import sys
import tempfile
import tomllib
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import build_bundle
import make_icons

sys.path.insert(0, str(build_bundle.engine_dir() / "tools"))
import flatpak_game  # noqa: E402

## The manifests' folder.
MANIFESTS = build_bundle.HERE / "flatpak"
## The side of the icon the manifests install.
ICON_SIDE = 256
## Where crates.io keeps its archives.
CRATE_URL = "https://static.crates.io/crates/{name}/{name}-{version}.crate"
## What a lock file calls crates.io; a crate without a source is part of the editor.
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
## The crates' folder inside the build.
CRATES_FOLDER = "cargo/vendor"
## Makes cargo take crates from that folder.
CARGO_CONFIG = f"""[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "{CRATES_FOLDER}"
"""


@dataclass(frozen=True)
class Editor:
   """!An editor that is packed."""

   ## Its Flatpak ID, which its manifest is named for.
   app_id: str
   ## What its files to hand out are called.
   name: str
   ## The folders of the toolkit its program is built from.
   sources: tuple[str, ...]
   ## The lock file with its crates, below the toolkit.
   lock: str


## The editors by their word on the command line.
EDITORS = {
   "lapis": Editor("org.capsulecreatures.lapis", "ProjectLapis", ("lapis",), "lapis/Cargo.lock"),
   "carnelian": Editor("org.capsulecreatures.carnelian", "ProjectCarnelian", ("lapis", "carnelian"),
                       "carnelian/Cargo.lock"),
}


def cargo_sources(lock: Path) -> list[dict[str, Any]]:
   """!The crates a lock file names, as sources of a manifest.
   @param lock  the lock file
   @return them, and the setting that makes cargo use them
   """
   sources: list[dict[str, Any]] = []
   for crate in tomllib.loads(lock.read_text(encoding="utf-8"))["package"]:
      if "source" not in crate:
         continue
      if crate["source"] != CRATES_IO:
         sys.exit(f"error: {lock}: {crate['name']} comes from {crate['source']}, not from crates.io")
      folder = f"{CRATES_FOLDER}/{crate['name']}-{crate['version']}"
      sources.append({"type": "archive", "archive-type": "tar-gzip", "sha256": crate["checksum"], "dest": folder,
                      "url": CRATE_URL.format(name=crate["name"], version=crate["version"])})
      # cargo checks a vendored crate against this; the archive's own hash was checked before
      sources.append({"type": "inline", "dest": folder, "dest-filename": ".cargo-checksum.json",
                      "contents": json.dumps({"files": {}, "package": crate["checksum"]})})
   sources.append({"type": "inline", "dest": ".cargo", "dest-filename": "config.toml", "contents": CARGO_CONFIG})
   return sources


def stage(editor: Editor, out: Path) -> Path:
   """!Puts everything the manifest reads into the output folder.
   @param editor  what is packed
   @param out     the output folder
   @return the manifest's copy there
   """
   toolkit, engine = build_bundle.TOOLKIT, build_bundle.engine_dir()
   staged = out / "stage"
   if staged.exists():
      shutil.rmtree(staged)   # made by an earlier run; a file that is gone must not stay
   source = staged / "source"
   # The program takes the target packages in when it is built.
   for folder in (*editor.sources, build_bundle.TARGET_PACKAGES):
      build_bundle.copy_files(toolkit, build_bundle.tracked_files(toolkit, folder), source)
   build_bundle.copy_files(toolkit, ["LICENSE", "THIRD_PARTY_NOTICES.md"], source)
   for part in (build_bundle.EDITOR_SOURCES, build_bundle.TARGET_PACKAGES):
      build_bundle.copy_files(toolkit, build_bundle.tracked_files(toolkit, part), staged / "toolkit")
   engine_files = [file for file in build_bundle.tracked_files(engine)
                   if file.split("/")[0] not in build_bundle.ENGINE_SKIPPED]
   build_bundle.copy_files(engine, engine_files, staged / "engine")

   packaging = source / "packaging"
   packaging.mkdir()
   shutil.copy2(MANIFESTS / f"{editor.app_id}.metainfo.xml", packaging)
   with tempfile.TemporaryDirectory() as icons:
      make_icons.main([icons])
      shutil.copy2(Path(icons) / f"{build_bundle.PRODUCT}-{ICON_SIDE}.png", packaging / "icon.png")

   lists = {"cargo-sources.json": cargo_sources(toolkit / editor.lock),
            "sdl2-source.json": flatpak_game.sdl2_source(None, out)}
   for name, sources in lists.items():
      (out / name).write_text(json.dumps(sources, indent=flatpak_game.JSON_INDENT) + "\n", encoding="utf-8")
   return Path(shutil.copy2(MANIFESTS / f"{editor.app_id}.json", out))


def parts_of(manifest: Path) -> list[str]:
   """!What has to be installed to build a manifest.
   @param manifest  its file
   @return each part as name//version
   """
   data = json.loads(manifest.read_text(encoding="utf-8"))
   version = data["runtime-version"]
   extensions = [f"{name}//{flatpak_game.RUNTIME_VERSION}" for name in data["sdk-extensions"]]
   return list(dict.fromkeys([f"{data['runtime']}//{version}", f"{data['sdk']}//{version}", *extensions]))


def main(argv: Sequence[str] | None = None) -> int:
   """!Command-line entry point; see the module's text.
   @param argv  arguments without the program name, or None for sys.argv
   @return exit status
   """
   parser = argparse.ArgumentParser(description="Pack the native Linux editors as Flatpaks.")
   parser.add_argument("editor", choices=EDITORS)
   parser.add_argument("--arch", action="append", choices=(*flatpak_game.ARCHES, flatpak_game.ALL_ARCHES),
                       help="a processor type (may be given again; default: this computer's own)")
   parser.add_argument("--out", type=Path, help="the output folder (default: build/flatpak/EDITOR)")
   parser.add_argument("--sources-only", action="store_true", help="write what is built, build nothing")
   options = parser.parse_args(argv)
   editor = EDITORS[options.editor]
   out = (options.out or build_bundle.TOOLKIT / "build" / "flatpak" / options.editor).resolve()
   out.mkdir(parents=True, exist_ok=True)
   manifest = stage(editor, out)
   print(f"wrote {manifest}")
   if options.sources_only:
      return 0
   arches = flatpak_game.chosen_arches(options.arch)
   lacks = flatpak_game.missing(arches, parts_of(manifest))
   if lacks:
      print("\n   ".join(["error: this computer lacks:", *lacks]), file=sys.stderr)
      return 1
   try:
      files = [flatpak_game.build(manifest, editor.name, arch) for arch in arches]
   except flatpak_game.FlatpakError as problem:
      print(f"error: {problem}", file=sys.stderr)
      return 1
   for file in files:
      print(f"made {file}")
   return 0


if __name__ == "__main__":
   sys.exit(main())
