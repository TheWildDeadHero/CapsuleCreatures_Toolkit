"""!Runs every comparison compare_*.py of this folder, several at once, and says which found a difference.

   python3 run_all.py --engine ENGINE --toolkit TOOLKIT --build BUILD [--rounds N] [--seed N] [NAME...]

BUILD is the folder with the programs jasper and jasper_probe.
"""
from __future__ import annotations

import argparse
import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

## This folder.
HERE = Path(__file__).resolve().parent
## What the names of the comparisons start with.
PREFIX = "compare_"
## The longest a comparison may take, in seconds.
TIME_LIMIT = 1800
## Comparisons whose rounds are single cases, with how many make one round here.
CASES = {"compilers": 500, "new_game": 60, "project_page": 300, "regions": 3, "scripts_page": 150, "tilesets": 500,
         "world_edits": 500}
## The comparison that takes the command line program.
WITH_PROGRAM = "regions"


def options_of(name: str, args: argparse.Namespace) -> list[str]:
   """!The command line options of one comparison.
   @param name  its name, without the prefix
   @param args  what was given for all
   @return the options
   """
   given = {"engine": args.engine, "rounds": args.rounds * CASES.get(name, 1), "seed": args.seed}
   if name == WITH_PROGRAM:
      given |= {"toolkit": args.toolkit, "jasper": args.build / "jasper"}
   else:
      given["probe"] = args.build / "jasper_probe"
   if name not in CASES:
      given["toolkit"] = args.toolkit
   return [f"--{key}={value}" for key, value in given.items()]


def run(name: str, options: list[str]) -> bool:
   """!Runs one comparison; its output is shown when it fails.
   @param name     its name, without the prefix
   @param options  its command line options
   @return whether both sides agreed
   """
   started = time.monotonic()
   try:
      done = subprocess.run([sys.executable, str(HERE / f"{PREFIX}{name}.py"), *options], capture_output=True,
                            text=True, timeout=TIME_LIMIT, check=False)
      failed, output = done.returncode != 0, done.stdout + done.stderr
   except subprocess.TimeoutExpired:
      failed, output = True, f"took longer than {TIME_LIMIT} s"
   print(f"{'FAILED' if failed else 'same  '} {name} ({time.monotonic() - started:.0f} s)"
         + (f"\n{output}" if failed else ""), flush=True)
   return not failed


def main() -> int:
   """!Runs the comparisons.
   @return exit status
   """
   parser = argparse.ArgumentParser()
   parser.add_argument("--engine", required=True)
   parser.add_argument("--toolkit", required=True)
   parser.add_argument("--build", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=1)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("names", nargs="*")
   args = parser.parse_args()
   names = args.names or sorted(path.stem.removeprefix(PREFIX) for path in HERE.glob(f"{PREFIX}*.py"))
   with ThreadPoolExecutor(os.cpu_count()) as pool:
      agreed = list(pool.map(lambda name: run(name, options_of(name, args)), names))
   print(f"{agreed.count(True)} of {len(names)} comparisons found no difference")
   return 0 if all(agreed) else 1


if __name__ == "__main__":
   sys.exit(main())
