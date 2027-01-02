"""!The edit functions compared, with their arguments."""
from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field
from typing import Any

from .arguments import (DELTA, EXPRESSION, FLAG, INDEX, NEW, TARGETS, TEXT, Maker, anything, found, many, maybe, mixed,
                        names,
                        number, one_of, or_none)

## Modules whose functions take the ruleset's document.
RULESET_MODULES = ("pipelines",)


@dataclass
class Call:
   """!One function of the editor's core."""
   ## "module.function", as the port's program knows it.
   name: str
   arguments: dict[str, Maker]
   ## The module's own path where the name's first part is shorter.
   module: str = ""
   ## Whether results are compared, not only refusals and files.
   compared: bool = True
   ## Puts a result into the port's shape.
   shape: Callable[[Any], Any] | None = None
   ## Arguments given by place.
   positional: tuple[str, ...] = ()
   takes_project: bool = False
   ## Whether it is a member of the project.
   is_method: bool = False
   ruleset: bool = False
   ## Counts this often.
   weight: int = 1
   ## Runs it in the Python core where that is more than one call.
   runs: Callable[[Any, dict[str, Any]], Any] | None = None
   names: list[str] = field(default_factory=list)


def whole_place(place: tuple[int, ...]) -> tuple[int, ...]:
   """!A place on the screen. Damaged data can hold half of one, which the Python core hands on and stops at later.
   @param place  what the Python core gives
   @return the same
   @throws ValueError when it is not two numbers
   """
   if len(place) != 2:
      raise ValueError("half a place")
   return place


def of(module: str, **calls: Any) -> list[Call]:
   """!Several functions of one structure module.
   @param module  the module's name
   @param calls   each function's arguments, or (arguments, members of Call)
   @return the calls
   """
   made = []
   for name, given in calls.items():
      arguments, more = given if isinstance(given, tuple) else (given, {})
      made.append(Call(f"{module}.{name}", arguments, module=f"structure.{module}", **more))
   return made


def fields(*wanted: str) -> Callable[[Any], Any]:
   """!Keeps some members of each row.
   @param wanted  "name", or "name=port's name"
   @return what puts rows into that shape
   """
   pairs = [w.split("=") for w in wanted]
   return lambda rows: [{p[-1]: r[p[0]] for p in pairs} for r in rows]


KINDS = ("types", "categories", "moves", "species", "passives", "items", "statuses", "weathers", "parties",
         "presenters",
         "traits", "volatiles", "side_conditions", "field_conditions", "formats")
KIND = one_of(*KINDS, "nothing")
STAT, TYPE, MOVE, SPECIES = names("stats"), names("types"), names("moves"), names("species")
CATEGORY, ITEM, PASSIVE = names("categories"), names("items"), names("passives")
TRAIT, STATUS = names("traits"), names("statuses")
TIER = found(lambda p: [t.get("name") for t in ((p.structure.data.get("type_chart") or {}).get("tiers") or [])
                        if isinstance(t, dict) and isinstance(t.get("name"), str)])


def stage_names(project: Any) -> list[str]:
   """!The stages' names."""
   from capsule_studio.core.structure import stages
   return [n for n in stages.stage_names(project.structure) if isinstance(n, str)]


STAGE = found(stage_names)
FORMULA = found(lambda p: [k for s in ("formulas", "stat_formulas") for k in (p.ruleset.data.get(s) or {})])
NAMED = found(lambda p: [k for k,
                         f in (p.ruleset.data.get("formulas") or {}).items() if isinstance(f, dict) and "args" in f])
STAT_FORMULA = found(lambda p: list(p.ruleset.data.get("stat_formulas") or {}))
POINT = found(lambda p: list(p.ruleset.data.get("points") or {}))
MESSAGE = found(lambda p: list(p.battle.data.get("messages") or {}))
VALUE = mixed(anything, TEXT, number(-3, 300), one_of(None))
ANY_NAME = mixed(STAT, TYPE, MOVE, SPECIES, CATEGORY, ITEM, PASSIVE, STATUS)


def kind_and_name(*more: str) -> dict[str, Maker]:
   """!A kind and a name that fits it: the name's generator looks at the kind drawn before it."""
   drawn: list[str] = []

   def kind(rng: Any, project: Any) -> str:
      """!Draws a kind."""
      drawn[:] = [rng.choice(KINDS)]
      return drawn[0]

   def name(rng: Any, project: Any) -> Any:
      """!Draws a name of it."""
      return names(drawn[0])(rng, project)
   return {"kind": kind, more[0] if more else "name": name}


BATTLE = [
   Call("battle.names", {"kind": KIND}, is_method=True),
   Call("battle.unique_name", {"kind": KIND, "base": mixed(NEW, ANY_NAME)}),
   Call("battle.add_entry", {"kind": KIND, "name": NEW, "unique": maybe(FLAG)}),
   Call("battle.add_entry", {**kind_and_name("copy_of"), "name": NEW, "unique": maybe(FLAG)}),
   Call("battle.references", kind_and_name(), shape=sorted),
   Call("battle.rename_entry", {**kind_and_name("old"), "new": NEW}, weight=3),
   Call("battle.remove_entry", kind_and_name()),
   Call("battle.move_entry", {**kind_and_name(), "delta": DELTA}),
   Call("battle.set_field", {**kind_and_name(),
                             "key": one_of("type", "power", "label", "category", "name", "pct", "text"),
                             "value": VALUE, "keep_null": maybe(FLAG)}, compared=False),
   Call("battle.learn", {"species": SPECIES, "level": number(0, 110), "move": MOVE}),
   Call("battle.teachable", {"species": SPECIES}),
   Call("battle.set_teachable", {"species": SPECIES, "move": MOVE, "on": FLAG}),
   Call("battle.forget", {"species": SPECIES, "move": MOVE, "level": maybe(number(1, 20))}),
   Call("battle.party_add", {"party": names("parties"), "species": SPECIES, "level": number(0, 110)}),
   Call("battle.party_remove", {"party": names("parties"), "index": INDEX}),
   Call("battle.presenter_attach", {"party": names("parties"), "presenter": names("presenters")}, compared=False),
   Call("battle.presenter_detach", {"party": names("parties"), "presenter": names("presenters")}, compared=False),
   Call("battle.plural_rule", {}),
   Call("battle.set_plural_rule", {"rule": one_of(None, "s", "none", "x", "e")}, compared=False),
   Call("battle.set_term", {"concept": one_of("move", "moves", "species", "stat", "x", "item"), "one": or_none(TEXT),
                            "many": maybe(or_none(TEXT))}, compared=False),
   Call("battle.term", {"concept": one_of("move", "species", "stat", "x", "item"), "many": maybe(FLAG)}),
   Call("battle.kind_label", {"kind": KIND, "many": maybe(FLAG)}),
   Call("battle.intro", {"party": names("parties"), "format_name": maybe(names("formats")),
                         "side": maybe(number(0, 2))}, shape=whole_place),
   Call("battle.stand", {"format_name": maybe(names("formats")), "side": maybe(number(0, 2))}, shape=whole_place),
   Call("battle.stats", {"species": SPECIES, "level": number(0, 110), "trait": maybe(TRAIT)}, is_method=True),
   Call("battle.formula_slots", {}, is_method=True),
   Call("battle.ruleset_report", {}, is_method=True,
        shape=lambda r: [[dict(zip(("slot", "bounds", "range", "clamp_active", "expr"), row)) for row in r[0]], r[1]]),
   Call("battle.formula_inputs", {"slot": FORMULA}, is_method=True),
   Call("battle.set_formula", {"slot": mixed(FORMULA, NEW), "expr": maybe(EXPRESSION), "lo": maybe(number(-5, 300)),
                               "hi": maybe(number(-5, 300)), "args": maybe(many(one_of("level", "n", "b a", "x.y")))},
        ruleset=True, compared=False),
   Call("battle.formula_users", {"name": mixed(NAMED, FORMULA)}, ruleset=True),
   Call("battle.remove_formula", {"name": NAMED}, ruleset=True, compared=False),
]

CHART = of("chart",
   message_keys={}, tier_names={}, default_tier={}, types_per_species={}, tier_uses={"name": TIER}, grid={},
   matchup={"attacker": TYPE, "defender": TYPE},
   add_tier={"name": NEW, "q8": maybe(number(-1, 600)), "decisive": maybe(one_of("zero", "ko", "x")),
             "message": maybe(MESSAGE),
             "index": maybe(INDEX)},
   remove_tier={"name": TIER, "replace": maybe(TIER)}, rename_tier={"old": TIER, "new": NEW},
   move_tier={"name": TIER, "delta": DELTA},
   set_tier=({"name": TIER, "key": one_of("q8", "decisive", "message", "shade", "x"), "value":
              mixed(VALUE, one_of("zero", "ko", "#112233", "#12", 128, 512), MESSAGE)}, {"compared": False}),
   set_option=({"key": one_of("combine", "default", "above", "below", "types_per_species", "added_types", "x"),
                "value": mixed(VALUE, one_of("multiply", "exponent", "sequential", 1, 2, 3), TIER, MESSAGE)},
               {"compared": False}),
   set_matchup=({"attacker": TYPE, "defender": TYPE, "tier": mixed(TIER, one_of(None))}, {"compared": False}),
   step_tier={"attacker": TYPE, "defender": TYPE, "delta": DELTA}, migrate={})

CATEGORIES = of("categories",
   damage_stats={}, mode={}, damaging_categories={}, check_by_type={}, check_hit={},
   set_mode={"wanted": one_of("type", "move"), "default": maybe(CATEGORY)},
   set_type_category={"type_name": TYPE, "category": CATEGORY}, set_hit={"on": FLAG, "default": maybe(CATEGORY)},
   set_hit_category=({"type_name": TYPE, "category": CATEGORY}, {"compared": False}),
   add_category={"name": NEW, "offense": maybe(STAT), "defense": maybe(STAT), "index": maybe(INDEX)},
   set_damage=({"name": CATEGORY, "offense": or_none(STAT), "defense": or_none(STAT)}, {"compared": False}),
   rename_category={"old": CATEGORY, "new": NEW}, remove_category=({"name": CATEGORY}, {"compared": False}),
   move_category={"name": CATEGORY, "delta": DELTA})

STATS = of("stats",
   stat_list=({}, {"shape": fields("index", "name", "label", "formula", "pool", "order", "odds", "stage", "trait",
                                   "transfer")}),
   limit_problems={"targets": maybe(TARGETS)}, stat_references=({"name": STAT}, {"shape": sorted}),
   add_stat={"name": NEW, "label": maybe(TEXT), "formula": maybe(STAT_FORMULA), "index": maybe(INDEX),
             "base": maybe(number(0, 90)),
             "pool": maybe(FLAG), "stage": maybe(FLAG), "trait": maybe(FLAG), "odds": maybe(FLAG),
             "order": maybe(FLAG)},
   remove_stat=({"name": STAT}, {"compared": False}), move_stat={"name": STAT, "delta": DELTA},
   rename_stat={"old": STAT, "new": NEW},
   set_stat=({"name": STAT, "key": one_of("label", "formula", "pool", "order", "odds", "stage", "trait", "transfer",
                                          "short", "x"),
              "value": mixed(FLAG, STAT_FORMULA, NEW, one_of(None))}, {"compared": False}))

STAGES = of("stages",
   stage_names={}, crit_max={}, formula_choices=({}, {"takes_project": True}),
   stage_list=({}, {"shape": fields("index", "name", "named", "kind", "stat", "label", "labelled", "range", "mode",
                                    "table",
                                    "formula")}),
   add_stage={"kind": one_of("stat", "accuracy", "evasion", "crit", "x"), "name": maybe(NEW), "stat": maybe(STAT),
              "rng": maybe(many(number(-7, 7), 2)), "index": maybe(INDEX), "label": maybe(TEXT)},
   remove_stage=({"name": STAGE}, {"compared": False}), move_stage={"name": STAGE, "delta": DELTA},
   rename_stage={"old": STAGE, "new": NEW},
   set_stage=({"name": STAGE, "key": one_of("label", "stat", "range", "table", "formula", "x"),
               "value": mixed(VALUE, STAT, NAMED, one_of([-6, 6], [0, 4], [-20, 1], [-1, 1]))}, {"compared": False}),
   set_mode=({"name": STAGE, "mode": one_of("table", "formula", "none"), "formula": maybe(FORMULA)},
             {"compared": False}),
   set_entry=({"name": STAGE, "stage": number(-7, 7), "value": mixed(VALUE, one_of("3/2", [2, 3], "0/1", "1/8"))},
              {"compared": False}),
   stat_stage_users={"stat": STAT},
   preview=({"name": STAGE, "value": maybe(number(0, 700))},
            {"takes_project": True, "shape": lambda rows: [dict(zip(("value", "how", "result"), r)) for r in rows]}))

PIPELINE = one_of("damage", "speed", "accuracy", "crit", "effect_odds", "self_hit", "combine_odds", "ai_score", "x")
STEP = one_of({"let": "a", "expr": "1"}, {"point": "power", "on": "power"}, {"roll": "r", "span": "16"}, {},
              {"let": "a", "roll": "b"},
              {"let": "damage", "expr": "damage + 1", "range": [0, 999]})
SOURCE = one_of("user.passive", "user.item", "target.passive", "weather", "move", "passive", "status", "x",
                "user.status")
RANGE = one_of([0, 65535], [1, "STAT_CAP"], [0], None, "x", [True, 1], [5, 1], [1.5, 2])
STEPS_ROW = ("index", "kind", "var=variable", "text", "bounds", "analysed", "range", "clamp_active")



def remove_point(project: Any, given: dict[str, Any]) -> None:
   """!Removes a point as the page does: the battle data's handlers are asked too.
   @param project  the open project
   @param given    the arguments
   @return None
   """
   from capsule_studio.core import pipelines
   pipelines.remove_point(project.ruleset, given["name"], project.battle)


PIPELINES = [Call(f"pipelines.{name}", arguments, **more) for name, arguments, more in (
   ("is_engine_default", {"name": PIPELINE}, {}), ("shown_steps", {"name": PIPELINE}, {}), ("reset_pipeline",
                                                                                            {"name": PIPELINE}, {}),
   ("pipeline_inputs", {"name": PIPELINE}, {"positional": ("name",), "is_method": False, "shape": None}),
   ("add_step", {"pipeline": PIPELINE, "step": STEP, "index": maybe(INDEX)}, {}),
   ("remove_step", {"pipeline": PIPELINE, "index": INDEX}, {}),
   ("move_step", {"pipeline": PIPELINE, "index": INDEX, "delta": DELTA}, {}),
   ("set_step", {"pipeline": PIPELINE, "index": INDEX,
                 "key": one_of("let", "expr", "range", "point", "on", "roll", "span", "x"),
                 "value": mixed(RANGE, EXPRESSION, VALUE)}, {"compared": False}),
   ("point_names", {}, {}), ("add_point", {"name": NEW, "holder": maybe(one_of("user", "target", "self", "x")),
                                          "sources": maybe(many(SOURCE)), "rng": maybe(RANGE)}, {"compared": False}),
   ("remove_point", {"name": POINT}, {"compared": False, "runs": remove_point}),
   ("set_point", {"name": POINT, "key": one_of("holder", "sources", "range", "x"),
                  "value": mixed(RANGE, many(SOURCE), one_of("user", "target"))}, {"compared": False}),
   ("add_source", {"name": POINT, "source": SOURCE, "index": maybe(INDEX)}, {"compared": False}),
   ("remove_source", {"name": POINT, "source": SOURCE}, {"compared": False}),
   ("move_source", {"name": POINT, "source": SOURCE, "delta": DELTA}, {}),
   ("pipeline_report", {"name": PIPELINE},
    {"takes_project": True, "shape": lambda r: [fields(*STEPS_ROW)(r[0]), r[1], r[2]]}),
   ("pipeline_trace", {"name": PIPELINE, "inputs": lambda rng, _p: {k: rng.randint(0, 200) for k in (
      "level", "move_power", "offense_raw", "defense_raw", "offense_stage", "defense_stage", "crit", "spread",
      "same_type",
      "type_exp", "speed_raw", "speed_stage", "move_accuracy", "accuracy_stage", "evasion_stage", "move_crit_stage",
      "effect_chance", "effect_out_of", "user_stat", "target_stat")}, "roll": maybe(number(0, 100))},
    {"takes_project": True, "shape": lambda r: [r[0], [dict(zip(("index", "kind", "variable", "before", "value",
                                                                 "text"), t))
                                                         for t in r[1]]]}),
   ("damage_trace", {"attacker": SPECIES, "defender": SPECIES, "move": MOVE, "level": maybe(number(1, 100)),
                     "roll": maybe(number(0, 15)), "crit": maybe(FLAG), "weather": maybe(names("weathers")),
                     "status": maybe(STATUS), "spread": maybe(FLAG), "passive": maybe(PASSIVE), "item": maybe(ITEM),
                     "genes": maybe(number(0, 40)), "training": maybe(number(0, 40)), "hp_pct": maybe(number(0, 100)),
                     "offense_stage": maybe(number(-8, 8)), "defense_stage": maybe(number(-8, 8)),
                     "defender_level": maybe(number(1, 100)), "attacker_volatiles": maybe(many(names("volatiles"), 2)),
                     "defender_side": maybe(many(names("side_conditions"), 2)), "defender_active": maybe(number(0, 5)),
                     "attacker_trait": maybe(TRAIT)},
    {"takes_project": True, "weight": 3,
     "shape": lambda d: {"damage": d.damage, "decisive": d.decisive, "inputs": d.inputs,
      "hit_type": d.hit_type, "own_type": d.own_type, "attacker": d.attacker, "defender": d.defender,
      "trace": [dict(zip(("index", "kind", "variable", "before", "value", "text"), t)) for t in d.trace]}}))
   if name != "pipeline_inputs"]
