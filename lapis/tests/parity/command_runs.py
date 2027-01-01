"""!Runs series of made up commands with the Python editor (in this process) and the native program, each in its own
copy of a folder, and compares what they print, their exit status and the files they leave."""
from __future__ import annotations

import contextlib
import io
import os
import random
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

## Characters of a difference shown.
SHOWN_WIDTH = 300
## Differences shown.
SHOWN_DIFFERENCES = 8
## What Python itself says when data has another kind than expected: any message will do instead.
PYTHON_WORDS = re.compile(
   r"'[A-Za-z]+' object (is|has|does)|not supported between|indices must be|unhashable|int\(\) arg|"
   r"error: 'name'$|gba: 'name'$|(index|assignment index) out of range|unsupported operand|unknown key\(s\) .(, .)*$|"
   r"can only concatenate|must be str|not enough values|too many values", re.MULTILINE)
## The list of every area's commands, which grows with each area.
TOP_CHOICES = re.compile(r"(?<=argument COMMAND: ).*")
## The Python program's exit status when it fails without a message of its own.
CRASHED = -1


class CommandRuns:
   """!Two folders that start the same, and the two programs that work in them."""

   def __init__(self, engine: Path, toolkit: Path, native: str) -> None:
      """!Loads the Python editor.
      @param engine   the engine checkout
      @param toolkit  the toolkit checkout
      @param native   the native program
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path[:0] = [str(toolkit / "editor"), str(engine / "tools")]
      sys.dont_write_bytecode = True
      from capsule_studio.cli import main   # pylint: disable=import-outside-toplevel
      import bitmap   # pylint: disable=import-outside-toplevel
      ## The Python program.
      self.main = main.main
      ## The engine's image reader.
      self.bitmap = bitmap
      ## The native program and its engine option.
      self.program = [native, "--engine", str(engine)]
      ## Commands run and how many differed.
      self.count = self.different = self.crashes = 0
      ## Commands that went through.
      self.successes = 0
      ## Commands by their first two words.
      self.kinds: dict[str, list[int]] = {}

   def python(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!Runs a command with the Python editor.
      @param folder  where
      @param words   the command line
      @return the exit status (CRASHED: an exception) and what it printed
      """
      out = io.StringIO()
      os.chdir(folder)
      try:
         with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = self.main(words)
      except SystemExit as e:
         status = int(e.code or 0)
      except Exception as e:   # pylint: disable=broad-exception-caught
         out.write(repr(e))
         status = CRASHED
      finally:
         os.chdir("/")
      return status, out.getvalue().replace(str(folder), "{place}")

   def native(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!Runs a command with the native program.
      @param folder  where
      @param words   the command line
      @return the exit status and what it printed
      """
      done = subprocess.run([*self.program, *words], cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            check=False)
      return done.returncode, done.stdout.decode("utf-8", "replace").replace(str(folder), "{place}")

   def content(self, path: Path) -> Any:
      """!A file as it is compared: pictures by their pixels.
      @param path  the file
      @return its content
      """
      if path.suffix == ".png":
         with contextlib.suppress(Exception):
            return "pixels", self.bitmap.read_png(path)
      return path.read_bytes()

   def files(self, folder: Path) -> dict[str, Any]:
      """!Every file below a folder.
      @param folder  the folder
      @return contents by relative path
      """
      return {p.relative_to(folder).as_posix(): self.content(p) for p in sorted(folder.rglob("*")) if p.is_file()}

   def series(self, prepare: Callable[[Path], None], commands: Callable[[random.Random, Path], list[str]],
              rng: random.Random, length: int) -> None:
      """!Runs commands one after the other in the same two folders.
      @param prepare   fills the folder
      @param commands  makes a command line for the folder as it is now
      @param rng       random numbers
      @param length    how many commands
      @return nothing
      """
      with tempfile.TemporaryDirectory(prefix="runs_") as holder:
         first, second = Path(holder).resolve() / "p" / "game", Path(holder).resolve() / "n" / "game"
         first.mkdir(parents=True)
         prepare(first)
         shutil.copytree(first, second)
         before = self.files(first)
         for _ in range(length):
            words = commands(rng, first)
            before = self.step(first, second, words, before)

   def step(self, first: Path, second: Path, words: list[str], before: dict[str, Any]) -> dict[str, Any]:
      """!One command in both folders; afterwards both are as the Python editor left its own.
      @param first   the Python editor's folder
      @param second  the native program's folder
      @param words   the command line
      @param before  the files before
      @return the files after
      """
      self.count += 1
      kind = self.kinds.setdefault(" ".join(w for w in words[:3] if "/" not in w and "." not in w), [0, 0])
      kind[1] += 1
      status, text = self.python(first, words)
      found, shown = self.native(second, words)
      self.successes += status == 0
      after, own = self.files(first), self.files(second)
      problems = []
      if status == CRASHED:   # the native program may do better, but must not say that all went well by accident
         self.crashes += 1
         kind[0] += 1
         self.level(first, second, after, own)
         return after
      if PYTHON_WORDS.search(text) and (status == found or found == 0 and after == own):   # or the native one reads it
         self.crashes += 1
         found, shown = status, text
      if status == 2:   # a wrong command line: only the last line has to be the same
         text, shown = (TOP_CHOICES.sub("", t.strip().split("\n")[-1]) for t in (text, shown))
      if status != found:
         problems.append(f"status {found}, not {status}")
      if text != shown:
         wanted, given = text.split("\n"), shown.split("\n")
         at = next((i for i, (a, b) in enumerate(zip(wanted, given)) if a != b), min(len(wanted), len(given)))
         problems += [f"python: {' / '.join(wanted[at:at + 3])}", f"native: {' / '.join(given[at:at + 3])}"]
      for name in sorted(set(after) | set(own)):
         if after.get(name) != own.get(name):
            problems.append(f"{name}: {self.where(after.get(name), own.get(name))}")
      if problems:
         self.different += 1
         if self.different <= SHOWN_DIFFERENCES:
            print(shlex.join(words)[:SHOWN_WIDTH])
            for problem in problems[:4]:
               print(f"   {problem[:SHOWN_WIDTH]}")
      else:
         kind[0] += 1
      self.level(first, second, after, own)
      return after

   @staticmethod
   def where(wanted: Any, found: Any) -> str:
      """!Where two files differ.
      @param wanted  the Python editor's
      @param found   the native one's
      @return a short text
      """
      if wanted is None or found is None:
         return "only the native program wrote it" if wanted is None else "the native program did not write it"
      if isinstance(wanted, tuple) or isinstance(found, tuple):
         return "other pixels"
      at = next((i for i, (a, b) in enumerate(zip(wanted, found)) if a != b), min(len(wanted), len(found)))
      return f"python {wanted[max(0, at - 50):at + 60]!r} native {found[max(0, at - 50):at + 60]!r}"

   @staticmethod
   def level(first: Path, second: Path, after: dict[str, Any], own: dict[str, Any]) -> None:
      """!Makes the second folder like the first.
      @param first   the Python editor's folder
      @param second  the native program's folder
      @param after   the first folder's files
      @param own     the second folder's files
      @return nothing
      """
      if after != own:
         shutil.rmtree(second)
         shutil.copytree(first, second)

   def report(self) -> int:
      """!Prints how many commands did the same.
      @return 1 when some differed
      """
      for name, (good, count) in sorted(self.kinds.items()):
         if good != count:
            print(f"   {name}: {good} of {count}")
      print(
         f"{self.count - self.different} of {self.count} commands do the same "
         f"({self.successes} went through, {self.crashes} without a message)"
      )
      return min(1, self.different)
