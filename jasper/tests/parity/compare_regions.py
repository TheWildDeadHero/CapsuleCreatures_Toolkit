#!/usr/bin/env python3
"""!Runs random `regions` commands (the worlds tree and its rules) with the Python editor and with ProjectJasper on
copies of the engine's map sandbox. Both must print the same, accept or refuse the same, give the same reason and leave
the same files.

   python3 compare_regions.py --engine ENGINE --toolkit TOOLKIT --jasper BUILD/jasper [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import contextlib
import io
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

## Commands tried on each copy.
COMMANDS_PER_ROUND = 30
## The sandbox used, below the engine checkout.
SANDBOX = "apps/sandbox_map"
## Files the sandbox uses.
SHARED = "samples/starter"
## Names given to new levels and maps' targets; some are refused.
NAMES = ("north", "south", "grotto", "deep_cave", "9th", "two words", "park", "surface", "x")
KINDS = ("world", "region", "subregion")
RULES = ("can_run", "darkness", "tags", "escape_point", "flight_menu", "rule_modules", "location", "kind",
         "transition", "fade_rules", "music")
## Rule values: JSON or bare words, fitting some rule or none.
VALUES = ("true", "false", "0", "2", "9", '["dark"]', '["dark", "dark"]', '{"replace": []}', '{"replace": ["dark"]}',
          "park", "cave", "region", "all", "fade", "spin", '["night"]', '["night", "rain"]', '[{"out": "white"}]',
          '[{"out": "red"}]', "[]", "null", '"cave"')
## What each program writes before a reason.
ONYX_ERROR, JASPER_ERROR = "capsule-studio: error: ", "jasper: "
LABELS = ("Up Top", "The Deep", "", "  ")


def words(rng: random.Random, world: dict[str, object]) -> list[str]:
   """!One random command, without the world file.
   @param rng    random numbers
   @param world  the world manifest as it is now
   @return its words
   """
   tops = [w for w in world.get("worlds", [])]
   regions = [r for w in tops for r in w.get("regions", [])]
   subs = [s for r in regions for s in r.get("subregions", [])]
   known = {"world": [w["name"] for w in tops], "region": [r["name"] for r in regions],
            "subregion": [s["name"] for s in subs]}
   kind = rng.choice(KINDS)
   above = {"region": "world", "subregion": "region"}.get(kind)

   def name(of: str) -> str:
      """!Mostly a level there is."""
      return rng.choice(known[of]) if known[of] and rng.random() < 0.85 else rng.choice(NAMES)

   maps = list(world["maps"])
   choices: list[Callable[[], list[str]]] = [
      lambda: ["show"],
      lambda: ["explain"] + ([rng.choice(maps + ["nowhere"])] if rng.random() < 0.7 else []),
      lambda: ["rules", kind, name(kind)],
      lambda: ["add", kind, rng.choice(NAMES)] + (["--in", name(above)] if above and rng.random() < 0.9 else []),
      lambda: ["rename", kind, name(kind), rng.choice(NAMES)],
      lambda: ["remove", kind, name(kind)],
      lambda: ["move", rng.choice(maps), name("subregion")],
      lambda: ["set", kind, name(kind), rng.choice(RULES), rng.choice(VALUES)],
      lambda: ["set", kind, name(kind), rng.choice(RULES), rng.choice(VALUES)],
      lambda: ["set", kind, name(kind), rng.choice(RULES), rng.choice(VALUES)],
      lambda: ["clear", kind, name(kind), rng.choice(RULES)],
      lambda: ["label", kind, name(kind)] + ([rng.choice(LABELS)] if rng.random() < 0.8 else []),
      lambda: ["from-groups"] + (["--name", rng.choice(NAMES)] if rng.random() < 0.5 else []),
      lambda: ["advanced"] + (["--duplicate-display-names", rng.choice(("on", "off"))] if rng.random() < 0.7 else []),
      lambda: ["map-set", rng.choice(maps), rng.choice(RULES), rng.choice(VALUES)],
      lambda: ["map-clear", rng.choice(maps), rng.choice(RULES)],
   ]
   return rng.choice(choices)()


def grouped(world: dict[str, object], rng: random.Random) -> None:
   """!Takes a world's tree away and puts its maps into random groups, for from-groups.
   @param world  the world manifest, changed
   @param rng    random numbers
   @return None
   """
   world.pop("worlds", None)
   maps = list(world["maps"])
   rng.shuffle(maps)
   cut = rng.randrange(len(maps) + 1)
   world["map_groups"] = [
      {"name": rng.choice(("Out side", "9 lives", "Dörf")), "maps": maps[:cut],
       "groups": [{"name": "Inner", "maps": maps[cut:cut + 1],
                    "groups": [{"name": "Core", "maps": maps[cut + 1:cut + 2]}]}]},
      {"name": "Empty", "maps": []},
      {"name": "Inner", "maps": []},
   ]


def files(folder: Path) -> dict[str, bytes]:
   """!Every manifest below a folder.
   @param folder  the folder
   @return relative path -> content
   """
   return {str(p.relative_to(folder)): p.read_bytes() for p in sorted(folder.rglob("*.json"))}


def main() -> int:
   """!Compares the two.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--jasper", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=5)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   sys.path.insert(0, str(args.toolkit.resolve() / "editor"))
   os.environ["CAPSULE_ENGINE"] = str(args.engine.resolve())
   from capsule_studio.cli.main import main as onyx

   def run_onyx(line: list[str]) -> tuple[bool, str, str]:
      """!Runs a command of the Python editor."""
      out, err = io.StringIO(), io.StringIO()
      with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
         try:
            status = onyx(line)
         except SystemExit as e:
            status = e.code
      return not status, out.getvalue(), err.getvalue()

   rng = random.Random(args.seed)
   compared = refused = mismatches = 0
   for _ in range(args.rounds):
      with tempfile.TemporaryDirectory() as tmp:
         sides = [Path(tmp) / side for side in ("onyx", "jasper")]
         for side in sides:
            for folder in (SANDBOX, SHARED):
               shutil.copytree(args.engine / folder, side / folder)
         if rng.random() < 0.4:
            state = rng.getstate()
            for side in sides:
               rng.setstate(state)
               path = side / SANDBOX / "data/world.json"
               world = json.loads(path.read_text(encoding="utf-8"))
               grouped(world, rng)
               path.write_text(json.dumps(world), encoding="utf-8")
         worlds = [side / SANDBOX / "data/world.json" for side in sides]
         for _ in range(COMMANDS_PER_ROUND):
            line = words(rng, json.loads(worlds[0].read_text(encoding="utf-8")))
            expected = run_onyx(["regions", line[0], str(worlds[0]), *line[1:]])
            given = subprocess.run([str(args.jasper), "regions", line[0], str(worlds[1]), *line[1:]],
                                   capture_output=True, text=True, check=False)
            got = (given.returncode == 0, given.stdout.replace(str(sides[1]), str(sides[0])), given.stderr)
            reason, theirs = expected[2].removeprefix(ONYX_ERROR), got[2].removeprefix(JASPER_ERROR)
            same = expected[:2] == got[:2] and files(sides[0]) == files(sides[1])
            if not same or (reason != theirs and "usage" not in expected[2]):
               mismatches += 1
               print(f"MISMATCH {line}\n  onyx:   {expected}\n  jasper: {got}")
               break
            compared += 1
            refused += not expected[0]
   print(f"{compared} commands compared, {refused} of them refused\n{mismatches} mismatches")
   return 1 if mismatches else 0


if __name__ == "__main__":
   sys.exit(main())
