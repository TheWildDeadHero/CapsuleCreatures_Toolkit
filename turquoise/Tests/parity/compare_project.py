#!/usr/bin/env python3
"""!Compares ProjectTurquoise's Project page, build, new projects and plugins with the Python editor
(editor/capsule_studio/core): answers, refusals and every file written, byte for byte.

   python3 turquoise/Tests/parity/compare_project.py --engine ENGINE --probe .build/debug/TurquoiseProbe
"""
from __future__ import annotations

import argparse
import importlib
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

from project_checks.case import Case, placed, write_files

## The toolkit's folder (this file is in turquoise/Tests/parity).
TOOLKIT = Path(__file__).resolve().parents[3]
## The subjects, each a module of project_checks with cases(rng, count, engine).
SUBJECTS = ("settings", "memory", "usage", "field", "pages", "builds", "games", "worlds", "saves", "plugins")
## Mismatches printed for each subject, and the characters of each.
MAX_SHOWN = 4
SHOWN_LENGTH = 600
## Seconds the probe may take for one subject.
PROBE_SECONDS = 170
## Messages of Python itself: the editor stumbled over data of a wrong kind instead of refusing it. Turquoise may answer
## what it likes then, but it must answer.
STUMBLED = re.compile(r"invalid literal for|object is not|not supported between|has no attribute|unhashable type|"
                      r"must be str|expected str|indices must be|object cannot be|can only concatenate|"
                      r"unsupported operand|could not convert|not enough values|too many values|^'?\w+'?$|"
                      r"dictionary update|not iterable|argument must be|cannot unpack|unsupported format|"
                      r"Unknown format|expected string")


## The time in the name of a folder of originals.
STAMP = re.compile(r"\d{8}T\d{6}Z")


def contents(folder: Path) -> dict[str, bytes]:
   """!A folder's files.
   @param folder  the folder
   @return their contents by path
   """
   return {STAMP.sub("TIME", p.relative_to(folder).as_posix()): p.read_bytes().replace(str(folder).encode(), b"@")
           for p in sorted(folder.rglob("*")) if p.is_file() and p.parent.name != "__pycache__"}


def as_answer(value: Any, folder: Path) -> Any:
   """!An answer as JSON gives it back, without the folder's own path.
   @param value   the answer
   @param folder  the folder
   @return the answer
   """
   return json.loads(json.dumps(value, ensure_ascii=False).replace(str(folder), "@"))


def run_python(case: Case, folder: Path) -> Any:
   """!A case done by the Python editor.
   @param case    the case
   @param folder  its folder
   @return the answer; a refusal is {"error": text}
   """
   try:
      return {"ok": case.python(folder)}
   except Exception as error:   # every refusal, whatever its class
      return {"error": str(error)}


def has_stumbled(answer: Any) -> bool:
   """!Whether Python's own words are in an answer, as its refusal or as one of a list of them.
   @param answer  the answer
   @return True: there is nothing to compare
   """
   refusals = [answer["error"]] if "error" in answer else answer["ok"][0] if isinstance(answer["ok"], list) and \
      answer["ok"] and isinstance(answer["ok"][0], list) else []
   return any(isinstance(r, str) and STUMBLED.search(r) for r in refusals)


def compare(name: str, cases: list[Case], probe: Path, engine: Path, root: Path) -> int:
   """!Compares a subject.
   @param name    the subject
   @param cases   its cases
   @param probe   Turquoise's probe
   @param engine  the engine checkout
   @param root    an empty folder
   @return the number of mismatches
   """
   python, swift = root / "a", root / "b"
   expected, lines = [], []
   for k, case in enumerate(cases):
      for side in (python, swift):
         write_files(side / str(k), case.files)
      expected.append(as_answer(run_python(case, python / str(k)), python / str(k)))
      lines.append(json.dumps({"call": "project", "do": case.do, "engine": str(engine), "toolkit": str(TOOLKIT),
                               **placed(case.values, swift / str(k))}, ensure_ascii=False) + "\n")
   done = subprocess.run([str(probe)], input="".join(lines), capture_output=True, text=True, encoding="utf-8",
                         check=False, timeout=PROBE_SECONDS)
   answers = list(map(json.loads, filter(None, done.stdout.split("\n"))))
   if len(answers) != len(cases):
      print(f"{name}: the probe stopped after {len(answers)} of {len(cases)} answers: "
            f"{lines[len(answers)][:SHOWN_LENGTH]}\n{done.stderr[:2000]}")
      return 1
   bad, stumbled = [], 0
   for k, (case, a, b) in enumerate(zip(cases, expected, answers)):
      b = as_answer(b, swift / str(k))
      if case.seen is not None:
         a, b = case.seen(a), case.seen(b)
      if a != b and has_stumbled(a):
         stumbled += 1
         continue
      if "error" in a and "[Errno" in a["error"] and "error" in b:   # the system's words for a file it can't open
         continue
      files_a, files_b = contents(python / str(k)), contents(swift / str(k))
      if a != b:
         bad.append((case, a, b))
      elif files_a != files_b:
         differ = [f for f in sorted(files_a.keys() | files_b.keys()) if files_a.get(f) != files_b.get(f)]
         bad.append((case, *((f"{differ[0]}: " + str(f.get(differ[0]))) for f in (files_a, files_b))))
   refused = sum(1 for a in expected if "error" in a)
   print(f"{name}: {len(cases)} asked, {refused} refused, {stumbled} not compared (Python "
         f"stumbled), {len(bad)} mismatches", flush=True)
   for case, a, b in bad[:MAX_SHOWN]:
      a, b = json.dumps(a, ensure_ascii=False), json.dumps(b, ensure_ascii=False)
      start = max(0, next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b))) - 80)
      print(f"   {case.do} {json.dumps(case.values, ensure_ascii=False)[:300]}\n"
            f"   python:    {a[start:start + SHOWN_LENGTH]}\n   turquoise: {b[start:start + SHOWN_LENGTH]}")
   return len(bad)


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Turquoise's project code with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=200, help="random cases a subject")
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--only", nargs="*", choices=SUBJECTS, default=list(SUBJECTS))
   options = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(options.engine.resolve())
   os.environ["CAPSULE_TOOLKIT"] = str(TOOLKIT)
   sys.path.insert(0, str(TOOLKIT / "editor"))
   bad = 0
   for name in options.only:
      cases = importlib.import_module(f"project_checks.{name}").cases(random.Random(options.seed), options.rounds,
                                                                      options.engine.resolve())
      with tempfile.TemporaryDirectory() as folder:
         bad += compare(name, cases, options.probe.resolve(), options.engine.resolve(), Path(folder).resolve())
   return 1 if bad else 0


if __name__ == "__main__":
   sys.exit(main())
