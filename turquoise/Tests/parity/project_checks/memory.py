"""!GBA memory: build folders and their settings, link reports out of a build's output and out of symbol listings."""
from __future__ import annotations

import random
from pathlib import Path
from typing import Any

from .case import Case

## Values given to the settings of a build folder.
VALUES = ("ON", "OFF", "on", "yes", "", "0", "256", "0x100", "2048", "40000", "-4", "x", "8192", "08", "1_0", " 512 ")
## Settings, the last one not to be changed here.
NAMES = ("CAPSULE_GBA_MEMORY_CHECKS", "CAPSULE_GBA_STACK_RESERVE", "CAPSULE_SCREEN_ARENA_BYTES", "CMAKE_NM")
## Lines of cache files.
LINES = ("# a comment", "", "CMAKE_NM:FILEPATH=/no/such/nm", "CMAKE_TOOLCHAIN_FILE:FILEPATH=/opt/devkitARM/arm.cmake",
         "CMAKE_TOOLCHAIN_FILE:FILEPATH=/x/gba.cmake", "CAPSULE_GBAFIX:FILEPATH=/x", "odd line",
         "ANY-ADVANCED:INTERNAL=1")
## An ELF program for ARM, and one that isn't.
ARM, OTHER = b"\x7fELF" + bytes(14) + b"\x28\x00", b"\x7fELF" + bytes(14) + b"\x3e\x00"
## Symbols of a listing.
SYMBOLS = ("__sbss_end__", "__iheap_start", "__sp_usr", "main", "_ZN7capsule3map4tickEv")


def cache(rng: random.Random) -> str:
   """!A cache file.
   @param rng  the random source
   @return its text
   """
   lines = rng.sample(LINES, rng.randrange(len(LINES)))
   lines += [f"{n}:{rng.choice(('STRING', 'BOOL'))}={rng.choice(VALUES)}" for n in NAMES[:3] if rng.random() < 0.5]
   rng.shuffle(lines)
   return rng.choice(("\n", "\r\n")).join(lines) + rng.choice(("", "\n"))


def log(rng: random.Random) -> str:
   """!A build's output.
   @param rng  the random source
   @return its text
   """
   out = []
   for _ in range(rng.randrange(6)):
      used, stack = rng.randrange(300000), rng.randrange(-500, 9000)
      out.append(rng.choice((
         "[1/2] Building", f"-- GBA memory (a{used % 7}): EWRAM {used} of 262144 B ({262144 - used} B free); IWRAM code"
         f" + data {used % 32768} of 32768 B, stack {stack} B (reserve 2048 B) - DOES NOT FIT",
         "CMake Error: GBA memory: EWRAM is 12 B over; move it. ", 'x "GBA memory: IWRAM leaves 3 B." y')))
   return "\n".join(out)


def cases(rng: random.Random, count: int, _engine: Path) -> list[Case]:
   """!The cases.
   @param rng    the random source
   @param count  how many
   @return them
   """
   from capsule_studio.core import gba_memory

   def shown(report: gba_memory.Report) -> list[Any]:
      """!A report as compared.
      @param report  the report
      @return its texts
      """
      return [report.line(), report.fits, report.problems(), gba_memory.arena_share(report, 9000)]

   def folder(root: Path, steps: list[list[str]]) -> Any:
      """!Changes a folder's settings and reads them.
      @param root   the case's folder
      @param steps  [name, value]
      @return the answer
      """
      build = root / "game/build"
      refused = []
      for name, value in steps:
         try:
            gba_memory.set_cache(build, name, value)
         except Exception as error:   # every refusal, whatever its class
            refused.append(str(error))
      s = gba_memory.settings(build)
      return [refused, [s.gba, s.checks, s.reserve, s.arena], [str(p) for p in gba_memory.programs(build)]]

   def reports(text: str) -> Any:
      """!A log's reports.
      @param text  the log
      @return the answer
      """
      found, failures = gba_memory.parse_log(text)
      return [[shown(r) for r in found], failures]

   out = []
   for k in range(count):
      kind = k % 4
      if kind == 0:
         text = log(rng)
         out.append(Case("memory", {"log": text}, lambda _root, t=text: reports(t)))
      elif kind == 1:
         text = "\n".join(f"{rng.choice((0x2000000, 0x3000000)) + rng.randrange(40000):08x} {rng.choice('TbA')} {s}"
                          for s in SYMBOLS if rng.random() < 0.95)
         reserve = rng.choice((0, 256, 2048, 20000))
         out.append(Case("memory", {"symbols": text, "reserve": reserve},
                         lambda _root, t=text, r=reserve: shown(gba_memory.report_from_symbols(t, "game.elf", r))))
      elif kind == 2:
         files: dict[str, str | bytes] = {f"game/{p}/CMakeCache.txt": cache(rng) for p in
                                          rng.sample(("build", "build-gba", "a", "build/gba", "build/dc", "x/y"), 4)}
         out.append(Case("memory", {"near": "@/game"},
                         lambda root: [str(p) for p in gba_memory.build_folders(root / "game")], files))
      else:
         files = {"game/build/CMakeCache.txt": cache(rng)} if rng.random() < 0.95 else {}
         if rng.random() < 0.5:
            files["game/build/x.elf"] = rng.choice((OTHER, b"no"))
            files[rng.choice(("game/build/a/b/y.elf", "game/build/a/b/c/y.elf", "game/build/a/b/c/d/y.elf"))] = ARM
         steps = [[rng.choice(NAMES), rng.choice(VALUES)] for _ in range(rng.randrange(4))]
         out.append(Case("memory", {"path": "@/game/build", "steps": steps},
                         lambda root, s=steps: folder(root, s), files))
   return out
