"""!Eggs, nurseries and calls, with their arguments."""
from __future__ import annotations

from typing import Any

from .arguments import DELTA, FLAG, NEW, TARGETS, TEXT, fitting, found, maybe, mixed, names, number, one_of, or_none
from .combine_table import creature, state
from .edit_table import SPECIES, Call, of


def _module(name: str) -> Any:
   """!A structure module of the Python core."""
   import importlib
   return importlib.import_module(f"capsule_studio.core.structure.{name}")


def choices(function: str) -> Any:
   """!One of the choices the nursery's module gives."""
   return found(lambda p: getattr(_module("nursery"), function)(p.structure))


ROLE, FIELD, STEP, SCRIPT, METHOD = (choices(f"{k}_choices") for k in ("role", "field", "step", "script", "method"))
NURSERY = found(lambda p: _module("nursery").nursery_names(p.structure))
NEW_NURSERY = mixed(NEW, one_of("meadow", "farm", "a_name_that_is_much_too_long"))
VALUE = one_of("level", "count * 100", "held.species", "slot + 1", "levels_gained * 5", " 7 ", "", "level *",
               "held.level + count", "nothing")
SYSTEMS = {"field_actions": names("field_actions"), "items": names("items"),
           "combine_methods": names("combine_methods"), "step_effects": STEP,
           **{k: one_of("") for k in ("rules", "recruit", "lead", "transformation")}}


def whole(value: Any, missing: int = 0) -> Any:
   """!A number of damaged data as the port's rows have it."""
   return value if isinstance(value, int) and not isinstance(value, bool) else missing


def nursery_row(row: Any) -> Any:
   """!A nursery's row in the port's shape."""
   return row and {**row, "slots": whole(row["slots"]), "odds_scale": whole(row["odds_scale"], 100)}


NURSERY_CALLS: list[Call] = of("nursery",
   egg_row={}, egg_methods={}, egg_defaults={}, role_choices={}, field_choices={}, step_choices={}, script_choices={},
                               method_choices={},
   species_eggs=({"species": SPECIES}, {"weight": 2}),
   enable_eggs=({"role": ROLE, "counter": ROLE, "cycles_field": FIELD, "step_effect": STEP}, {"weight": 3}),
                               disable_eggs=({}, {"weight": 2}),
   set_egg=(fitting("key", "value",
                    {"role": or_none(ROLE), "counter": or_none(ROLE), "cycles_field": or_none(FIELD),
                     "step_effect": or_none(STEP),
      "hatch_script": or_none(SCRIPT), "name": or_none(mixed(TEXT, one_of("Egg", "A name too long"))),
                     "sprite": or_none(TEXT), "sprite_field": or_none(FIELD)}), {"weight": 5}),
   refusal_rows={}, allowed=fitting("system", "name", SYSTEMS),
                               set_refusal=({**fitting("system", "name", SYSTEMS), "on": FLAG}, {"weight": 3}),
   transfer_eggs={}, set_transfer_eggs={"rule": one_of("refuse", "hatch", "x")},
   max_slots=({"targets": TARGETS}, {"runs": lambda _p, g: _module("nursery").max_slots(g["targets"])}),
   max_nurseries=({"targets": TARGETS}, {"runs": lambda _p, g: _module("nursery").max_nurseries(g["targets"])}),
   is_named={}, nursery_names={}, nursery_row=({"name": maybe(NURSERY)}, {"weight": 2, "shape": nursery_row}),
                               nursery_defaults={},
   enable_nursery=({"method": METHOD, "check": STEP}, {"weight": 2}), disable_nursery={}, new_name={},
   add_nursery=({"name": NEW_NURSERY, "method": METHOD, "check": STEP}, {"weight": 4}),
                               remove_nursery=({"name": NURSERY}, {"weight": 2}),
   rename_nursery=({"old": NURSERY, "new": NEW_NURSERY}, {"weight": 4}),
                               move_nursery=({"name": NURSERY, "delta": DELTA}, {"weight": 2}),
                               script_users={"name": NURSERY},
   set_nursery=({"name": maybe(NURSERY),
                 **fitting("key", "value",
                           {"slots": number(0, 6), "method": METHOD, "check": STEP,
                            "odds_scale": one_of(0, 50, 100, 70000),
      "gain": mixed(FLAG, VALUE), "fee": mixed(FLAG, VALUE)})}, {"weight": 6}),
   fee_table=({"levels": number(0, 20), "level": number(1, 60), "count": number(1, 4), "name": maybe(NURSERY),
               "species": maybe(found(lambda p: _module("combination").species_names(p.structure)))},
              {"weight": 3}),
   gain_of=({"level": number(1, 60), "slot": number(0, 3), "name": maybe(NURSERY),
             "species": maybe(found(lambda p: _module("combination").species_names(p.structure))),
             "count": number(1, 3)},
            {"weight": 3}))

KIND = ("lists", "methods")


def entries(kind: str) -> Any:
   """!The name of a contact list or a call method."""
   return found(lambda p: _module("calls").names(p.structure, kind))


OF_KIND = fitting("kind", "name", {k: entries(k) for k in KIND})
CONTACT_LIST, CALL = entries("lists"), entries("methods")
READS = one_of("callee.level", "caller.level * 2", "calls + 1", "contacts", "alike > 1", "", " 50 ", "100",
               "level_avg", "calls *", "nothing", "coming", "callee.bond",
               "min(calls, 5)", "0")
ROLES = mixed(ROLE, ROLE, one_of("level"))
MOMENT = one_of("answered", "answered", "unanswered", "arrived", "lost", "x")


def changes(rng: Any, project: Any) -> int:
   """!A change's place."""
   return rng.randint(0, 2) if rng.random() < 0.9 else 9


def parts(rng: Any, project: Any) -> Any:
   """!What the expressions read of the call."""
   return {k: rng.randint(0, 9) for k in _module("calls").call_words() if rng.random() < 0.7}


def preview(project: Any, given: dict[str, Any]) -> Any:
   """!A call's preview with its line; the engine's refusal of an unknown call, which the core lets by, counts too."""
   from capsule_studio.core.document import DocumentError
   c = _module("calls")
   context, game = _module("combination").parse_state(given["state"])
   try:
      p = c.preview(project.structure, given["name"], given["callee"], given.get("caller"), given.get("parts"),
                    context, game)
   except Exception as e:   # the engine's own class, loaded at run time
      raise DocumentError(str(e)) from None if type(e).__name__ == "ManifestError" else e
   return p and {**p, "text": c.preview_text(p)}


CALLS: list[Call] = NURSERY_CALLS + of("calls",
   max_entries=({"kind": one_of(*KIND), "targets": TARGETS},
                {"runs": lambda _p, g: _module("calls").max_entries(g["kind"], g["targets"])}),
   names={"kind": one_of(*KIND)}, list_row=({"name": CONTACT_LIST},
                                            {"shape": lambda r: {**r, "capacity": whole(r["capacity"])}}),
   method_row=({"name": CALL}, {"weight": 3,
                                "shape": lambda r: {**r, "out_of": whole(r["out_of"], 100),
                                                    "arrive_out_of": whole(r["arrive_out_of"], 100)}}),
   changes={"name": CALL}, script_of={"event": one_of("ring", "arrive", "lose")}, role_choices={},
                                       new_name={"kind": one_of(*KIND)}, script_users=OF_KIND,
   add_list=({"name": NEW_NURSERY, "capacity": number(0, 40)}, {"weight": 3}),
                                       add_method=({"name": NEW_NURSERY, "list_name": or_none(CONTACT_LIST)},
                                                   {"weight": 3}),
   remove=(OF_KIND, {"weight": 2}), rename=((lambda f: {"kind": f["kind"], "old": f["name"],
                                                        "new": NEW_NURSERY})(fitting("kind", "name",
                                                                                     {k: entries(k) for k in KIND})),
                                            {"weight": 5}),
   move=({**OF_KIND, "delta": DELTA}, {"weight": 2}),
   set_list=({"name": CONTACT_LIST,
              **fitting("key", "value",
                        {"label": or_none(TEXT), "capacity": number(-1, 300), "accepts": or_none(READS)})},
             {"weight": 3}),
   set_method=({"name": CALL, **fitting("key", "value",
                                        {"label": or_none(TEXT), "list": CONTACT_LIST,
                                         "direction": one_of("outgoing", "incoming", "incoming", "x"), "check": STEP,
      "requires": or_none(READS), "odds": or_none(READS), "out_of": one_of(0, 100, 255, 70000), "fee": or_none(READS),
                                         "arrives": FLAG, "after": or_none(READS),
      "arrive_odds": or_none(READS), "arrive_out_of": one_of(0, 100, 255), "rest": or_none(READS)})}, {"weight": 14}),
   add_change=({"name": CALL, "moment": MOMENT, "role": ROLES, "value": or_none(READS)}, {"weight": 4}),
                                       set_change=({"name": CALL, "index": changes, "value": or_none(READS)},
                                                   {"weight": 2}),
   remove_change=({"name": CALL, "index": changes}, {"weight": 2}),
   set_script=({"event": one_of("ring", "arrive", "lose", "x"), "script": or_none(SCRIPT)}, {"weight": 3}),
   test_record={"species": SPECIES, "level": number(1, 60), "roles": maybe(one_of({"bond": 5}, {}))},
   preview=({"name": found(lambda p: _module("calls").names(p.structure, "methods")), "callee": creature,
             "caller": maybe(creature), "parts": maybe(parts), "state": state}, {"weight": 15, "runs": preview}))
