#!/usr/bin/env python3
"""!Tests of importing target packages (peridot/target_packages/imports.py, core.targets, `capsule-studio target`)."""
from __future__ import annotations

import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from typing import Any
from unittest import mock

## Repository root.
ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "editor"))

from capsule_studio.cli.main import main  # noqa: E402
from capsule_studio.core import game_build, targets  # noqa: E402
from target_packages import imports, library, manifest  # noqa: E402

## A version later than every built-in package's, and one before them.
LATER, EARLIER = "2999.01.01.0000", "2001.01.01.0000"
## The built-in GBA package's manifest, without the files it names.
GBA = {k: v for k, v in json.loads((library.BUILT_IN / "gba" / manifest.MANIFEST_NAME).read_text(
   encoding="utf-8")).items() if k != "docs"}
## A target of its own.
MINE = {**GBA, "id": "mine", "name": "Mine", "version": EARLIER, "limits": {"max_stats": 7}}
## Unix attributes of a zip entry that is a program, and of one that is a link.
PROGRAM, LINK = 0o100755 << imports.MODE_SHIFT, 0o120777 << imports.MODE_SHIFT


class TargetImportTests(unittest.TestCase):
   """!Packages imported into a temporary folder."""

   def setUp(self) -> None:
      """!Makes the folder and points the editor at it.
      @return None
      """
      ## Temporary root.
      self.root = Path(tempfile.mkdtemp(prefix="capsule_imports_")).resolve()
      ## The folder of imported packages.
      self.folder = self.root / "own"
      self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
      variables = mock.patch.dict(os.environ, {imports.FOLDER_ENV: str(self.folder)})
      variables.start()
      self.addCleanup(targets.refresh)
      self.addCleanup(variables.stop)
      targets.refresh()

   def write(self, data: dict[str, Any], name: str = "given") -> Path:
      """!Writes a package.
      @param data  its manifest
      @param name  its folder's name
      @return the folder
      """
      folder = self.root / name
      folder.mkdir(parents=True, exist_ok=True)
      (folder / manifest.MANIFEST_NAME).write_text(json.dumps(data), encoding="utf-8")
      return folder

   def packed(self, entries: dict[str, str], attributes: dict[str, int] | None = None) -> Path:
      """!Writes a zip file.
      @param entries     texts by name
      @param attributes  Unix attributes by name
      @return the file
      """
      path = self.root / "given.zip"
      with zipfile.ZipFile(path, "w") as out:
         for name, text in entries.items():
            entry = zipfile.ZipInfo(name)
            entry.external_attr = (attributes or {}).get(name, 0)
            out.writestr(entry, text)
      return path

   def refused(self, source: Path, message: str) -> None:
      """!Expects an import to be refused and to leave nothing behind.
      @param source   the package
      @param message  a pattern of the message
      @return None
      """
      before = sorted(self.folder.iterdir()) if self.folder.is_dir() else []
      with self.assertRaisesRegex(manifest.PackageError, message):
         targets.import_package(source)
      self.assertEqual(sorted(self.folder.iterdir()), before)

   def command(self, *words: str) -> tuple[int, str]:
      """!Runs `capsule-studio`.
      @param words  the command line
      @return the exit status and what it printed
      """
      text = io.StringIO()
      with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
         try:
            status = main(list(words))
         except SystemExit as e:
            status = int(e.code or 0)
      return status, text.getvalue()

   def test_one_more_target(self) -> None:
      """!An imported target is there for every game under its own id, with its own limits, and needs trust."""
      package = targets.import_package(self.write(MINE) / manifest.MANIFEST_NAME)
      self.assertEqual(package.folder, self.folder / "mine")
      self.assertEqual(game_build.targets()[-1].target_id, "mine")
      self.assertEqual([t.target_id for t in game_build.own_targets(self.root, None)], ["mine"])
      name = targets.own_targets(None)[0]
      self.assertEqual(targets.platform_limits(name)["max_stats"], 7)
      # It is no variant of the GBA: games for that keep their limits.
      self.assertEqual(targets.platform_limits("gba")["max_stats"], GBA["limits"]["max_stats"])
      targets.remove_package("mine")
      self.assertEqual(targets.own_targets(None), [])

   def test_a_newer_built_in_target(self) -> None:
      """!It takes the built-in one's place after a question, and only while it is the newer one."""
      self.refused(self.write({**GBA, "version": EARLIER}), "as new or newer")
      newer = self.write({**GBA, "version": LATER, "limits": {**GBA["limits"], "max_stats": 9}})
      self.refused(newer, "is there already")
      targets.import_package(newer, replace=True)
      self.assertEqual(targets.platform_limits("gba")["max_stats"], 9)
      self.assertEqual([p.target_id for p in targets.installed().games()],
                       [p.target_id for p in library.Library().games()])
      self.assertEqual([t.target_id for t in game_build.own_targets(self.root, None)], ["gba"])
      # A later editor brings a newer one of its own.
      self.write({**GBA, "version": EARLIER}, "own/gba")
      targets.refresh()
      self.assertFalse(targets.installed().game("gba").imported)

   def test_replacing_an_imported_one(self) -> None:
      """!The new files take the old ones' place whole; without the question's Yes nothing changes."""
      source = self.write(MINE)
      (source / "old.txt").write_text("x", encoding="utf-8")
      targets.import_package(source)
      (source / "old.txt").unlink()
      self.write({**MINE, "name": "Other"})
      self.refused(source, "Mine .* is there already")
      self.assertTrue((self.folder / "mine" / "old.txt").exists())
      self.assertEqual(targets.import_package(source, replace=True).name, "Other")
      self.assertEqual([f.name for f in (self.folder / "mine").iterdir()], [manifest.MANIFEST_NAME])

   def test_a_zip_file(self) -> None:
      """!The package may be in a folder of the file, and its programs stay programs."""
      data = json.dumps({**MINE, "docs": "README.md"})
      file = self.packed({"mine-1/target.json": data, "mine-1/README.md": "x", "mine-1/bin/emu": "#!/bin/sh\n"},
                         {"mine-1/bin/emu": PROGRAM})
      program = targets.import_package(file).folder / "bin" / "emu"
      self.assertTrue(os.access(program, os.X_OK))

   def test_wrong_zip_files(self) -> None:
      """!Nothing is written outside the folder, and a file without exactly one package is refused."""
      data = json.dumps(MINE)
      self.refused(self.packed({"target.json": data, "../out.txt": "x"}), "leave the package's folder")
      self.refused(self.packed({"target.json": data, "link": "/etc"}, {"link": LINK}), "leave the package's folder")
      self.refused(self.packed({"a/target.json": data, "b/target.json": data}), "one package")
      self.refused(self.packed({"a.txt": "x"}), "one package")
      with mock.patch.object(imports, "LARGEST", 1):
         self.refused(self.packed({"target.json": data}), "more than 1 bytes")
      (self.root / "given.zip").write_text("no zip", encoding="utf-8")
      self.refused(self.root / "given.zip", "cannot import")
      self.assertFalse((self.folder / "out.txt").exists() or (self.root / "out.txt").exists())

   def test_wrong_packages(self) -> None:
      """!A message names the file the person picked, not the copy that was checked."""
      self.refused(self.write({**MINE, "kind": "toy"}), r"given.*:\n.*kind")
      self.refused(self.write({**MINE, "extends": "none"}), "extends none")
      source = self.write({**MINE, "limits": {"max_toys": 1}})
      self.refused(source, str(source).replace("\\", "\\\\"))
      self.refused(self.root / "nothing", "no target package")

   def test_one_that_does_not_fit_stops_nothing(self) -> None:
      """!A package put there by hand, or one whose base is gone, is left out with a reason."""
      self.write({**MINE, "id": "a-toy", "extends": "my-base"}, "own/a-toy")
      self.write({**MINE, "kind": "toy"}, "own/broken")
      base = {k: v for k, v in MINE.items() if k != "default_for_new_games"}
      self.write({**base, "id": "my-base", "kind": "base"}, "own/z-base")
      targets.refresh()
      self.assertEqual([str(t) for t in targets.own_targets(None)], ["a-toy"])
      self.assertEqual(len(targets.imported().problems), 1)
      shutil.rmtree(self.folder / "z-base")
      targets.refresh()
      self.assertEqual(targets.own_targets(None), [])
      self.assertIn("not used: ", self.command("target", "list")[1])

   def test_a_game_keeps_its_own(self) -> None:
      """!A game's own package goes before an imported one with the same id."""
      targets.import_package(self.write(MINE))
      game = self.root / "game"
      (game / "reference").mkdir(parents=True)
      self.write({**MINE, "name": "The game's"}, "game/mine")
      (game / "reference" / "project.json").write_text(json.dumps({"name": "demo", "target_packages": ["mine"]}),
                                                       encoding="utf-8")
      self.assertEqual(targets.of_game(game).game("mine").name, "The game's")
      self.assertEqual(targets.of_game(None).game("mine").name, "Mine")

   def test_command_line(self) -> None:
      """!Import, list, build and remove."""
      source = str(self.write(MINE))
      self.assertEqual(self.command("target", "import", source)[0], 0)
      status, text = self.command("target", "import", source)
      self.assertNotEqual(status, 0)
      self.assertIn("--replace", text)
      self.assertEqual(self.command("target", "import", source, "--replace")[0], 0)
      self.assertIn(f"mine: Mine, version {EARLIER} (imported: ", self.command("target", "list")[1])
      self.assertIn("imported, needs --own-packages", self.command("build", source, "--list")[1])
      self.assertEqual(self.command("target", "remove", "mine")[0], 0)
      self.assertIn("no imported target", self.command("target", "remove", "mine")[1])

   def test_the_folder(self) -> None:
      """!Each system's data folder holds it, unless the variable names another."""
      for system, variable in (("linux", "XDG_DATA_HOME"), ("win32", "LOCALAPPDATA")):
         with mock.patch.object(sys, "platform", system):
            self.assertEqual(imports.user_folder({variable: "data"}), Path("data") / imports.OWN_FOLDER)
            self.assertTrue(imports.user_folder({}).is_relative_to(Path.home()))


if __name__ == "__main__":
   unittest.main()
