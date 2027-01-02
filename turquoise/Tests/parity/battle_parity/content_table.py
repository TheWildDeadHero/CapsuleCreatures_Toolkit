"""!The edit functions of items, shops, messages, holders, conditions, flags, unowned items, field rules, previews."""
from __future__ import annotations

from typing import Any

from .arguments import (DELTA, FLAG, INDEX, NEW, TEXT, anything, fitting, found, many, maybe, mixed, names,
                        number, one_of, or_none)
from .edit_table import CATEGORY, ITEM, MESSAGE, MOVE, SPECIES, STAGE, STAT, TYPE, Call, of
from .record_table import ROLE

SMALL = number(-1, 40)


def core(module: str, **calls: Any) -> list[Call]:
   """!Several functions of a module that is no structure module."""
   made = of(module, **calls)
   for call in made:
      call.module = module
   return made


HOOK = one_of("use_field", "use_battle", "x")
SHOP = names("shops")
INVENTORY = core("inventory",
   fields_of=({"name": ITEM}, {"weight": 2}),
   set_item_field=({"name": ITEM, **fitting("field", "value", {
      "pocket": or_none(names("pockets")), "price": mixed(number(-1, 70000), one_of(None, "a")),
      "use": one_of(None, "none", "field", "battle", "both", "x"),
      "target": one_of(None, "none", "member", "battler", "x"), "key": or_none(FLAG), "consumed": or_none(FLAG),
      "holdable": or_none(FLAG),
      "allow_eggs": or_none(FLAG), "x": FLAG})}, {"compared": False, "weight": 4}),
   use_logic=({"name": ITEM}, {"takes_project": True}),
                 add_use_handler=({"name": ITEM, "hook": HOOK}, {"takes_project": True, "weight": 2}),
   shops={}, shop_names={}, add_shop=({"name": NEW}, {"weight": 2}), remove_shop={"name": SHOP},
                 rename_shop={"old": SHOP, "new": NEW},
   add_shop_item=({"shop": SHOP, "item": ITEM, "index": maybe(INDEX)}, {"weight": 2}),
                 remove_shop_item={"shop": SHOP, "item": ITEM})


def engine_messages(_project: Any) -> list[str]:
   """!The engine's messages."""
   from capsule_studio.core import messages
   return messages.engine_keys()


KEY = mixed(MESSAGE, MESSAGE, found(engine_messages))
MESSAGES = core("messages",
   given={}, game_keys={}, kind_of=({"key": KEY},
                                    {"runs": lambda _p,
                                     g: __import__("capsule_studio.core.messages", fromlist=["x"]).kind_of(g["key"])}),
   args_of=({"key": KEY}, {"runs": lambda p,
                           g: __import__("capsule_studio.core.messages", fromlist=["x"]).args_of(g["key"], p.battle)}),
   rows={}, absent_optional={},
                text_problem={"key": KEY, "text": mixed(TEXT, one_of("{user} {move}", "{x}", "{item}!"))},
   key_problem={"key": mixed(KEY, NEW)}, uses={"key": KEY},
   set_text=({"key": KEY, "text": mixed(TEXT, one_of("{user} {move}", "{x}", "{item}!"))}, {"weight": 2}),
   add={"key": mixed(KEY, NEW), "text": maybe(TEXT)}, remove={"key": KEY},
                rename=({"old": KEY, "new": mixed(NEW, KEY)}, {"weight": 2}))

LIST = one_of("passives", "items", "volatiles", "weathers", "statuses", "side_conditions", "field_conditions",
              "species")


def entry_of(**more: Any) -> dict[str, Any]:
   """!A list whose entries have point handlers and mostly one of its entries, with more arguments."""
   drawn: list[str] = []

   def key(rng: Any, project: Any) -> str:
      """!Draws a list."""
      from capsule_studio.core import holders
      drawn[:] = [rng.choice(list(holders.handler_lists()))]
      return drawn[0]

   def point(rng: Any, project: Any) -> str | None:
      """!Draws a point, mostly one the list may work on."""
      from capsule_studio.core import holders
      fitting_points = holders.point_choices(project, drawn[0])
      every = list(project.ruleset.data.get("points") or {})
      return rng.choice([*(fitting_points * 4 or [None]), *every, "", "x"])

   made = {"key": key, "name": lambda rng, project: mixed(*[names(drawn[0])] * 5, NEW)(rng, project), **more}
   return {**made, "point": or_none(point) if more["point"] is None else point} if "point" in more else made


CODE = one_of("{ modify by 1; }", "{ modify by 3/2; }", "{ modify by 2; }", "when (damage > 1) { modify by 2; }",
              "{", " ", "{ x }", "{ modify by 1/2; } ", "{\n   # a comment\n   modify by 2;\n}")
PLACE = mixed(one_of(0), one_of(0), number(-1, 2))


def point_choices(rng: Any, project: Any) -> list[str] | None:
   """!Sometimes the points a list may work on."""
   return rng.choice([*[None] * 6, [], list(project.ruleset.data.get("points") or {})])


HOLDERS = core("holders",
   add_handler=(entry_of(point=True, code=maybe(CODE), choices=point_choices,
                         index=maybe(INDEX)), {"weight": 6}),
   set_handler=(entry_of(index=PLACE, point=None, code=or_none(CODE), choices=point_choices),
                {"weight": 4}),
   remove_handler=(entry_of(index=PLACE), {"weight": 2}),
   code_problem=({**entry_of(code=CODE), "point": found(lambda p: list(p.ruleset.data.get("points") or {}))},
                 {"runs": lambda _p, g: __import__("capsule_studio.core.holders", fromlist=["x"]).code_problem(**g)}),
   move_handler=(entry_of(index=PLACE, delta=DELTA), {"weight": 3}),
   holder_rows={"key": LIST}, set_announce=({"key": one_of("passives", "items", "moves"),
                                             "name": mixed(ITEM, names("passives")), "on": FLAG}, {"weight": 2}),
   point_choices=({"key": LIST}, {"takes_project": True}), handlers=(entry_of(), {"weight": 2}))

LISTS = {"status": "statuses", "volatile": "volatiles", "weather": "weathers", "side_condition": "side_conditions",
         "field_condition": "field_conditions"}
KIND = one_of(*LISTS, "x")


def of_kind(**more: Any) -> dict[str, Any]:
   """!A condition kind and a name that fits it, with more arguments."""
   drawn: list[str] = []

   def kind(rng: Any, _project: Any) -> str:
      """!Draws a kind."""
      drawn[:] = [rng.choice(list(LISTS))]
      return drawn[0]
   return {"kind": kind, **{k: (lambda rng, project: names(LISTS[drawn[0]])(rng, project)) if v is None else v for k,
                            v in more.items()}}


def condition_keys(_project: Any) -> list[str]:
   """!Every field of a condition."""
   from capsule_studio.core.structure import conditions
   return sorted({k for kind in conditions.kinds() for k in conditions.fields(kind)})


def condition_slots(_project: Any) -> list[str]:
   """!Every text of a condition."""
   from capsule_studio.core.structure import conditions
   return sorted({s for kind in conditions.kinds()
                  for s in conditions.template_slots(kind) + conditions.fixed_slots(kind)})


SLOT = found(condition_slots)
FLAG_NAME, TAG = found(lambda p: [f for f in p.structure.data.get("move_flags") or [] if isinstance(f, str)]), \
   found(lambda p: [f for f in p.structure.data.get("tags") or [] if isinstance(f, str)])
CONDITIONS = of("conditions",
   template_slots=({"kind": KIND},
                   {"runs": lambda _p, g: _conditions().template_slots(g["kind"]) if g["kind"] != "x" else []}),
   fixed_slots=({"kind": KIND},
                {"runs": lambda _p, g: _conditions().fixed_slots(g["kind"]) if g["kind"] != "x" else []}),
   messages={}, names={"kind": KIND}, record=of_kind(name=None), texts_of=of_kind(name=None),
                budget=({}, {"shape": lambda rows: [r._asdict() for r in rows]}),
   text_problem={"kind": one_of(*LISTS), "text": mixed(TEXT, one_of("{user} {move}", "{x}", "{source}", "{item}"))},
   add_record=({"kind": one_of(*LISTS), "name": NEW, "index": maybe(INDEX)}, {"weight": 3}),
   uses=(of_kind(name=None), {"shape": sorted}), remove_record=of_kind(name=None),
                rename_record=(of_kind(old=None, new=NEW), {"weight": 3}),
   move_record=of_kind(name=None, delta=DELTA),
   set_field=(of_kind(name=None, key=found(condition_keys),
                      value=mixed(anything, SMALL, FLAG, FLAG_NAME, TYPE, many(TAG), many(TYPE), STAT, STAGE,
      one_of(None, "x", "until_cured", "turns", [2, 5], [5, 2], {"den": 3, "cap": 3}, {"den": 2},
             {"den": 3, "kept_by": "protect"}, 0, ""))),
      {"compared": False, "weight": 12}),
   set_text=(of_kind(name=None, slot=mixed(SLOT, NEW),
                     value=mixed(TEXT, or_none(MESSAGE), one_of({"message": "missed"}, "{user} {move}", "{x}", 5))),
             {"compared": False, "weight": 4}))


def _conditions() -> Any:
   """!The conditions' module."""
   from capsule_studio.core.structure import conditions
   return conditions


WHICH = one_of("move_flags", "tags")
FLAGS = of("flags",
   names={"which": WHICH}, uses={"which": WHICH, "name": mixed(FLAG_NAME, TAG)}, use_counts={"which": WHICH},
   add_name=({"which": WHICH, "name": NEW, "index": maybe(INDEX)}, {"weight": 2}),
           remove_name={"which": WHICH, "name": mixed(FLAG_NAME, TAG)},
   rename_name=({"which": WHICH, "old": mixed(FLAG_NAME, TAG), "new": NEW}, {"weight": 3}),
           move_name={"which": WHICH, "name": mixed(FLAG_NAME, TAG), "delta": DELTA},
   weather_suppress_tag={}, set_weather_suppress_tag={"name": or_none(TAG)})

HIT = names("delayed_hits")
DELAYED = of("delayed_hits",
   hit_names={}, users={"name": HIT}, hit_rows=({}, {"weight": 2}), compile_check=({}, {"shape": lambda v: v[1]}),
   add_hit=({"name": NEW, "at": maybe(INDEX)}, {"weight": 3}), remove_hit={"name": HIT},
             rename_hit=({"old": HIT, "new": NEW}, {"weight": 2}),
   move_hit={"name": HIT, "delta": DELTA},
             set_at_use={"name": HIT,
                         "values": many(one_of("stats", "stages", "level", "types", "target_defense", "x"), 6)},
   set_flag={"name": HIT, "flag": one_of("typed", "crit", "x"), "value": FLAG},
             set_accuracy={"name": HIT, "accuracy": number(-1, 120)},
   set_miss_message={"name": HIT, "message": mixed(KEY, one_of("missed"))})

STEP = names("step_effects")
STEPS = of("step_effects",
   effect_names={}, users={"name": STEP}, message_choices={}, script_choices={}, effect_rows=({}, {"weight": 2}),
           compile_check=({}, {"shape": lambda v: v[1]}),
   add_effect=({"name": NEW, "every": maybe(number(-1, 9)), "at": maybe(INDEX)}, {"weight": 3}),
           remove_effect={"name": STEP},
   rename_effect=({"old": STEP, "new": NEW}, {"weight": 3}), move_effect={"name": STEP, "delta": DELTA},
           set_label={"name": STEP, "label": TEXT},
   set_every={"name": STEP, "every": number(-1, 70)},
           set_damage={"name": STEP, "damage": one_of("faint", "survive", "x")},
   set_message=({"name": STEP, "moment": one_of("hurt", "survived", "fainted", "x"), "message": or_none(KEY)},
                {"weight": 3}),
   set_script={"name": STEP, "script": one_of(None, "", " run ", "Main")},
   step_handlers=({}, {"takes_project": True,
                       "shape": lambda v: [h if isinstance(h, dict) else h._asdict() for h in v]}))

EFFECT = names("field_effects")
FIELD_EFFECTS = of("field_effects",
   effect_names={}, users={"name": EFFECT}, effect_rows=({}, {"weight": 2}),
                   compile_check=({}, {"shape": lambda v: v[1]}),
   add_effect=({"name": NEW, "unit": maybe(one_of("steps", "minutes", "x")), "at": maybe(INDEX)}, {"weight": 3}),
                   remove_effect={"name": EFFECT},
   rename_effect=({"old": EFFECT, "new": NEW}, {"weight": 3}), move_effect={"name": EFFECT, "delta": DELTA},
                   set_label={"name": EFFECT, "label": TEXT},
   set_unit={"name": EFFECT, "unit": one_of("steps", "minutes", "x")},
                   set_stack={"name": EFFECT, "stack": one_of("refresh", "add", "refuse", "x")},
   set_expiry={"name": EFFECT, "message": TEXT}, set_persists={"name": EFFECT, "persists": FLAG},
   item_field_effect=({"item": ITEM}, {"takes_project": True}),
   set_item_field_effect=({"item": ITEM, "effect": EFFECT, "amount": mixed(number(-1, 90), one_of(70000))},
                          {"takes_project": True, "weight": 3}))

ACTION = names("field_actions")
REQUIRES = one_of("", "level >= 5", "knows.x", "level", "level >", "passive != 0", "flag.none == 1", "0",
                  "level > 500", " level > 3 ")
FIELD_ACTIONS = of("field_actions",
   action_names={}, action_rows=({}, {"weight": 2}), compile_check=({}, {"shape": lambda v: v[1]}),
                   target_choices={"kind": one_of("none", "behavior", "object", "tag")},
   script_names={}, requirement_words={}, check_requirement=({"name": ACTION, "text": REQUIRES}, {"weight": 2}),
   preview=({"party": names("parties")}, {"runs": lambda p, g: _preview(p, g["party"])}),
                   party_records=({"party_name": names("parties")}, {"takes_project": True}),
   add_action=({"name": NEW, "script": one_of("", " run ", "Main"),
                "target": maybe(one_of("none", "behavior", "object", "tag", "x")),
                "target_name": maybe(TEXT), "at": maybe(INDEX)}, {"weight": 3}), remove_action={"name": ACTION}, 
   # the only rename that leaves out what kind of file its places are in
   rename_action=({"old": ACTION, "new": NEW},
                  {"weight": 3, "shape": lambda places: [f"scripts: {p}" for p in places]}),
   move_action={"name": ACTION, "delta": DELTA}, set_label={"name": ACTION, "label": TEXT},
                   set_requires=({"name": ACTION, "text": REQUIRES}, {"weight": 3}),
   set_target={"name": ACTION, "kind": one_of("none", "behavior", "object", "tag", "x"), "target_name": or_none(TEXT)},
                   set_ask={"name": ACTION, "ask": FLAG},
   set_prompt={"name": ACTION, "prompt": TEXT}, set_script={"name": ACTION, "script": one_of("", " run ", "Main")})


def _preview(project: Any, party: str) -> Any:
   """!Who of a party does each field action."""
   from capsule_studio.core.structure import field_actions
   return field_actions.preview(project, field_actions.party_records(project, party))


WHEN = one_of("level > 5", "level >", "hp > 0", "level < 3", "", " level > 2 ", "stat.x > 1")
ENCOUNTERS = of("encounter_rules",
   lead_when={}, hook_lead_when={}, describe={}, describe_hooks={}, set_lead=({"when": WHEN}, {"weight": 3}),
                clear_lead={}, set_hook_lead=({"when": WHEN}, {"weight": 2}),
   clear_hook_lead={}, encounter_handlers=({}, {"takes_project": True,
                                                "shape": lambda v: [h if isinstance(h, dict) else h._asdict()
                                                                    for h in v]}),
   encounter_pipelines=({}, {"takes_project": True}),
                add_global_rule=({"name": NEW}, {"takes_project": True, "weight": 2}),
   lead_preview=({"party_name": names("parties"), "hooks": FLAG}, {"takes_project": True, "weight": 3}))

CHANCE = one_of("1/20", "5%", "50%", [1, 3], "12.5%", "0%", "x", [1, 0], 1, "100%", "1/7", "33.33%")
UNOWNED = core("unowned_items",
   describe={"species": SPECIES},
               table=({}, {"shape": lambda t: t and {"out_of": t["out_of"], "empty_first": t["empty_first"]}}),
               draw_text={}, draw_lines=({}, {"weight": 2}),
   set_item=({"species": SPECIES, "item": ITEM, "chance": CHANCE}, {"weight": 5}),
               remove_item={"species": SPECIES, "item": ITEM},
   move_item={"species": SPECIES, "item": ITEM, "offset": DELTA}, roll={},
   set_roll=({"out_of": or_none(mixed(number(-1, 100), one_of(100, 420))),
              "empty": maybe(one_of("first", "last", "x"))}, {"weight": 2}))


def typed(rng: Any, project: Any) -> dict[str, int]:
   """!Values for the roles a preview asks for."""
   from capsule_studio.core.structure import record_preview
   return {r: rng.choice((0, 1, 77, rng.getrandbits(32), rng.getrandbits(16)))
           for r in record_preview.input_roles(project)}


def sending(project: Any) -> tuple[str | None, list[str], list[str], list[str]]:
   """!A game that sends a record, with the names of its species, stats and own roles.
   @param project  the receiver, which may send to itself
   @return its battle manifest (None: the receiver), and the names
   """
   import json
   path = sending.path   # type: ignore[attr-defined]
   if path is None:
      data = {**project.battle.data, **project.structure.data}
   else:
      data = json.loads(path.read_text(encoding="utf-8"))
      data.update(json.loads((path.parent / data["structure"]).read_text(encoding="utf-8")))

   def listed(rows: Any, key: str = "name") -> list[str]:
      """!The names in a list."""
      return [r[key] for r in rows if isinstance(r, dict)
              and isinstance(r.get(key), str)] if isinstance(rows, list) else []
   layout = data.get("monster_layout")
   return (path and str(path), listed(data.get("species")), listed(data.get("stats")),
           listed(layout.get("roles"), "custom") if isinstance(layout, dict) else [])


def sender(rng: Any, project: Any) -> str | None:
   """!Another game's battle manifest, or none; the species and the values are then drawn from its names."""
   from capsule_studio.core import engine
   samples = sorted((engine.root() / "samples").rglob("battle.json"))
   sending.path = None if rng.random() < 0.3 else rng.choice(samples)   # type: ignore[attr-defined]
   return sending(project)[0]


def sent_species(rng: Any, project: Any) -> str | None:
   """!A species of the sender, now and then none or one of the receiver."""
   names_of = sending(project)[1]
   return rng.choice((*names_of, *names_of, None, SPECIES(rng, project))) if names_of else None


def sent(rng: Any, project: Any) -> dict[str, Any]:
   """!Values of a record another game sends: small enough for most roles, now and then one that is not."""
   _path, _species, stats, own = sending(project)
   values: dict[str, Any] = {r: rng.randrange(1 << rng.choice((1, 1, 2, 4, 4, 8))) for r in
                             ("seed", "experience", "level", "trait", "held_item", "friendship", "current_hp", "x",
                              *own)
                             if rng.random() < 0.4}
   if rng.random() < 0.5:
      values["moves"] = [rng.choice((0, 1, 5, 0xFFFF)) for _ in range(rng.randint(0, 4))]
   if rng.random() < 0.5:
      values["stat_genes"] = {rng.choice((*stats, *stats, *stats, "x")): rng.randint(0, 16)
                              for _ in range(rng.randint(0, 4))}
   return values


## What the port says instead of the engine's name for a refused egg.
REFUSED_EGG = ("the creature is an egg, and this game's records have no role for eggs (Structure > Eggs can let such "
               "eggs arrive "
               "hatched)")


def transfer(project: Any, given: dict[str, Any]) -> Any:
   """!Sends a record in the Python core.
   @param project  the receiver
   @param given    the species, the values and the sender's file
   @return what arrived
   """
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.structure import record_preview
   try:
      return record_preview.transfer_preview(project, given["species"], given["values"], given["sender"])
   except DocumentError as e:
      raise DocumentError(REFUSED_EGG if str(e) == "EggRefused" else str(e)) from None


RECORD_PREVIEW = of("record_preview",
   input_roles=({}, {"takes_project": True}), role_max=({"role": ROLE}, {"takes_project": True}),
   derived_rows=({"species": or_none(SPECIES), "values": typed}, {"takes_project": True, "weight": 3}),
   transfer_preview=({"sender": sender, "species": sent_species, "values": sent}, {"runs": transfer, "weight": 6}))
CALLS = [*INVENTORY, *MESSAGES, *HOLDERS, *CONDITIONS, *FLAGS, *DELAYED, *STEPS, *FIELD_EFFECTS, *FIELD_ACTIONS,
         *ENCOUNTERS, *UNOWNED,
         *RECORD_PREVIEW]
