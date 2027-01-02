"""packaging/complete_editor.py puts a Python beside a native editor: what it leaves out, what it checks and what it
refuses, with small archives in the place of the real ones."""
from __future__ import annotations

import contextlib
import dataclasses
import hashlib
import io
import sys
import tarfile
import tempfile
import unittest
import unittest.mock
import zipfile
from pathlib import Path

## The toolkit checkout.
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "packaging"))

import complete_editor  # noqa: E402

## Files of the small Windows package: what stays, and what is left out.
KEPT = ("tools/python.exe", "tools/Lib/json/__init__.py", "tools/Lib/ensurepip/__init__.py", "tools/DLLs/_ssl.pyd",
        "tools/LICENSE.txt")
LEFT_OUT = ("tools/include/Python.h", "tools/Lib/tkinter/__init__.py", "tools/Lib/site-packages/pip/__init__.py",
            "tools/DLLs/tcl86t.dll", "tools/DLLs/_testcapi.pyd", "python.nuspec")


def package(names: tuple[str, ...]) -> bytes:
   """!A small NuGet package.
   @param names  its files
   @return its bytes
   """
   made = io.BytesIO()
   with zipfile.ZipFile(made, "w") as packed:
      for name in names:
         packed.writestr(name, name)
   return made.getvalue()


class CompleteEditor(unittest.TestCase):
   """The folder an editor gets."""

   def setUp(self) -> None:
      """A folder for an editor, one with a finished download, and the target that reads it."""
      held = tempfile.TemporaryDirectory()
      self.addCleanup(held.cleanup)
      self.editor = Path(held.name) / "editor"
      self.downloads = Path(held.name) / "downloads"
      self.editor.mkdir()
      self.downloads.mkdir()
      data = package(KEPT + LEFT_OUT)
      build = complete_editor.Download("https://example.invalid/small.nupkg", hashlib.sha256(data).hexdigest(), "tools")
      (self.downloads / "small.nupkg").write_bytes(data)
      self.target = dataclasses.replace(complete_editor.TARGETS["windows-x64"], builds=(build,))

   def refused(self, target: complete_editor.Target) -> str:
      """!What is said when Python isn't put there.
      @param target  the editor's computer
      @return the message
      """
      said = io.StringIO()
      with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said), self.assertRaises(SystemExit) as raised:
         complete_editor.put_python(target, self.editor, self.downloads)
      return f"{said.getvalue()}{raised.exception}"

   def test_python_without_what_is_unused(self) -> None:
      """Twice gives the same: the second takes the place of the first."""
      for _ in ("first", "again"):
         python = complete_editor.put_python(self.target, self.editor, self.downloads)
         found = {path.relative_to(python).as_posix() for path in python.rglob("*") if path.is_file()}
         licences = {name for name in found if name.startswith("licenses/")}
         self.assertEqual(found - licences, {name.removeprefix("tools/") for name in KEPT})
         self.assertIn("licenses/LICENSE.openssl-3.txt", licences)
         self.assertEqual([path.name for path in self.editor.iterdir()], ["python"])

   def test_a_changed_download_is_refused(self) -> None:
      """The hash says so, and the editor's folder stays as it was."""
      (self.downloads / "small.nupkg").write_bytes(package(KEPT))
      self.assertIn("has the hash", self.refused(self.target))
      self.assertEqual(list(self.editor.iterdir()), [])

   def test_another_folder_named_python_stays(self) -> None:
      """Only a folder made before is replaced."""
      (self.editor / "python").mkdir()
      (self.editor / "python" / "mine.py").write_text("", encoding="utf-8")
      self.assertIn("was not made by this program", self.refused(self.target))
      self.assertTrue((self.editor / "python" / "mine.py").is_file())

   def test_builds_with_different_programs_are_not_joined(self) -> None:
      """The Mac's two builds have to match, file for file."""
      builds = []
      for name, program in (("arm", "lib/a.so"), ("intel", "lib/b.so")):
         made = io.BytesIO()
         with tarfile.open(fileobj=made, mode="w:gz") as packed:
            entry = tarfile.TarInfo(f"python/{program}")
            entry.size = len(complete_editor.MAC_PROGRAM)
            packed.addfile(entry, io.BytesIO(complete_editor.MAC_PROGRAM))
         (self.downloads / f"{name}.tar.gz").write_bytes(made.getvalue())
         builds.append(complete_editor.Download(f"https://example.invalid/{name}.tar.gz",
                                                hashlib.sha256(made.getvalue()).hexdigest(), "python"))
      target = dataclasses.replace(complete_editor.TARGETS["macos-universal"], builds=tuple(builds))
      with unittest.mock.patch("shutil.which", return_value="lipo"):
         self.assertIn("different programs", self.refused(target))

   def test_every_target_has_the_same_version(self) -> None:
      """A plugin finds the same Python in every editor."""
      for name, target in complete_editor.TARGETS.items():
         for build in target.builds:
            self.assertIn(complete_editor.VERSION, build.url, name)


if __name__ == "__main__":
   unittest.main()
