"""!The edit functions of species fields, changes of species, training, recruiting, pockets and storage."""
from __future__ import annotations

from typing import Any

from .arguments import (DELTA, FLAG, INDEX, NEW, TARGETS, TEXT, fitting, found, many, maybe, mixed, names,
                        number, one_of, or_none)
from .edit_table import ITEM, MESSAGE, NAMED, POINT, SPECIES, STAT, STATUS, Call, of
from .record_table import ROLE

FIELD = names("species_fields")
SMALL = number(-1, 40)
WORDS = many(one_of("red", "blue", "green", "red", "Bad", "", "level"), 4)


def field_values(project: Any) -> list[str]:
   """!The names of the species fields' values."""
   from capsule_studio.core.structure import species_fields
   return [v for f in species_fields.fields(project.structure) for v in f.get("values") or [] if isinstance(v, str)]


FIELD_VALUE = found(field_values)
SPECIES_FIELDS = of("species_fields",
   is_stated={}, field_names={}, users={"name": FIELD}, readers={"name": FIELD}, field_rows=({}, {"weight": 2}),
   values_of={"species": SPECIES}, compile_check=({}, {"shape": lambda v: v[1]}),
   add_field=({"name": NEW, "width": mixed(number(1, 16), number(-1, 40)), "default": maybe(SMALL),
               "index": maybe(INDEX)}, {"weight": 4}),
   remove_field={"name": FIELD}, rename_field=({"old": FIELD, "new": NEW}, {"compared": False}),
   move_field={"name": FIELD, "delta": DELTA},
   set_field={"name": FIELD, "key": one_of("width", "default", "x"), "value": or_none(SMALL)},
   set_value=({"species": SPECIES, "name": FIELD, "value": mixed(or_none(SMALL), FIELD_VALUE)}, {"weight": 2}),
   set_values=({"name": FIELD, "values": WORDS}, {"weight": 2}),
   rename_value=({"name": FIELD, "old": mixed(FIELD_VALUE, one_of("red")), "new": NEW}, {"compared": False}))


def contexts(project: Any) -> list[str]:
   """!The names of the values changes read besides the record."""
   from capsule_studio.core.structure import transformation
   return transformation.context_names(project.structure)


CONTEXT = found(contexts)
RANGE = one_of([0, 3], [0, 100], [5, 1], [-5, 5])
TRIGGERS = many(one_of("level_up", "trade", "after_battle", "script", "item_use", "x"))
TRANSFORMATION = of("transformation",
   transformation={}, compile_check=({}, {"shape": lambda v: v[1]}), context_rows={}, context_names={},
                    form_role_choices={},
   training={}, stat_cap_max={}, gain_formulas={}, training_points={}, rule_rows={},
   set_transformation=(fitting("field", "value", {
      "cancel": or_none(TRIGGERS), "blocked": one_of(None, "", "level > 5", "level >", "trigger == trade", 5),
      "learn": or_none(mixed(FLAG, SMALL)),
      "form_role": or_none(ROLE), "x": SMALL}), {"compared": False, "weight": 3}),
   add_context=({"name": NEW, "values": maybe(WORDS), "rng": maybe(RANGE),
                 "default": maybe(mixed(SMALL, one_of("red")))}, {"weight": 3}),
   remove_context={"name": CONTEXT},
   set_context=({"name": CONTEXT,
                 **fitting("field", "value", {"name": NEW, "values": or_none(WORDS), "range": or_none(RANGE),
                                                              "default": mixed(SMALL, one_of(None, "red", "clock"))})},
                {"compared": False, "weight": 3}),
   enable_training=({"gain": NAMED}, {"weight": 3}), disable_training=({}, {"compared": False}),
   set_training=({"field": one_of("gain", "stat_cap", "total_cap", "point", "x"),
                  "value": mixed(NAMED, POINT, number(-1, 600), one_of(None, True))},
                 {"compared": False, "weight": 2}),
   context_order_warning={"name": CONTEXT, "values": WORDS},
   set_yield_field=({"stat": STAT, "field": or_none(FIELD)}, {"weight": 2}))

def moments(project: Any) -> list[str]:
   """!The moments of recruiting with a message."""
   from capsule_studio.core.structure import recruit
   return recruit.moments()


def section_words(_project: Any) -> list[str]:
   """!What a recruited creature may keep, and why recruiting is refused."""
   from capsule_studio.core.structure import recruit
   return recruit.keeps() + recruit.refusals() + recruit.owned_choices()


MOMENT = one_of("thrown", "check", "caught", "broke_free", "refused", "x")
RECRUIT_LABELS = ("sure", "chance", "out_of", "checks", "per_check", "all_checks")
RECRUIT = of("recruit",
   is_stated={}, given={}, status_names={}, rate_choices={}, role_choices={}, message_choices={}, section={},
   has_pipeline=({}, {"takes_project": True}), enable=({"checks": maybe(number(-1, 9))}, {"weight": 4}),
             disable=({}, {"compared": False}),
   set_field=(fitting("field", "value",
                      {"checks": mixed(number(-1, 10), one_of(None, "a")), "species_rate": or_none(FIELD),
                       "item_role": or_none(ROLE),
                                         "owned": or_none(found(section_words)), "x": SMALL}),
              {"compared": False, "weight": 4}),
   set_status_bonus={"status": mixed(STATUS, one_of("none")), "value": or_none(number(-5, 300))},
   set_keep={"kept": many(one_of("hp", "status", "item", "moves", "x"))},
   set_refusal_consumes={"refused": many(one_of("owned", "full", "blocked", "x"))},
   set_message=({"moment": MOMENT, "key": or_none(MESSAGE)}, {"weight": 2}), set_break_free={"keys": many(MESSAGE)},
   add_pipeline=({}, {"ruleset": True, "weight": 3}),
   odds=({"inputs": maybe(one_of({}, {"target_hp": 3}, {"recruit_rate": 200, "bonus": 20}, {"x": 1}))},
         {"takes_project": True, "weight": 2}),
   species_rate=({"species": SPECIES}, {"takes_project": True}),
             recruit_bonus=({"item": ITEM}, {"takes_project": True}),
   recruit_rate=({"item": ITEM}, {"takes_project": True}), recruit_items=({}, {"takes_project": True}),
   set_recruit_logic=({"item": ITEM, "bonus": number(-1, 300), "rate": maybe(number(-300, 300))},
                      {"takes_project": True, "weight": 2}))


for call in RECRUIT:
   if call.name == "recruit.set_message":
      call.arguments["moment"] = found(moments)
   if call.name in ("recruit.set_keep", "recruit.set_refusal_consumes"):
      key = next(iter(call.arguments))
      call.arguments[key] = many(found(section_words))

POCKET = names("pockets")
POCKETS = of("pockets",
   max_pockets=({"targets": maybe(TARGETS)}, {"runs": lambda _p, g: _pockets().max_pockets(**g)}),
   max_slots=({"targets": maybe(TARGETS)}, {"runs": lambda _p, g: _pockets().max_slots(**g)}), is_stated={},
             pocket_names={}, users={"name": POCKET},
   rows=({}, {"weight": 2}), slot_count={}, compile_check=({"targets": maybe(TARGETS)}, {"shape": lambda v: v[1]}),
   add_pocket=({"name": NEW, "label": maybe(TEXT), "capacity": maybe(number(-1, 300)), "index": maybe(INDEX)},
               {"weight": 3}),
   remove_pocket={"name": POCKET}, rename_pocket={"old": POCKET, "new": NEW},
             move_pocket={"name": POCKET, "delta": DELTA},
   set_field=({"name": POCKET, "field": one_of("label", "capacity", "quantity_max", "sort", "x"),
               "value": mixed(TEXT, number(-1, 300), one_of(None, "manual", "name", "id", "index"))},
              {"compared": False, "weight": 2}),
   move_items={"old": POCKET, "new": or_none(POCKET)}, budget={"targets": maybe(TARGETS)})


def _pockets() -> Any:
   """!The pockets' module."""
   from capsule_studio.core.structure import pockets
   return pockets


STORAGE = of("storage",
   is_stated={}, section={}, box_names={}, rows={}, slot_count={}, budget={"targets": maybe(TARGETS)},
   enable=({"count": maybe(number(-1, 40)), "size": maybe(number(-1, 60))}, {"weight": 3}),
             disable=({}, {"compared": False}),
   set_field=({"field": one_of("box_count", "box_size", "x"), "value": mixed(number(-1, 40), one_of(None, "a"))},
              {"compared": False, "weight": 2}),
   set_names=({"names": mixed(one_of("Box {n}", "Box", "", "{n}{n}", "A very long name for a box {n}"),
                              many(TEXT, 9))}, {"weight": 2}),
   rename_box=({"index": INDEX, "name": TEXT}, {"weight": 2}))
CALLS = [*SPECIES_FIELDS, *TRANSFORMATION, *RECRUIT, *POCKETS, *STORAGE]
