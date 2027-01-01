"""!Runs every comparison compare_*.py of this folder, several at once, and says which found a difference.

   python3 run_all.py --engine ENGINE --toolkit TOOLKIT --jade "dotnet path/to/jade.dll" \
      [--rounds N] [--seed N] [NAME...]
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
TIME_LIMIT = 900


def run(name: str, options: list[str]) -> bool:
   """!Runs one comparison; its output is shown when it fails.
   @param name     its name, without the prefix
   @param options  command line options of every comparison
   @return whether both sides agreed
   """
   started = time.monotonic()
   try:
      done = subprocess.run([sys.executable, str(HERE / f"{PREFIX}{name}.py"), *options], capture_output=True,
                            text=True,
                            timeout=TIME_LIMIT, check=False)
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
   parser.add_argument("--jade", required=True)
   parser.add_argument("--rounds", default="1")
   parser.add_argument("--seed", default="1")
   parser.add_argument("names", nargs="*")
   args = parser.parse_args()
   names = args.names or sorted(path.stem.removeprefix(PREFIX) for path in HERE.glob(f"{PREFIX}*.py"))
   options = [f"--{key}={getattr(args, key)}" for key in ("engine", "toolkit", "jade", "rounds", "seed")]
   with ThreadPoolExecutor(os.cpu_count()) as pool:
      agreed = list(pool.map(lambda name: run(name, options), names))
   print(f"{agreed.count(True)} of {len(names)} comparisons found no difference")
   return 0 if all(agreed) else 1


if __name__ == "__main__":
   sys.exit(main())
