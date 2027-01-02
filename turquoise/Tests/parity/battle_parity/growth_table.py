"""!Transformations, forms, passive slots, AI profiles and the bench's scenarios, with their arguments."""
from __future__ import annotations

from typing import Any

from .arguments import (DELTA, FLAG, INDEX, NEW, TARGETS, TEXT, anything, fitting, found, many, maybe, mixed, names,
                        number, one_of,
                        or_none)
from .content_table import core
from .edit_table import of

SPECIES, ITEM, PASSIVE = names("species"), names("items"), names("passives")
TYPE, PARTY = names("types"), names("parties")
WHEN = one_of("level >= 16", "level >", "", " level > 2 ", "item == item.x", "hp > 0", "level > 5 && trigger == 1",
              "0", "nothing > 1",
              "bond > 3")
TRIGGERS = ("level", "use", "trade", "battle", "end", "x")


def triggers(rng: Any, project: Any) -> Any:
   """!Some triggers of the engine, now and then a wrong one."""
   from capsule_studio.core import species_growth
   return [rng.choice(species_growth.triggers() + ["x"] * (rng.random() < 0.1)) for _ in range(rng.randint(0, 2))]


def trigger(rng: Any, project: Any) -> Any:
   """!A trigger, now and then a wrong one."""
   from capsule_studio.core import species_growth
   return "x" if rng.random() < 0.05 else rng.choice(species_growth.triggers())


FORM = found(lambda p: [f["name"] for s in p.battle.data.get("species") or [] if isinstance(s, dict)
                        and isinstance(s.get("forms"), list)
                        for f in s["forms"] if isinstance(f, dict) and isinstance(f.get("name"), str)])


def grown(key: str) -> Any:
   """!A species, mostly one that has transformations or forms."""
   def make(rng: Any, project: Any) -> Any:
      """!Draws one."""
      some = [s["name"] for s in project.battle.data.get("species") or [] if isinstance(s, dict) and s.get(key)
              and isinstance(s.get("name"), str)]
      return rng.choice(some) if some and rng.random() < 0.7 else SPECIES(rng, project)
   return make


def of_species() -> dict[str, Any]:
   """!A species that has forms and one of them."""
   drawn: list[Any] = []

   def species(rng: Any, project: Any) -> Any:
      """!Draws the species."""
      drawn[:] = [grown("forms")(rng, project)]
      return drawn[0]

   def form(rng: Any, project: Any) -> Any:
      """!Draws one of its forms."""
      forms = [f["name"] for s in project.battle.data.get("species") or [] if isinstance(s, dict)
               and s.get("name") == drawn[0]
               and isinstance(s.get("forms"), list) for f in s["forms"] if isinstance(f, dict)
               and isinstance(f.get("name"), str)]
      return rng.choice(forms) if forms and rng.random() > 0.05 else "Nothing"
   return {"species": species, "name": form}


def roles(rng: Any, project: Any) -> dict[str, Any]:
   """!Values of the record's roles."""
   return {k: v for k, v in (("level", rng.randint(1, 60)), ("bond", rng.randint(0, 200))) if rng.random() < 0.7}


def context(rng: Any, project: Any) -> dict[str, Any]:
   """!The structure's own values."""
   section = project.structure.data.get("transformation")
   given = section.get("context") if isinstance(section, dict) else None
   given = given if isinstance(given, list) else []
   return {c["name"]: rng.choice((0, 1, "x", *[v for v in c.get("values") or [] if isinstance(v, str)] * 2))
           for c in given
           if isinstance(c, dict) and isinstance(c.get("name"), str) and rng.random() < 0.6}


STAT = names("stats")
PASSIVES = many(mixed(PASSIVE, one_of(None)))
TYPES = many(TYPE, 2)
BASE = one_of([1, 2, 3], [10] * 6, [10] * 5, 5)
GROWTH = core("species_growth",
   triggers=({}, {"runs": lambda p, g: _growth().triggers()}),
              base_form=({}, {"runs": lambda p, g: _growth().base_form()}), form_names={},
              transforms={"species": grown("transforms")}, forms={"species": grown("forms")},
   form=({**of_species()}, {}), yields={"species": SPECIES}, form_users={"name": FORM},
              form_removal_warning={**of_species()},
   preview=({"species": mixed(grown("transforms"), grown("forms")), "roles": roles, "trigger": trigger,
             "item": maybe(ITEM), "context": maybe(context)},
            {"weight": 6, "shape": lambda v: {k: v[k] for k in ("text", "rules")}}),
   training_preview=({"foe": SPECIES, "level": number(0, 101), "training": maybe(one_of([0] * 6, [3] * 5, [250] * 6))},
                     {"weight": 2}),
   add_transform=({"species": SPECIES, "into": SPECIES, "when": WHEN, "on": or_none(triggers), "takes_item": FLAG,
                   "also": or_none(SPECIES),
                   "index": maybe(INDEX)}, {"weight": 5}),
   remove_transform={"species": grown("transforms"), "index": INDEX},
   move_transform={"species": grown("transforms"), "index": INDEX, "delta": DELTA},
   set_transform=({"species": grown("transforms"), "index": number(0, 1), **fitting("field", "value", {
      "into": SPECIES, "when": WHEN, "on": or_none(triggers), "takes_item": FLAG, "also": or_none(SPECIES),
      "x": TEXT})}, {"weight": 4}),
   add_form=({"species": SPECIES, "name": mixed(NEW, one_of("base", "Base", "Frost")), "when": or_none(WHEN),
              "on": or_none(triggers),
              "overrides": maybe(one_of({"types": ["Fire"]}, {"base": [1, 2]}, {"x": 1}, {"passives": []}))},
             {"weight": 5}),
   remove_form={**of_species()},
              rename_form=(lambda f: ({"species": f["species"], "old": f["name"], "new": NEW},
                                      {"weight": 3}))(of_species()),
   set_form=({**of_species(), **fitting("field", "value",
                                        {"types": or_none(TYPES), "base": or_none(BASE), "passives": or_none(PASSIVES),
                                                           "when": or_none(WHEN), "on": or_none(triggers),
                                         "front": or_none(TEXT), "x": TEXT})},
             {"weight": 4}),
   set_yield=({"species": SPECIES, "stat": STAT, "value": or_none(number(-1, 5))}, {"weight": 2}))

SLOT = found(lambda p: __import__("capsule_studio.core.structure.passive_slots",
                                  fromlist=["x"]).slot_names(p.structure))
SLOTS = of("passive_slots",
   slot_names={}, slot_count={},
           max_slots=({"targets": TARGETS}, {"runs": lambda p, g: _slots().max_slots(g["targets"])}), selector_max={},
           slot_rows=({}, {"weight": 2}),
   users={"name": SLOT}, budget_text={}, saved_records_warning={"name": SLOT, "delta": or_none(DELTA)},
   add_slot=({"name": mixed(NEW, one_of("hidden", "third")), "rolled": FLAG, "index": maybe(INDEX)}, {"weight": 4}),
           remove_slot=({"name": SLOT}, {"weight": 2}),
   rename_slot=({"old": SLOT, "new": NEW}, {"weight": 2}), move_slot=({"name": SLOT, "delta": DELTA}, {"weight": 2}),
           set_rolled={"name": SLOT, "rolled": FLAG})


def _slots() -> Any:
   """!The Python core's module of the passive slots."""
   from capsule_studio.core.structure import passive_slots
   return passive_slots


PROFILE = found(lambda p: __import__("capsule_studio.core.ai", fromlist=["x"]).profile_names(p.battle))
WHICH = one_of("rules", "rules", "switching", "items")
KINDS = {"rules": ("noise", "damage", "avoid_useless", "status", "status_move", "save_resources", "pipeline", "hook",
                   "x"),
         "switching": ("below", "hook", "x"), "items": ("below_hp", "hook", "x")}
ARGS = ("max", "weight", "ko_bonus", "score", "whole_pool", "veto_below", "percent", "margin")
NUMBER = mixed(number(-3, 300), one_of(-40000, 32767, 0))


def arguments(rng: Any, project: Any) -> Any:
   """!Numbers of a rule."""
   return {rng.choice(ARGS): rng.randint(-2, 120)} if rng.random() < 0.6 else {}


AI = core("ai",
   profile_names={}, default_name={}, flag_parties={}, users={"name": PROFILE}, item_choices={},
   hook_entry=({}, {"runs": lambda p,
                    g: (lambda h: {"name": h["name"], "binds": h["binds"],
                                   "results": len(h["results"])})(_ai().hook_entry())}),
   rule_kinds=({"which": WHICH}, {"runs": lambda p, g: _ai().rule_kinds(g["which"])}),
   rule_args=(fitting("which", "rule", {k: one_of(*v) for k, v in KINDS.items()}), {
      "runs": lambda p, g: [[k, *v] for k, v in _ai().rule_args(g["which"], g["rule"]).items()]}),
   rule_rows=({"name": PROFILE, "which": WHICH}, {"weight": 3}),
   add_profile=({"name": NEW, "like": or_none(PROFILE), "at": maybe(INDEX)}, {"weight": 3}),
          remove_profile={"name": PROFILE},
   rename_profile=({"old": PROFILE, "new": NEW}, {"weight": 2}), move_profile={"name": PROFILE, "delta": DELTA},
          set_default={"name": PROFILE},
   add_rule=({"name": PROFILE, **fitting("which", "rule", {k: one_of(*v) for k, v in KINDS.items()}),
              "at": maybe(INDEX), "args": maybe(arguments),
              "item": maybe(ITEM)}, {"weight": 6}),
   remove_rule={"name": PROFILE, "index": INDEX, "which": WHICH},
          move_rule={"name": PROFILE, "index": INDEX, "delta": DELTA, "which": WHICH},
   set_rule_arg=({"name": PROFILE, "index": number(0, 3), "arg": one_of(*ARGS), "value": or_none(NUMBER),
                  "which": WHICH}, {"weight": 5}),
   set_rule_item=({"name": PROFILE, "index": number(0, 2), "item": ITEM}, {"weight": 2}),
          migrate_flags=({}, {"weight": 2}))


def _ai() -> Any:
   """!The Python core's module of the AI profiles."""
   from capsule_studio.core import ai
   return ai


def _growth() -> Any:
   """!The Python core's module of the transformations."""
   from capsule_studio.core import species_growth
   return species_growth


CONTEXT_LISTS = ("encounter_methods", "map_kinds", "battle_kinds", "times_of_day")


def context_names(rng: Any, project: Any) -> dict[str, Any]:
   """!A changed list of the battle's own words: one of them renamed, moved, added or gone."""
   from capsule_studio.core.structure import battle_context
   now = battle_context.names(project.structure, rng.choice(CONTEXT_LISTS))
   change = rng.randrange(4)
   if now and change < 2:
      now[rng.randrange(len(now))] = rng.choice(("fresh", "rod", "a b", now[0]))
   elif now and change == 2:
      now.pop(rng.randrange(len(now)))
   return now if change < 3 else [*now, "fresh"]


CONTEXT_LIST = one_of(*CONTEXT_LISTS, *CONTEXT_LISTS, "x")
CONTEXT_NAME = found(lambda p: [n for k in CONTEXT_LISTS for n in _context().names(p.structure, k)])
WORLD = one_of({}, {"encounter_methods": [{"name": "grass"}, {"name": "rod"}, 3], "map_kinds": ["town", "cave", 1]},
               {"map_kinds": ["town"]}, {"encounter_methods": "x"})
CONTEXT = of("battle_context",
   names={"key": one_of(*CONTEXT_LISTS)}, is_given={"key": one_of(*CONTEXT_LISTS)},
             uses=({"key": CONTEXT_LIST, "name": CONTEXT_NAME}, {"weight": 2}),
   set_names=({"key": CONTEXT_LIST, "values": or_none(context_names)}, {"weight": 6}),
   rename=({"key": one_of(*CONTEXT_LISTS), "old": CONTEXT_NAME, "new": NEW}, {"weight": 4}),
             from_world={"world": WORLD}, check_world={"world": WORLD})


def _context() -> Any:
   """!The Python core's module of the battle's own words."""
   from capsule_studio.core.structure import battle_context
   return battle_context


CALLS = [*CONTEXT, *GROWTH, *SLOTS, *AI]
