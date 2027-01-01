#!/usr/bin/env python3
"""!Compares `gba-memory` of the native program with the Python editor's, on made up build folders.

   compare_memory_commands.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import random
import sys
from pathlib import Path

from command_runs import CommandRuns

## Commands per folder.
SERIES = 20
## A program's first bytes: the file kind, and the GBA's processor.
PROGRAM = b"\x7fELF" + bytes(14) + (40).to_bytes(2, "little")


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=10)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)

   def prepare(folder: Path) -> None:
      """!Build folders, programs, a symbol lister and logs.
      @param folder  where
      @return nothing
      """
      pick = rng.choice
      lister = folder / "nm.sh"
      lister.write_text("#!/bin/sh\ncat \"$1.sym\" || exit 1\n", encoding="utf-8")
      lister.chmod(0o755)
      for name in ("build", "other"):
         build = folder / name
         (build / "apps" / "a" / "b").mkdir(parents=True)
         lines = [
            "# comment", "CMAKE_NM:FILEPATH=/bin/sh", *rng.sample([
               "CAPSULE_GBAFIX:FILEPATH=x", "CMAKE_TOOLCHAIN_FILE:FILEPATH=/opt/cmake/GBA.cmake",
               "CMAKE_TOOLCHAIN_FILE:PATH=/opt/devkitARM/x.cmake",
               f"CAPSULE_GBA_MEMORY_CHECKS:BOOL={pick(['ON', 'off', '1', 'yes', 'x'])}",
               f"CAPSULE_GBA_STACK_RESERVE:STRING={pick(['100', '0x200', 'x', '', '3000'])}",
               f"CAPSULE_SCREEN_ARENA_BYTES:STRING={pick(['', ' 4096 ', '0x800', 'q', '0'])}", "bad line",
               "CAPSULE_GBA_STACK_RESERVE:STRING=512"
            ], rng.randint(0, 6))
         ]
         rng.shuffle(lines)
         if rng.random() < 0.8:
            lines.append(f"CMAKE_NM:FILEPATH={pick(['nm.sh', 'nm.sh', '/nowhere/nm'])}")
         (build / "CMakeCache.txt").write_text("\n".join(lines) + pick(["", "\n"]), encoding="utf-8")
         for i, place in enumerate(
               rng.sample(["one.elf", "apps/two.elf", "apps/a/three.elf", "apps/a/b/four.elf", "apps/five.bin"],
                          rng.randint(0, 2))):
            path = build / place
            path.write_bytes(PROGRAM if rng.random() < 0.9 else b"\x7fELF")
            symbols = [
               f"{0x02000000 + rng.randrange(0x48000):08x} B __sbss_end__",
               f"{0x03000000 + rng.randrange(0x7f00):08x} A __iheap_start", "03007f00 A __sp_usr", "03000000 T main",
               "         U nothing"
            ]
            if rng.random() < 0.2:
               symbols.pop(rng.randrange(3))
            if rng.random() < 0.9:
               Path(f"{path}.sym").write_text("\n".join(symbols), encoding="utf-8")
      line = ("GBA memory (%s): EWRAM %d of 262144 B (%d B free); IWRAM code + data %d of 32768 B, "
              "stack %d B (reserve 2048 B)%s")
      log = [line % (n, used, 262144 - used, iwram, 32512 - iwram, pick(["", " - DOES NOT FIT"])) for n, used, iwram in
             ((f"g{i}", rng.randrange(0, 270000), rng.randrange(0, 32600)) for i in range(rng.randint(0, 3)))]
      log += rng.sample([
         "GBA memory: EWRAM is 12 B over; ", "x \"GBA memory: IWRAM leaves\" y", "GBA memory: EWRAM is 12 B over",
         "nothing", "GBA memory (x): EWRAM a"
      ], 3)
      rng.shuffle(log)
      (folder / "log.txt").write_text("\n".join("[1/2] " + part for part in log), encoding="utf-8")

   def command(_rng: random.Random, _folder: Path) -> list[str]:
      """!A command line.
      @param _rng     random numbers
      @param _folder  where the builds are
      @return its words
      """
      pick = rng.choice
      arena = ["--arena", pick(["4096", "0", "x", "300000"])] if rng.random() < 0.5 else []
      return [
         "gba-memory",
         pick(["build"] * 5 + ["other", "other", "none"]),
         *pick([["show"], ["set", "checks", pick(["on", "off", "ON", "maybe"])],
                ["set", "reserve", pick(["-", "100", "0x400", "40000", "-1", "x"])],
                ["set", "arena",
                 pick(["-", "1024", "0x2000", "1026", "100", "300000", "x", " 2048 ", ""])], ["set", "x", "1"],
                ["report", *arena], ["report", *arena],
                ["report", "--log", pick(["log.txt", "log.txt", "none.txt"]), *arena]])
      ]

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
