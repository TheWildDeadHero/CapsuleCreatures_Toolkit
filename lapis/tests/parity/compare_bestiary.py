#!/usr/bin/env python3
"""!Compares the native bestiary with the Python editor's: compiled data (every field) of the engine's bestiaries and
of damaged copies, and series of made up `bestiary` commands on copies of the engine's games.

   compare_bestiary.py --engine E --toolkit T --native PROGRAM [--rounds N] [--series N] [--seed S]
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
from parity_tools import compare, damaged, native_results

## Commands in one copy of a game.
SERIES = 16
## How often a series starts with something damaged.
DAMAGED = 0.2
## Words that name nothing.
WRONG = ("Nothing", "", " ", "-1", "a b", "é", "none", "null")
## What damaged manifests get.
WORDS = ("Sproutle", "sproutle", "meadow", "pond", "habitat", "research", "met", "met>=2", "caught", "20%", "1/3",
         "all", "save", "rom", "number", "area", "species", "Strike", 0.5, 40)
## A tree for the sandbox's world.
TREE = [{"name": "island", "regions": [
   {"name": "south", "subregions": [{"name": "fields", "maps": ["meadow_east", "meadow_west"]},
                                    {"name": "shore", "maps": ["pond"]}]},
   {"name": "north", "subregions": [{"name": "depths", "maps": ["cave"]}]}]}]


def shown(made: dict[str, Any], section: int) -> dict[str, Any]:
   """!The engine's compiled bestiary in the form the native program prints it.
   @param made     compile_bestiary() result
   @param section  the bytes it takes in a save
   @return the data
   """
   none = 0xFFFF

   def fraction(f: Any) -> list[int]:
      """!A fraction as two numbers.
      @param f  Fraction
      @return [numerator, denominator]
      """
      return [f.numerator, f.denominator]

   def records(rows: Any, shares: Any, tiers: Any) -> list[Any]:
      """!Habitat records with their shares and tiers.
      @param rows    (area, methods, conditions) records
      @param shares  per record
      @param tiers   per record
      @return them together
      """
      return [[*row, [fraction(x) for x in xs], list(ts)] for row, xs, ts in zip(rows, shares, tiers)]

   def value(v: Any) -> Any:
      """!A value.
      @param v  a number, bytes or a list
      @return JSON
      """
      return list(v) if isinstance(v, (bytes, bytearray, list, tuple)) else v

   h, r, i, s, p = (made[k] for k in ("habitat", "reveal", "held_items", "research", "places"))
   level = {"world": "world", "region": "region", "subregion": "subregion"}
   from bestiary_compiler import SCOPE_LEVELS   # pylint: disable=import-outside-toplevel
   return {
      "entries": [[e["key"], e["species"]] for e in made["entries"]],
      "dexes": [[d["name"], d["entries"]] for d in made["dexes"]],
      "parameters": [[
         q["name"], q["kind"], q["list"], q["storage"] == "save", q["key"], q["bytes"], q["signed"], q["min"], q["max"],
         q.get("choices", []),
         q.get("flags", []), q["raw_default"]
      ] for q in made["params"]],
      "areas": [[a["name"], a["maps"]] for a in made["areas"]],
      "functions": [[f["name"], f["kind"]] for f in made["functions"]],
      "species": [None if n == none else n for n in made["species"]],
      "values": [[value(v) for v in row] for row in made["values"]],
      "habitat":
      h and {
         "methods":
         h["methods"],
         "conditions":
         h["conditions"],
         "tiers":
         h["tier_names"],
         "entries": [[
            records(h["computed"][k], h["computed_shares"][k], h["computed_tiers"][k]),
            records(h["records"][k], h["shares"][k], h["tiers"][k]), h["overrides"][k]
            and [h["overrides"][k][key] for key in ("add", "remove", "hidden")]
         ] for k in range(len(made["entries"]))]
      },
      "reveal":
      r and [r["name"], [[x["subjects"], [list(c) for c in x["when"]]] for x in r["rules"]]],
      "held_items":
      i and [
         i["out_of"], i["items"],
         [[[n, share, fraction(c)] for (n, share), c in zip(row, chances)]
          for row, chances in zip(i["records"], i["chances"])]
      ],
      "research":
      s and [
         s["name"],
         [[
            x["name"], x["event"], x["move"], x["counter"], [list(y) for y in x["steps"]],
            x["entries"] if x["entries"] is None else sorted(x["entries"])
         ] for x in s["tasks"]],
         list(s["levels"])
      ],
      "places":
      p and [[
         a and [None if a[k] in (none, 0xFF) else a[k] for k in ("subregion", "region", "world")] + [a["label"]]
         for a in p["areas"]
      ], [d if d is None else [level.get(d[0]) or SCOPE_LEVELS[d[0]], d[1]]
          for d in p["dexes"]], p["names"]["world"], p["names"]["region"], p["names"]["subregion"]],
      "species_names":
      list(made["species_names"]),
      "warnings":
      made["warnings"],
      "save_bytes":
      made["save_bytes"],
      "section_bytes":
      section
   }


def compiled(engine: Path, native: str, rng: random.Random, rounds: int) -> int:
   """!Compares compiled bestiaries.
   @param engine  the engine checkout
   @param native  the native program
   @param rng     random numbers
   @param rounds  damaged copies of each
   @return how many differ
   """
   import bestiary_compiler as bc   # pylint: disable=import-outside-toplevel
   starter = str(engine / "samples/starter/battle.json")
   games = [(engine / "tests/data/bestiary", None), (engine / "apps/sandbox_bestiary/data", None),
            (engine / "apps/sandbox_map/data", starter)]
   calls: list[dict[str, Any]] = []
   for folder, battle in games:
      path, world = folder / "bestiary.json", folder / "world.json"
      data = json.loads(path.read_text(encoding="utf-8"))
      manifest = json.loads(world.read_text(encoding="utf-8"))
      base = {"call": "bestiary", "path": str(path), "world": str(world), "battle": battle}
      tree = dict(manifest)
      if "worlds" not in tree and "meadow_east" in str(tree.get("maps")):
         tree["worlds"] = TREE
      scoped = dict(data)
      scoped["dexes"] = [{"name": "national", "entries": "all"},
                         {"name": "north", "scope": {"region": "north"}, "entries": "habitat"},
                         {"name": "fields", "scope": {"subregion": "fields"}, "entries": "habitat"}]
      placed = {**base, "manifests": {str(world): tree}}
      calls += [base, {**base, "dex_entries": len(data["entries"])}, {**base, "dex_entries": 3}, placed,
                {**base, "world": None}, {**base, "world": None, "battle": starter},
                {**base, "manifests": {str(world): tree, str(path): scoped}}]
      for _ in range(rounds):
         own = scoped if rng.random() < 0.2 else data
         for _ in range(rng.choice([1, 1, 2, 3])):
            try:
               own = damaged(own, rng, WORDS)
            except (IndexError, KeyError):
               break
         calls.append({**placed, "manifests": {str(world): tree, str(path): own}})

   def wanted(call: dict[str, Any]) -> dict[str, Any]:
      """!What the engine gives.
      @param call  the call
      @return {"ok"}, {"error"} or {"crash"}
      """
      sources = {Path(p).resolve(): d for p, d in call.get("manifests", {}).items()}
      try:
         made = bc.compile_bestiary(call["path"], call["world"], call["battle"], bc.text_encoder.DEFAULT,
                                    call.get("dex_entries"), sources)
         return {"ok": json.loads(json.dumps(shown(made, bc.save_section_bytes(made))))}
      except bc.ManifestError as e:
         return {"error": str(e)}
      except Exception:   # pylint: disable=broad-exception-caught
         return {"crash": True}
   return compare(calls, native_results(native, engine, calls), wanted)


class Game:
   """!A game's bestiary as it is now, and random commands about it."""

   def __init__(self, folder: Path, project: str, rng: random.Random) -> None:
      """!Reads the bestiary.
      @param folder   the folder the command runs in
      @param project  the project manifest in there
      @param rng      random numbers
      """
      ## Random numbers.
      self.rng = rng
      ## The bestiary's data.
      self.data = self.read(folder, project)

   @staticmethod
   def read(folder: Path, project: str) -> dict[str, Any]:
      """!Reads the bestiary's file.
      @param folder   the folder
      @param project  the project manifest in there
      @return its data; empty when it cannot be read
      """
      try:
         path = folder / project
         named = json.loads(path.read_text(encoding="utf-8")).get("bestiary")
         data = json.loads((path.parent.parent / named).read_text(encoding="utf-8"))
      except (OSError, ValueError, TypeError):
         return {}
      return data if isinstance(data, dict) else {}

   def pick(self, words: list[Any]) -> str:
      """!One of some words, or a wrong one.
      @param words  the words
      @return one
      """
      good = [w for w in words if isinstance(w, str) and not w.startswith("-")]
      return self.rng.choice(good) if good and self.rng.random() > 0.07 else self.rng.choice(WRONG[:3] + WRONG[4:])

   def names(self, key: str, name: str = "name") -> list[Any]:
      """!The names in a list.
      @param key   the list
      @param name  the key of a name
      @return them
      """
      found = self.data.get(key)
      return [e.get(name) for e in found if isinstance(e, dict)] if isinstance(found, list) else []

   def function(self, kind: str, key: str) -> list[Any]:
      """!A list of a function.
      @param kind  the function's kind
      @param key   the list
      @return it
      """
      found = self.data.get("functions")
      for f in found if isinstance(found, list) else []:
         if isinstance(f, dict) and f.get("kind") == kind and isinstance(f.get(key), list):
            return f[key]
      return []

   def new(self) -> str:
      """!A name nothing has, mostly.
      @return it
      """
      return self.rng.choice(["new", "other", "second", " spaced ", "met", "habitat", "é", "9x", ""])

   def some(self, words: list[Any]) -> str:
      """!Several words as "a,b".
      @param words  the words
      @return the text
      """
      return self.rng.choice([",", ", "]).join(self.pick(words) for _ in range(self.rng.choice([1, 1, 2, 3])))

   def at(self) -> list[str]:
      """!Sometimes a position.
      @return the option
      """
      return ["--at", str(self.rng.choice([1, 2, 0, -3, 99]))] if self.rng.random() < 0.4 else []

   def settings(self, removable: bool) -> list[str]:
      """!Settings of a parameter.
      @param removable  whether "-" may take one away
      @return the options
      """
      words: list[str] = []
      choices = {"--bits": ["8", "16", "0x4", "x", "40"], "--min": ["0", "-5", "3"], "--max": ["10", "200", "0x10", ""],
                 "--length": ["2", "4", "0"], "--choices": ["a,b", "red, green,blue", ""], "--flags": ["x,y", "one"],
                 "--of": ["number", "species", "flags", "choice", "text"], "--storage": ["rom", "save", "disk"],
                 "--default": ["1", "a", "x,y", "0x3", "Sproutle", "meadow", "x+y,x", "1,2"]}
      for _ in range(self.rng.choice([0, 1, 1, 2, 3])):
         key = self.rng.choice(list(choices))
         words += [f"{key}={'-' if removable and self.rng.random() < 0.2 else self.rng.choice(choices[key])}"]
      return words

   def when(self) -> str:
      """!A reveal rule's condition.
      @return the text
      """
      return self.rng.choice([
         "seen", "caught", "met>=2", "met >= 0x3", "research_level>=1", "caught,met>=1", "seen, caught", "defeated>=x",
         "nothing>=2", "known", "", "-", "research_level>=300"
      ])

   def value(self) -> list[str]:
      """!A value for an entry.
      @return the words after "value"
      """
      declared = [p for p in self.data.get("parameters") or [] if isinstance(p, dict)]
      p = self.rng.choice(declared) if declared else {}
      words = [self.pick(self.names("entries", "key")), self.pick([p.get("name")])]
      texts = {
         "number": ["1", "0x5", "-3", "9999", "x"],
         "text": ["Seed", "A longer text than fits", "", "é"],
         "choice": p.get("choices") or [],
         "flags": ["-", "glows", "glows, flies", "footprint+glows", "x"],
         "species": self.names("entries", "species"),
         "area": self.names("areas"),
         "list": ["1,2", "300", "", "1, x"]
      }
      fits = texts.get(p.get("kind"), ["1"])
      extra = self.rng.choice([[], ["--clear"],
                               ["--json", self.rng.choice(["3", "[1, 2]", "{", "null", '"Seed"', "true"])],
                               *[[self.pick(fits)]] * 5])
      return ["value", *words, *extra]

   def numbers(self) -> str:
      """!Some whole numbers.
      @return the text
      """
      return self.rng.choice(["1", "1,2", "1, 2, 5", "5,1", "0x2,0x4", "x", "", "0", "10,20,30"])

   def command(self) -> list[str]:
      """!A random command after "bestiary PROJECT".
      @return its words
      """
      rng, pick = self.rng, self.pick
      keys, dexes, params = self.names("entries", "key"), self.names("dexes"), self.names("parameters")
      areas, functions = self.names("areas"), self.names("functions")
      maps = [m for a in self.data.get("areas") or [] if isinstance(a, dict)
              for m in a.get("maps") or []] + ["cave", "pond"]
      species = self.names("entries", "species") + ["Emberkit", "Tidepup"]
      tasks = [t.get("name") for t in self.function("research", "tasks") if isinstance(t, dict)]
      tiers = [t.get("name") for t in self.function("habitat", "tiers") if isinstance(t, dict)]
      way = rng.choice(["up", "down"])
      share = rng.choice(["20%", "1/5", "0.2", "0", "50%", "", "x", "1e-1", "true", "100%"])
      rule = str(rng.choice([1, 2, 3, 4, 0, 9]))
      counters = [
         w for _ in range(rng.choice([0, 1, 2]))
         for w in ("--counter", rng.choice(["met=2", "defeated=0x3", " met = 5", "met", "met=x", "rival=1", "nope=1"]))
      ]
      commands = [
         ["show"], ["show"], ["entry", "list"],
         ["entry", "add", self.new(), *rng.choice([[], ["--species", pick(species)]]), *self.at()],
         ["entry", "remove", pick(keys)], ["entry", "move", pick(keys), way],
         [
            "entry",
            "set",
            pick(keys),
            *rng.choice([[], ["--key", self.new()], ["--species", "-"], ["--species", pick(species)],
                         ["--key", self.new(), "--species", pick(species)]])
         ], ["entry", "fill"], ["dex", "list"],
         ["dex", "add", self.new(), *rng.choice([[], ["--entries", self.some(keys)]])], ["dex", "remove",
                                                                                         pick(dexes)],
         ["dex", "rename", pick(dexes), self.new()], ["dex", "move", pick(dexes), way],
         ["dex", "set", pick(dexes), rng.choice(["all", self.some(keys), "-"])], ["param", "list"],
         [
            "param", "add",
            self.new(),
            rng.choice(["number", "text", "choice", "flags", "species", "area", "list", "x"]), *self.settings(False)
         ], ["param", "remove", pick(params)], ["param", "rename", pick(params),
                                                self.new()], ["param", "move", pick(params), way],
         [
            "param", "set",
            pick(params), *rng.choice([[], [], ["--kind", rng.choice(["number", "text", "choice", "list"])]]),
            *self.settings(True), *rng.choice([[], ["--clear-values"]])
         ],
         self.value(),
         self.value(),
         self.value(), ["area", "list"], ["area", "add",
                                          self.new(), *rng.choice([[], ["--maps", self.some(maps)]])],
         ["area", "remove", pick(areas)], ["area", "rename", pick(areas),
                                           self.new()], ["area", "move", pick(areas), way],
         [
            "area", "maps",
            pick(areas),
            *rng.choice([[], [self.some(maps)], ["-"], ["--add", pick(maps)], ["--remove", pick(maps)],
                         ["--add", pick(maps), "--remove", pick(maps)]])
         ],
         [
            "habitat",
            pick(keys),
            *rng.choice([[], ["--add", pick(areas)], ["--remove", pick(areas)], ["--clear", pick(areas)],
                         ["--hidden", "on"], ["--hidden", "off"],
                         ["--add", pick(areas), "--add",
                          pick(areas), "--remove", pick(areas)]])
         ], ["habitat-tiers", "list"], ["habitat-tiers", "add", self.new(), share, *self.at()],
         ["habitat-tiers", "remove", pick(tiers)], ["habitat-tiers", "move", pick(tiers), way],
         ["habitat-tiers", "set",
          pick(tiers), *rng.choice([[], ["--name", self.new()], [f"--min={share}"]])],
         rng.choice([["habitat-tiers", "clear"], ["show"]]), ["reveal", "list"],
         ["reveal", "add", self.some(params + functions),
          self.when(), *self.at()], ["reveal", "remove", rule],
         [
            "reveal", "set", rule,
            *rng.choice([[], ["--params", self.some(params + functions)], [f"--when={self.when()}"]])
         ], ["reveal", "move", rule, way],
         [
            "reveal", "preview",
            rng.choice(["unseen", "seen", "caught"]), *counters, *rng.choice([[], ["--entry", pick(keys)]])
         ], ["research", "list"], ["research", "remove", pick(tasks)], ["research", "move",
                                                                        pick(tasks), way],
         [
            "research", "add",
            self.new(),
            rng.choice(["seen", "defeated", "move_used", "x"]),
            pick(["met", "defeated", *params]),
            self.numbers(),
            self.numbers(), *rng.choice([[], ["--move", rng.choice(["Tackle", "Ember", "x"])],
                                         ["--entries", self.some(keys)]]), *self.at()
         ],
         [
            "research", "set",
            pick(tasks),
            *rng.choice([[], ["--name", self.new()], ["--event", rng.choice(["seen", "recruited", "y"])],
                         ["--counter", pick(params)], [f"--steps={self.numbers()}"], [f"--points={self.numbers()}"],
                         ["--move", rng.choice(["-", "Tackle", "x"])],
                         ["--entries", rng.choice(["-", self.some(keys)])]])
         ], ["research", "levels", rng.choice(["-", self.numbers()])], ["research", "preview",
                                                                        pick(keys), *counters], ["held"],
         ["held", pick(keys)], ["function", "list"],
         [
            "function", "add",
            self.new(),
            *rng.choice([[], ["--kind", rng.choice(["habitat", "reveal", "held_items", "research", "x"])]])
         ], ["function", "remove", pick(functions)] if rng.random() < 0.3 else ["function", "list"],
         ["function", "rename", pick(functions), self.new()],
         [
            "new", *rng.choice([[], ["--no-fill"],
                                ["--file", rng.choice(["data/other.json", "../out.json", "data/world.json"])]])
         ]
      ]
      return rng.choice(commands)


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=300)
   parser.add_argument("--series", type=int, default=30)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   rng = random.Random(args.seed)
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   different = compiled(args.engine, args.native, rng, args.rounds) if args.rounds else 0

   for i in range(args.series):
      app = ("sandbox_bestiary", "sandbox_map")[i % 2]
      project = f"apps/{app}/reference/project.json"
      kind = rng.random()

      def prepare(folder: Path) -> None:
         """!Copies a game, sometimes with a tree, without a bestiary or with a damaged one.
         @param folder  where
         @return nothing
         """
         shutil.copytree(args.engine / "apps" / app, folder / "apps" / app)
         shutil.copytree(args.engine / "samples/starter", folder / "samples/starter")
         shutil.copytree(args.engine / "tests/data", folder / "tests/data")
         manifest, data = folder / project, folder / "apps" / app / "data/bestiary.json"
         if kind < DAMAGED:
            own = damaged(json.loads(data.read_text(encoding="utf-8")), rng, WORDS)
            data.write_text(json.dumps(own), encoding="utf-8")
         elif kind < DAMAGED + 0.15:
            own = json.loads(manifest.read_text(encoding="utf-8"))
            del own["bestiary"]
            if rng.random() < 0.3:
               own.pop("maps")
            manifest.write_text(json.dumps(own), encoding="utf-8")
            data.unlink()
         elif kind < 0.6 and app == "sandbox_bestiary":
            world = folder / "apps" / app / "data/world.json"
            own = json.loads(world.read_text(encoding="utf-8"))
            own["worlds"] = TREE
            world.write_text(json.dumps(own), encoding="utf-8")

      def command(own: random.Random, folder: Path) -> list[str]:
         """!A random command.
         @param own     random numbers
         @param folder  the folder it runs in
         @return the command line
         """
         return ["bestiary", project, *Game(folder, project, own).command()]
      runs.series(prepare, command, rng, SERIES)
   return max(runs.report(), min(1, different))


if __name__ == "__main__":
   sys.exit(main())
