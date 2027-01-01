#!/usr/bin/env python3
"""!Compares what the pages about effect logic use in both editors: the JSON reader's messages, the language's tables,
the statement templates, handler costs, the ranges of expressions, edits of trees and single pipelines.

   python3 compare_logic_calls.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

from bench_scenarios import broken

## Kinds of fields by their name in the Python editor; the others have a list or words.
FIELD_KINDS = {
   "expr": "Expression",
   "opt_expr": "OptionalExpression",
   "kw": "OptionalExpression",
   "exprs": "Expressions",
   "subj": "Subject",
   "side": "Subject",
   "kws": "OptionalSubject",
   "name": "Name",
   "int": "Number",
   "flag": "Flag"
}
## Texts to put into fields and expressions.
EXPRESSIONS = ("1", "n", "n + 1", "holder.hp", "holder.hp / 2", "rand(4)", "min(3, holder.level)", "odds(1, 2)", "user",
               "move.power * 2", "holder.alive and true", "1 +", "", "value", "value * 3 / 2", "-5", "foo.bar",
               "other.stage(attack)", "chance(1, 3)")
## Statements to put into blocks.
STATEMENTS = ("damage;", "let n = 3;", "if holder.alive { heal holder 1; } else { stop; }", "chance 1/2 { damage; }",
              "odd", "stop", "for each in foes(holder) { damage_hp each 1; }", "repeat 2 max 2 { damage; }", "n += 1;",
              "ask choice holder into n;", "stage target attack -1 silent;", "stop; stop;")
## Texts of fields.
FIELD_TEXTS = (*EXPRESSIONS, "holder", "target", "foes", "allies", "Flame", "1", "0x10", "+=", "9999", " 3 ",
               "switch_target")


def outcome(run: Any) -> dict[str, Any]:
   """!What a call gives.
   @param run  the call
   @return {"ok": result} or {"error": message}
   """
   from capsule_studio.core.document import DocumentError   # pylint: disable=import-outside-toplevel
   try:
      return {"ok": run()}
   except (DocumentError, ValueError) as e:
      return {"error": str(e)}


def paths(node: Any, at: str = "") -> list[str]:
   """!Every path in a tree.
   @param node  the tree
   @param at    its own path
   @return paths such as "handlers/0/body"
   """
   found = [at] if at else []
   rows = node.items() if isinstance(node, dict) else enumerate(node) if isinstance(node, list) else ()
   for key, value in rows:
      found += paths(value, f"{at}/{key}" if at else str(key))
   return found


def steps_of(path: str) -> list[str | int]:
   """!A path's steps.
   @param path  the path
   @return keys and indices
   """
   return [int(p) if p.isdigit() else p for p in path.split("/") if p]


class Calls:
   """!Made up calls with the Python editor's results."""

   def __init__(self, battles: list[Path], rng: random.Random) -> None:
      """!Opens the battles.
      @param battles  their manifests
      @param rng      random numbers
      """
      from capsule_studio.core import battle, logic, pipelines   # pylint: disable=import-outside-toplevel
      self.logic, self.pipelines, self.rng = logic, pipelines, rng
      self.battles = [(str(b), battle.BattleProject.open(b)) for b in battles]
      self.calls: list[dict[str, Any]] = []
      self.wanted: list[dict[str, Any]] = []

   def add(self, call: dict[str, Any], run: Any) -> None:
      """!Adds a call.
      @param call  for the native program
      @param run   the same in Python
      @return nothing
      """
      self.calls.append(call)
      self.wanted.append(json.loads(json.dumps(outcome(run))))

   def field_kind(self, kind: str) -> str:
      """!A field's kind in the native program's words.
      @param kind  the Python editor's
      @return the kind
      """
      if kind in FIELD_KINDS:
         return FIELD_KINDS[kind]
      head, _, rest = kind.partition(":")
      if head == "kw":   # the Python editor knows only the bare word, so it keeps such a field as text
         return FIELD_KINDS[head]
      words = self.logic.field_choices(kind)
      if words:
         return f"Choice([{', '.join(json.dumps(w) for w in words)}])"
      return f"{'Id' if head == 'id' else 'OptionalId'}({json.dumps(rest)})"

   def language(self) -> dict[str, Any]:
      """!The language's tables.
      @return them
      """
      words = self.logic.words()
      return {
         "hooks":
         self.logic.hook_catalog(),
         "functions":
         [[*f, [self.logic.function_text(f[0], n) for n in range(f[2] + 2)]] for f in self.logic.function_catalog()],
         "references":
         self.logic.ref_catalog(),
         "words":
         words,
         "fields": {
            w: [[k, self.field_kind(kind)] for k, kind in self.logic.statement_fields({"stmt": w})]
            for w in [*words["keywords"], *words["primitives"]]
         }
      }

   def json_text(self) -> None:
      """!A text with something wrong.
      @return nothing
      """
      rng = self.rng
      text = json.dumps(broken({
         "a": [1, 2.5, -3, {
            "b": "x\né\\",
            "c": None
         }],
         "d": True,
         "e": {
            "f": [],
            "g": 1e30
         }
      }, rng),
                        indent=rng.choice([None, 1]))
      for _ in range(rng.randrange(3)):
         at = rng.randrange(len(text) + 1)
         text = rng.choice([
            text[:at], text[:at] + rng.choice([
               '"', ",", "}", "]", "\\", "\\u12", "\\u00e9", "\\x", "\n", "0", ".", "e5", "-", " ", "[", ":", "\t",
               "NaN", "é"
            ]) + text[at:], text[:at] + text[at + 1:]
         ])
      if "NaN" not in text and "\\ud" not in text:
         self.add({"call": "json", "text": text}, lambda: json.loads(text))

   def owner(self) -> None:
      """!An owner's costs and the ranges of its expressions.
      @return nothing
      """
      rng, logic = self.rng, self.logic
      file, project = rng.choice([b for b in self.battles if logic.owners(b[1])])
      row = rng.choice(logic.owners(project))
      ref = f"{row.kind}:{row.name}"
      tree = logic.owner_ast(project, ref)
      places: list[dict[str, str]] = [
         {
            "path": p
         } for p in paths(tree)
         if p.split("/")[-1] in ("cond", "value", "when", "n", "m", "count", "by", "amount") or rng.random() < 0.05
      ]
      places += [{"path": p["path"], "text": rng.choice(EXPRESSIONS)} for p in places]

      def run() -> dict[str, Any]:
         """!The same in Python.
         @return costs and ranges
         """
         rows = logic.budgets(project, ref)
         ranges = []
         for place in places:
            steps = steps_of(place["path"])
            try:
               if "text" in place:
                  ranges.append(logic.expression_range(project, ref, steps, logic.parse_expression(place["text"])))
               else:
                  ranges.append(logic.expression_range(project, ref, steps))
            except Exception:   # pylint: disable=broad-exception-caught
               ranges.append(None)
         return {"budgets": rows, "ranges": ranges}
      self.add({"call": "owner", "battle": file, "owner": ref, "places": places}, run)

   def edit(self, tree: Any, step: dict[str, Any]) -> Any:
      """!One change of a tree.
      @param tree  the tree
      @param step  the change
      @return what it gives
      """
      logic = self.logic
      path, block = steps_of(step.get("path", "")), steps_of(step.get("block", ""))
      index, text = step.get("index"), step.get("text")
      match step["do"]:
         case "insert":
            return logic.insert_statement(tree, block, index, text)
         case "delete":
            return logic.delete_statement(tree, path)
         case "move":
            return logic.move_statement(tree, path, step["by"])
         case "move_to":
            return "/".join(map(str, logic.move_statement_to(tree, path, block, index)))
         case "set":
            return logic.set_expression(tree, path, text)
         case "fields":
            node = logic.node_at(tree, path)
            return {k: logic.field_text(node, k, kind) for k, kind in logic.statement_fields(node)}
         case "field":
            kinds = dict(logic.statement_fields(logic.node_at(tree, path)))
            return logic.set_field(tree, path, step["key"], kinds[step["key"]], text)
         case _:
            return logic.format_expression(logic.node_at(tree, path))

   def edits(self) -> None:
      """!Changes of an owner's tree.
      @return nothing
      """
      rng, logic = self.rng, self.logic
      _file, project = rng.choice([b for b in self.battles if logic.owners(b[1])])
      row = rng.choice(logic.owners(project))
      first = logic.owner_ast(project, f"{row.kind}:{row.name}")
      tree = json.loads(json.dumps(first))
      steps, given = [], []
      for _ in range(8):
         known = paths(tree)
         blocks = [
            p for p in known
            if isinstance(logic.node_at(tree, steps_of(p)), list) and p.split("/")[-1] in ("body", "then", "else")
         ]
         statements = [
            p for p in known if p.split("/")[-1].isdigit() and isinstance(logic.node_at(tree, steps_of(p)), dict)
            and "stmt" in logic.node_at(tree, steps_of(p))
         ]
         slots = [p for p in known if p.split("/")[-1] in ("cond", "value", "when", "count")]
         path = rng.choice(statements or known)
         block = rng.choice(blocks or known) if rng.random() < 0.95 else rng.choice([*known, "handlers/9/body"])
         index = rng.choice([None, 0, 1, 2, 9])
         keys = [(k, kind)
                 for k, kind in logic.statement_fields(logic.node_at(tree, steps_of(path)))] if statements else []
         step = rng.choice([{
            "do": "insert",
            "block": block,
            "index": index,
            "text": rng.choice(STATEMENTS)
         }, {
            "do": "delete",
            "path": path
         }, {
            "do": "move",
            "path": path,
            "by": rng.choice([-1, 1])
         }, {
            "do": "move_to",
            "path": path,
            "block": block,
            "index": index
         }, {
            "do": "move_to",
            "path": path,
            "block": block,
            "index": index
         }, {
            "do": "set",
            "path": rng.choice(slots or ["handlers/0/when"]),
            "text": rng.choice(EXPRESSIONS)
         }, {
            "do": "set",
            "path": rng.choice([*[s for s in slots if s.endswith("when")], "handlers/0/when", "x/y"]),
            "text": None
         } if rng.random() < 0.3 else {
            "do": "text",
            "path": rng.choice(slots or ["x"])
         }, {
            "do": "fields",
            "path": path
         }] + ([{
            "do": "field",
            "path": path,
            "key": rng.choice(keys)[0],
            "text": rng.choice(FIELD_TEXTS)
         }] * 3 if keys else []))
         kind = dict(keys)[step["key"]] if step["do"] == "field" else ""
         if kind == "exprs" and "(" in step["text"] or kind.startswith("kw:"):
            continue   # the Python editor splits calls at their commas, and keeps optional expressions as text
         before = copy.deepcopy(tree)
         try:
            given.append(outcome(lambda step=step: copy.deepcopy(self.edit(tree, step))))
         except (KeyError, TypeError, AttributeError, IndexError, StopIteration):   # no message in Python
            tree = before
            continue
         steps.append({k: v for k, v in step.items() if v is not None})
      self.add({"call": "edits", "tree": first, "steps": steps}, lambda: {"given": given, "tree": tree})

   def pipeline(self) -> None:
      """!One pipeline on made up inputs.
      @return nothing
      """
      rng, pipelines = self.rng, self.pipelines
      file, project = rng.choice(self.battles)
      name = rng.choice(pipelines.pipeline_names())
      inputs = {n: rng.choice([0, 1, 2, 7, 50, 100, 255, 999]) for n in pipelines.pipeline_inputs(name)}
      if rng.random() < 0.5:
         inputs = {n: v for n, v in inputs.items() if not n.endswith("stage_id")}
      if inputs and rng.random() < 0.05:
         del inputs[rng.choice(list(inputs))]
      roll = rng.randrange(20)

      def run() -> dict[str, Any]:
         """!The same in Python.
         @return outputs and steps
         """
         outputs, steps = pipelines.pipeline_trace(project, name, inputs, roll)
         return {"outputs": outputs, "steps": [[s[0], s[2], s[4], s[5]] for s in steps]}
      try:
         self.add({"call": "pipeline", "battle": file, "name": name, "inputs": inputs, "roll": roll}, run)
      except Exception:   # pylint: disable=broad-exception-caught
         self.calls.pop()


def difference(wanted: Any, found: Any, at: str = "") -> str:
   """!The first place where two results differ.
   @param wanted  the Python editor's
   @param found   the native program's
   @param at      their path
   @return a text, empty when they are the same
   """
   if isinstance(wanted, dict) and isinstance(found, dict) and list(wanted) == list(found):
      return next((d for k in wanted if (d := difference(wanted[k], found[k], f"{at}/{k}"))), "")
   if isinstance(wanted, list) and isinstance(found, list) and len(wanted) == len(found):
      return next((d for i, (a, b) in enumerate(zip(wanted, found)) if (d := difference(a, b, f"{at}/{i}"))), "")
   return "" if wanted == found and type(wanted) is type(
      found) else f"{at}: python {json.dumps(wanted)[:300]} native {json.dumps(found)[:300]}"


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=100)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine)
   sys.dont_write_bytecode = True
   sys.path[:0] = [str(args.toolkit / "editor"), str(args.engine / "tools")]
   battles = sorted(p for p in args.engine.glob("**/battle.json")
                    if '"capsule.battle' in p.read_text(encoding="utf-8")[:400] and "build" not in p.parts)
   made = Calls(battles, random.Random(args.seed))
   made.add({"call": "language"}, made.language)
   for file, project in made.battles:
      made.add({"call": "templates", "battle": file}, lambda project=project: made.logic.statement_templates(project))
   for _ in range(args.rounds):
      for _ in range(4):
         made.json_text()
      made.owner()
      made.edits()
      made.pipeline()
   with tempfile.NamedTemporaryFile("w", suffix=".json", encoding="utf-8") as file_:
      json.dump(made.calls, file_)
      file_.flush()
      done = subprocess.run(
         [args.native, "--engine", str(args.engine), "developer", "logic", file_.name],
         capture_output=True,
         text=True,
         check=False)
   lines = done.stdout.split("\n")[:-1]
   print(done.stderr[-2000:], end="")
   kinds: dict[str, list[int]] = {}
   shown = 0
   for i, (call, wanted) in enumerate(zip(made.calls, made.wanted)):
      found = json.loads(lines[i]) if i < len(lines) else None
      problem = difference(wanted, found)
      row = kinds.setdefault(call["call"], [0, 0])
      row[1] += 1
      row[0] += not problem
      if problem and shown < 14:
         shown += 1
         print(json.dumps({k: v for k, v in call.items() if k not in ("tree", "places")})[:500] + "\n   " + problem)
   for kind, (good, count) in kinds.items():
      print(f"{kind}: {good} of {count}")
   return int(any(good != count for good, count in kinds.values()))


if __name__ == "__main__":
   sys.exit(main())
