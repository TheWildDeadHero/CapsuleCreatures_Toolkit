"""!The edit functions of the effect logic."""
from __future__ import annotations

import random
from typing import Any

from .arguments import DELTA, FLAG, INDEX, NEW, UNKNOWN, WRONG, LeftOut, found, maybe, mixed, names, one_of
from .edit_table import ANY_NAME, Call

OWNER_KIND = one_of("move", "passive", "item", "status", "weather", "volatile", "side_condition", "field_condition",
                    "global", "x")
CODE = ("damage;", "heal target max(holder.max_hp / 8, 1);", "if holder.alive { cure target; } else { damage; }",
        "let a = 3;",
        "chance 1 in 3 { damage; }", "damage", "stage user attack 1;", "repeat 2 max 5 { damage; }",
        "inflict target burn;", "}")
FIELD_TEXTS = ("", "1", "target", "user", "holder.hp / 2", "a, b", "x", "level >=", "attack", "pass", "+=", "7",
               "max(1, 2)")


def owner_names(project: Any) -> list[str]:
   """!The owners with code; none when a source does not read."""
   from capsule_studio.core import logic
   from capsule_studio.core.document import DocumentError
   try:
      return [f"{o.kind}:{o.name}" for o in logic.owners(project)]
   except DocumentError:
      return []


OWNER = found(owner_names)


def owner_code(rng: random.Random, project: Any) -> str:
   """!An owner's block, sometimes changed."""
   from capsule_studio.core import logic
   owners = owner_names(project)
   text = logic.owner_text(project, rng.choice(owners)) if owners else "move x {}"
   cut = rng.randrange(len(text))
   return rng.choice((text, text.replace("\n", "\n\n", 1), text[:cut], text[:cut] + " x " + text[cut:]))


def paths(node: Any, at: list[Any] | None = None) -> tuple[list[list[Any]], list[list[Any]]]:
   """!The paths to the statements and to the blocks of a tree.
   @param node  a part of it
   @param at    its own path
   @return the paths
   """
   at = at or []
   statements, blocks = [], []
   if isinstance(node, dict):
      if "stmt" in node:
         statements.append(at)
      parts = list(node.items())
   else:
      parts = list(enumerate(node)) if isinstance(node, list) else []
   for key, part in parts:
      if key in ("body", "then", "else") and isinstance(part, list):
         blocks.append([*at, key])
      s, b = paths(part, [*at, key])
      statements += s
      blocks += b
   return statements, blocks


class TreeEdit:
   """!Arguments of one change of an owner's tree; the first one drawn chooses the others."""

   def __init__(self) -> None:
      """!Starts without an owner."""
      self.statements: list[Any] = []
      self.blocks: list[Any] = []

   def ref(self, rng: random.Random, project: Any) -> str:
      """!Chooses the owner."""
      from capsule_studio.core import logic
      ref = rng.choice(owner_names(project) or [UNKNOWN])
      try:
         self.statements, self.blocks = paths(logic.owner_ast(project, ref))
      except Exception:   # noqa: BLE001 - the edit itself says what is wrong
         self.statements, self.blocks = [], []
      return ref

   def path(self, rng: random.Random, _project: Any) -> list[Any]:
      """!A statement's path."""
      return ["handlers", 0, "body", 99] if not self.statements or rng.random() < WRONG else rng.choice(self.statements)

   def block(self, rng: random.Random, _project: Any) -> list[Any]:
      """!A block's path."""
      return ["handlers", 9, "body"] if not self.blocks or rng.random() < WRONG else rng.choice(self.blocks)

   def arguments(self) -> dict[str, Any]:
      """!The generators, in the order they must draw."""
      return {"ref": self.ref, "what": one_of("insert", "delete", "move", "move_to", "set", "set", "set"),
              "path": self.path,
              "block": self.block, "index": maybe(INDEX), "delta": DELTA, "field": lambda rng, _p: rng.randrange(12),
              "text": mixed(one_of(*CODE), one_of(*FIELD_TEXTS), lambda _r, _p: LeftOut)}


def edit_tree(project: Any, given: dict[str, Any]) -> Any:
   """!Makes one change of an owner's tree in the Python core.
   @param project  the open project
   @param given    the arguments
   @return its result
   """
   from capsule_studio.core import logic
   ast = logic.owner_ast(project, given["ref"])
   path, block, what, result = given["path"], given["block"], given["what"], None
   if what == "insert":
      result = logic.insert_statement(ast, block, given.get("index"), logic.parse_statement(given.get("text", "")))
   elif what == "delete":
      result = logic.delete_statement(ast, path)
   elif what == "move":
      result = logic.move_statement(ast, path, given["delta"])
   elif what == "move_to":
      result = logic.move_statement_to(ast, path, block, given.get("index"))
   else:
      node = logic.node_at(ast, path)
      own = logic.statement_fields(node) if isinstance(node, dict) else []
      if not own:
         return None
      field, kind = own[given["field"] % len(own)]
      # The core forgets that these are optional expressions: it keeps their text unread, which stops the formatter.
      kind = "kw" if kind.startswith("kw:") else kind
      before = logic.field_text(node, field, kind)
      logic.set_field(ast, path, field, kind, given.get("text", before))
      result = [field, before]
   logic.set_owner_ast(project, given["ref"], ast)
   return result


LISTS = ("moves", "types", "statuses", "volatiles", "stats", "stages", "messages", "items", "passives", "points",
         "roles", "tags",
         "resources", "species_fields", "categories", "weathers")


def references(project: Any, given: dict[str, Any]) -> list[str]:
   """!Where the logic names something."""
   from capsule_studio.core import logic
   return logic.references(project.battle, given["lists"], given["name"])


def used_names(project: Any) -> list[str]:
   """!Names the logic uses."""
   from capsule_studio.core import logic
   return [] if not owner_names(project) else [n for names_ in logic.name_uses(project).values() for n in names_]


def calls(**given: Any) -> list[Call]:
   """!Several functions of the logic module.
   @param given  each function's arguments, or (arguments, members of Call)
   @return the calls
   """
   made = []
   for name, value in given.items():
      arguments, more = value if isinstance(value, tuple) else (value, {})
      made.append(Call(f"logic.{name}", arguments, module="logic", **{"takes_project": True, **more}))
   return made


def rows(*wanted: str) -> Any:
   """!Named tuples as the port's rows.
   @param wanted  "field" or "field=port's name"
   @return the shape
   """
   pairs = [w.split("=") for w in wanted]
   return lambda found_: None if found_ is None else [{p[-1]: getattr(r, p[0]) for p in pairs} for r in found_]


LOGIC = calls(
   owners=({"kind": maybe(OWNER_KIND)}, {"shape": rows("kind", "name", "file", "line", "handlers")}),
   owner_text={"ref": OWNER}, owner_ast={"ref": OWNER},
   set_owner_text=({"ref": OWNER, "text": owner_code}, {"compared": False}),
   add_owner=({"kind": OWNER_KIND, "name": mixed(ANY_NAME, NEW, names("volatiles"))}, {"weight": 3}),
   remove_owner=({"ref": OWNER}, {"compared": False}),
   rename_owner=({"ref": OWNER, "new": mixed(ANY_NAME, NEW)}, {"compared": False}),
   format_sources={"write": maybe(FLAG)},
   handlers=({"ref": OWNER}, {"shape": rows("index", "member", "name", "per_foe", "when", "statements")}),
   name_lists={}, name_uses={},
   diagnostics=({}, {"shape": lambda d: [{"file": p.file, "line": p.line, "column": p.col,
                                          "is_error": p.severity == "error",
                                          "code": p.code, "message": p.message} for p in d], "weight": 2}),
   budgets=({"ref": OWNER}, {"shape": rows("index", "stack", "stack_limit", "events", "events_limit", "draws",
                                           "yields", "asks",
                                           "locals", "locals_limit"), "weight": 2}),
   statement_templates=({}, {"shape": lambda t: [dict(zip(("group", "label", "text"), r)) for r in t]}),
   hook_catalog=({"kind": maybe(OWNER_KIND)}, {"takes_project": False, "runs": lambda _p, g: hooks(g)}),
   point_catalog={},
   function_catalog=({}, {"runs": lambda _p, _g: functions()}), words=({}, {"runs": lambda _p, _g: language_words()}))
LOGIC += [Call("logic.tree_edit", TreeEdit().arguments(), runs=edit_tree, weight=8),
          Call("logic.references", {"lists": lambda rng, _p: rng.sample(LISTS, 3), "name": found(used_names)},
               runs=references, weight=2)]


def hooks(given: dict[str, Any]) -> list[Any]:
   """!The hooks, with a range as the port writes it."""
   from capsule_studio.core import logic
   return [{**h, "value": h["value"]}
           for h in logic.hook_catalog(given.get("kind"))]


def functions() -> list[Any]:
   """!The effect language's functions."""
   from capsule_studio.core import logic
   return [dict(zip(("name", "fewest", "most", "signature", "help"), f)) for f in logic.function_catalog()]


def language_words() -> dict[str, list[str]]:
   """!The effect language's words."""
   from capsule_studio.core import logic
   return logic.words()
