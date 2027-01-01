#!/usr/bin/env python3
"""!Compares the native commands for worlds, regions and subregions with the Python editor's: random `regions`
commands, and the ones for maps, tags, kinds and locations that the tree's rules follow, on copies of the engine's
worlds that have a tree (or map groups to build one from), some with a random change in the tree.

   python3 compare_region_commands.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import json
import random
import shutil
import sys
from pathlib import Path
from typing import Any

from command_runs import CommandRuns
from parity_tools import damaged

## The folders of the engine checkout with worlds, and their world files.
GAMES = [("apps/sandbox_map", "data/world.json"), ("apps/sandbox_bestiary", "data/world.json"),
         ("tests/data", "world_tree/world.json"), ("tests/data", "maps/world.json")]
## What the games name outside their own folder.
SHARED = "samples/starter"
## Files that are not part of a game's data.
LEFT_OUT = ("build", "*.gba", "*.cpp", "bench", "__pycache__")
## Commands of a round.
SERIES = 12
## The kinds of level.
KINDS = ["world", "region", "subregion"]
## The rules, and one that is none.
RULES = ["can_run", "darkness", "tags", "escape_point", "flight_menu", "encounters", "rule_modules", "location", "kind",
         "transition", "fade_rules", "gravity"]
## Values of rules, right and wrong.
VALUES = [
   "true", "false", "1", "3", "99", "-1", "null", '"cave"', "cave", '["dark"]', '["dark", "lit"]', '{"replace": []}',
   '{"replace": ["dark"]}', "[]", '"region"', "subregion", "galaxy", '"white"', "white",
   '{"map": "cave", "x": 1, "y": 1}', '[{"to": "cave", "out": "white"}]', '[{"from": "cave", "in": "white"}]',
   '[{"to": "nowhere"}]', " x ", "{", '"é"', "1.5"
]
## Names of levels and maps that are none.
JUNK = ["", "x", "new", "a b", "é", "1st", "it's", "surface"]


def names(data: Any, kind: str) -> list[str]:
   """!The names of a tree's levels.
   @param data  the world manifest
   @param kind  the kind
   @return them
   """
   levels = [w for w in data.get("worlds") or [] if isinstance(w, dict)] if isinstance(data.get("worlds"), list) else []
   for key in {"world": [], "region": ["regions"], "subregion": ["regions", "subregions"]}[kind]:
      levels = [
         c for level in levels for c in (level.get(key) if isinstance(level.get(key), list) else [])
         if isinstance(c, dict)
      ]
   return [level["name"] for level in levels if isinstance(level.get("name"), str)]


def main() -> int:
   """!Runs the comparison. @return 1 when something differed"""
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=30)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)
   world_file = [""]

   def prepare(folder: Path) -> None:
      """!A game, sometimes without its tree or with a damaged one. @param folder  where @return nothing"""
      game, world = rng.choice(GAMES)
      world_file[0] = world if game == "tests/data" else f"{game}/{world}"
      if game == "tests/data":
         shutil.copytree(args.engine / game / Path(world).parent,
                         folder / Path(world).parent,
                         ignore=shutil.ignore_patterns(*LEFT_OUT))
      else:
         for part in (game, SHARED):
            shutil.copytree(args.engine / part, folder / part, ignore=shutil.ignore_patterns(*LEFT_OUT))
      path = folder / world_file[0]
      data = json.loads(path.read_text(encoding="utf-8"))
      what = rng.random()
      if what < 0.12:
         data.pop("worlds", None)
      elif what < 0.3 and "worlds" in data:
         data["worlds"] = damaged({"worlds": data["worlds"]}, rng,
                                  ["cave", "surface", "map"])["worlds"] if rng.random() < 0.95 else 3
      else:
         return
      path.write_text(json.dumps(data, indent=2), encoding="utf-8")

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line. @param _rng  random numbers @param folder  where @return its words"""
      pick = rng.choice
      data = json.loads((folder / world_file[0]).read_text(encoding="utf-8"))
      maps = list(data["maps"]) if isinstance(data.get("maps"), dict) else []
      one = lambda known: pick(known) if known and rng.random() < 0.9 else pick(JUNK)   # noqa: E731
      file = str(world_file[0])
      kind = pick(KINDS)
      level = [kind, one(names(data, kind))]
      above = {"world": "world", "region": "world", "subregion": "region"}[kind]
      parent = ["--in", one(names(data, above))] if rng.random() < 0.85 else []
      locations = data.get("locations")
      places = [e.get("name") for e in locations if isinstance(e, dict)] if isinstance(
         locations, list) else list(locations or {}) if isinstance(locations, dict) else []
      tags = [t for t in data.get("map_tags") or []
              if isinstance(t, str)] if isinstance(data.get("map_tags"), list) else []
      kinds = [t for t in data.get("map_kinds") or []
               if isinstance(t, str)] if isinstance(data.get("map_kinds"), list) else []
      new = pick(["new", "deep", "bright", "a b", "", "surface", "9x", "_x"])
      return pick(
         [["regions", "show", file],
          ["regions", "explain", file], ["regions", "explain", file, one(maps)], ["regions", "rules", file, *level],
          ["regions", "rules", file,
           *level], ["regions", "add", file, kind,
                     new, *parent],
          ["regions", "add", file, kind,
           new, *parent], ["regions", "rename", file, *level,
                           new],
          ["regions", "remove", file,
           *level], ["regions", "move", file, one(maps),
                     one(names(data, "subregion"))
                     ], ["regions", "set", file, *level, pick(RULES),
                         pick(VALUES)],
          ["regions", "set", file, *level, pick(RULES), pick(VALUES)
           ], ["regions", "set", file, *level, pick(RULES), pick(VALUES)],
          ["regions", "clear", file, *level,
           pick(RULES)], ["regions", "label", file, *level, *pick([[], ["Up Top"], ["Up Top"], [""], [" x "]])],
          ["regions", "advanced", file,
           *pick([[], ["--duplicate-display-names", pick(["on", "off", "maybe"])]])],
          ["regions", "map-set", file, one(maps), pick(RULES),
           pick(VALUES)],
          ["regions", "map-set", file,
           one(maps),
           pick(["flight_menu", "transition", "fade_rules"]),
           pick(VALUES)], ["regions", "map-clear", file, one(maps),
                           pick(RULES)], ["regions", "from-groups", file, *pick([[], ["--name", new]])],
          ["map", "new", file, new, *pick([[], ["--subregion", one(names(data, "subregion"))]])],
          ["map", "rename", file, one(maps), new], ["map", "remove", file, one(maps)],
          ["map-field", file, "tag", "rename", one(tags), new], ["map-field", file, "tag", "remove",
                                                                 one(tags)],
          ["map-field", file, "kind", "rename", one(kinds), new], ["map-field", file, "kind", "remove",
                                                                   one(kinds)],
          ["locations", "rename", file, one(places), new], ["locations", "remove", file,
                                                            one(places)], ["world", "validate", file]])

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
