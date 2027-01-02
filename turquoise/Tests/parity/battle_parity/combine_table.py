"""!The ways to combine creatures: methods, slots, tables, rules, moves, lists and previews, with their arguments."""
from __future__ import annotations

from typing import Any

from .arguments import DELTA, FLAG, INDEX, NEW, TEXT, fitting, found, many, maybe, mixed, names, number, one_of, or_none
from .edit_table import MESSAGE, SPECIES, TYPE, Call, of

ITEM, FIELD = names("items"), names("species_fields")


def _combination() -> Any:
   """!The Python core's module of the methods."""
   from capsule_studio.core.structure import combination
   return combination


def _methods(project: Any) -> list[dict[str, Any]]:
   """!The methods as they are now."""
   return _combination().methods(project.structure)


METHOD = found(lambda p: [m["name"] for m in _methods(p)])
ROLE = found(lambda p: [r for m in _methods(p) for r in _combination().roles_of(m)])
FIELDS = one_of("species", "level", "type", "base", "item", "nothing", "stat.speed", "knows.x")
EXPRESSION = one_of("level_avg", "count + 1", "same_species", "result.species", "1", "", " ", "2 + 1", "level_max *",
                    "level_sum / 0", "50",
                    "first.level", "second.species", "min(level_avg, 5)", "result.level * 10", "0", "level_min > 3")


def expression(rng: Any, project: Any) -> Any:
   """!An expression over a slot, or one of the common ones."""
   return EXPRESSION(rng, project) if rng.random() < 0.6 else f"{ROLE(rng, project)}.{FIELDS(rng, project)}"


def of_method(kind: str, key: str) -> dict[str, Any]:
   """!A method and one of its parts: a table's or a list's name, or a rule's or a slot's place."""
   drawn: list[Any] = []

   def method(rng: Any, project: Any) -> Any:
      """!Draws the method, mostly one that has such a part."""
      parts = {m["name"]: list(of(m)) for m in _methods(project)}
      with_some = [n for n, p in parts.items() if p]
      name = rng.choice(with_some) if with_some and rng.random() < 0.9 else METHOD(rng, project)
      drawn[:] = [parts.get(name, [])]
      return name

   def of(m: dict[str, Any]) -> Any:
      """!A method's parts."""
      c = _combination()
      return {"table": lambda: c.tables_of(m),
              "list": lambda: [x.get("role") for x in c.lists_of(m) if isinstance(x.get("role"), str)],
              "rule": lambda: range(len(c.rules_of(m))), "slot": lambda: range(len(c.slots_of(m)))}[kind]()

   def part(rng: Any, project: Any) -> Any:
      """!Draws the part."""
      if not drawn[0] or rng.random() < 0.05:
         return "nothing" if kind in ("table", "list") else rng.choice((-1, 9))
      return rng.choice(drawn[0])
   return {"name": method, key: part}


def group(rng: Any, project: Any) -> Any:
   """!A group of a table."""
   fields = _combination().battle.merged(project.structure).get("species_fields")
   values = [v for f in fields or [] if isinstance(f, dict) for v in f.get("values") or []] if isinstance(fields,
                                                                                                          list) else []
   return rng.choice([*values, *values, *values, 0, 1, 2, "nothing", TYPE(rng, project), TYPE(rng, project)])


def matcher(rng: Any, project: Any) -> Any:
   """!What an input of a recipe must be."""
   return rng.choice((SPECIES(rng, project), SPECIES(rng, project), "any", {"type": TYPE(rng, project)},
                      {"item": ITEM(rng, project)},
                      {FIELD(rng, project): group(rng, project)}, {"when": "level > 5"}, {"when": "level >"}))


PICK = one_of("cand.species > 1", {"order": "index", "choose": "last"}, {"choose": "random"}, {"choose": "every"},
              {"where": "cand.base == first.base", "else": "first"},
              {"choose": "x"}, {"order": "nothing"}, "cand.type >")
CHANCE = one_of({"value": "50"}, {"value": "level_avg", "out_of": 200}, {"value": "x"}, {"out_of": 5})


def rule(rng: Any, project: Any) -> Any:
   """!A result rule."""
   tables = [t for m in _methods(project) for t in _combination().tables_of(m)] or ["t"]
   made = rng.choice(({"recipe": [matcher(rng, project) for _ in range(rng.randint(1, 3))],
                       "result": SPECIES(rng, project)},
                      {"table": rng.choice(tables)}, {"table": rng.choice(tables), "pick": PICK(rng, project)},
                      {"expression": expression(rng, project)}, {"when": "1"}))
   for key, make in (("when", expression), ("chance", CHANCE), ("weight", mixed(number(0, 5), expression))):
      if rng.random() < 0.2:
         made[key] = make(rng, project)
   return made


def creature(rng: Any, project: Any) -> Any:
   """!A creature as a preview's record."""
   # Python's own words for a name that is not there ("'x' is not in list") are no message; the port has one of its own.
   species = _combination().species_names(project.structure) or ["nothing"]
   made = {"species": rng.choice(species), "level": rng.randint(1, 60)}
   moves = [m.get("name") for m in project.battle.data.get("moves") or [] if isinstance(m, dict)]
   learnt = [e[1] for s in project.battle.data.get("species") or [] if isinstance(s, dict) for e in s.get("learnset")
             or [] if isinstance(e, list) and len(e) == 2]
   lists = [x for s in project.battle.data.get("species") or [] if isinstance(s, dict) for x in s.get("combine_moves")
            or []]
   pool = [m for m in (*moves, *learnt, *lists) if m in moves]
   made["moves"] = [rng.choice(pool) for _ in range(rng.randint(0, 4) if pool else 0)]
   for role, count in _combination().list_roles(project.structure).items():
      if rng.random() < 0.8:
         stats = [s.get("name") for s in _combination().battle.merged(project.structure).get("stats") or []]
         made[role] = {s: rng.randint(0, 20)
                       for s in stats} if _combination().is_per_stat(role) else [rng.randint(0, 4)
                                                                                 for _ in range(count)]
   if rng.random() < 0.3:
      made["bond"] = rng.randint(0, 200)
   if rng.random() < 0.1:
      made["item"] = ITEM(rng, project)
   return made


def inputs() -> dict[str, Any]:
   """!A method and what it is tried with, mostly as many creatures and items as it takes."""
   drawn: list[Any] = []

   def method(rng: Any, project: Any) -> Any:
      """!Draws the method."""
      drawn[:] = [METHOD(rng, project)]
      return drawn[0]

   def given(rng: Any, project: Any) -> Any:
      """!Draws the inputs."""
      c = _combination()
      m = next((m for m in _methods(project) if m["name"] == drawn[0]), {})
      out = []
      for slot in c.slots_of(m)[:rng.choice((None, None, None, None, 1, 2))]:
         if c.is_item_slot(slot) and rng.random() < 0.95:
            choices = c.item_choices(project.structure, slot)
            one = {"item": rng.choice(choices) if choices else "nothing"}
            out.append({**one, "held": rng.randint(0, 9)} if rng.random() < 0.3 else one)
         else:
            out.append(creature(rng, project))
      if rng.random() < 0.3:   # a recipe's own species make its rule match
         recipes = [r["recipe"] for r in c.rules_of(m) if isinstance(r.get("recipe"), list)]
         for one, wanted in zip(out, rng.choice(recipes) if recipes else ()):
            if isinstance(wanted, str) and "species" in one and wanted != "any":
               one["species"] = wanted
      return out
   return {"name": method, "records": given}


STATE = one_of("", "flag.gate_open=1", "moon_phase=full, var.x=3", "moon_phase=1", "x", "flag.a=b", "=1", "a=",
               " var.steps = 12 ,", "x=nothing")


def state(rng: Any, project: Any) -> Any:
   """!What a preview's conditions read besides its inputs."""
   if rng.random() < 0.4:
      return STATE(rng, project)
   section = _combination().battle.merged(project.structure).get("transformation")
   given = [c for c in (section.get("context") if isinstance(section, dict) else None) or [] if isinstance(c, dict)]
   return ", ".join(f"{c.get('name')}={rng.choice([*(c.get('values') or []), 0, 1])}" for c in given)


def preview(project: Any, given: dict[str, Any]) -> Any:
   """!A preview with its line."""
   c = _combination()
   context, game = c.parse_state(given["state"])
   p = c.preview(project, given["name"], given["records"], context, game)
   apart = {k: p[k] for k in ("moves", "lists", "chooser")}
   options = [{"group_name": None, **o} for o in p["options"]]
   return {"result": {**{k: v for k, v in p.items() if k not in apart}, "options": options}, **apart,
           "text": c.preview_text(p, given["records"])}


def slot_role(project: Any, given: dict[str, Any]) -> Any:
   """!Renames a slot."""
   return _combination().set_slot(project.structure, given["name"], given["slot"], role=given["role"])


def slot_requires(project: Any, given: dict[str, Any]) -> Any:
   """!Writes a slot's condition."""
   _combination().set_slot(project.structure, given["name"], given["slot"], requires=given["requires"])


def moves(project: Any, given: dict[str, Any]) -> Any:
   """!Writes one part of the moves."""
   _combination().set_moves(project.structure, given["name"], **{given["part"]: given["value"]})


def table(project: Any, given: dict[str, Any]) -> Any:
   """!Writes one part of a table."""
   _combination().set_table(project.structure, given["name"], given["table"], **{given["part"]: given["value"]})


def parts(function: str) -> Any:
   """!Calls a function that takes named parts."""
   def run(project: Any, given: dict[str, Any]) -> Any:
      """!Writes them."""
      key = "k" if "k" in given else "role"
      getattr(_combination(), function)(project.structure, given["name"], given[key], **given["parts"])
   return {"runs": run}


def texts(call: str) -> dict[str, Any]:
   """!Calls a function over text, or over a part of a method."""
   return {"runs": lambda _p, g: getattr(_combination(), call)(g["text"])}


def written(project: Any, given: dict[str, Any]) -> Any:
   """!Every text the page shows of a method."""
   c = _combination()
   m = c.method(project.structure, given["name"])
   return {"rules": [c.rule_text(r) for r in c.rules_of(m)], "lists": [c.list_text(x) for x in c.lists_of(m)],
           "items": [c.items_text(s) for s in c.slots_of(m)],
           "names": [c.names_text(x.get("names")) for x in c.lists_of(m)],
           "choices": [c.item_choices(project.structure, s) for s in c.slots_of(m) if c.is_item_slot(s)],
           "kinds": [c.rule_kind(r) for r in c.rules_of(m)], "roles": c.record_roles(m), "offers": c.offers_results(m),
           "from_boxes": c.from_boxes(m), "count": list(c.count_of(m))}


def rule_parts(rng: Any, project: Any) -> Any:
   """!Parts of a rule."""
   makers = {"when": or_none(expression), "chance": or_none(CHANCE),
             "weight": or_none(mixed(number(0, 5), expression)), "recipe": many(matcher),
             "result": SPECIES, "table": one_of("types", "t", "kind"), "pick": or_none(PICK),
             "expression": or_none(expression), "x": TEXT}
   return {k: makers[k](rng, project) for k in rng.sample(list(makers), rng.choice((1, 1, 2)))}


LIST_ROLE = found(lambda p: list(_combination().list_roles(p.structure)))


def list_parts(rng: Any, project: Any) -> Any:
   """!Parts of a list."""
   makers = {"entries": or_none(one_of("values", "places", "x")), "amounts": or_none(LIST_ROLE), "from": or_none(ROLE),
             "limit": or_none(number(0, 6)),
             "chooser": one_of("ordered", "random", "player", "x"), "fill": FLAG,
             "amount": or_none(one_of("entry.best", "entry.sum / 2", "entry.x", "entry.own + entry.count", "")),
             "names": or_none(one_of("numbers", "moves", "x", ["a", "b"], ["a", "b", "c", "d"])), "x": TEXT}
   return {k: makers[k](rng, project) for k in rng.sample(list(makers), rng.choice((1, 1, 2)))}


NAMES_TEXT = one_of("", "moves", "Fire, Water", "a", " items ", ",", "numbers, moves")
MATCHERS = one_of("any", "Emberling, any", "type=Fire, level", "when=min(level, 3) > 2, any", "", "a=1", "x=", "=5",
                  "when=a==b, item=Tonic", "a), b, (c, d")
SLOT, RULE, TABLE, LIST = (of_method("slot", "slot"), of_method("rule", "k"), of_method("table", "table"),
                           of_method("list", "role"))


def limits(project: Any, _given: dict[str, Any]) -> Any:
   """!The most of everything."""
   return _combination().limits()


CALLS: list[Call] = of("combination",
   limits=({}, {"runs": limits}), method_names={}, method_rows={},
                       texts=({"name": METHOD}, {"runs": written, "weight": 3}),
   expression_words=({}, {"runs": lambda _p, _g: _combination().expression_words()}), list_roles={},
                       amount_roles={"role": mixed(LIST_ROLE, one_of("stat_genes"))},
   key_values={"key": mixed(FIELD, one_of("type"))},
                       cells=(TABLE, {"shape": lambda v: [[a, b, g] for (a, b), g in v.items()]}),
   script_users={"name": METHOD},
   parse_items=({"text": NAMES_TEXT},
                {"runs": lambda _p,
                 g: (lambda v: [v] if isinstance(v, str) else v)(_combination().parse_items(g["text"]))}),
   parse_names=({"text": NAMES_TEXT}, texts("parse_names")),
                       parse_matchers=({"text": MATCHERS}, texts("parse_matchers")),
   add_method=({"name": NEW, "count": number(0, 5), "at": maybe(INDEX)}, {"weight": 3}),
                       remove_method=({"name": METHOD}, {"weight": 2}),
   rename_method=({"old": METHOD, "new": NEW}, {"weight": 5}), move_method={"name": METHOD, "delta": DELTA},
   set_label={"name": METHOD, "label": mixed(TEXT, one_of("A label that is much too long"))},
                       set_kind={"name": METHOD, "kind": one_of("nursery", "immediate", "x")},
   set_delivery={"name": METHOD, "delivery": one_of("immediate", "egg", "x")},
                       set_afterwards={"name": METHOD, "after": one_of("kept", "consumed", "changed")},
   set_held_items={"name": METHOD, "where": one_of("lost", "bag", "result", "x")},
                       set_result_chooser=({"name": METHOD, "who": one_of("first", "player", "random", "best", "x")},
                                           {"weight": 3}),
   set_allow_eggs={"name": METHOD, "on": FLAG}, set_from_boxes={"name": METHOD, "on": FLAG},
                       set_level=({"name": METHOD, "expr": expression}, {"weight": 2}),
   set_value=({"name": METHOD, "key": one_of("odds", "fee"), "expr": or_none(expression)}, {"weight": 2}),
   set_count=({"name": METHOD, "lo": number(0, 4), "hi": number(1, 5)}, {"weight": 3}),
   set_slot_item=({**SLOT, "items": or_none(mixed(ITEM, one_of("any"), many(ITEM, 3, unlike=1)))}, {"weight": 3}),
   set_slot_quantity=({**SLOT, "quantity": or_none(one_of("1", "2", "3", "", "level_avg", "nothing"))}, {"weight": 3}),
   set_slot_afterwards=({**SLOT, "after": or_none(one_of("kept", "consumed", "changed", "x"))}, {"weight": 2}),
   set_slot_role=({**SLOT, "role": mixed(NEW, ROLE)}, {"weight": 6, "runs": slot_role}),
   set_slot_requires=({**SLOT, "requires": one_of("", "level > 3", "level >", " bond > 2 ", "has_type.fire", "x")},
                      {"weight": 2, "runs": slot_requires}),
   add_table=({"name": METHOD, "table": mixed(NEW, one_of("kinds")), "key": mixed(FIELD, one_of("type", "x"))},
              {"weight": 3}), remove_table=TABLE,
   rename_table=({"name": TABLE["name"], "old": TABLE["table"], "new": NEW}, {"weight": 2}),
   set_table=({**TABLE, **fitting("part", "value",
                                  {"key": mixed(FIELD, one_of("type", "x")), "symmetric": FLAG,
                                   "inputs": one_of([0, 1], [1, 0], [0, 0], [1, 2])})},
              {"weight": 2, "runs": table}),
   set_cell=({**TABLE, "a": group, "b": group, "value": or_none(group)}, {"weight": 6}),
   add_rule=({"name": METHOD, "rule": rule, "at": maybe(INDEX)}, {"weight": 6}), remove_rule=RULE,
                       move_rule={**RULE, "delta": DELTA},
   set_rule=({**RULE, "parts": rule_parts}, {"weight": 6, **parts("set_rule")}),
   set_chance=({**RULE, "value": or_none(expression), "out_of": maybe(number(0, 200))}, {"weight": 3}),
                       set_weight=({**RULE, "value": or_none(mixed(expression, one_of("1", "3", "0")))}, {"weight": 3}),
   set_moves=({"name": METHOD, **fitting("part", "value",
                                         {"limit": number(-1, 5),
                                          "chooser": one_of("ordered", "random", "player", "x"), "fill": FLAG,
                                          "push": FLAG})},
              {"weight": 3, "runs": moves}),
   set_source=({"name": METHOD, "kind": one_of("known", "combine_moves", "shared_level_up", "teachable_known", "x"),
                "on": FLAG, "limit": number(-1, 5), "every": FLAG,
                "role": or_none(ROLE)}, {"weight": 4}),
   remove_source={"name": METHOD, "kind": one_of("known", "combine_moves", "shared_level_up", "teachable_known")},
   add_list=({"name": METHOD, "role": LIST_ROLE, "at": maybe(INDEX)}, {"weight": 4}), remove_list=LIST,
                       move_list={**LIST, "delta": DELTA},
   set_list=({**LIST, "parts": list_parts}, {"weight": 6, **parts("set_list")}),
   set_message=({"name": METHOD, "moment": one_of("unfit", "incompatible", "refused", "no_room", "combined", "x"),
                 "key": or_none(MESSAGE)}, {"weight": 3}),
   preview=({**inputs(), "state": state}, {"weight": 25, "runs": preview}))
