#!/usr/bin/env python3
"""!Runs made up `battle` commands with the Python editor and the native program on copies of the engine's battles, and
compares what they print, their exit status and the files they leave.

   python3 compare_battle_commands.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--seed N]
      [--game TEXT] [GROUP ...]

GROUP: which commands, one of GROUPS (default: all). To compare more commands, add a function that takes a Battle and
gives a command line after "battle FILE", and its name in GROUPS.
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import re
import shutil
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

import battle_combine_commands as combine
import battle_follower_commands as readers
import battle_record_commands as records
import battle_structure_commands as structure
import battle_system_commands as systems
from command_runs import CommandRuns
from compare_battle_compilers import damaged

## Commands in one copy of a game.
SERIES = 14
## How often a game starts with something damaged.
DAMAGED = 0.15
## The kinds of entries `battle list` takes.
KINDS = ("types", "categories", "moves", "species", "parties", "presenters", "items", "passives", "statuses",
         "volatiles", "weathers", "traits", "side_conditions", "field_conditions", "formats", "growth", "move_flags",
         "effects", "sequences", "ai_profiles", "resources")
## Words no list has.
WRONG = ("Nothing", "", " ", "9", "-1", "a b", "é", "none", "null")


class Battle:
   """!A game's battle data as it is now, and random words for commands about it."""

   def __init__(self, folder: Path, file: str, rng: random.Random) -> None:
      """!Reads the battle.
      @param folder  the game
      @param file    its battle manifest in there
      @param rng     random numbers
      """
      ## Random numbers.
      self.rng = rng
      ## The game's folder.
      self.folder = folder
      self.path = folder / file
      ## The battle's data, its structure's and its ruleset's.
      self.battle = self.read(self.path)
      self.structure = self.beside("structure")
      self.ruleset = self.beside("ruleset")

   @staticmethod
   def read(path: Path) -> dict[str, Any]:
      """!Reads a manifest.
      @param path  the file
      @return its data; empty when it is not readable
      """
      try:
         data = json.loads(path.read_text(encoding="utf-8"))
      except (OSError, ValueError):
         return {}
      return data if isinstance(data, dict) else {}

   def beside(self, key: str) -> dict[str, Any]:
      """!Reads a manifest the battle names.
      @param key  the battle's key
      @return its data
      """
      name = self.battle.get(key)
      return self.read(self.path.parent / name) if isinstance(name, str) and name else {}

   def rows(self, kind: str) -> list[Any]:
      """!The entries of a kind.
      @param kind  the list's key
      @return them
      """
      for data in (self.battle, self.structure):
         found = data.get(kind)
         if isinstance(found, list):
            return found
         if isinstance(found, dict):
            return [{"name": name} for name in found]
      return []

   def names(self, kind: str) -> list[str]:
      """!The names of a kind's entries.
      @param kind  the list's key
      @return them
      """
      names = [e.get("name") if isinstance(e, dict) else e for e in self.rows(kind)]
      return [n for n in names if isinstance(n, str) and not n.startswith("-")]

   def pick(self, kind: str, wrong: float = 0.05) -> str:
      """!The name of an entry.
      @param kind   the list's key
      @param wrong  how often it is not one
      @return a word
      """
      names = self.names(kind)
      return self.rng.choice(names) if names and self.rng.random() > wrong else self.rng.choice(WRONG[:-3])

   def maybe(self, *words: str, chance: float = 0.3) -> list[str]:
      """!Words that are sometimes there.
      @param words   the words
      @param chance  how often
      @return them or nothing
      """
      return list(words) if self.rng.random() < chance else []

   def level(self) -> str:
      """!A level.
      @return a word
      """
      return self.rng.choice(["1", "5", "12", "50", "99", "100", "0", "101", "-3", "x"])

   def name(self) -> str:
      """!A new name.
      @return a word
      """
      return self.rng.choice(
         ["Newling", "Another One", "Third", "newword", " Spaced ", "", "Ünï", "base", "none", "a.b"])


def random_value(battle: Battle, name: str | None = None) -> str:
   """!A JSON value for a field.
   @param battle  the battle
   @param name    a value the field has somewhere, as JSON
   @return a word
   """
   pick = battle.rng.choice
   if name is not None and battle.rng.random() < 0.7:
      return name
   return pick([
      "0", "1", "40", "255", "-5", "1.5", "true", "null", '""', "word", '"Fire"', "[]", "{}", '["contact"]', "[1,2]",
      '{"a": 1}', "sprite:X", "100%", "1/2", "é"
   ])


def entries(battle: Battle) -> list[str]:
   """!Commands about any kind of entry.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   kind = pick(KINDS[:12] if rng.random() < 0.7 else KINDS)
   rows = [e for e in battle.rows(kind) if isinstance(e, dict)]
   name = battle.pick(kind)

   def field() -> list[str]:
      """!A field of an entry like this and a value.
      @return two words
      """
      keys = [(k, v) for e in rows for k, v in e.items() if k != "name"] or [("power", 5)]
      key, value = pick(keys)
      others = [v for k, v in keys if k == key]
      return [
         key if rng.random() < 0.95 else pick(["name", "other", ""]),
         random_value(battle, json.dumps(pick(others or [value])))
      ]

   return pick([
      ["info"], ["list", kind], ["show", kind, name],
      *[["set", kind, name, *field()]] * 4,
      *[["add", kind, battle.name(), *battle.maybe("--from", battle.pick(kind), chance=0.6)]] * 3,
      *[["rename", kind, name, battle.name() if rng.random() < 0.8 else battle.pick(kind)]] * 5,
      *[["remove", kind, name]] * 3])


def members(battle: Battle) -> list[str]:
   """!Commands about species' moves, parties, held items and the type chart.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   species, move, party, item = (battle.pick(k) for k in ("species", "moves", "parties", "items"))
   own = next((e for e in battle.rows("species") if isinstance(e, dict) and e.get("name") == species), {})
   learned = [r[1] for r in own.get("learnset") or [] if isinstance(r, list) and len(r) == 2 and isinstance(r[1], str)]
   held = [
      r.get("item") for r in own.get("unowned_items") or [] if isinstance(r, dict) and isinstance(r.get("item"), str)
   ] or [item]
   small = lambda: pick(["0", "1", "2", "3", "-1", "9", "x"])   # pylint: disable=unnecessary-lambda-assignment
   # pylint: disable-next=unnecessary-lambda-assignment
   chance = lambda: pick(["5%", "1/20", "0.5", "50%", "100%", "0", "33.3%", "1/3", "x", "2/1", "12.25%", "1/7"])
   passive = pick([*(own.get("passives") or []), "0", "1", "5", "hidden", "x"])
   return pick(
      [["learn", species, battle.level(), move], ["learn", species, battle.level(), move],
       ["forget", species, pick([*learned, move]), *battle.maybe("--level", battle.level())],
       ["teachable", species,
        *pick([[], ["add", move], ["remove", move], ["add"]])], ["teachable", species, "add",
                                                                 move], ["unowned-items", species],
       ["unowned-items", species, "set", pick([*held, item]),
        chance()], ["unowned-items", species, "set", item,
                    chance()],
       ["unowned-items", species, pick(["remove", "up", "down"]),
        pick(held)], ["unowned-items", species, "set",
                      item], ["unowned-roll",
                              *battle.maybe("--explain", chance=0.6)],
       [
          "unowned-roll", *battle.maybe("--out-of", pick(["default", "100", "0", "240", "7", "x", "70000"])),
          *battle.maybe("--empty", pick(["first", "last", "x"]))
       ], *[[
          "party", party, "add", species,
          battle.level(), *battle.maybe("--moves", ",".join(battle.pick("moves") for _ in range(rng.randrange(1, 6)))),
          *battle.maybe("--item", item), *battle.maybe("--passive", str(passive)),
          *battle.maybe("--genes", pick(["0", "31", "40", "-1"])), *battle.maybe("--trait", battle.pick("traits"))
       ]] * 2, ["party", party, "remove",
                small()], ["party", party, pick(["add", "remove"]),
                           small(), small(), small()],
       ["presenter", party, pick(["attach", "detach"]),
        battle.pick("presenters")], *[[
           "chart",
           battle.pick("types"),
           battle.pick("types"),
           pick([
              *(str(t.get("name"))
                for t in (battle.structure.get("chart") or {}).get("tiers", []) if isinstance(t, dict)), "0", "2",
              "0.5", "1", "4", "1.3", "x"
           ])
        ]] * 2])


def words(battle: Battle) -> list[str]:
   """!Commands about the game's words, a battle's intro and formulas.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   import battle_compiler   # pylint: disable=import-outside-toplevel
   concepts = list(battle_compiler.TERMS)
   slots = [
      n for part in ("formulas", "stat_formulas") for n in (battle.ruleset.get(part) or {})
      if isinstance(battle.ruleset.get(part), dict)
   ]
   slots = slots or ["damage", "accuracy"]

   expression = pick([
      "level * 2", "power + 1", "level", "level +", "nothing * 2", "min(level, 5)", "attack * 3 / 2", "(level", "",
      "level // 0", "damage(1)"
   ])
   sprites = pick([[], [], ["--size", "32", "64"], ["--size", "0", "0"], ["--size", "x", "1"]])
   party = battle.pick("parties")
   return pick(
      [["terms"], ["terms", pick([*concepts, "x"])],
       ["terms",
        pick(concepts),
        pick(["beast", "-", "box", "fly", ""]), *battle.maybe(pick(["beasts", "-", ""]))],
       ["terms", "--plural", pick(["-", "same", "english", "none", "x"])],
       ["terms", pick(concepts),
        pick(["beast", "city"]), "--plural",
        pick(["-", "english", "same", "s"])], ["intro", party, *battle.maybe("--format", battle.pick("formats"))],
       [
          "presenter-track",
          battle.pick("presenters"), *battle.maybe("--format", battle.pick("formats")),
          *battle.maybe("--side", pick(["0", "1", "2"])),
          *battle.maybe("--cue", pick(["enter", "exit", "return", "x"]), chance=0.6), *sprites
       ],
       [
          "stats",
          battle.pick("species"),
          battle.level(), *battle.maybe("--genes", pick(["0", "15", "31", "99"])),
          *battle.maybe("--training", pick(["0", "85", "300"])), *battle.maybe("--awaken", pick(["0", "1", "99"])),
          *battle.maybe("--trait", battle.pick("traits"))
       ], *[[
          "rule",
          pick([*slots, "newrule"]), *battle.maybe("--expr", expression, chance=0.8),
          *battle.maybe("--range", *pick([("0", "100"), ("5", "1"), ("-10", "999999999999"), ("x", "1")])),
          *battle.maybe("--args", pick(["level", "level,power", "x", ""])), *battle.maybe("--remove", chance=0.15)
       ]] * 3, ["info"], ["split"], ["split", "--check"]])


## The commands that can be compared.
GROUPS: dict[str, Callable[[Battle], list[str]]] = {
   "entries": entries,
   "members": members,
   "words": words,
   "growth": structure.growth,
   "fields": structure.species_fields,
   "bag": structure.bag,
   "saves": structure.test_saves,
   "checks": structure.checks,
   "messages": structure.messages,
   "migration": structure.migration,
   **systems.GROUPS,
   **records.GROUPS,
   **combine.GROUPS,
   **readers.GROUPS
}


def games(engine: Path) -> list[tuple[str, Callable[[Path], None], str]]:
   """!The games commands run on.
   @param engine  the engine checkout
   @return for each its name, what fills a folder with it, and its battle manifest
   """
   found: list[tuple[str, Callable[[Path], None], str]] = []

   def whole_game(folder: Path) -> None:
      """!The bestiary's sandbox with the starter's battle, as games are laid out.
      @param folder  where
      @return nothing
      """
      shutil.copytree(engine / "apps/sandbox_bestiary", folder, dirs_exist_ok=True)
      shutil.copytree(engine / "samples/starter", folder / "data/battle")
      path = folder / "reference/project.json"
      data = json.loads(path.read_text(encoding="utf-8"))
      data |= {"battle": "data/battle/battle.json", "assets": "data/battle/assets.json"}
      path.write_text(json.dumps(data, indent=2), encoding="utf-8")

   found.append(("game", whole_game, "data/battle/battle.json"))
   for path in sorted([engine / "samples/starter/battle.json", *(engine / "tests/data").rglob("*.json")]):
      if '"capsule.battle/1"' not in path.read_text(encoding="utf-8"):
         continue

      def copy_folder(folder: Path, source: Path = path.parent) -> None:
         """!A folder of the engine.
         @param folder  where
         @param source  the folder
         @return nothing
         """
         shutil.copytree(source, folder, dirs_exist_ok=True)

      beside = {
         name.split("/")[1]
         for file in path.parent.glob("*.json")
         for name in re.findall(r'"(\.\./[^"]*)"', file.read_text(encoding="utf-8"))
      }

      def copy_with_others(folder: Path,
                           source: Path = path.parent,
                           others: frozenset[str] = frozenset(beside)) -> None:
         """!A folder of the engine that reads files of others, as a game.
         @param folder  where
         @param source  the folder
         @param others  the names of the others
         @return nothing
         """
         for name in sorted({source.name, *others}):
            shutil.copytree(source.parent / name, folder / name, dirs_exist_ok=True)
         if (source / "scripts.json").is_file():
            project = {
               "schema": "capsule.project/1",
               "name": source.name,
               "battle": f"{source.name}/battle.json",
               "scripts": f"{source.name}/scripts.json"
            }
            (folder / "project.json").write_text(json.dumps(project, indent=2), encoding="utf-8")

      if beside:
         found.append((path.relative_to(engine).as_posix(), copy_with_others, f"{path.parent.name}/{path.name}"))
         continue
      found.append((path.relative_to(engine).as_posix(), copy_folder, path.name))
   return found


def main(groups: dict[str, Callable[[Battle], list[str]]], about: str | None) -> int:
   """!Runs the comparison.
   @param groups  what makes the commands, by name
   @param about   the script's description
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=about)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=12)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--game", default="", help="only games with this in their name")
   parser.add_argument("groups", nargs="*", metavar="GROUP")
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)
   makers = [groups[name] for name in args.groups or groups]
   choices = [game for game in games(args.engine) if args.game in game[0]]
   now = [choices[0]]

   def prepare(folder: Path) -> None:
      """!A game, sometimes with damaged data.
      @param folder  where
      @return nothing
      """
      now[0] = rng.choice(choices[:2]) if rng.random() < 0.5 else rng.choice(choices)
      now[0][1](folder)
      if makers == [combine.combinations]:
         combine.write_save(folder, now[0][2], rng)
      if makers == [readers.followers]:
         readers.fill(folder, now[0][2], rng)
      aged = (folder / now[0][2]).with_name("structure.json")
      if makers == [structure.migration] and aged.is_file():
         data = json.loads(aged.read_text(encoding="utf-8"))
         structure.age(data, rng)
         content = json.loads((folder / now[0][2]).read_text(encoding="utf-8"))
         if "stage_names" in data and rng.random() < 0.9:
            content["stage_names"] = data.pop("stage_names")
         (folder / now[0][2]).write_text(json.dumps(content, indent=2), encoding="utf-8")
         aged.write_text(json.dumps(data, indent=2), encoding="utf-8")
      if rng.random() < DAMAGED:
         file = rng.choice([
            p for p in (folder / now[0][2]).parent.glob("*.json")
            if p.name in ("battle.json", "structure.json", "ruleset.json")
         ])
         data = damaged(copy.deepcopy(json.loads(file.read_text(encoding="utf-8"))), rng)
         file.write_text(json.dumps(data, indent=2), encoding="utf-8")

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the game as it is.
      @param _rng    random numbers
      @param folder  where the game is
      @return its words
      """
      return ["battle", now[0][2], *rng.choice(makers)(Battle(folder, now[0][2], rng))]

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main(GROUPS, __doc__))
