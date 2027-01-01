#!/usr/bin/env python3
"""!Compares the native battle compilers with the engine's, call by call.

   python3 compare_battle_compilers.py --engine ENGINE --native PROGRAM [--rounds N] [--only WORD]
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import re
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

## Seed of the random calls: a difference can be run again.
SEED = 11
## Values that take the place of others in damaged data.
ODD_VALUES: list[Any] = [
   None, True, False, 0, 1, -1, 7, 255, 256, 65536, 2**31, -2**31 - 1, 1.5, "", "x", "none", "a b", [], {}, [1],
   ["a", "a"], {
      "a": 1
   }, "0", "level", "user"
]
## Pieces that take the place of others in damaged formulas.
FORMULA_PIECES = [
   "+", "-", "*", "/", "%", "(", ")", ",", "level", "0", "1", "255", "70000", "min", "clamp", "if", "==", "&&", "!",
   "~", "<<", ">>", "|", "^", "abs", "isqrt", "x", ".", "$", "", "power", "base", "2147483647"
]
## Pieces that take the place of others in damaged effect sources.
EFFECT_PIECES = [
   "{", "}", ";", "(", ")", "holder", "user", "target", "other", "move", "field", "value", "none", "1", "0.5", "70000",
   "0x1F", "damage", "yield", "if", "else", "for", "repeat", "max", "chance", "call", "block", "modify", "by", "add",
   "set", "on", "point", "sub", "tags", "when", "and", "or", "not", "==", "+", "-", "/", "+=", "=", ".", ",", "#x\n",
   '"a b"', '"', "$", "\\", "stop", "fail", "return", "rand", "min", "pick", "x", "turn", "announce", "input", "side",
   "quiet", "per_foe", "ask", "into", "switch"
]
## The longest battles that are damaged, in characters of JSON: longer ones take too long.
LARGEST_BATTLE = 200_000
## Characters of a value that differs.
LONGEST_VALUE = 400
## The platforms battles are compiled for, and one there is not.
PLATFORMS = ["desktop", "headless", "gba", "dreamcast", "default", "abacus"]
## Places shown of one call that differs.
MOST_PLACES = 12


class Engine:
   """!Runs the calls with the engine's modules."""

   def __init__(self, engine: Path) -> None:
      """!Loads them.
      @param engine  the checkout
      """
      sys.path.insert(0, str(engine / "tools"))
      import effect_compiler
      from battlec.common import strip
      import battle_compiler
      import ruleset_compiler
      import sequence_compiler
      import text_encoder
      ## The battle compiler.
      self.battles = battle_compiler
      ## The sequence compiler.
      self.sequences = sequence_compiler
      ## The text encoder.
      self.text = text_encoder
      ## The effect compiler.
      self.effects = effect_compiler
      ## A manifest without what only editors read.
      self.stripped = strip
      ## The ruleset compiler.
      self.rules = ruleset_compiler

   def run(self, call: dict[str, Any]) -> dict[str, Any] | None:
      """!Runs a call.
      @param call  the call
      @return "ok" with the result, "error" with the message, None when the engine's program breaks off
      """
      try:
         result = {
            "effects": self._effects,
            "ruleset": self._ruleset,
            "battle": self._battle,
            "sequence": self._sequence
         }[call["call"]](call)
         return json.loads(json.dumps({"ok": result}, default=sorted))
      except (self.effects.ScriptError, self.rules.RulesetError, self.battles.ManifestError,
              self.sequences.ManifestError, self.text.TextError) as e:
         return {"error": str(e)}
      except (AttributeError, KeyError, TypeError, ValueError, IndexError, RecursionError, OverflowError,
              AssertionError):
         return None

   def _effects(self, call: dict[str, Any]) -> Any:
      """!Effect sources with a structure.
      @param call  the call
      @return the findings, the trees and the bank
      """
      ec = self.effects
      unit = ec.Unit([tuple(s) for s in call["sources"]], call.get("structure"))
      shown = []
      for _file, _text, tree, _positions in unit.sources:
         text = ec.format(tree)
         shown.append([ec.to_json(tree), text, ec.format(ec.parse(text, "again"))])
      bank = None
      if unit.ok():
         made = unit.bank()
         bank = [ec.disassemble(made), [[p["label"], [p["ir"]["when"], p["ir"]["body"]]] for p in made.points]]
      return [[[d.code, str(d)] for d in unit.diagnostics], shown, bank]

   def _sequence(self, call: dict[str, Any]) -> Any:
      """!A sequence.
      @param call  the call
      @return its numbers
      """
      return self._sequence_shown(self.sequences.Compiler(call["data"]).run())

   @staticmethod
   def _sequence_shown(made: Any) -> dict[str, Any]:
      """!A compiled sequence as the native program prints it.
      @param made  the compiler after its run
      @return its numbers
      """
      return {"id": made.id, "cmds": made.cmds, "tracks": made.tracks, "stages": made.stage_recs, "combos": made.combos,
              "start": made.start, "used_tracks": made.used_tracks, "used_sprite": made.used_sprite,
              "used_affine": made.used_affine, "rom_bytes": made.rom_bytes(), "warnings": made.warnings}

   def _battle(self, call: dict[str, Any]) -> Any:
      """!A battle, with unsaved data in the place of some files.
      @param call  the call
      @return every compiled section, without what is only C++ text, and the files read
      """
      files: list[Path] = []
      sources = {Path(p): copy.deepcopy(d) for p, d in call["sources"].items()}
      page = self.text.load(call["page"]) if "page" in call else self.text.DEFAULT
      made = self.battles.compile_battle(call["path"], files, sources, codepage=page, platform=call.get("platform"),
                                         scripts=call.get("scripts"))
      made.pop("effect_catalog")
      made["ruleset"] = self._rules_shown(made["ruleset"])
      made["pipelines"] = self._rules_shown(made["pipelines"])
      made["effects"] = self.effects.disassemble(made["effects"]["bank"])
      made["point_handlers"] = [{"label": e["label"], "point": e["point"], "ir": [e["ir"]["when"], e["ir"]["body"]]}
                                for e in made["point_handlers"]]
      for presenter in made["presenters"]:
         for motion in (presenter["enter"], presenter["exit"]):
            motion.pop("symbol")
            motion["seq"] = motion["seq"] is not None
      for entry in made["rules"]["progress"]["generation"]:
         if "formula" in entry:
            entry["formula"] = {k: entry["formula"][k] for k in ("expr", "range", "bounds", "used")}
      made["transform"].pop("scope", None)
      for rule in made["transform"]["rules"]:
         for key in set(rule) - {"expr", "used", "triggers", "on", "owner"}:
            rule.pop(key)
      made["combine"].pop("scope", None)
      for value in made["combine"]["exprs"]:
         for key in set(value) - {"expr", "used", "range", "owner"}:
            value.pop(key)
      made["files"] = sorted({str(f) for f in files})
      return made

   def _ruleset(self, call: dict[str, Any]) -> Any:
      """!A ruleset, loaded, bound to no battle and run.
      @param call  the call
      @return the compiled ruleset before and after, and the runs' outputs
      """
      rc = self.rules
      loaded = rc.load(call["data"], "rules")
      bound = rc.bind(loaded, None, "rules")
      runs = []
      for run in call.get("runs", []):
         try:
            runs.append(rc.run_pipeline(bound, run["pipeline"], run["inputs"], None, run["roll"])["outputs"])
         except rc.RulesetError as e:
            runs.append(str(e))
      return [self._rules_shown(loaded), self._rules_shown(bound), runs]

   def _rules_shown(self, rules: dict[str, Any]) -> dict[str, Any]:
      """!A compiled ruleset as the native program prints it.
      @param rules  the ruleset
      @return its parts
      """
      def formula(f: dict[str, Any]) -> list[Any]:
         return [f["inputs"], f["expr"], f["tree"], f["range"], f["bounds"], f["clamp_active"], f["ranges"]]

      def step(s: dict[str, Any]) -> list[Any]:
         return [s["kind"], s["var"], s.get("point"), s.get("tree"), s.get("range"), s.get("analysed"),
                 s.get("clamp_active"), s.get("bounds", [0, 0])]

      return {
         "constants": rules["constants"],
         "inputs": rules["inputs"],
         "formulas": {
            n: formula(f)
            for n, f in rules["formulas"].items()
         },
         "stat_formulas": {
            n: formula(f)
            for n, f in rules["stat_formulas"].items()
         },
         "points": {
            n: [p["id"], p["holder"], p["sources"], p.get("range", [0, 0])]
            for n, p in rules["points"].items()
         },
         "pipelines": {
            n: [[step(s) for s in p["steps"]], p["inputs"], p["outputs"],
                p.get("ranges", {})]
            for n, p in rules["pipelines"].items()
         }
      }


def paths_of(data: Any, path: tuple[Any, ...] = ()) -> list[tuple[Any, ...]]:
   """!The places inside some data.
   @param data  the data
   @param path  the place of the data itself
   @return every place below it
   """
   found = []
   for key, value in data.items() if isinstance(data, dict) else enumerate(data) if isinstance(data, list) else ():
      found.append((*path, key))
      found += paths_of(value, (*path, key))
   return found


def damaged(data: Any, rng: random.Random) -> Any:
   """!A copy with one thing changed.
   @param data  the data
   @param rng   random source
   @return the copy
   """
   out = copy.deepcopy(data)
   path = rng.choice(paths_of(out))
   at = out
   for key in path[:-1]:
      at = at[key]
   key = path[-1]
   value = at[key]
   roll = rng.random()
   if isinstance(value, str) and roll < 0.6:
      pieces = re.findall(r"\w+|\s+|<<|>>|&&|\|\||[<>=!]=|.", value) or [""]
      pieces[rng.randrange(len(pieces))] = rng.choice(FORMULA_PIECES)
      at[key] = "".join(pieces)
   elif roll < 0.75:
      at[key] = rng.choice(ODD_VALUES)
   elif roll < 0.9:
      del at[key]
   elif isinstance(at, list):
      at.append(copy.deepcopy(value))
   else:
      at[rng.choice(["extra", "schema", f"{key}2"])] = copy.deepcopy(value)
   return out


def damaged_source(text: str, rng: random.Random) -> str:
   """!An effect source with some words changed.
   @param text  the source
   @param rng   random source
   @return the changed source
   """
   pieces = re.findall(r"\w+|\s+|.", text)
   for _ in range(rng.randrange(1, 4)):
      at = rng.randrange(len(pieces))
      roll = rng.random()
      if roll < 0.6:
         pieces[at] = rng.choice(EFFECT_PIECES)
      elif roll < 0.8:
         del pieces[at]
      else:
         pieces.insert(at, " " + rng.choice(EFFECT_PIECES) + " ")
   return "".join(pieces)


class Names:
   """!Lists with every name effect sources use, so that sources without a battle compile."""

   def __init__(self, ec: Any) -> None:
      """!Begins empty lists.
      @param ec  the effect compiler
      """
      ## The effect compiler.
      self.ec = ec
      ## Names by list.
      self.lists: dict[str, list[Any]] = {
         k: []
         for k in ec.LIST_KEYS if k not in ("points", "combine_slots", "combine_items")
      }

   def add(self, key: str, name: Any) -> None:
      """!Adds a name to a list.
      @param key   the list
      @param name  the name
      """
      if key in self.lists and isinstance(name, str) and name not in self.lists[key]:
         self.lists[key].append(name)

   def walk(self, node: Any) -> None:
      """!Adds the names of a tree.
      @param node  the tree
      """
      if isinstance(node, list):
         for x in node:
            self.walk(x)
      if not isinstance(node, dict):
         return
      if "owner" in node:
         kind = node["owner"]["kind"]
         self.add(self.ec.OWNER_KINDS[kind] or "", node["owner"]["name"])
         for tag in node.get("tags", []):
            self.add("tags", tag)
      for field, kind in self.ec.PRIMITIVES.get(node.get("stmt"), []):
         head, _, rest = kind.partition(":")
         if head in ("id", "opt_id", "kwid"):
            self.add(rest.rpartition(":")[2], node.get(field))
      if "ref" in node:
         field = node["ref"].partition(".")[2]
         for table in (self.ec.BATTLER_REFS, self.ec.MOVE_REFS, self.ec.FIELD_REFS, self.ec.SIDE_REFS):
            if field in table and table[field].arg:
               want = table[field].arg
               self.add({
                  "has": "volatiles",
                  "counters": "volatiles",
                  "words": "volatiles"
               }.get(want, want), node.get("arg"))
      for value in node.values():
         self.walk(value)

   def structure(self) -> dict[str, Any]:
      """!The lists as a structure.
      @return the structure
      """
      out: dict[str, Any] = dict(self.lists)
      out["volatiles"] = [{
         "name": n,
         "counter": i < 8,
         "word": i < 4,
         "turns": i
      } for i, n in enumerate(out["volatiles"])]
      out["statuses"] = [{"name": n, "texts": {"start": 300 + i}} for i, n in enumerate(out["statuses"])]
      out["combine_slots"] = [{
         "name": n,
         "input": i
      } for i, n in enumerate(["mother", "father", "graft.root"])] + [{
         "name": "x",
         "input": None
      }]
      out["combine_items"] = [{"name": "charm", "input": 1}, {"name": "empty", "input": None}]
      out["roles"] = [{
         "name": n,
         "id": 3 * i,
         **({
            "stored": False
         } if i % 5 == 4 else {})
      } for i, n in enumerate(out["roles"])]
      return out


class Writer:
   """!Writes random effect logic with the words of the language."""

   def __init__(self, ec: Any, structure: dict[str, Any], rng: random.Random) -> None:
      """!Takes the names.
      @param ec         the effect compiler
      @param structure  the lists
      @param rng        random source
      """
      ## The effect compiler.
      self.ec = ec
      ## The lists.
      self.structure = structure
      ## Random source.
      self.rng = rng
      ## Locals written so far.
      self.locals = ["n"]

   def name(self, key: str) -> str:
      """!A name of a list, now and then a wrong one.
      @param key  the list
      @return the name as a source writes it
      """
      names = [x if isinstance(x, str) else x["name"] for x in self.structure.get(key) or []]
      if not names or self.rng.random() < 0.03:
         return "nobody"
      return self.ec.format_id(self.rng.choice(names))

   def subject(self) -> str:
      """!A battler.
      @return the word
      """
      return self.rng.choice(["holder", "user", "target", "other"] * 6 +
                             ["input.0", "input.mother", "input.graft.root", "input.9", "b", "nobody"])

   def value(self, depth: int = 0) -> str:
      """!A random expression.
      @param depth  how deep it is nested
      @return its text
      """
      r = self.rng
      roll = r.random() if depth < 4 else r.random() * 0.5
      if roll < 0.18:
         return str(r.choice([0, 1, 2, 5, 100, 127, 128, 255, 256, 32767, 40000, 65536, 2147483647]))
      if roll < 0.22:
         return r.choice(["0.5", "1.25", "2.001", "300.0", "0.1"])
      if roll < 0.28:
         return r.choice(self.locals)
      if roll < 0.32:
         return r.choice(["none", self.name(r.choice(list(self.ec.VALUE_KINDS.values()))), self.subject()])
      if roll < 0.5:
         where, table = r.choice([("", self.ec.GLOBAL_REFS), ("move.", self.ec.MOVE_REFS),
                                  ("field.", self.ec.FIELD_REFS), ("side(%s)." % self.subject(), self.ec.SIDE_REFS)] +
                                 [(self.subject() + ".", self.ec.BATTLER_REFS)] * 4)
         name, spec = r.choice(list(table.items()))
         arg = "" if spec.arg is None else "(%s)" % (
            r.randrange(4) if spec.arg == "index" else self.name({
               "has": r.choice(["volatiles", "tags", "statuses"]),
               "counters": "volatiles",
               "words": "volatiles"
            }.get(spec.arg, spec.arg)))
         return where + name + arg
      if roll < 0.7:
         fn, (lo, hi) = r.choice(list(self.ec.FUNCTIONS.items()))
         return fn + "(" + ", ".join(self.value(depth + 1) for _ in range(r.randint(lo, min(hi, lo + 2)))) + ")"
      if roll < 0.76:
         return r.choice(["not ", "-"]) + self.value(depth + 1)
      text = self.value(depth + 1) + " " + r.choice([*self.ec.BINARY_OPS, "and", "or"]) + " " + self.value(depth + 1)
      return f"({text})" if r.random() < 0.7 else text

   def statement(self, depth: int = 0) -> str:
      """!A random statement.
      @param depth  how deep it is nested
      @return its text
      """
      r = self.rng
      roll = r.random()
      if roll < 0.1:
         name = r.choice(["n", "m", "k", "value", "min"])
         self.locals = self.locals + [name] if name in "nmk" else self.locals
         return f"let {name} = {self.value()};"
      if roll < 0.2:
         return f"{r.choice([*self.locals, self.value(9)])} {r.choice(['=', '+=', '-='])} {self.value()};"
      if roll < 0.4 and depth < 3:
         kind = r.randrange(5)
         body = self.block(depth + 1)
         other = r.choice(["", " else " + self.block(depth + 1), " else if value > 1 " + self.block(depth + 1)])
         return [
            f"if {self.value()} {body}{other}",
            f"chance {self.value(4)}/{self.value(4)} {body}" + (other if "if" not in other else ""),
            f"repeat {self.value(3)} max {r.randrange(18)} {body}",
            f"for b in {r.choice(self.ec.BATTLER_SETS)}({self.subject()}) {body}", "call help;"
         ][kind]
      if roll < 0.46:
         return r.choice([
            "yield;", "stop;", "fail;", "return;",
            f"ask {r.choice(self.ec.ASK_KINDS)} {self.subject()} into {r.choice('nmk')};", "# note\n"
         ])
      word, signature = r.choice(list(self.ec.PRIMITIVES.items()))
      parts = [word]
      for _field, kind in signature:
         head, _, rest = kind.partition(":")
         if head == "subj":
            parts.append(self.subject())
         elif head == "side":
            parts.append(f"side({self.subject()})")
         elif head == "id" or (head == "opt_id" and r.random() < 0.7):
            parts.append(self.name(rest))
         elif head == "expr" or (head == "opt_expr" and r.random() < 0.7):
            parts.append(self.value(2))
         elif head == "exprs":
            parts.append(", ".join(self.value(3) for _ in range(r.randint(1, 4))))
         elif head == "flags":
            parts += [w for w in rest.split(",") if r.random() < 0.3]
         elif head == "mode":
            parts += [r.choice(rest.partition(":")[2].split(","))]
         elif r.random() < 0.5 and head in ("kw", "kws", "kwid"):
            parts.append(rest.partition(":")[0])
            parts.append(
               self.value(3) if head == "kw" else self.subject() if head ==
               "kws" else self.name(rest.partition(":")[2]))
      return " ".join(parts) + ";"

   def block(self, depth: int = 0) -> str:
      """!A random block.
      @param depth  how deep it is nested
      @return its text
      """
      known = self.locals
      text = "{ " + " ".join(self.statement(depth) for _ in range(self.rng.randrange(4))) + " }"
      self.locals = known
      return text

   def source(self) -> str:
      """!A random source with one or two owners.
      @return its text
      """
      r = self.rng
      out = []
      for _ in range(r.randint(1, 2)):
         kind, key = r.choice(list(self.ec.OWNER_KINDS.items()))
         name = json.dumps(self.name(key).strip('"') if key else "rule", ensure_ascii=False)
         hooks = [h["name"] for h in self.ec.HOOKS if kind in h["owners"]]
         members = []
         for _ in range(r.randint(1, 3)):
            when = f" when {self.value(2)}" if r.random() < 0.3 else ""
            if kind == "move":
               head = r.choice(self.ec.MOVE_PHASES)
            elif r.random() < 0.2:
               head = "point " + r.choice(list(self.ec.POINTS))
            else:
               head = "on " + r.choice(hooks) + (" per_foe" if r.random() < 0.05 else "")
            members.append(f"{head}{when} {self.block()}")
         if r.random() < 0.5:
            members.append("sub help " + self.block())
         if r.random() < 0.2:
            members.insert(0, f"tags [{self.name('tags')}];")
         out.append(f"{kind} {name} {{\n" + "\n".join(members) + "\n}")
      return "\n".join(out)


def make_calls(engine: Engine, root: Path, rounds: int, seed: int) -> list[dict[str, Any]]:
   """!The calls to compare.
   @param engine  the engine's modules
   @param root    the checkout
   @param rounds  how many damaged and random calls of each kind
   @param seed    begins the random numbers
   @return the calls
   """
   rng = random.Random(seed)
   ec = engine.effects
   calls: list[dict[str, Any]] = []
   sources = [(p.name, p.read_text(encoding="utf-8")) for p in sorted(root.rglob("*.ceffect"))]
   names = Names(ec)
   for file, text in sources:
      names.walk(ec.parse(text, file))
   everything = names.structure()
   data = root / "tests" / "data" / "effects"
   for file, structure in (("vm_ops.ceffect", "vm_structure.json"), ("examples.ceffect", "examples_structure.json")):
      calls.append({
         "call": "effects",
         "sources": [[file, (data / file).read_text()]],
         "structure": json.loads((data / structure).read_text())
      })
   calls += [{"call": "effects", "sources": [[file, text]], "structure": everything} for file, text in sources]
   calls += [{"call": "effects", "sources": [[file, text]]} for file, text in sources]
   calls.append({"call": "effects", "sources": [list(s) for s in sources], "structure": everything})
   owners = [(f, part) for f, t in sources for part in re.split(r"\n(?=\w+ \")", t)]
   for _ in range(rounds):
      file, text = rng.choice(owners)
      structure = damaged(everything, rng) if rng.random() < 0.1 else everything
      calls.append({"call": "effects", "sources": [[file, damaged_source(text, rng)]], "structure": structure})
      calls.append({
         "call": "effects",
         "sources": [["random", Writer(ec, everything, rng).source()]],
         "structure": everything
      })
   rulesets = [engine.stripped(json.loads(p.read_text())) for p in sorted(root.rglob("*ruleset*.json"))]
   for rules in rulesets:
      runs = []
      try:
         bound = engine.rules.bind(engine.rules.load(rules, "rules"), None, "rules")
      except (engine.rules.RulesetError, AttributeError, TypeError, KeyError):
         bound = {"pipelines": {}}
      for name, pipeline in bound["pipelines"].items():
         for _ in range(20):
            inputs = {
               i: rng.randint(*pipeline["ranges"][i]) if rng.random() < 0.5 else rng.choice(pipeline["ranges"][i])
               for i in pipeline["inputs"]
            }
            runs.append({"pipeline": name, "inputs": inputs, "roll": rng.randrange(16)})
      calls.append({"call": "ruleset", "data": rules, "runs": runs})
   calls += [{"call": "ruleset", "data": damaged(rng.choice(rulesets), rng)} for _ in range(rounds)]
   return calls + sequence_calls(engine, root, rounds, rng) + battle_calls(engine, root, rounds, rng)


def sequence_calls(engine: Engine, root: Path, rounds: int, rng: random.Random) -> list[dict[str, Any]]:
   """!Sequences, as they are and damaged.
   @param engine  the engine's modules
   @param root    the checkout
   @param rounds  how many damaged ones
   @param rng     random source
   @return the calls
   """
   made = []
   for path in sorted(root.rglob("*.json")):
      text = path.read_text(encoding="utf-8", errors="replace")
      if '"capsule.sequence/1"' in text and "node_modules" not in str(path):
         made.append(json.loads(text))
   calls = [{"call": "sequence", "data": data} for data in made]
   return calls + [{"call": "sequence", "data": damaged(rng.choice(made), rng)} for _ in range(rounds)]


def battle_calls(engine: Engine, root: Path, rounds: int, rng: random.Random) -> list[dict[str, Any]]:
   """!Battles, as they are and with one thing of a manifest changed.
   @param engine  the engine's modules
   @param root    the checkout
   @param rounds  how many damaged ones
   @param rng     random source
   @return the calls
   """
   battles = []
   for path in sorted(root.rglob("*.json")):
      text = path.read_text(encoding="utf-8", errors="replace")
      if '"capsule.battle/1"' in text and isinstance(json.loads(text),
                                                     dict) and json.loads(text).get("schema") == "capsule.battle/1":
         battles.append(path)
   pages = [str(p) for p in sorted(root.rglob("*.codepage.json"))]
   scripts = {
      path:
      [str(p) for p in (path.parent / "scripts.json", *sorted(path.parent.glob("*/scripts.json"))) if p.is_file()]
      for path in battles
   }
   calls = [{"call": "battle", "path": str(path), "sources": {}, **extra} for path in battles
            for extra in ({}, *({"platform": p} for p in PLATFORMS), *({"page": p} for p in pages),
                          *({"scripts": p} for p in scripts[path] or [str(root / "tests/data/scripts/scripts.json")]))]
   parts = {}
   for path in battles:
      battle = json.loads(path.read_text(encoding="utf-8"))
      names = [path] + [(path.parent / battle[key]).resolve()
                        for key in ("structure", "ruleset") if isinstance(battle.get(key), str)]
      found = {str(p): engine.stripped(json.loads(p.read_text(encoding="utf-8"))) for p in names if p.is_file()}
      if sum(len(json.dumps(d)) for d in found.values()) < LARGEST_BATTLE:
         parts[path] = found
   for _ in range(rounds):
      path = rng.choice(list(parts))
      weights = {"structure": 6, "battle": 4}
      name = rng.choices(list(parts[path]), [weights.get(json_kind(d), 1) for d in parts[path].values()])[0]
      call = {"call": "battle", "path": str(path), "sources": {name: damaged_section(parts[path][name], rng)}}
      if rng.random() < 0.3:
         call["platform"] = rng.choice(PLATFORMS)
      if rng.random() < 0.2:
         call["page"] = rng.choice(pages)
      if scripts[path] and rng.random() < 0.6:
         call["scripts"] = rng.choice(scripts[path])
      calls.append(call)
   return calls


def json_kind(data: dict[str, Any]) -> str:
   """!What a manifest is.
   @param data  the manifest
   @return the word in its schema
   """
   return str(data.get("schema", "")).removeprefix("capsule.").partition("/")[0]


def damaged_section(data: dict[str, Any], rng: random.Random) -> dict[str, Any]:
   """!A manifest with one thing changed; every section is as likely as the others, however long it is.
   @param data  the manifest
   @param rng   random source
   @return the copy
   """
   key = rng.choice([k for k in data if k != "schema"])
   if not isinstance(data[key], (dict, list)) or not data[key] or rng.random() < 0.03:
      return damaged(data, rng)
   out = dict(data)
   out[key] = damaged(data[key], rng)
   return out


def main() -> int:
   """!Runs the comparison.
   @return exit status: 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=1500)
   parser.add_argument("--seed", type=int, default=SEED)
   parser.add_argument("--only", help="compare the calls of one kind")
   parser.add_argument("--first", type=int, default=0, help="calls to leave out at the beginning")
   parser.add_argument("--show", type=int, default=5, help="differences to print")
   options = parser.parse_args()
   engine = Engine(options.engine)
   calls = [
      c for c in make_calls(engine, options.engine.resolve(), options.rounds, options.seed)
      if options.only in (None, c["call"])
   ]
   calls = calls[options.first:]
   with tempfile.TemporaryDirectory() as holder:
      file = Path(holder) / "calls.json"
      file.write_text(json.dumps(calls), encoding="utf-8")
      done = subprocess.run([options.native, "--engine", str(options.engine), "developer", "compile-battle", str(file)],
                            capture_output=True, text=True, check=False)
   lines = done.stdout.splitlines()
   if len(lines) != len(calls):
      print(f"the native program answered {len(lines)} of {len(calls)} calls: {done.stderr[-2000:]}")
      return 1
   counts: dict[str, list[int]] = {}
   shown = 0
   for call, line in zip(calls, lines):
      wanted = engine.run(call)
      count = counts.setdefault(call["call"], [0, 0, 0, 0])
      if wanted is None:
         count[3] += 1
         continue
      got = json.loads(line)
      for presenter in got.get("ok", {}).get("presenters", []) if call["call"] == "battle" and "ok" in got else []:
         for motion in (presenter["enter"], presenter["exit"]):
            motion["seq"] = motion["seq"] is not None
      count[0 if "ok" in wanted else 1] += 1
      if got == wanted:
         continue
      count[2] += 1
      if shown < options.show:
         shown += 1
         print(f"--- {call['call']} differs")
         seen = set()
         for path, text in differences(wanted, got):
            general = re.sub(r"\[\d+\]", "[]", path)
            if general not in seen and len(seen) < MOST_PLACES:
               seen.add(general)
               print(f"{path}: {text}")
         print("call:",
               json.dumps({
                  k: v
                  for k, v in call.items() if k not in ("structure", "runs", "data", "sources")
               })[:1500])
   for kind, (fine, refused, wrong, broken) in counts.items():
      print(f"{kind}: {fine} compiled, {refused} refused, {broken} the engine breaks off at, {wrong} differ")
   return int(any(c[2] for c in counts.values()))


def differences(wanted: Any, got: Any, path: str = "") -> Iterator[tuple[str, str]]:
   """!The places where two results differ.
   @param wanted  the engine's
   @param got     the native one
   @param path    where they are
   @return each place with both values
   """
   if wanted == got:
      return
   if isinstance(wanted, dict) and isinstance(got, dict):
      for key in wanted.keys() & got.keys():
         yield from differences(wanted[key], got[key], f"{path}.{key}")
      for key in wanted.keys() ^ got.keys():
         side, values = ("the engine's", wanted) if key in wanted else ("the native one's", got)
         yield f"{path}.{key}", f"only {side}: {str(values[key])[:LONGEST_VALUE]}"
      return
   if isinstance(wanted, list) and isinstance(got, list) and len(wanted) == len(got):
      for i, (a, b) in enumerate(zip(wanted, got)):
         yield from differences(a, b, f"{path}[{i}]")
      return
   if isinstance(wanted, str) and isinstance(got, str) and len(wanted.splitlines()) == len(got.splitlines()) > 1:
      for a, b in zip(wanted.splitlines(), got.splitlines()):
         if a != b:
            yield path, f"\n   engine {a!r}\n   native {b!r}"
            return
   yield path, f"\n   engine {str(wanted)[:LONGEST_VALUE]}\n   native {str(got)[:LONGEST_VALUE]}"


if __name__ == "__main__":
   sys.exit(main())
