"""!Runs every comparison with the Python editor and the engine with few rounds, and tells which ones found differences.

python3 run_all.py --engine DIR --toolkit DIR --native PROGRAM [--driver DRIVE_PAGE] [--rounds N] [WORD ...]

The pages' side by side drives (drive_*.py) need PySide6 and the example `drive_page`
(`cargo build -p studio-core --example drive_page`), which is looked for beside PROGRAM.

The words choose the comparisons with one of them in their names. What takes prepared data is left out (see
replay_commands.py)."""
from __future__ import annotations

import argparse
import importlib.util
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
## What the comparisons call the number of their rounds.
ROUNDS = ("--rounds", "--series", "--count")
## Options that name a folder for what a comparison makes.
WORK = ("--work", "--build")
## Lines of a comparison with differences that are shown.
SHOWN_LINES = 40


def command(script: Path, given: argparse.Namespace, work: str) -> list[str]:
   """!The command of a comparison, with the options it knows.
   @param script  the comparison
   @param given   the options of this program
   @param work    a folder for what it makes
   @return the command
   """
   text = script.read_text(encoding="utf-8")
   # One comparison can run with the main program, and so the options, of another file.
   if other := re.search(r"^from (\w+) import .*\b(main|run_cases|started)\b", text, re.MULTILINE):
      text += (HERE / f"{other[1]}.py").read_text(encoding="utf-8")
   out = [sys.executable, str(script)]
   values = {"--engine": given.engine, "--toolkit": given.toolkit, "--native": given.native,
             "--driver": given.driver,
             **dict.fromkeys(ROUNDS, given.rounds), **dict.fromkeys(WORK, work)}
   for option, value in values.items():
      if f'add_argument("{option}"' in text:
         out += [option, str(value)]
   return out


def main() -> int:
   """!Runs the comparisons.
   @return exit status: 1 when one found differences
   """
   p = argparse.ArgumentParser(description=__doc__)
   p.add_argument("--engine", type=Path, required=True)
   p.add_argument("--toolkit", type=Path, required=True)
   p.add_argument("--native", type=Path, required=True)
   p.add_argument("--driver", type=Path)
   p.add_argument("--rounds", type=int, default=4)
   p.add_argument("words", nargs="*")
   given = p.parse_args()
   for name in ("engine", "toolkit", "native"):
      setattr(given, name, getattr(given, name).resolve())
   given.driver = (given.driver or given.native.parent / "examples" / "drive_page").resolve()
   found = [*sorted(HERE.glob("compare_*.py")), *sorted(HERE.glob("drive_*.py"))]
   if importlib.util.find_spec("PySide6") is None or not given.driver.exists():
      print("left out: the drives of the pages, which need PySide6 and the example drive_page")
      found = [s for s in found if not s.name.startswith("drive_")]
   os.environ["CAPSULE_ENGINE"] = str(given.engine)
   os.environ["CAPSULE_TOOLKIT"] = str(given.toolkit)
   scripts = [s for s in found
              if "__main__" in s.read_text(encoding="utf-8")
              and (not given.words or any(word in s.name for word in given.words))]
   failed = []
   for script in scripts:
      start = time.monotonic()
      with tempfile.TemporaryDirectory() as work:
         done = subprocess.run(command(script, given, work), capture_output=True, text=True)
      lines = (done.stdout.strip() or done.stderr.strip()).split("\n")
      good = done.returncode == 0
      print(
         f"{'same  ' if good else 'DIFFER'} {script.stem.removeprefix('compare_'):20} "
         f"{time.monotonic() - start:5.0f} s  {lines[-1]}",
         flush=True)
      if not good:
         failed.append(script.stem)
         print("\n".join(lines[-SHOWN_LINES:]))
   return 1 if failed else 0


if __name__ == "__main__":
   sys.exit(main())
