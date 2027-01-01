"""!Records what the Python editor's (ProjectOnyx's) commands do, so replay_commands.py can check that the native
command line does the same.

It is a pytest plugin: while Onyx's own tests run, every `capsule-studio` command they give is written down with the
files it found, its output, its exit status and the files it left. Files are kept once by content.

   cd TOOLKIT/editor
   CAPSULE_ENGINE=ENGINE CORPUS=FOLDER PYTHONPATH=LAPIS/tests/parity python3 -m pytest -p record_commands tests

The folder gets cases.jsonl (one command per line) and objects/ (the files, by hash).
"""
from __future__ import annotations

import hashlib
import io
import json
import os
import shutil
import sys
import tempfile
from collections.abc import Sequence
from pathlib import Path
from typing import Any

## Where the record goes.
CORPUS = Path(os.environ["CORPUS"]).resolve()
## The file with the commands (the process id keeps parallel runs apart).
CASES = CORPUS / f"cases-{os.getpid()}.jsonl"
## Stands for the temporary folder in what is recorded.
PLACE = "{place}"
## Stands for the engine checkout.
ENGINE = "{engine}"
## Stands for the toolkit checkout.
TOOLKIT = "{toolkit}"
## Folders above this many files are not recorded (a test that copies a whole checkout).
MAX_FILES = 6000

## Every temporary folder of the tests is made below this one.
_root = Path(tempfile.mkdtemp(prefix="record-")).resolve()
tempfile.tempdir = str(_root)

## Hashes already known: (path, size, time in ns) -> hash.
_known: dict[tuple[str, int, int], str] = {}


def _keep(path: Path) -> str:
   """!Keeps a file's content.
   @param path  the file
   @return its hash
   """
   state = path.stat()
   key = (str(path), state.st_size, state.st_mtime_ns)
   found = _known.get(key)
   if found is None:
      found = hashlib.sha1(path.read_bytes()).hexdigest()
      _known[key] = found
      kept = CORPUS / "objects" / found
      if not kept.exists():
         kept.parent.mkdir(parents=True, exist_ok=True)
         part = kept.with_suffix(f".{os.getpid()}")
         shutil.copyfile(path, part)
         part.replace(kept)
   return found


def _tree(folder: Path) -> dict[str, str] | None:
   """!The files below a folder.
   @param folder  the folder
   @return {relative path: hash} (a folder without files ends in "/", with an empty hash), or None when there are
           too many
   """
   files: dict[str, str] = {}
   for at, folders, names in os.walk(folder):
      folders[:] = [f for f in folders if f != "__pycache__"]
      if not folders and not names:
         files[f"{Path(at).relative_to(folder).as_posix()}/"] = ""
      for name in names:
         path = Path(at) / name
         if path.is_file():
            files[path.relative_to(folder).as_posix()] = _keep(path)
      if len(files) > MAX_FILES:
         return None
   return files


def _place(argv: Sequence[str]) -> Path | None:
   """!The temporary folder a command works in.
   @param argv  its arguments
   @return the folder, or None
   """
   for text in [*argv, os.getcwd()]:
      at = str(text).find(str(_root) + os.sep)
      if at >= 0:
         rest = str(text)[at + len(str(_root)) + 1:]
         return _root / rest.split(os.sep, 1)[0].split("=")[0]
   return None


def _install() -> None:
   """!Puts the recorder around the command line.
   @return None
   """
   from capsule_studio.cli import main as module
   from capsule_studio.core import engine

   run = module.main
   toolkit = Path(module.__file__).resolve().parents[3]

   def recorded(argv: Sequence[str] | None = None) -> int:
      """!Runs a command and writes it down.
      @param argv  its arguments
      @return its exit status
      """
      words = [str(a) for a in (sys.argv[1:] if argv is None else argv)]
      place = _place(words)
      before = _tree(place) if place is not None and place.is_dir() else {}
      out, err = io.StringIO(), io.StringIO()
      real_out, real_err = sys.stdout, sys.stderr
      status: Any = 0
      leaving: SystemExit | None = None
      sys.stdout, sys.stderr = out, err
      try:
         status = run(argv)
      except SystemExit as e:
         status, leaving = e.code or 0, e
      finally:
         sys.stdout, sys.stderr = real_out, real_err
         real_out.write(out.getvalue())
         real_err.write(err.getvalue())
      after = _tree(place) if place is not None and place.is_dir() else {}
      if before is not None and after is not None:
         _write(words, place, before, after, out.getvalue(), err.getvalue(), status, engine.root(), toolkit)
      if leaving is not None:
         raise leaving
      return status

   module.main = recorded


def _write(words: list[str], place: Path | None, before: dict[str, str], after: dict[str, str], out: str, err: str,
           status: Any, engine: Path, toolkit: Path) -> None:
   """!Writes one command down.
   @param words    its arguments
   @param place    the folder it worked in, or None
   @param before   the files it found
   @param after    the files it left
   @param out      its output
   @param err      its error output
   @param status   its exit status
   @param engine   the engine checkout
   @param toolkit  the toolkit checkout
   @return None
   """
   def plain(text: str) -> str:
      """!Text without this machine's folders.
      @param text  the text
      @return the text with the places' names
      """
      if place is not None:
         text = text.replace(str(place), PLACE)
      return text.replace(str(engine), ENGINE).replace(str(toolkit), TOOLKIT)

   cwd = os.getcwd()
   changed = {path: h for path, h in after.items() if before.get(path) != h}
   case = {"test": os.environ.get("PYTEST_CURRENT_TEST", ""), "args": [plain(w) for w in words], "cwd": plain(cwd),
           "before": before, "changed": changed, "removed": sorted(set(before) - set(after)), "out": plain(out),
           "err": plain(err), "status": status}
   CORPUS.mkdir(parents=True, exist_ok=True)
   with CASES.open("a", encoding="utf-8") as file:
      file.write(json.dumps(case) + "\n")


_install()


def pytest_sessionfinish() -> None:
   """!Removes the temporary folders.
   @return None
   """
   shutil.rmtree(_root, ignore_errors=True)
