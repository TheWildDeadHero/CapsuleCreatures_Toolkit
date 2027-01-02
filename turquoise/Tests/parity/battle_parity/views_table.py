"""!What the pages only show: names, limits and texts that no edit gives back."""
from __future__ import annotations

import json
import random
import re
from collections.abc import Callable
from typing import Any

from .arguments import EXPRESSION, FLAG, INDEX, NEW, UNKNOWN, found, many, maybe, mixed, names, number, one_of
from .edit_table import FORMULA, MOVE, PIPELINE, POINT, SPECIES, STEP, Call
from .logic_table import CODE, OWNER, owner_names, paths
from .record_table import OWN_ROLE, RESOURCE, ROLE

## One of this many old files still names a structure.
KEEPS_STRUCTURE = 6
CONDITION_KINDS = {"status": "statuses", "volatile": "volatiles", "weather": "weathers",
                   "side_condition": "side_conditions"}
NAME_LISTS = many(one_of("cave", "surf", "grass", "night"), 4)
TOKENS = mixed(EXPRESSION, one_of("a.b + c(1)", "min (1, x)", "3 $ 4", "a  \n", "\n", "~a ^ b", "0x1F", "level<<2",
                                  "STAT_CAP * é"))


class ExpressionPlace:
   """!Arguments that name a place in an owner's code; the owner is drawn first."""

   def __init__(self) -> None:
      """!Starts without an owner."""
      self.places: list[Any] = []

   def ref(self, rng: random.Random, project: Any) -> str:
      """!Chooses the owner."""
      from capsule_studio.core import logic
      ref = rng.choice(owner_names(project) or [UNKNOWN])
      try:
         tree = logic.owner_ast(project, ref)
         self.places = [[*path, key] for path in paths(tree)[0] for key in logic.node_at(tree, path)
                        if key not in ("stmt", "line")]
      except Exception:   # noqa: BLE001 - the call itself says what is wrong
         self.places = []
      return ref

   def path(self, rng: random.Random, _project: Any) -> list[Any]:
      """!Chooses the place."""
      return rng.choice(self.places or [["handlers", 9, "body", 0, "value"], []])


def shown_names(value: Any) -> dict[str, Any]:
   """!What an expression may name, as the port shows it.
   @param value  core.expressions.Names
   @return its members and the words it completes
   """
   from capsule_studio.core import expressions
   return {"inputs": value.inputs, "constants": value.constants, "functions": value.functions,
           "words": expressions.completion_words(value)}


def expression_view(project: Any, given: dict[str, Any]) -> Any:
   """!An expression of a formula or a pipeline as its field shows it."""
   from capsule_studio.core import expressions
   known = expressions.formula_names(project, given["slot"]) if given["formula"] else \
      expressions.pipeline_names(project, given["pipeline"], given.get("upto"))
   return [shown_names(known), [list(s) for s in expressions.spans(given["text"], known)],
           expressions.unknown_names(given["text"], known)]


def step_view(_project: Any, given: dict[str, Any]) -> Any:
   """!A pipeline's step in words."""
   from capsule_studio.core import pipelines
   return [pipelines.step_kind(given["step"]), pipelines.step_text(given["step"])]


def logic_texts(project: Any, given: dict[str, Any]) -> Any:
   """!The first lines of an owner's handlers and statements."""
   from capsule_studio.core import logic
   tree = logic.owner_ast(project, given["ref"])
   return [[logic.handler_text(h) for h in tree["handlers"] if "stmt" not in h],
           [logic.statement_text(logic.node_at(tree, path)) for path in paths(tree)[0]]]


def source_edit(project: Any, given: dict[str, Any]) -> Any:
   """!Replaces a source's text and says what is wrong with it."""
   from capsule_studio.core import logic
   source = given["file"]
   logic.set_source_text(project, source, given["text"])
   problem = logic.source_error(project, source)
   return None if problem is None else {"line": problem.line, "column": problem.col, "message": problem.message}


def of_module(path: str, name: str) -> Callable[..., Any]:
   """!A function of the Python core that takes the battle document.
   @param path  the module, from core
   @param name  the function
   @return what runs it
   """
   def run(project: Any, given: dict[str, Any]) -> Any:
      """!Runs it."""
      import importlib
      return getattr(importlib.import_module(f"capsule_studio.core.{path}"), name)(project.battle, **given)
   return run


def scenario_uses(project: Any, given: dict[str, Any]) -> list[str]:
   """!The test battles naming a condition."""
   from capsule_studio.core.structure import conditions
   return conditions.bench_uses(project, given["kind"], given["name"])


def move_categories(project: Any, _given: dict[str, Any]) -> list[Any]:
   """!Each move's category."""
   from capsule_studio.core import battle
   from capsule_studio.core.structure import categories
   return [categories.category_of(project.battle, m) for m in battle.data_of(project.battle, "moves").get("moves", [])
           if isinstance(m, dict)]


def renamed(_project: Any, given: dict[str, Any]) -> Any:
   """!The rename between two lists."""
   from capsule_studio.core.structure import battle_context
   return battle_context.renamed_pair(given["before"], given["after"])


def stage_ranges(project: Any, given: dict[str, Any]) -> Any:
   """!The stages a move's two stats take."""
   from capsule_studio.core import pipelines
   return pipelines.move_stage_ranges(project, given["move"])


def point_users(project: Any, given: dict[str, Any]) -> Any:
   """!What uses a point."""
   from capsule_studio.core import pipelines
   return pipelines.point_users(project.ruleset, given["name"], project.battle)


def expression_range(project: Any, given: dict[str, Any]) -> Any:
   """!The values an expression of an owner's code can have."""
   from capsule_studio.core import logic
   return logic.expression_range(project, given["ref"], tuple(given["path"]), given.get("text"))


def member_names(project: Any, _given: dict[str, Any]) -> dict[str, list[str]]:
   """!The hooks and points of each owner."""
   from capsule_studio.core import logic
   return {f"{kind} {name}": members for (kind, name), members in logic.member_names(project).items()}


def function_text(_project: Any, given: dict[str, Any]) -> str:
   """!A call to insert."""
   from capsule_studio.core import logic
   return logic.function_text(given["name"], given["count"], given.get("subjects"))


def references(_project: Any, _given: dict[str, Any]) -> dict[str, list[str]]:
   """!What code can read, by name."""
   from capsule_studio.core import logic
   return {group: [name for name, _argument, _kind in table] for group, table in logic.ref_catalog().items()}


def presenter_track(project: Any, given: dict[str, Any]) -> Any:
   """!How a presenter moves, frame by frame."""
   from capsule_studio.core import battle
   from capsule_studio.core.document import DocumentError
   compiled, error = project.compile()
   if compiled is None:
      raise DocumentError(error)
   return battle.presenter_track(compiled, given["presenter"], given.get("format"), given["side"], given["cue"],
                                 (given["width"], given["height"]))


def one_file(rng: random.Random, project: Any) -> str:
   """!Battle data as older engines read it: both manifests in one file, now and then with the structure still named."""
   both = {k: v for d in (project.battle.data, project.structure.data) for k, v in d.items() if k != "schema"}
   if rng.randrange(KEEPS_STRUCTURE):
      both.pop("structure", None)
   keys = list(both)
   rng.shuffle(keys)
   return json.dumps({"schema": project.battle.data.get("schema"), **{k: both[k] for k in keys}},
                     indent=rng.choice((2, 3, None)), ensure_ascii=False)


def new_data(project: Any, given: dict[str, Any]) -> None:
   """!Starts new battle data in a folder of its own, or in one that has some."""
   from capsule_studio.core import battle
   path = project.battle.path.parent / given["file"]
   path.parent.mkdir(exist_ok=True)
   battle.BattleProject.create(path, given["name"]).save_all()


def split_file(project: Any, given: dict[str, Any]) -> Any:
   """!Splits battle data that is one file."""
   from capsule_studio.core import battle
   path = project.battle.path.parent / given["file"]
   path.write_text(given["text"], encoding="utf-8")
   written, keys = battle.split(path, check=given["check"])
   return [written.name, keys]


def sprite_sizes(project: Any, _given: dict[str, Any]) -> Any:
   """!The sizes of the game's sprites."""
   from capsule_studio.core import battle
   return battle.sprite_sizes(project.battle.path)


def follow_game_rename(project: Any, given: dict[str, Any]) -> Any:
   """!Follows a rename of a script, flag or variable into the saved battle data."""
   from capsule_studio.core.structure import field_expressions
   return field_expressions.follow_game_rename(project.battle.path, given["kind"], given["old"], given["new"])


def world_target_users(project: Any, given: dict[str, Any]) -> Any:
   """!The field actions that name an object kind or a map tag."""
   from capsule_studio.core import map_field
   from capsule_studio.core.structure import field_actions
   return field_actions.world_target_users(project.battle.path.parent / "world.json",
                                           map_field.TARGET_KINDS[given["list"]], given["name"])


def follow_world_rename(project: Any, given: dict[str, Any]) -> Any:
   """!Follows a rename of the world's lists into the saved battle data, told as the world's page does it."""
   from capsule_studio.core.structure import field_actions
   return [f"{place}: {given['old']} -> {given['new']}" for place in field_actions.follow_world_rename(
      project.battle.path.parent / "world.json", given["kind"], given["old"], given["new"])]


def row_texts(project: Any, _given: dict[str, Any]) -> list[str]:
   """!The generation's entries in words."""
   from capsule_studio.core.structure import progression
   return [progression.row_text(r) for r in progression.generation_rows(project.battle)]


def value_text(_project: Any, given: dict[str, Any]) -> str:
   """!A role's value as the preview shows it."""
   from capsule_studio.core.structure import record_preview
   return record_preview.value_text(given["value"])


def used_type_removed(project: Any, given: dict[str, Any]) -> None:
   """!Removes a type whose cells of the chart are set."""
   from capsule_studio.core import battle
   from capsule_studio.core.structure import chart
   name = battle.add_entry(project.battle, "types", given["name"], unique=True)
   chart.set_matchup(project.battle, name, given["other"], given["tier"])
   chart.set_matchup(project.battle, given["other"], name, given["tier"])
   battle.remove_entry(project.battle, "types", name)


def known_value_renamed(project: Any, given: dict[str, Any]) -> None:
   """!Renames a value of the field that has it; what uses it follows."""
   from capsule_studio.core.structure import species_fields
   species_fields.rename_value(project.battle, given["field"], given["old"], given["new"])


def role_users(project: Any, given: dict[str, Any]) -> Any:
   """!Where the game's scripts use a role, or a number that its change moves."""
   from capsule_studio.core.structure import record
   return record.role_users(project.battle, given["name"], given["removing"], given["removing"] and given["storing"])


def chart_steps(project: Any) -> list[Any]:
   """!The tiers of the chart as it is read, and multipliers."""
   from capsule_studio.core.structure import chart
   return [*chart.tier_names(project.battle), 0, 0.5, 2]


class FieldValue:
   """!Arguments that name a species field and one of its values; the field is drawn first."""

   def __init__(self) -> None:
      """!Starts without a field."""
      self.values: list[Any] = []

   def field(self, rng: random.Random, project: Any) -> str:
      """!Chooses the field."""
      from capsule_studio.core.structure import species_fields
      known = [f for f in species_fields.fields(project.structure) if f.get("values")]
      chosen = rng.choice(known)
      self.values = chosen["values"]
      return chosen["name"]

   def value(self, rng: random.Random, _project: Any) -> Any:
      """!Chooses the value."""
      return rng.choice(self.values)


def script_words(project: Any) -> list[str]:
   """!Names of scripts, flags and variables the battle data has."""
   text = project.structure.path.read_text(encoding="utf-8")
   return sorted(set(re.findall(r'(?:flag|var)\.(\w+)', text)
                     + re.findall(r'"(?:script|hatch_script|incoming|answered)": "(\w+)"', text)))


def targets(project: Any) -> list[str]:
   """!The object kinds and map tags the saved field actions name."""
   return sorted(set(re.findall(r'"(?:object|tag)": "(\w+)"', project.structure.path.read_text(encoding="utf-8"))))


PLACE, FIELD_VALUE = ExpressionPlace(), FieldValue()
TARGET, SCRIPT_WORD = mixed(found(targets), one_of("boulder", UNKNOWN)), mixed(found(script_words), one_of(UNKNOWN))
NEW_NAMES = 9999


def new_name(rng: random.Random, _project: Any) -> str:
   """!A name that nothing has: a rename to the same name never reaches the battle data."""
   return f"renamed_{rng.randint(0, NEW_NAMES)}"



CALLS = [
   Call("battle.presenter_track", {"presenter": names("presenters"), "format": maybe(names("formats")),
                                   "side": number(0, 2), "cue": one_of("enter", "exit", "return", "jump"),
                                   "width": one_of(0, 32, 64, 63), "height": one_of(0, 32, 64, 15)},
        runs=presenter_track, weight=2),
   Call("battle.new_data", {"file": one_of("new/battle.json", "newer/fight.json", "more.json"), "name": NEW},
        runs=new_data),
   Call("battle.split_file", {"file": one_of("old.json", "older.json"), "text": one_file, "check": FLAG},
        runs=split_file),
   Call("battle.sprite_sizes", {}, runs=sprite_sizes),
   Call("progression.row_texts", {}, runs=row_texts, weight=2),
   Call("record_preview.value_text", {"value": one_of(None, 3, "a", [1, [2, "b"]], {"hp": 1, "atk": None}, [], True)},
        runs=value_text),
   Call("chart.tier_list", {}, runs=of_module("structure.chart", "tier_list"), weight=2),
   Call("battle.used_type_removed", {"name": NEW, "other": names("types"), "tier": found(chart_steps)},
        runs=used_type_removed),
   Call("species_fields.known_value_renamed", {"field": FIELD_VALUE.field, "old": FIELD_VALUE.value, "new": NEW},
        runs=known_value_renamed),
   Call("record.role_users", {"name": mixed(ROLE, OWN_ROLE), "removing": FLAG, "storing": FLAG}, runs=role_users),
   Call("field_expressions.follow_game_rename", {"kind": one_of("script", "flag", "var", "native"),
                                                 "old": SCRIPT_WORD, "new": new_name}, runs=follow_game_rename),
   Call("field_actions.world_target_users", {"list": one_of("object_kinds", "map_tags"), "name": TARGET},
        runs=world_target_users),
   Call("field_actions.follow_world_rename", {"kind": one_of("object", "tag"), "old": TARGET, "new": new_name},
        runs=follow_world_rename),
   Call("stages.needs_any_migration", {}, runs=of_module("structure.stages", "needs_any_migration"), weight=2),
   Call("stages.migrate_all", {}, runs=of_module("structure.stages", "migrate_all"), weight=3),
   *[Call("conditions.bench_uses", {"kind": one_of(kind), "name": names(key)}, runs=scenario_uses)
     for kind, key in CONDITION_KINDS.items()],
   Call("resources.bench_users", {"name": RESOURCE}, runs=of_module("structure.resources", "bench_users"), weight=2),
   Call("categories.category_of", {}, runs=move_categories),
   Call("categories.category_rows", {}, runs=of_module("structure.categories", "category_rows")),
   Call("categories.type_rows", {}, runs=of_module("structure.categories", "type_rows")),
   Call("battle_context.renamed_pair", {"before": NAME_LISTS, "after": NAME_LISTS}, runs=renamed),
   Call("progression.species_values", {"species": SPECIES}, runs=of_module("structure.progression", "species_values")),
   Call("stats.stat_budget", {}, runs=of_module("structure.stats", "stat_budget")),
   Call("expressions.view", {"formula": one_of(True, False), "slot": FORMULA, "pipeline": PIPELINE,
                             "upto": maybe(number(0, 5)),
                             "text": TOKENS}, runs=expression_view, weight=3),
   Call("pipelines.step_view", {"step": STEP}, runs=step_view),
   Call("pipelines.move_stage_ranges", {"move": MOVE}, runs=stage_ranges),
   Call("pipelines.point_users", {"name": POINT}, runs=point_users),
   Call("logic.texts", {"ref": OWNER}, runs=logic_texts),
   Call("logic.source_edit", {"file": found(lambda p: list(p.battle.data.get("effects") or [])),
                              "text": mixed(one_of("move x {", "", "# only a comment\n"), one_of(*CODE))},
        runs=source_edit),
   Call("logic.expression_range", {"ref": PLACE.ref, "path": PLACE.path,
                                   "text": maybe(one_of("1", "holder.hp / 2", "max(1, 2)", "x", "level >="))},
        runs=expression_range, weight=4),
   Call("logic.member_names", {}, runs=member_names),
   Call("logic.function_text", {"name": one_of("odds", "min", "max", "if", "x"), "count": INDEX,
                                "subjects": maybe(many(one_of("user", "target"), 2))}, runs=function_text),
   Call("logic.ref_catalog", {}, runs=references),
]
