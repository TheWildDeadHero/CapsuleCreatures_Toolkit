#!/usr/bin/env python3
"""!Runs the commands record_commands.py recorded from the Python editor with the native command line, and compares
what each prints, its exit status and the files it leaves.

   python3 replay_commands.py --corpus FOLDER --engine ENGINE --toolkit TOOLKIT --native PROGRAM [WORD ...]

WORD ...: only the commands that contain these words in this order ("battle combine", "world"). Other files with
cases can be named with --cases. A case is one line of JSON (see record_commands.py).
"""
from __future__ import annotations

import argparse
import collections
import difflib
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Any

## Stands for the temporary folder in what is recorded.
PLACE = "{place}"
## Stands for the engine checkout.
ENGINE = "{engine}"
## Stands for the toolkit checkout.
TOOLKIT = "{toolkit}"
## Lines of a difference shown.
SHOWN_LINES = 14
## Longest line of a difference shown.
SHOWN_WIDTH = 240
## Seconds a command may take.
TIME_LIMIT = 120
## Words after which a command has no more words that name what it does.
GROUP_WORDS = 2

## A recorded command.
Case = dict[str, Any]


class Replay:
   """!Runs recorded commands and compares the results."""

   def __init__(self, options: argparse.Namespace) -> None:
      """!Reads the options.
      @param options  the command line
      """
      ## The recorded files, by hash.
      self.objects = options.corpus / "objects"
      ## The program to check, as words.
      self.program = shlex.split(options.native)
      ## The engine checkout.
      self.engine = options.engine.resolve()
      ## The toolkit checkout.
      self.toolkit = options.toolkit.resolve()
      ## The engine's bitmap module, to compare pictures by their pixels.
      self.bitmap = self._bitmap()

   def _bitmap(self) -> Any:
      """!Loads the engine's bitmap module.
      @return the module
      """
      sys.path.insert(0, str(self.engine / "tools"))
      import bitmap
      return bitmap

   def _real(self, text: str, place: Path) -> str:
      """!Recorded text with this run's folders.
      @param text   the text
      @param place  the case's temporary folder
      @return the text
      """
      return text.replace(PLACE, str(place)).replace(ENGINE, str(self.engine)).replace(TOOLKIT, str(self.toolkit))

   def _plain(self, text: str, place: Path) -> str:
      """!Output with the places' names instead of this run's folders.
      @param text   the text
      @param place  the case's temporary folder
      @return the text
      """
      return text.replace(str(place), PLACE).replace(str(self.engine), ENGINE).replace(str(self.toolkit), TOOLKIT)

   def run(self, case: Case) -> list[str]:
      """!Runs one case.
      @param case  the case
      @return what differs (nothing when all is the same)
      """
      holder = Path(tempfile.mkdtemp(prefix="replay-")).resolve()
      place = holder / "game"
      place.mkdir()
      try:
         for name, digest in case["before"].items():
            target = place / name
            if name.endswith("/"):
               target.mkdir(parents=True, exist_ok=True)
               continue
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(self.objects / digest, target)
         return self._compare(case, place)
      finally:
         shutil.rmtree(holder, ignore_errors=True)

   def _compare(self, case: Case, place: Path) -> list[str]:
      """!Runs a case whose files are in place.
      @param case   the case
      @param place  the folder with its files
      @return what differs
      """
      words = [self._real(w, place) for w in case["args"]]
      cwd = Path(self._real(case["cwd"], place))
      if not cwd.is_dir():
         cwd = place
      env = {**os.environ, "CAPSULE_ENGINE": str(self.engine), "CAPSULE_TOOLKIT": str(self.toolkit)}
      try:
         done = subprocess.run([*self.program, *words], cwd=cwd, env=env, capture_output=True, text=True,
                               timeout=TIME_LIMIT, stdin=subprocess.DEVNULL)
      except subprocess.TimeoutExpired:
         return ["takes too long"]
      out, err = self._plain(done.stdout, place), self._plain(done.stderr, place)
      problems = []
      if done.returncode != case["status"]:
         problems.append(f"exit status {done.returncode}, not {case['status']}")
      wanted_err = case["err"]
      problems += _difference("output", case["out"], out) + _difference("errors", wanted_err, err)
      return problems + self._files(case, place)

   def _files(self, case: Case, place: Path) -> list[str]:
      """!Compares the files a command left.
      @param case   the case
      @param place  the folder with its files
      @return what differs
      """
      wanted = {**case["before"], **case["changed"]}
      for name in case["removed"]:
         wanted.pop(name, None)
      found = {}
      for at, folders, names in os.walk(place):
         if not folders and not names and Path(at) != place:
            found[f"{Path(at).relative_to(place).as_posix()}/"] = b""
         for name in names:
            path = Path(at) / name
            found[path.relative_to(place).as_posix()] = path.read_bytes()
      problems = [f"file {name} is missing" for name in sorted(set(wanted) - set(found)) if not name.endswith("/")]
      problems += [f"file {name} is new" for name in sorted(set(found) - set(wanted)) if not name.endswith("/")]
      for name in sorted(set(wanted) & set(found)):
         data = found[name]
         if name.endswith("/") or hashlib.sha1(data).hexdigest() == wanted[name]:
            continue
         kept = self.objects / wanted[name]
         expected = kept.read_bytes()
         if name.endswith(".png"):
            if self._pixels(kept) != self._pixels(place / name):
               problems.append(f"picture {name} differs")
            continue
         try:
            problems += _difference(f"file {name}", self._plain(expected.decode(), place),
                                    self._plain(data.decode(), place))
         except UnicodeDecodeError:
            problems.append(f"file {name} differs ({len(expected)} bytes, {len(data)} here)")
      return problems

   def _pixels(self, path: Path) -> Any:
      """!A picture's size and pixels.
      @param path  a PNG file
      @return what bitmap.read_png() gives, or the bytes when it is no picture
      """
      try:
         w, h, pixels = self.bitmap.read_png(path)
         return w, h, bytes(pixels)
      except Exception:
         return path.read_bytes()


def _difference(what: str, wanted: str, found: str) -> list[str]:
   """!How two texts differ.
   @param what    what they are
   @param wanted  the recorded text
   @param found   this run's text
   @return a description, or nothing
   """
   if wanted == found:
      return []
   lines = [line[:SHOWN_WIDTH] for line in difflib.unified_diff(wanted.splitlines(), found.splitlines(), "python",
                                                                "native", lineterm="", n=0)]
   return ["\n      ".join([f"{what} differs:", *lines[:SHOWN_LINES]])]


def group_of(case: Case) -> str:
   """!What a command is about.
   @param case  the case
   @return its first words that are no files
   """
   words = [w for w in case["args"] if not w.startswith("-") and "/" not in w]
   return " ".join(words[:GROUP_WORDS])


def is_wanted(case: Case, words: list[str]) -> bool:
   """!Whether a command contains words in this order.
   @param case   the case
   @param words  the words
   @return True when it does
   """
   left = iter(case["args"])
   return all(word in left for word in words)


def read(files: list[Path]) -> Iterator[Case]:
   """!The recorded cases, each different one once.
   @param files  files with a case per line
   @return the cases
   """
   seen = set()
   for file in files:
      for line in file.read_text(encoding="utf-8").splitlines():
         case = json.loads(line)
         key = json.dumps([case["args"], case["before"]], sort_keys=True)
         if key not in seen:
            seen.add(key)
            yield case


def main() -> int:
   """!Runs the comparison.
   @return exit status: 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
   parser.add_argument("--corpus", type=Path, required=True)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True, help="the program to check")
   parser.add_argument("--cases", type=Path, action="append", help="files with cases (default: the corpus's)")
   parser.add_argument("--jobs", type=int, default=os.cpu_count())
   parser.add_argument("--show", type=int, default=5, metavar="N", help="differing cases to describe (default 5)")
   parser.add_argument("--write-same", type=Path, metavar="FILE", help="write the cases without a difference here")
   parser.add_argument("words", nargs="*")
   options = parser.parse_args()
   files = options.cases or sorted(options.corpus.glob("cases*.jsonl"))
   cases = [case for case in read(files) if is_wanted(case, options.words)]
   replay = Replay(options)
   with ThreadPoolExecutor(options.jobs) as pool:
      results = list(pool.map(replay.run, cases))
   groups: dict[str, list[int]] = collections.defaultdict(lambda: [0, 0])
   shown = 0
   for case, problems in zip(cases, results):
      groups[group_of(case)][1] += 1
      if not problems:
         groups[group_of(case)][0] += 1
      elif shown < options.show:
         shown += 1
         print(f"{shlex.join(case['args'])}\n   ({case['test']})")
         print("".join(f"   {problem}\n" for problem in problems))
   for name, (same, count) in sorted(groups.items()):
      print(f"{'ok  ' if same == count else 'DIFF'} {name}: {same} of {count}")
   same = sum(1 for problems in results if not problems)
   print(f"{same} of {len(cases)} commands do the same")
   if options.write_same:
      kept = [json.dumps(case) for case, problems in zip(cases, results) if not problems]
      options.write_same.write_text("\n".join(kept) + "\n", encoding="utf-8")
   return int(same != len(cases))


if __name__ == "__main__":
   sys.exit(main())
