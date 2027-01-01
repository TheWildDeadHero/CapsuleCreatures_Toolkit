#!/usr/bin/env python3
"""!Compares what the logic page says about effect logic and how it changes it (see parity.py for how to run it)."""
from __future__ import annotations

import ast
import re
import sys
from random import Random
from typing import Any

import battle_data
import parity

## The subjects a read can be of, with their groups.
OTHERS = [("move", "move"), ("field", "field"), ("side(holder)", "side"), ("side(other)", "side"),
          ("(global)", "global")]
## The lists behind "has" of a creature.
HAS = ["volatiles", "tags", "statuses"]
## Values that fields are set to.
VALUES = ["", "1", "holder.hp / 2", "target", "0x10", "1.5", "holder.has(", "true", "by", "ask", "foes", "+=", "a, 2",
          "types(1)", "user", "none", "min(1, 2)", "  3 ", "1_0", "side(other)", "Fire", "not holder.alive"]
## Damaged sources per file and round.
DAMAGES = 6
## Changed owners per battle and round.
EDITED = 12


def damaged(random: Random, text: str) -> str:
   """!A source with a mistake or two.
   @param random  the draws
   @param text    the source
   @return the new text
   """
   words = list(re.finditer(r"[A-Za-z_]+|[0-9]+|\"[^\"\n]*\"|[^\sA-Za-z0-9_\"]", text))
   for _ in range(random.randrange(1, 3)):
      if not words:
         break
      one, other = random.choice(words), random.choice(words)
      if random.random() < 0.2:
         text = text[:one.start()] + text[one.end():]
      elif random.random() < 0.8:
         text = text[:one.start()] + other.group() + text[one.end():]
      else:
         text = text[:one.start()] + random.choice(["é ", "\n", "99999 ", "# x\n", "let n = 1; ", "yield; "]) + \
            text[one.start():]
      words = list(re.finditer(r"[A-Za-z_]+|[0-9]+|\"[^\"\n]*\"|[^\sA-Za-z0-9_\"]", text))
   return text


def paths_of(tree: Any, path: str = "") -> list[str]:
   """!The paths of the lists and nodes of a tree."""
   items = tree.items() if isinstance(tree, dict) else enumerate(tree) if isinstance(tree, list) else ()
   out = [path] if path else []
   for key, value in items:
      if isinstance(value, (dict, list)):
         out += paths_of(value, f"{path}/{key}" if path else str(key))
   return out


def split(path: str) -> list[str | int]:
   """!A path's steps."""
   return [int(step) if step.lstrip("-").isdigit() else step for step in path.split("/")] if path else []


def kind_of(kind: str) -> str:
   """!A field's kind; the editor takes the kinds after a word ("kw:heal") for plain names, and so shows and stores
   their expressions as raw text: they are compared as the expressions they are."""
   return "kw" if kind.startswith("kw:") else kind


def node_of(tree: Any, path: str) -> Any:
   """!The node a path leads to."""
   for step in split(path):
      tree = tree[step]
   return tree


def range_of(found: Any) -> list[int] | None:
   """!A range as a list."""
   return None if found is None else list(found)


def page_names(both: parity.Both) -> dict[str, Any]:
   """!The page's texts and lists, without its widgets (Qt may be missing).
   @param both  both sides
   @return what its module defines
   """
   from capsule_studio.core import logic
   source = both.toolkit / "editor" / "capsule_studio" / "ui" / "editors" / "logic" / "catalog.py"
   wanted = [node for node in ast.parse(source.read_text(encoding="utf-8")).body
             if isinstance(node, (ast.FunctionDef, ast.Assign, ast.AnnAssign)) and "QtGui" not in ast.unparse(node)]
   made: dict[str, Any] = {"logic": logic, "re": re, "Any": Any}
   annotations = ast.ImportFrom(module="__future__", names=[ast.alias("annotations")], level=0)
   exec(compile(ast.fix_missing_locations(ast.Module([annotations, *wanted], [])), str(source), "exec"), made)
   return made


def shown(text: str) -> str:
   """!A description without the engine's design numbers such as "(G3, D-51)", which Jade does not show.
   @param text  the Python editor's
   @return it as Jade shows it
   """
   return re.sub(r" \([A-Z]\d+, D-\d+\)", "", text)


def catalog(page: dict[str, Any], logic: Any, project: Any) -> dict[str, Any]:
   """!What logic can be written with.
   @param page     the page's module
   @param logic    the editor's module
   @param project  the battle
   @return the lists
   """
   lists, refs = logic.name_lists(project), logic.ref_catalog()

   def names(arg: str | None) -> list[str]:
      """!The names an argument can be."""
      out: list[str] = ["0", "1"] if arg == "index" else []
      for key in page["ARG_LISTS"].get(arg or "", [arg] if arg else []):
         out += [name for name in lists.get(key, []) if name not in out]
      return out

   groups = [(subject, "battler") for subject in logic.battler_subjects()] + OTHERS
   return {"hooks": [[h["name"], h["phase"], h["per_foe"],
                      shown(page["describe_hook"](h))] for h in logic.hook_catalog()],
           "points": [[p["name"], page["describe_point"](p)] for p in logic.point_catalog(project)],
           "functions": [[*row, logic.function_text(row[0], row[2])] for row in logic.function_catalog()],
           "reads": [[subject, [[name, kind, arg, names(arg)] for name, arg, kind in refs[group]]]
                     for subject, group in groups],
           "palette": [list(one) for one in logic.statement_templates(project)],
           "words": page["completion_words"](project)}


def owner_rows(logic: Any, project: Any, ref: str) -> list[Any]:
   """!An owner's statements with their fields and ranges."""
   tree = logic.owner_ast(project, ref)
   out: list[Any] = []

   def body(path: list[Any], statements: list[Any]) -> None:
      """!Adds the statements of a block."""
      for i, one in enumerate(statements):
         at, fields = [*path, i], []
         for name, given in logic.statement_fields(one):
            kind = kind_of(given)
            head, _colon, rest = kind.partition(":")
            optional = head in ("opt_expr", "kw", "kws", "flag", "opt_id", "kwid")
            is_value = head in logic.EXPRESSION_KINDS and name in one
            fields.append([name, optional, rest if head in ("id", "opt_id", "kwid") else "", logic.field_choices(kind),
                           logic.field_text(one, name, kind),
                           range_of(logic.expression_range(project, ref, [*at, name])) if is_value else None])
         out.append(["/".join(map(str, at)), logic.statement_text(one), fields])
         for key in logic.STATEMENT_BLOCKS.get(one.get("stmt"), ()):
            body([*at, key], one.get(key, []))

   for i, handler in enumerate(tree["handlers"]):
      out.append([f"handlers/{i}", logic.handler_text(handler)])
      if "when" in handler:
         out.append(range_of(logic.expression_range(project, ref, ["handlers", i, "when"])))
      body(["handlers", i, "body"], handler.get("body", []))
   return out


def edited(logic: Any, error: type[Exception], tree: dict[str, Any], steps: list[list[Any]]) -> dict[str, Any]:
   """!Changes a tree step by step.
   @param logic  the editor's module
   @param error  what it raises
   @param tree   the tree
   @param steps  the steps
   @return what each step said, and the tree
   """
   told: list[Any] = []
   for what, at, text, place in steps:
      path = split(at)
      try:
         if what == "insert":
            told.append(logic.insert_statement(tree, path, place, text))
         elif what == "delete":
            logic.delete_statement(tree, path)
            told.append(None)
         elif what == "move":
            told.append(logic.move_statement(tree, path, place))
         elif what == "into":
            told.append("/".join(map(str, logic.move_statement_to(tree, path, split(text), place))))
         elif what == "expression":
            logic.set_expression(tree, path, text)
            told.append(None)
         else:
            fields = logic.statement_fields(logic.node_at(tree, path))
            if fields:
               name, kind = fields[place % len(fields)]
               logic.set_field(tree, path, name, kind_of(kind), text)
            told.append(None)
      except error as e:
         told.append(str(e))
   return {"told": told, "tree": tree}


def steps_for(random: Random, tree: dict[str, Any], texts: list[str]) -> list[list[Any]]:
   """!Random changes of a tree."""
   paths = paths_of(tree)
   blocks = [p for p in paths if re.search(r"(body|then|else)$", p)] or paths
   statements = [p for p in paths if re.search(r"(body|then|else)/\d+$", p)] or ["handlers/0"]
   out: list[list[Any]] = []
   lists = [p for p in paths if isinstance(node_of(tree, p), list) and not re.search(r"(handlers|body|then|else)$", p)]
   for i in range(8):
      what = random.choice(["insert", "delete", "move", "into", "field", "field", "field"]) if i else "expression"
      value = random.choice(blocks if (what == "insert") != (random.random() < 0.02
                                                             and what != "field") else statements)
      place = random.choice([None, 0, 1, 2, 9]) if what in ("insert", "into") else random.choice([-1, 1]) \
         if what == "move" else random.randrange(12)
      text = random.choice(texts) if what == "insert" else random.choice(blocks) if what == "into" else \
         random.choice(VALUES)
      if what == "expression":
         value = f"{random.choice(lists)}/{random.randrange(3)}" if lists and random.random() < 0.5 else \
            f"{random.choice(paths)}/{random.choice(['value', 'cond', 'when'])}"
      out.append([what, value, text, place])
   return out


def compare(both: parity.Both) -> None:
   """!Asks both sides the same about every battle's logic.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core import engine, logic
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.workspace import Workspace

   random, known = both.random, (DocumentError, engine.tool("battle_compiler").ManifestError)
   page = page_names(both)
   for path in battle_data.battle_files(both):
      project = core.BattleProject.open(path, Workspace())
      if not project.effects:
         continue
      where = str(path)
      battle_data.check(both, "logic.catalog", lambda: catalog(page, logic, project), known, path=where)
      owners = [f"{one.kind}:{one.name}" for one in logic.owners(project)]
      texts = [text for _group, _label, text in logic.statement_templates(project) if text]
      for ref in owners if len(owners) < 60 else random.sample(owners, 60):
         battle_data.check(both, "logic.owner", lambda: owner_rows(logic, project, ref), known, path=where, owner=ref)
      for _ in range(EDITED * both.rounds):
         ref = random.choice(owners)
         tree = logic.owner_ast(project, ref)
         steps = steps_for(random, tree, texts)
         battle_data.check(both, "logic.edits", lambda: edited(logic, DocumentError, tree, steps), known, path=where,
                           owner=ref, steps=steps)
      sources = {name: source.text for name, source in project.effects.items()}
      changes: list[dict[str, str]] = [{}]
      for name, text in sources.items():
         changes += [{name: damaged(random, text)} for _ in range(DAMAGES * both.rounds)]
      changes.append({name: next(iter(sources.values())) for name in sources})
      for changed in changes:

         def checked() -> dict[str, Any]:
            """!The messages, and what the handlers need."""
            fresh = core.BattleProject.open(path, Workspace())
            for name, text in changed.items():
               logic.set_source_text(fresh, name, text)
            found = logic.diagnostics(fresh)
            budgets = None if any(one.severity == "error" for one in found) else {
               f"{row.kind}:{row.name}": [[b.index, b.stack, b.events, b.events_limit, b.draws, b.yields, b.asks,
                                           b.locals] for b in logic.budgets(fresh, f"{row.kind}:{row.name}") or []]
               for row in logic.owners(fresh)}
            return {"problems": [one.text() for one in found], "budgets": budgets}

         battle_data.check(both, "logic.check", checked, known, path=where, texts=changed)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
