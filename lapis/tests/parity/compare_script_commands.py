#!/usr/bin/env python3
"""!Compares the `script` commands of the native program with the Python editor's.

   compare_script_commands.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import json
import random
import re
import shutil
import sys
from pathlib import Path

from command_runs import CommandRuns
from parity_tools import damaged

## Commands per folder.
SERIES = 20
## Folders with scripts, relative to the engine, and their manifests.
GAMES = [("apps/sandbox_map/data", "scripts/scripts.json"), ("tests/data/maps", "scripts/scripts.json"),
         ("tests/data/doors_overrides", "scripts/scripts.json"),
         ("tests/data/cell_interactions", "scripts/scripts.json"), ("tests/data/field_options", "scripts/scripts.json")]
## Names to declare, rename to and look for.
NAMES = ["coins", "met_rowan", "Fresh", "x1", "1x", "script", "naïve", "", "a b", "self", "lead", "player", "greeting"]
## Texts to complete.
TEXTS = [
   "", "fl", "script a {\\n", "script a {\\n lock", "script a { fade ", "script a { call ", "script a { route 1 {",
   "script a { route 1 { face ", "script a { route 1 { set ", "script a { set flag(", "script a { if var(", "flag a ",
   "flag a : ", "var a : ", "var a : u8 ", "map_scripts town {", "map_scripts town { on_frame ",
   "map_scripts town { on_load -> ", "mart shop { ", "movement m { in_place ", "when ", "when not g",
   "script a { msg \\\"x\\\" ", "script a { // c\\n", "script a { /* fade ", "script a { override ",
   "script a { override apply ", "script a { set_warp dynamic ", "script a { warp ", "script a { goto l; }",
   "script a { move ", "script a { route 2 ", "script a { step ", "script é { 1é ", "script a { while x ", "} st"
]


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
   rng = random.Random(args.seed)
   manifest = Path("scripts.json")

   def prepare(folder: Path) -> None:
      """!A game with scripts, sometimes with one thing damaged.
      @param folder  where
      @return nothing
      """
      nonlocal manifest
      source, name = rng.choice(GAMES)
      shutil.copytree(args.engine / source, folder / "game" / "data" / "own", dirs_exist_ok=True)
      shutil.copytree(args.engine / "samples" / "starter", folder / "samples" / "starter",
                      ignore=shutil.ignore_patterns("*.png", "*.wav"))
      path = folder / "game/data/own" / name
      manifest = path.relative_to(folder)
      data = json.loads(path.read_text("utf-8"))
      if rng.random() < 0.6 and "battle" not in data:
         data["battle"] = str(Path(*[".."] * (len(manifest.parts) - 1)) / "samples/starter/battle.json")
      battle = folder / "samples/starter/structure.json"
      if rng.random() < 0.6:
         names = re.findall(r"\bflag (\w+)", "".join(p.read_text("utf-8")
                                                     for p in path.parent.rglob("*.cscript"))) or ["a"]
         scripts = re.findall(r"\bscript (\w+)", "".join(p.read_text("utf-8") for p in path.parent.rglob("*.cscript")))
         structure = json.loads(battle.read_text("utf-8"))
         structure["field_actions"] = [{
            "name": "wade",
            "label": "Wade",
            "requires": f"flag.{rng.choice(names)} && knows.surf",
            "script": rng.choice(scripts)
         }]
         battle.write_text(json.dumps(structure, indent=1), "utf-8")
      if rng.random() < 0.3:
         whole = data
         data = damaged(whole, rng, ["battle", "world", "assets"])
         while isinstance(data.get("sources"), str):   # Python takes each letter for a source and writes such files
            data = damaged(whole, rng, ["battle", "world", "assets"])
      path.write_text(json.dumps(data, indent=2), "utf-8")
      if rng.random() < 0.3:
         (folder / "reference").mkdir()
         (folder / "reference/project.json").write_text(
            json.dumps({
               "schema": "capsule.project/1",
               "scripts": manifest.as_posix(),
               "bestiary": "none.json",
               **({
                  "text": {
                     "language": "en",
                     "code_pages": {
                        "en": "page.json"
                     }
                  }
               } if rng.random() < 0.5 else {})
            }), "utf-8")
      if rng.random() < 0.3:
         source = rng.choice(sorted(path.parent.rglob("*.cscript")))
         text = source.read_text("utf-8")
         at = rng.randrange(len(text))
         junk = rng.choice(["{", "}", ";", "\"", " word ", "\n/*", "é", " 5 ", "// x\n", "{player} "])
         source.write_text(text[:at] + junk + text[at + rng.choice([0, 0, 3]):], "utf-8")

   def declared(folder: Path) -> list[str]:
      """!Names the sources declare.
      @param folder  where
      @return names
      """
      text = "".join(p.read_text("utf-8", "replace") for p in (folder / manifest).parent.rglob("*.cscript"))
      return re.findall(r"\b(?:flag|var|script|const|native|movement|mart|step|map_scripts)\s+(\w+)", text) or ["none"]

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the manifest as it is.
      @param _rng    random numbers
      @param folder  where
      @return the words
      """
      path = manifest.as_posix() if rng.random() < 0.97 else rng.choice(
         ["none.json", "samples/starter/battle.json", "."])
      try:
         data = json.loads((folder / manifest).read_text("utf-8"))
      except ValueError:
         data = {}
      sources = [s for s in data.get("sources", [])
                 if isinstance(s, str)] if isinstance(data.get("sources"), list) else []
      bound = data.get("placeholders") if isinstance(data.get("placeholders"), dict) else {}
      terms = data.get("terms") if isinstance(data.get("terms"), dict) else {}
      names = declared(folder)
      some = lambda *lists: rng.choice([x for one in lists for x in one] or ["none"])   # noqa: E731
      kind = rng.choice([
         "check", "list", "declare", "declare", "rename", "rename", "add", "remove", "settings", "settings", "words",
         "words", "holders", "bind", "bind", "bind", "unbind", "bound", "move", "markup", "term", "unterm", "shapes",
         "shapes", "new"
      ])
      if kind == "check":
         return ["script", "check", path] + rng.choice([[], ["--warnings"]])
      if kind == "list":
         return ["script", "list", path] + rng.choice(
            [[], ["--kind", rng.choice(["map", "var", "native", "step", "x"])]])
      if kind == "declare":
         words = ["script", "declare", path, rng.choice(["flag", "var"]), some(NAMES, names[:3])]
         if rng.random() < 0.4:
            words += ["--source", some(sources, ["none.cscript"])]
         if rng.random() < 0.5:
            words += ["--lifetime", rng.choice(["permanent", "daily", "map", "session", "x"])]
         if rng.random() < 0.5:
            words += ["--type", rng.choice(["u8", "u16", "u32", "s8"])]
         if rng.random() < 0.4:
            words += ["--range", rng.choice(["0..99", "5..2", "0..900", "a..b", "1", "1..2..3", " 1 .. 2", "-1..4"])]
         return words
      if kind == "rename":
         return ["script", "rename", path, some(names, ["none"]), some(NAMES, ["renamed", "other"], names[:2])]
      if kind == "add":
         return [
            "script", "add-source", path,
            some(["more.cscript", "./sub//new.cscript", "x.txt", "../up.cscript"], sources)
         ]
      if kind == "remove":
         return ["script", "remove-source", path, some(sources[-1:], ["none.cscript"])]
      if kind == "settings":
         words = ["script", "settings", path]
         for option, values in (("--game", ["base", "", "gold"]), ("--games", ["", "a, b,,c", "base"]),
                                ("--stack-depth", ["0", "5", "32", "33", "x"]), ("--assets", ["", "none.json"]),
                                ("--world", ["", "none.json"]), ("--object-base", ["0", "1", "2", "-1"]),
                                ("--warn-unused", ["on", "off", "maybe"])):
            if rng.random() < 0.12:
               words += [option, rng.choice(values)]
         if rng.random() < 0.15:
            words += ["--glitch", rng.choice(["surf", "wall"]), rng.choice(["on", "off", "x"])]
         if rng.random() < 0.2:
            words += [
               "--vm",
               rng.choice(["resume", "vars", "x"]),
               rng.choice(["next_frame", "same_frame", "wrap", "x"])
            ]
         return words
      if kind == "words":
         words = ["script", "words"]
         if rng.random() < 0.95:
            words += ["--at", rng.choice(TEXTS)]
         return words + (["--manifest", path] if rng.random() < 0.6 else [])
      if kind == "holders":
         return ["script", "placeholders", path]
      if kind == "bind":
         words = ["script", "placeholder", path, rng.choice(["add", "add", "set"]), some(NAMES, list(bound)),
                  rng.choice(["name", "var", "term", "record", "x"]),
                  some(["7", "0", "24", "25", "[1]", "nickname", "species"], names, list(terms))]
         if rng.random() < 0.2:
            words += ["--form", rng.choice(["one", "many", "x"])]
         if rng.random() < 0.2:
            words += ["--slot", rng.choice(["0", "5", "6", "x"])]
         return words
      if kind == "unbind":
         return ["script", "placeholder", path, "remove", some(list(bound), ["none"])]
      if kind == "bound":
         return ["script", "placeholder", path, "rename", some(list(bound), ["none"]), some(NAMES, ["hero", "prompt"])]
      if kind == "move":
         return ["script", "placeholder", path, "move", some(list(bound), ["none"]), rng.choice(["up", "down", "x"])]
      if kind == "markup":
         return ["script", "placeholder", path, "markup", rng.choice(["on", "off"])]
      if kind == "term":
         words = ["script", "term", path, "set", some(["creature", "Bad", " item ", "x-y"], list(terms)),
                  rng.choice(["Creature", "", "é", "日", "a{b}"])]
         return words + (["--plural", rng.choice(["Creatures", ""])] if rng.random() < 0.4 else [])
      if kind == "unterm":
         return ["script", "term", path, "remove", some(list(terms), ["none"])]
      if kind == "shapes":
         return ["script", "save-shapes", path] + rng.choice([[], ["--record"], ["--check"]])
      return ["script", "new", rng.choice(["fresh/scripts.json", path, "a.json"])] + rng.choice([[],
                                                                                                 ["--source", "one"]])

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
