#!/usr/bin/env python3
"""!Compares `door` of the native program with the Python editor's, on the engine's games with doors; some of their
doors are damaged.

   compare_door_commands.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import json
import random
import shutil
import sys
from pathlib import Path

from command_runs import CommandRuns
from parity_tools import damaged

## Commands per folder.
SERIES = 20
## The games: the folder to copy, its asset manifest and its world, inside the engine.
GAMES = (("apps/sandbox_map/data", "assets.json", "world.json"), ("tests/data/doors_overrides", "assets.json",
                                                                  "world.json"))


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=12)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   from capsule_studio.core import indexed_png   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)
   game = [GAMES[0]]

   def prepare(folder: Path) -> None:
      """!A game with one more door of each kind.
      @param folder  where
      @return nothing
      """
      game[0] = rng.choice([g for g in GAMES if (args.engine / g[0]).is_dir()])
      shutil.copytree(args.engine / game[0][0], folder, dirs_exist_ok=True)
      path = folder / game[0][1]
      data = json.loads(path.read_text(encoding="utf-8"))
      for asset in [a for a in data["assets"] if a.get("kind") == "door"]:
         if rng.random() < 0.3:
            data["assets"][data["assets"].index(asset)] = damaged(asset, rng)
      path.write_text(json.dumps(data, indent=2), encoding="utf-8")
      colors = bytes(rng.randrange(256) for _ in range(16 * 3))
      for name, w, h in (("sheet", 16, 48), ("wide", 32, 96), ("odd", 20, 16), ("tiny", 8, 8)):
         rows = bytes(rng.randrange(16) for _ in range(w * h))
         (folder / f"{name}.png").write_bytes(indexed_png.encode(w, h, rows, colors, None))

   def option(*words: str, chance: float = 0.35) -> list[str]:
      """!Words that are sometimes there.
      @param words   the words
      @param chance  how often
      @return them or nothing
      """
      return list(words) if rng.random() < chance else []

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the game as it is.
      @param _rng    random numbers
      @param folder  where the game is
      @return its words
      """
      pick = rng.choice
      _, assets, world = game[0]
      data = json.loads((folder / assets).read_text(encoding="utf-8"))
      doors = [a["key"]
               for a in data["assets"] if a.get("kind") == "door" and isinstance(a.get("key"), str)] or ["door:NO"]
      others = [a["key"] for a in data["assets"] if isinstance(a.get("key"), str)]
      key = pick(doors * 6 + [pick(others), "door:NONE"])
      maps = list(json.loads(
         (folder / world).read_text(encoding="utf-8")).get("maps", {})) if (folder / world).is_file() else []
      maps = [Path(str(m)).stem for m in maps] or ["none"]
      small = lambda: pick(["0", "0", "1", "1", "2", "3", "-1", "7"])   # pylint: disable=unnecessary-lambda-assignment
      # pylint: disable-next=unnecessary-lambda-assignment
      size = lambda: pick(["1x1", "1x2", "2x2", "2x1", "3x3", "0x1", "9x9", "2", "ax1", "1X2", "-1x2"])
      # pylint: disable-next=unnecessary-lambda-assignment
      sound = lambda: pick(["-", "sound:NONE", "sound:DOOR", "DOOR", "sound:", pick(others)])
      step = lambda: pick(["closed", "0", "1", "2", "0x1", "7", "-1", "x"]) + pick(
         [":4", ":8", ":0", ":1", ":", "", ":256", ":x"] + [":3"] * 8)   # pylint: disable=unnecessary-lambda-assignment
      entry = lambda: pick([
         "t0", "t3 p1 h", "t1 p2 hv", "T2 V", "0x1004", "7", "t99", "t1 p16", "t1 q", "", "70000", "-1", "abc", "0",
         "t1 p0"
      ])   # pylint: disable=unnecessary-lambda-assignment
      return [
         "door", assets, *pick([
            ["list"], ["show", key], ["show", key],
            [
               "new",
               pick(["door:NEW", "door:B", "x", "door:", key]), *option("--cells", size(), chance=0.7),
               *option("--show", pick(["tiles", "override", "x"]), chance=0.5)
            ], ["remove", key], ["cells", key, size()], ["cells", key, size()],
            ["layers", key, pick(["1", "2", "3", "4", "0", "5", "x"
                                  ])], ["show-as", key, pick(["tiles", "override"])], *[[
                                     "set", key, *option("--exit", pick(["-", "down", "up", "left", "right", "north"])),
                                     *option("--load-at", pick(["-", "end", "0x200", "900", "4000", "x"])),
                                     *option("--frame-tiles", pick(["4", "8", "2", "0", "300"])),
                                     *option("--open-sound", sound()), *option("--close-sound", sound())
                                  ]] * 2,
            *[["entry", key,
               small(),
               pick(["0", "0", "1", "-1", "4"]),
               small(),
               entry(), *option("--frame", small())]] * 3, *[[
                  "steps", key,
                  pick(["open", "close"]), *pick([["reverse"], [step()], [step(), step()],
                                                  [step(), step(), step()], ["reverse", step()]])
               ]] * 3,
            ["sheet", key,
             pick(["sheet.png", "sheet.png", "wide.png", "odd.png", "tiny.png", "none.png", assets])],
            ["render", key, "out.png", *option("--frame", pick(["closed", "0", "1", "2", "9", "-1", "x"]), chance=0.8)
             ], *[[
                "render", key, "out.png", *option("--frame", pick(["closed", "0", "1", "2"]), chance=0.8), "--world",
                world, "--map",
                pick(maps * 6 + ["nomap"]), *option("--at", pick(["1,1", "0,0", "5,3", "30,2", "x", "2"]), chance=0.7)
             ]] * 2
         ])
      ]

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
