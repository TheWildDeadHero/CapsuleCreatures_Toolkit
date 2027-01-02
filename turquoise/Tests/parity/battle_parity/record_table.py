"""!The edit functions of the record, its generation, the resources and the turn."""
from __future__ import annotations

import random
from typing import Any

from .arguments import (DELTA, EXPRESSION, FLAG, INDEX, NEW, TARGETS, TEXT, found, many, maybe, mixed, names,
                        number, one_of, or_none)
from .edit_table import MOVE, NAMED, SPECIES, STAT, Call, of


def role_names(project: Any) -> list[str]:
   """!The record's roles."""
   from capsule_studio.core.structure import record
   return record.role_names(project.structure)


def own_roles(project: Any) -> list[str]:
   """!The game's own roles."""
   from capsule_studio.core.structure import record
   return [r["name"] for r in record.role_rows(project.structure) if r["kind"] == "custom"]


def engine_roles(project: Any) -> list[str]:
   """!Every engine role."""
   from capsule_studio.core.structure import record
   return list(record._lay().ROLE_NAMES)


ROLE, OWN_ROLE, ENGINE_ROLE = found(role_names), found(own_roles), found(engine_roles)
RESOURCE = names("resources")
SMALL = number(-1, 40)

def budget_rows(report: Any) -> Any:
   """!A layout report as the port has it."""
   return {**{k: v for k, v in report.items() if k != "hash_changed"},
           "budgets": [dict(zip(("target", "used", "most"), b)) for b in report["budgets"]]}


RECORD = of("record",
   role_rows=({}, {"weight": 2}), layout_report=({"targets": maybe(TARGETS)}, {"shape": budget_rows}), stat_inputs={},
            role_max={"name": ROLE},
   free_engine_roles={}, stored_problem={"name": OWN_ROLE}, set_move_slots={"value": number(-1, 9)},
   set_party_size={"value": number(-1, 9)},
   add_engine_role={"name": ENGINE_ROLE, "index": maybe(INDEX), "width": maybe(SMALL), "count": maybe(SMALL)},
   add_custom_role={"name": NEW, "width": SMALL, "count": maybe(SMALL), "default": maybe(SMALL), "index": maybe(INDEX)},
   remove_role=({"name": ROLE}, {"compared": False, "weight": 2}), move_role_to={"name": ROLE, "index": INDEX},
   move_role={"name": ROLE, "delta": DELTA}, rename_role=({"old": mixed(OWN_ROLE, ROLE), "new": NEW}, {"weight": 3}),
   set_role={"name": mixed(OWN_ROLE, ROLE), "key": one_of("width", "count", "default", "x"),
             "value": mixed(SMALL, one_of(None, "a", True))},
   set_stored={"name": mixed(OWN_ROLE, ROLE), "stored": FLAG}, transfer_defaults={},
   set_transfer_default=({"stat": STAT, "value": or_none(number(-1, 40)),
                          "role": maybe(mixed(ROLE, one_of("stat_genes")))},
                         {"compared": False}))


def transfer_texts(project: Any, _given: dict[str, Any]) -> list[str]:
   """!What a transfer finds each role by."""
   from capsule_studio.core.structure import record
   return [record.transfer_text(r) for r in record.role_rows(project.structure)]


RECORD.append(Call("record.role_texts", {}, runs=transfer_texts))


def policy_rows(value: Any) -> list[dict[str, Any]]:
   """!A policy in the port's rows."""
   given, left = value
   return [{"name": k, "value": v, "is_default": k in left} for k, v in given.items()]


WAY = one_of("random_range", "constant", "derived", "x")
BOUND = mixed(number(-1, 70000), one_of("max", "last", "12", " 3 ", "x", None, True, 65535, 0, (1 << 32) - 1))


def entry_roles(project: Any) -> list[str]:
   """!Roles that generation entries may fill."""
   from capsule_studio.core.structure import progression
   return progression.role_choices(project.structure)


PROGRESSION = of("progression",
   policy=({"part": one_of("learn", "exp_policy")}, {"shape": policy_rows}),
   set_policy=({"key": one_of("learn.on_full", "learn.default_moves", "exp_policy.share", "exp_policy.receivers",
                              "exp_policy.outsider", "x"),
                "value": one_of(None, "skip", "request", "last_n_by_level", "first_n", "faced", "party", "never",
                                "owner_id",
                                "human_side", "x")}, {"compared": False}),
   compile_progress={}, generation_rows=({}, {"weight": 2,
                                              "shape": lambda rows: [{k: v for k, v in r.items() if k != "default"}
                                                                     for r in rows]}), role_choices={},
   derived_names=({}, {"shape": lambda n: {"inputs": n.inputs, "constants": sorted(n.constants),
                                           "functions": n.functions}}),
   add_entry=({"role": mixed(found(entry_roles), ROLE), "way": WAY, "index": maybe(INDEX)}, {"weight": 2}),
   remove_entry=({"index": INDEX}, {"compared": False}), move_entry_to={"index": INDEX, "to": INDEX},
   set_role=({"index": INDEX, "role": mixed(found(entry_roles), ROLE)}, {"compared": False}),
   set_way=({"index": INDEX, "way": WAY}, {"compared": False}),
   set_random=({"index": INDEX, "lo": BOUND, "hi": BOUND}, {"compared": False, "weight": 2}),
   set_order=({"index": INDEX, "order": one_of(None, "low_first", "high_first", "x")}, {"compared": False}),
   set_constant=({"index": INDEX, "value": mixed(SMALL, one_of(True, "1", None))}, {"compared": False}),
   set_derived=({"index": INDEX,
                 "expr": mixed(EXPRESSION, one_of("seed_lo % 25", "element", "level + element", "TRAIT_COUNT")),
                 "rng": maybe(one_of([0, 1], [0, "STAT_CAP"], [3], [2, 1]))}, {"compared": False, "weight": 3}),
   reset_generation={},
   preview={"index": INDEX, "element": maybe(number(0, 5)), "species": maybe(SPECIES)})

SCOPE = one_of("battler", "move", "x")
FIELD = one_of("pp", "mana", "power", "Bad", "base_b")
RESOURCES = of("resources",
   resource_rows={}, budget=({"targets": maybe(TARGETS)},
      {"shape": lambda rows: [dict(zip(("target", "battler", "most_battler", "move", "most_move"), r)) for r in rows]}),
   formula_count={}, pool_caps={}, formula_choices={},
               role_choices={"scope": one_of("battler", "move"), "current": maybe(RESOURCE)},
   add_resource=({"name": NEW, "scope": SCOPE, "label": maybe(TEXT), "stat": maybe(STAT), "base": maybe(FIELD),
                  "index": maybe(INDEX)}, {"weight": 2}),
   remove_resource=({"name": RESOURCE}, {"compared": False}), move_resource={"name": RESOURCE, "delta": DELTA},
   rename_resource=({"old": RESOURCE, "new": NEW}, {"weight": 2}), set_scope={"name": RESOURCE, "scope": SCOPE},
   set_resource=({"name": RESOURCE,
                  "key": one_of("label", "stat", "base", "max", "raises", "persist", "empty", "regen", "x"),
                  "value": mixed(TEXT, STAT, NAMED, ROLE, FIELD, number(-3, 9), one_of(None, "none", "faint", "5"))},
                 {"compared": False, "weight": 3}),
   cost_of={"move": MOVE}, cost_rows={"move": MOVE}, base_rows={"move": MOVE},
   set_cost=({"move": MOVE, "resource": RESOURCE, "amount": mixed(number(-1, 300), NAMED, one_of(None, "3", 0, 1))},
             {"compared": False, "weight": 2}),
   reset_cost={"move": MOVE})

SOURCES = ("status", "volatile", "side", "field", "weather", "passive", "item")
FORMAT = names("formats")


def shuffled(rng: random.Random, _project: Any) -> Any:
   """!An order of the hooks' sources, sometimes not complete."""
   order = rng.sample(SOURCES, len(SOURCES))
   return None if rng.random() < 0.2 else order[:rng.choice((7, 7, 7, 3))]


TURN = of("turn",
   turn_value=({}, {"shape": lambda v: [v[0], sorted(v[1])]}),
   set_bracket=({"name": one_of("run", "switch", "item", "move", "x"),
                 "value": mixed(number(-70, 70), one_of(None, "priority", True))}, {"compared": False}),
   set_choice=({"key": one_of("tie", "switching.send_out", "switching.switch_in", "x"),
                "value": one_of(None, "position", "random_byte", "foes_first", "speed", "send_out", "x")},
               {"compared": False}),
   set_effect_order=({"order": shuffled}, {"compared": False}),
          move_source={"name": one_of(*SOURCES, "x"), "delta": DELTA},
   phase_rows=({}, {"shape": lambda rows: [{**r, "run": r["run"] if isinstance(r["run"], str) else None}
                                           for r in rows]}),
          add_phase={"run": one_of("weather", "battlers", "regen", "delayed", "x"), "index": maybe(INDEX)},
   remove_phase=({"index": INDEX}, {"compared": False}), move_phase_to={"index": INDEX, "to": INDEX},
   set_phase_sources=({"index": INDEX, "names": or_none(many(one_of(*SOURCES)))}, {"compared": False}),
   set_phase_each=({"index": INDEX, "each": one_of(None, "once", "battler", "x")}, {"compared": False}),
   reset={"key": one_of("turn", "tie", "brackets", "end_of_turn", "effect_order", "switching", "x")},
   format_rows={}, add_format={"name": NEW, "copy_of": maybe(FORMAT), "index": maybe(INDEX)},
   remove_format=({"name": FORMAT}, {"compared": False}),
   set_sides=({"name": FORMAT, "counts": many(number(0, 3), 4)}, {"compared": False}),
   set_place=({"name": FORMAT, "what": one_of("layout", "stands"), "index": INDEX, "x": number(-1, 260),
               "y": number(0, 255)},
              {"compared": False}),
   clear_stands={"name": FORMAT},
   set_format_field=({"name": FORMAT, "key": one_of("range", "party_max", "on_target_fainted", "x"),
                      "value": mixed(number(-1, 9), one_of(None, "all", "adjacent", "redirect", "fail", "x"))},
                     {"compared": False}))


def phase_note(_project: Any, given: dict[str, Any]) -> str:
   """!What a phase of a turn's end runs."""
   from capsule_studio.core.structure import turn
   return turn.phase_note(given["run"])


TURN.append(Call("turn.phase_note", {"run": one_of("weather", "battlers", "delayed", "regen", "x")}, runs=phase_note))
