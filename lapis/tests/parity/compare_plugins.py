#!/usr/bin/env python3
"""!Compares the native plugin data with the Python editor's: series of made up `ext` commands, world checks, battle
renames and plugins' own commands on copies of the engine's map sandbox, with the engine's sample plugin and made up
connectors (fields of every kind at every attach point), some damaged.

   compare_plugins.py --engine E --toolkit T --native PROGRAM [--series N] [--seed S] [--alone]

--alone runs the native program without Python, with connectors that are only lists of fields: nothing may differ.
"""
from __future__ import annotations

import argparse
import contextlib
import json
import os
import random
import shutil
import sys
import textwrap
from pathlib import Path
from typing import Any

from command_runs import CommandRuns
from parity_tools import damaged

## Commands in one copy of a game.
SERIES = 16
## How often something of a game is damaged.
DAMAGED = 0.3
## The game.
GAME = "apps/sandbox_map"
## Its project manifest.
PROJECT = f"{GAME}/reference/project.json"
## The sample plugin and the made up one.
SAMPLE, MADE = "sample.party_moods", "parity.made"
## Every attach point.
POINTS = ("project", "world", "map", "cell", "layer", "battle", "species", "move", "item", "party", "presenter",
          "asset", "bestiary", "area")
## What a field may refer to.
KINDS = ("species", "move", "item", "party", "presenter", "map", "asset")
## Values for fields and damaged files.
VALUES = (0, 1, -1, 3, 20, 21, 999999, 1.5, -0.25, True, False, None, "", "calm", "angry", "é", "Novice Kit",
          "Sproutle", "Strike", "meadow", "cave", [], [1], [1, 2, 3, 4, 5], {}, {
             "a": 1
          }, {
             "deep": 2,
             "who": "Sproutle"
          }, 10**20)
## The extension of the made up plugin.
STUDIO = '''
from capsule_studio.plugins.registry import Diagnostic, FileFormat, Preview


class Lines(FileFormat):
   """!Blocks as lines."""
   id = "lines"
   title = "Lines"
   suffix = ".txt"
   plugin = "parity.made"

   def export_data(self, data):
      """!Every block."""
      found = []
      for point in data.points(self.plugin):
         found += [f"{point}|{name}|{data.get(self.plugin, point, name)!r}"
                   for name in data.records(self.plugin, point)]
      print("exporting", len(found))
      return "\\n".join(found)


class Words(Preview):
   """!The block as words."""
   id = "words"
   title = "Words"
   plugin = "parity.made"
   attach_points = ()

   def render(self, data, attach, name, block):
      """!The block."""
      if attach == "item":
         raise KeyError("no items")
      return f"{attach} {name}: {sorted(block)}"


def follow(change):
   """!Names the rename."""
   return [f"made: {change.old}"] if change.new != "Tonic" else []


def say(args):
   """!A command."""
   print("said", args.word, args.loud)
   return 3 if args.loud else 0


def setup(p):
   """!Its arguments."""
   p.add_argument("word")
   p.add_argument("--loud", action="store_true")


def check(world, name):
   """!Two findings."""
   return [Diagnostic("warning", f"made for {name}", name, (1, 2)), Diagnostic("info", "made")]


def register(ctx):
   """!Adds everything."""
   ctx.add_format(Lines())
   ctx.add_preview(Words())
   ctx.add_command("say", "says a word", setup, say)
   ctx.add_validator(check)
   %s
'''


def field(rng: random.Random, depth: int = 0) -> str:
   """!A random field as its declaration.
   @param rng    random numbers
   @param depth  how deep it is in others
   @return Python text
   """
   titles = rng.choice(["", ", title='A title'", ", title='T', help='What it is for'", ", help=\"It's 'quoted'\""])

   def default(*values: Any) -> str:
      """!A default, or none.
      @param values  what it can be
      @return Python text
      """
      return rng.choice(["", f", default={rng.choice(values)!r}"])

   kind = rng.randrange(7 if depth > 1 else 9)
   if kind == 0:
      low = rng.choice([0, -5, 1])
      return f"c.integer({low}, {rng.choice(['20', 'BIG', '2 * 50'])}{default(3, 0, 20)}{titles})"
   if kind == 1:
      return f"c.number(-1, {rng.choice(['2.5', '10', '0.5'])}{default(0, 0.25)}{titles})"
   if kind == 2:
      return f"c.boolean({default(True, False)[2:]}{titles if titles and False else ''})"
   if kind == 3:
      return f"c.choice({rng.choice(['*MOODS', repr('calm') + ', ' + repr('other')])}{default('calm')}{titles})"
   if kind == 4:
      return f"c.text({rng.choice([3, 12, 40])}{default('', 'abc')}{titles})"
   if kind == 5:
      return f"c.ref({rng.choice(KINDS)!r}{default(None)}{titles})"
   if kind == 6:
      return f"c.json({default(None, [1, 'a'], {'a': 1.5})[2:]})"
   if kind == 7:
      return f"c.list_of({field(rng, depth + 1)}, {rng.choice([2, 4])}{default([])}{titles})"
   return "c.block(" + ", ".join(f"{key}={field(rng, depth + 1)}" for key in ("deep", "who")[:rng.randint(1, 2)]) + ")"


def connector(rng: random.Random, points: list[str], has_hooks: bool) -> str:
   """!A connector's module.
   @param rng        random numbers
   @param points     where it attaches
   @param has_hooks  whether it checks by itself
   @return Python text
   """
   lines = [
      '"""!A made up connector."""', "from __future__ import annotations", "", "MOODS = ('calm', 'angry', 'cheerful')",
      "BIG = 1 << 16", "", "", "def register(c):", '   """!Declares it."""'
   ]
   for point in points:
      fields = ", ".join(f"{key}={field(rng)}" for key in ("mood", "bonus", "who", "parts")[:rng.randint(1, 4)])
      lines.append(f"   c.attach({point!r}, c.block({fields}))")
   if has_hooks:
      lines += ["   c.on_resolve(resolve)", "   c.on_validate(validate)", "", "", "def resolve(record, ctx):",
                "   record.values['extra'] = record.number", "", "", "def validate(record, ctx):",
                "   if record.block.get('bonus') == 1:", "      ctx.error(record, f'one {record.values!r}')",
                "   if record.block.get('bonus') == 3:", "      ctx.warning(record, f'three {record.name}')"]
   return "\n".join(lines) + "\n"


def targets(folder: Path, point: str) -> list[str]:
   """!Records at an attach point as the files list them.
   @param folder  the sandbox's folder
   @param point   the attach point
   @return names
   """
   with contextlib.suppress(Exception):
      game = folder / GAME
      if point in ("project", "world", "battle", "bestiary"):
         return [point]
      if point in ("map", "cell", "layer"):
         maps = [m["name"] for m in json.loads((game / "data/world.json").read_text(encoding="utf-8"))["maps"]]
         ends = {"map": [""], "cell": ["@1,1", "@-3,-4", "@900,1", "@x", "@1", ""],
                 "layer": ["/ground", "/objects", "/0", ""]}[point]
         return [m + end for m in maps for end in ends]
      if point == "asset":
         return list(json.loads((game / "data/assets.json").read_text(encoding="utf-8"))["assets"])
      if point == "area":
         return [a["name"] for a in json.loads((game / "data/bestiary.json").read_text(encoding="utf-8"))["areas"]]
      lists = {"species": "species", "move": "moves", "item": "items", "party": "parties", "presenter": "presenters"}
      battle = json.loads((folder / "samples/starter/battle.json").read_text(encoding="utf-8"))
      return [e["name"] for e in battle[lists[point]]]
   return ["nothing"]


def command(rng: random.Random, folder: Path, alone: bool) -> list[str]:
   """!A random command.
   @param rng     random numbers
   @param folder  the folder it runs in
   @param alone   without Python
   @return the command line
   """
   plugin = rng.choice([SAMPLE, MADE, MADE, MADE] if not alone else [MADE]) if rng.random() < 0.95 else "a.b"
   source = folder / GAME / "plugins/made/made/connector.py"
   declared = [p for p in POINTS if source.exists() and f"attach({p!r}" in source.read_text(encoding="utf-8")]
   own = ["party", "map", "cell"] if plugin == SAMPLE else declared or ["party"]
   point = rng.choice(own) if rng.random() < 0.93 else rng.choice([*POINTS, "x"])
   names = [n for n in targets(folder, point) if isinstance(n, str)] or ["nothing"]
   record = [plugin, point, rng.choice(names) if rng.random() < 0.95 else rng.choice(["Nothing", "", "é"])]

   def value() -> str:
      """!A field's value.
      @return text
      """
      v = rng.choice(VALUES)
      return v if isinstance(v, str) and rng.random() < 0.7 else json.dumps(v)

   keys = ["mood", "bonus", "who", "parts", "music_mood", "rival"]
   fields = [w for _ in range(rng.randint(1, 3)) for w in ("--field", f"{rng.choice(keys)}={value()}")]
   block = json.dumps({k: rng.choice(VALUES) for k in rng.sample(keys, rng.randint(0, 3))})
   ext = [
      ["points"], ["plugins"], ["list"], ["list", "--at", point], ["list", "--plugin", plugin], ["targets", point],
      ["show", *record], ["show", *record, "--complete"], ["check"], ["formats"],
      *[["set", *record, *fields]] * 6, *[["set", *record, "--json", block]] * 3, ["set", *record],
      ["set", *record, "--json", rng.choice(["1", "{", "[]"])], ["set", *record, "--field", rng.choice(["a", "=1"])],
      ["remove", *record]]
   battle = "samples/starter/battle.json"
   others = [["world", "validate", f"{GAME}/data/world.json"],
             [
                "battle", battle, "rename",
                *rng.choice([["species", "Sproutle", "Leafy"], ["items", "Potion", "Tonic"], ["moves", "Strike", "Hit"],
                             ["parties", "Novice Kit", "First"]])
             ]]
   if not alone:
      ext += [["preview", "mood", *record[1:]], ["preview", "words", *record[1:]], ["export", "moods-csv", "out.csv"],
              ["export", "lines", "out.txt"], ["export", "lines", "no/folder.txt"], ["import", "lines", "out.txt"],
              ["import", "moods-csv", "out.csv", *rng.choice([[], ["--dry-run"]])], ["import", "moods-csv", "none.csv"],
              ["export", "x", "y"], ["preview", "x", "party", "y"]]
      others += [[MADE, "say", "hi"], [MADE, "say", "hi", "--loud"]]
   made = rng.choice(others) if rng.random() < 0.15 else ["ext", *rng.choice(ext)]
   return [*(["--project", PROJECT] if rng.random() < 0.97 else []), *made]


def add_plugins(folder: Path, engine: Path, rng: random.Random, alone: bool) -> None:
   """!Gives the game its plugins.
   @param folder  the sandbox's folder
   @param engine  the engine checkout
   @param rng     random numbers
   @param alone   without Python
   @return nothing
   """
   plugins = folder / GAME / "plugins"
   shutil.copytree(engine / "samples/plugins/party_moods", plugins / "party_moods",
                   ignore=shutil.ignore_patterns("__pycache__"))
   made = plugins / "made"
   (made / "made").mkdir(parents=True)
   (made / "made/__init__.py").write_text("", encoding="utf-8")
   points = rng.sample(POINTS, rng.randint(1, 6))
   (made / "made/connector.py").write_text(connector(rng, points, not alone and rng.random() < 0.6), encoding="utf-8")
   manifest: dict[str, Any] = {"schema": "capsule.plugin/1", "id": MADE, "version": "2026.11.12.1080", "api": 3,
                               "title": rng.choice(["Made up", ""]), "connector": {"module": "made.connector"}}
   if not alone and rng.random() < 0.7:
      manifest["extension"] = {"module": "made.studio"}
      hook = rng.choice(["ctx.add_rename_hook(follow)", "pass"])
      (made / "made/studio.py").write_text(textwrap.dedent(STUDIO) % hook, encoding="utf-8")
   if rng.random() < DAMAGED / 2:
      manifest = damaged(manifest, rng, ("sample.party_moods", ">=2026.01.01.0000", "1", 2, 1))
   (made / "plugin.json").write_text(json.dumps(manifest), encoding="utf-8")
   project = folder / PROJECT
   data = json.loads(project.read_text(encoding="utf-8"))
   data["plugins"] = ["plugins/made"] if alone else rng.sample(["plugins/party_moods", "plugins/made"], 2)
   if rng.random() < DAMAGED / 3:
      data["plugins"] = damaged({"p": data["plugins"]}, rng, ("plugins/none", "plugins")).get("p", [])
   project.write_text(json.dumps(data, indent=rng.choice([1, 2, None])), encoding="utf-8")


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--series", type=int, default=20)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--alone", action="store_true")
   args = parser.parse_args()
   rng = random.Random(args.seed)
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   os.environ["CAPSULE_TOOLKIT"] = str(args.toolkit)
   os.environ["CAPSULE_PYTHON"] = "/nowhere/python" if args.alone else sys.executable

   for _ in range(args.series):
      def prepare(folder: Path) -> None:
         """!Copies the game with its plugins, sometimes with damaged blocks.
         @param folder  where
         @return nothing
         """
         for part in (GAME, "samples/starter", "tests/data"):
            shutil.copytree(args.engine / part, folder / part)
         add_plugins(folder, args.engine, rng, args.alone)
         if rng.random() < DAMAGED:
            path = folder / rng.choice([f"{GAME}/data/world.json", f"{GAME}/data/maps/cave.json",
                                        "samples/starter/battle.json", f"{GAME}/data/bestiary.json"])
            if path.exists():
               own = json.loads(path.read_text(encoding="utf-8"))
               own["ext"] = rng.choice([{MADE: {"mood": rng.choice(VALUES)}}, {MADE: 1}, 1, {"no.plugin": {}}, {}])
               own["cell_ext"] = rng.choice([{
                  MADE: [{
                     "at": [1, 1]
                  }, {
                     "at": [1, 1]
                  }]
               }, {
                  MADE: 1
               }, {
                  SAMPLE: [{
                     "at": [9999, 0]
                  }]
               }, 1])
               if "maps" not in path.parts:
                  del own["cell_ext"]
               path.write_text(json.dumps(own), encoding="utf-8")

      runs.series(prepare, lambda own, folder: command(own, folder, args.alone), rng, SERIES)
      for name in [n for n in sys.modules if n.startswith(("capsule_connector_", "_capsule_plugin_"))]:
         del sys.modules[name]
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
