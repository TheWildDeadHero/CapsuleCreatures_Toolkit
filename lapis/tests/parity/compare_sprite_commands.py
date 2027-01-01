#!/usr/bin/env python3
"""!Compares `sprite`, `sprite grid` and `validate` of the native program with the Python editor's.

   compare_sprite_commands.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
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
SERIES = 25


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=16)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   from capsule_studio.core import indexed_png   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)

   def prepare(folder: Path) -> None:
      """!Images, and an asset manifest with sprites and grids.
      @param folder  where
      @return nothing
      """
      source = args.engine / rng.choice(["apps/sandbox_map/data", "samples/starter", "apps/sandbox_sequence/data"])
      shutil.copytree(source, folder, dirs_exist_ok=True)
      for name, w, h in (("a", 16, 16), ("b", 16, 32), ("Big One", 40, 30), ("tiny", 5, 7), ("c", 32, 32)):
         pixels = bytearray()
         for i in range(w * h):
            pixels += bytes([i * 7 % 256, i // w * 8 % 256, 200, rng.choice([255, 255, 0, 100])])
         runs.bitmap.write_png(folder / f"{name}.png", w, h, pixels)
      colors = bytes(v for i in range(16) for v in (i * 16, 255 - i * 16, i * 8))
      for name, w, h in (("sheet", 48, 96), ("walk", 64, 32), ("wrong", 50, 32)):
         rows = bytes((x // 3 + y // 5) % 16 for y in range(h) for x in range(w))
         (folder / f"{name}.png").write_bytes(indexed_png.encode(w, h, rows, colors, None if name == "walk" else b"\0"))
      (folder / "broken.png").write_bytes(b"\x89PNG\r\n\x1a\nxx")
      path = folder / "assets.json"
      data = json.loads(path.read_text(encoding="utf-8"))
      shapes = [{
         "shape": "rect",
         "x": 2,
         "y": 3,
         "w": 5,
         "h": 6,
         "color": 1
      }, {
         "shape": "circle",
         "cx": 4,
         "cy": 9,
         "r": 3,
         "color": 2
      }]
      data.setdefault("assets", []).extend([{
         "key":
         "sprite:SHEET",
         "kind":
         "sprite",
         "width":
         16,
         "height":
         32,
         "palette": ["#101010", "#808080"] * 7,
         "layout":
         "direction_grid",
         "rows": ["stand", "a", "b"],
         "grid": {
            "image": "sheet.png",
            "indexed": True
         },
         "animations": [{
            "rows": ["stand"],
            "period": 1
         }, {
            "rows": ["a", "stand", "b"],
            "durations": [3, 4, 5],
            "loop": False
         }]
      }, {
         "key":
         "sprite:SHAPES",
         "kind":
         "sprite",
         "width":
         16,
         "height":
         16,
         "palette": ["#101010", "#808080"],
         "layout":
         "direction_grid",
         "rows": ["one", "two"],
         "grid": [[{
            "shapes": shapes
         }, {
            "shapes": []
         }, {
            "shapes": shapes[:1]
         }] for _ in range(2)],
         "animations": [{
            "rows": ["one", "two"],
            "period": 6,
            "direction": "left"
         }]
      }, {
         "key":
         "sprite:FEW",
         "kind":
         "sprite",
         "width":
         16,
         "height":
         16,
         "palette": ["#ff0000"],
         "frames": [{
            "shapes": shapes[:1]
         }, {
            "shapes": []
         }],
         "animations": [{
            "frames": [0, 1, 0],
            "durations": [2, 3, 2],
            "flips": [0, 1, 3]
         }, {
            "frames": [1],
            "period": 9
         }]
      }])
      if rng.random() < 0.3:
         data["assets"] = [*data["assets"][:-1], damaged(data["assets"][-1], rng), damaged(data["assets"][-2], rng)]
      path.write_text(json.dumps(data, indent=3), encoding="utf-8")

   def number() -> str:
      """!A number an option gets.
      @return text
      """
      return rng.choice(["0", "1", "2", "8", "300", "-1", "x", "0"])

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the manifest as it is.
      @param _rng    random numbers
      @param folder  where the manifest is
      @return its words
      """
      data = json.loads((folder / "assets.json").read_text(encoding="utf-8"))
      keys = [a.get("key") for a in data["assets"] if a.get("kind") == "sprite" and isinstance(a.get("key"), str)]
      grids = [
         a["key"] for a in data["assets"] if a.get("layout") == "direction_grid" and isinstance(a.get("key"), str)
      ]
      key = rng.choice([*keys, *keys, "sprite:NEW", "text:X", "nothing", "sprite:other"])
      file = rng.choices(["assets.json", "new.json"], [30, 1])[0]
      rows = rng.choice(["all", "0", "1", "0-1", "1,0", "0-9", "x", "", "0,,1"])
      anim = [] if rng.random() < 0.6 else ["--anim", number()]
      images = rng.choices(["a.png", "b.png", "c.png", "Big One.png", "tiny.png", "broken.png", "none.png"],
                           [5, 5, 3, 3, 3, 1, 1], k=rng.randint(1, 3))
      grid = rng.choice([*grids, *grids, *grids, key])
      a = next((x for x in data["assets"] if x.get("key") == grid), {})
      names = [str(n) for n in a.get("rows", []) if n] if isinstance(a.get("rows"), list) else []
      row = lambda: rng.choice([*names, *names, "other", "stand"])   # pylint: disable=unnecessary-lambda-assignment
      # pylint: disable-next=unnecessary-lambda-assignment
      several = lambda: ",".join(row() for _ in range(rng.randint(1, 3)))
      timing: list[str] = []
      for option, values in (("--period", ["4", "0", "300"]), ("--durations", ["1,2", "3", "2,2,2", "x", ""]),
                             ("--loop", ["on", "off", "-"]), ("--direction", ["up", "left", "-", "around"])):
         if rng.random() < 0.35:
            timing += [option, rng.choice(values)]
      choices = [
         ["sprite", "new", file, key, "--size",
          rng.choice(["16x16", "32x32", "9x9", "16", "64X32"])],
         [
            "sprite", "import", file, key, *images, *anim, "--fit",
            rng.choice(["center", "nearest", "smooth"]), "--transparent",
            rng.choice(["alpha", "corner", "#0008c8", "#zz",
                        "red"]), *rng.choice([[], [], ["--create", "auto"], ["--create", "32x32"]]),
            *rng.choice([[], ["--at", number()]]), *rng.choice([[], ["--duration", number()]])
         ],
         ["sprite", "duration", file, key,
          rng.choice(["5", "0", "255", "256"]), "--steps", rows, *anim],
         ["sprite", "loop", file, key, rng.choice(["on", "off", "maybe"]), *anim],
         ["sprite", "remove", file, key, rows, *anim],
         ["sprite", "show", file, key],
         ["sprite", "sheet", file, key, "out.png", *rng.choice([[], ["--scale", number()]])],
         ["sprite", "flips", file, key,
          rng.choice(["none", "h", "v", "hv", "q"]), "--steps", rows, *anim],
         ["sprite", "stream", file, key, rng.choice(["on", "off"])],
         [
            "sprite", "step-table", file, key,
            *rng.choice([["-"], ["0", "1", "2", "3"], ["1", "2"], ["a"], ["0", "1", "2", "999"]])
         ],
         [
            "sprite", "sheet-frames", file, key,
            rng.choice(["walk.png", "sheet.png", "wrong.png", "a.png", "none.png"]), *anim
         ],
         ["validate", file, *rng.choice([[], ["-q"]])],
         ["sprite", "grid", file, grid, "show"],
         [
            "sprite", "grid", file,
            rng.choice(["sprite:G1", "sprite:G2", key]), "new", "--size",
            rng.choice(["16x32", "7x7"]), "--rows",
            rng.choice(["a,b", "x", "a,a", ""]), *rng.choice([[], ["--four"]])
         ],
         ["sprite", "grid", file, grid, "mirror", rng.choice(["on", "off"])],
         [
            "sprite", "grid", file, grid, "row",
            rng.choice(["add", "rename", "remove", "up", "down"]),
            row(), *rng.choice([[], [row()], ["third"]])
         ],
         ["sprite", "grid", file, grid, "anim-add", several(), *timing],
         ["sprite", "grid", file, grid, "anim-set",
          number(), *rng.choice([[], ["--rows", several()]]), *timing],
         ["sprite", "grid", file, grid, "anim-remove", number()],
         ["sprite", "grid", file, grid, "walk",
          number(), *rng.choice([[], ["--frames", number()]])],
         ["sprite", "grid", file, grid, "sheet", "grid.png"],
      ]
      return rng.choice(choices)

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
