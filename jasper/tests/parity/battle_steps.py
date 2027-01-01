"""!Random editing steps on a battle, and the Python editor's functions for them."""
from __future__ import annotations

import inspect
from collections.abc import Callable
from random import Random
from typing import Any

## One way to make an argument from the battle's data.
Maker = Callable[[Random, dict[str, Any]], Any]
## Numbers that fields are given.
NUMBERS = (0, 1, 2, 3, 5, 8, 10, 16, 25, 50, 100, 200, 255, 256, 300, 1000, -1, 65535, 70000)
## Names that nothing has at first.
NEW_NAMES = ("nova", "zest", "quill", "two words", "", " spaced ", "Umbra", "speed", "hp", "attack", "level", "9lives")
## The lists of the kinds of conditions.
LISTS = {"status": "statuses", "weather": "weathers", "volatile": "volatiles", "side_condition": "side_conditions",
         "field_condition": "field_conditions"}
## Conditions, amounts and other expressions.
EXPRESSIONS = ("1", "level >= 5", "level + 1", "0", "100", "", "nonsense(", "species == nothing", "50", "count * 2",
               "flag.met && level > 3", "same_species", "max_hp / 8", "attack + level", "result.level", "a.level", "x")
## Code of point handlers.
CODES = ("{ modify by 1; }", "{ modify by 3 / 2; }", "{ modify by 1; message m; }", "{", "", "{ nothing at all; }")
## Points of the sample rulesets.
POINTS = ("final", "power", "attack", "defense", "speed", "accuracy", "damage", "hit", "critical", "")
## The lists whose entries have point handlers.
HOLDERS = ("passives", "items", "statuses", "weathers", "moves", "volatiles", "side_conditions", "species")
## Texts a script, a message or a label can be.
WORDS = ("hello", "", "fainted", "script_a", "HP", "Attack", "a rather long label that is refused", "message", "none")


def names_of(data: dict[str, Any], key: str) -> list[str]:
   """!The names of a list's entries.
   @param data  the battle with its structure
   @param key   the list
   @return the names
   """
   entries = data.get(key)
   if isinstance(entries, dict):
      return list(entries)
   return [e["name"] if isinstance(e, dict) else e for e in entries or []
           if isinstance(e, str) or (isinstance(e, dict) and isinstance(e.get("name"), str))]


def made(spec: str, random: Random, data: dict[str, Any], given: list[Any]) -> Any:
   """!One argument.
   @param spec    what it is: a kind, `@list`, `a|b|c`, or one of these after `?` for perhaps nothing
   @param random  the random numbers
   @param data    the battle with its structure
   @param given   the arguments before it
   @return its value
   """
   if spec.startswith("?"):
      return None if random.random() < 0.35 else made(spec[1:], random, data, given)
   if spec.startswith("*"):
      return [made(spec[1:], random, data, given) for _ in range(random.randrange(4))]
   if spec.startswith("@"):
      key = LISTS.get(given[0], given[0]) if spec == "@0" else spec[1:]
      names = names_of(data, key)
      return random.choice(names) if names and random.random() > 0.05 else "nothing"
   if "|" in spec:
      return random.choice(spec.split("|"))
   makers: dict[str, Callable[[], Any]] = {
      "new": lambda: random.choice(NEW_NAMES), "word": lambda: random.choice(WORDS),
      "n": lambda: random.choice(NUMBERS), "i": lambda: random.randrange(5), "by": lambda: random.choice((-1, 1)),
      "at": lambda: random.choice((None, 0, 1, 9)), "bool": lambda: random.random() < 0.5,
      "expr": lambda: random.choice(EXPRESSIONS), "pair": lambda: [random.choice((-6, 0, 1)), random.choice((1, 6, 9))],
      "value": lambda: random.choice((random.choice(NUMBERS), random.choice(WORDS), None, True, False)),
      "low": lambda: -random.randrange(6), "few": lambda: random.randrange(6),
      "inputs": lambda: random.choice(([0, 1], [1, 0], [0, 2])),
      "message": lambda: random.choice([*names_of(data, "messages"), "nothing"]),
      "holder": lambda: random.choice(HOLDERS), "point": lambda: random.choice(points_of(data)),
      "code": lambda: random.choice(CODES),
      "slot": lambda: random.randrange(3), "field": lambda: part_of(random, data, given),
      "role": lambda: random.choice(roles_of(data)), "stat": lambda: random.choice([*names_of(data, "stats"), "none"]),
      "rule": lambda: random.choice(({"expression": "first.species"}, {"table": "t", "pick": "first"}, {}, {
         "recipe": ["any", {"field": "x"}], "result": (names_of(data, "species") or ["x"])[0]})),
   }
   return makers[spec]()


def points_of(data: dict[str, Any]) -> list[str]:
   """!The names of points: those of the ruleset, where the data has it, and others.
   @param data  the battle with its structure
   @return the names
   """
   return [*data.get("ruleset points", ()), *POINTS]


def roles_of(data: dict[str, Any]) -> list[str]:
   """!The names of the record's roles and some it does not have.
   @param data  the battle with its structure
   @return the names
   """
   record = data.get("record")
   roles = record.get("roles") if isinstance(record, dict) else None
   listed = names_of({"roles": roles}, "roles") + names_of(data, "record")
   return [*listed, "exp", "held_item", "friendship", "nothing"]


def part_of(random: Random, data: dict[str, Any], given: list[Any]) -> str:
   """!A key of the entry that the first arguments name.
   @param random  the random numbers
   @param data    the battle with its structure
   @param given   a list and a name
   @return the key
   """
   entry = next((e for e in data.get(LISTS.get(given[0], given[0])) or [] if isinstance(e, dict)
                 and e.get("name") == given[1]), {})
   return random.choice([k for k in entry if k != "name"] or ["power"])


## Every step's arguments.
STEPS: dict[str, str] = {
   "battle.add_entry": "moves|species|items|passives|types|parties|traits ?new|zeta ?@0 bool",
   "battle.rename_entry": "moves|species|items|passives|types|parties|traits|presenters @0 new",
   "battle.remove_entry": "moves|species|items|passives|types|parties|traits|presenters @0",
   "battle.move_entry": "moves|species|items|passives|types|parties @0 by",
   "battle.set_field": "moves|species|items|passives|types|parties @0 field value",
   "species_growth.add_transform": "@species @species expr ?*level_up|item|trade|step bool ?@species",
   "species_growth.remove_transform": "@species i", "species_growth.move_transform": "@species i by",
   "species_growth.add_form": "@species new ?expr ?*level_up|item|switch_in",
   "species_growth.remove_form": "@species @forms", "species_growth.set_yield": "@species stat ?n",
   "ai.add_profile": "new ?@ai_profiles at", "ai.remove_profile": "@ai_profiles",
   "ai.rename_profile": "@ai_profiles new",
   "ai.move_profile": "@ai_profiles by", "ai.set_default": "@ai_profiles",
   "ai.set_party_profile": "@parties ?@ai_profiles",
   "ai.remove_rule": "@ai_profiles rules|switching|items i", "ai.move_rule": "@ai_profiles rules|switching|items i by",
   "ai.set_rule_arg": "@ai_profiles rules|switching|items i weight|chance|value|percent ?n",

   "inventory.set_item_field": "@items pocket|use|target|key|consumed|holdable|allow_eggs ?word|"
                                "field|battle|both|none|member|battler",
   "inventory.add_use_handler": "@items use_field|use_battle", "inventory.add_shop": "new",
   "inventory.remove_shop": "@shops", "inventory.rename_shop": "@shops new",
   "inventory.add_shop_item": "@shops @items at",
   "inventory.remove_shop_item": "@shops @items",
   "unowned_items.set_item": "@species @items 1/10|1/2|0|x|5%|1/3", "unowned_items.remove_item": "@species @items",
   "unowned_items.move_item": "@species @items by", "unowned_items.set_roll": "?n first|none|again",
   "stats.add_stat": "new ?word ?expr at", "stats.remove_stat": "@stats", "stats.move_stat": "@stats by",
   "stats.rename_stat": "@stats new", "stats.set_flag": "@stats pool|order|odds|stage|trait bool",
   "stats.set_text": "@stats label|formula|short|transfer ?word",
   "chart.add_tier": "new ?n ?double|half|immune|none ?message at", "chart.remove_tier": "@effect_tiers ?@effect_tiers",
   "chart.rename_tier": "@effect_tiers new", "chart.move_tier": "@effect_tiers by", "chart.set_q8": "@effect_tiers n",
   "chart.set_message": "@effect_tiers ?message", "chart.set_matchup": "@types @types value",
   "stages.add_stage": "stat|accuracy|crit ?new ?stat ?pair at", "stages.remove_stage": "@stages",
   "stages.move_stage": "@stages by", "stages.rename_stage": "@stages new", "stages.set_label": "@stages ?word",
   "stages.set_stat": "@stages stat", "stages.set_range": "@stages low few",
   "stages.set_mode": "@stages table|formula ?expr",
   "stages.set_entry": "@stages few 2/3|1|x|300/100|0",
   "categories.set_type_category": "@types @categories", "categories.set_mode": "move|type ?@categories",
   "categories.set_hit": "bool ?@categories", "categories.set_hit_category": "@types @categories",
   "categories.add_category": "new ?stat ?stat at", "categories.set_damage": "@categories ?stat ?stat",
   "categories.rename_category": "@categories new", "categories.remove_category": "@categories",
   "categories.move_category": "@categories by",
   "flags.add_name": "move_flags|tags new at", "flags.remove_name": "move_flags|tags @0",
   "flags.rename_name": "move_flags|tags @0 new", "flags.move_name": "move_flags|tags @0 by",
   "flags.set_weather_suppress_tag": "?@tags", "encounter_rules.set_rule": "when|hook_when expr",
   "conditions.add_record": "status|weather|volatile|side_condition|field_condition new ?@0 at",
   "conditions.remove_record": "status|weather|volatile|side_condition|field_condition @0",
   "conditions.rename_record": "status|weather|volatile|side_condition|field_condition @0 new",
   "conditions.move_record": "status|weather|volatile|side_condition|field_condition @0 by",
   "conditions.set_field": "status|weather|volatile|side_condition|field_condition @0 field value",
   "recruit.enable": "", "recruit.disable": "", "recruit.set_checks": "few", "recruit.set_rate": "?@species_fields",
   "recruit.set_item_role": "?role", "recruit.set_owned": "refuse|allow|party|storage|word",
   "recruit.set_status_bonus": "@statuses ?n", "recruit.set_keep": "*hp|status|moves|held_item",
   "recruit.set_refusal_consumes": "*full|owned|trainer",
   "recruit.set_message": "throw|caught|broke_free|full|refused ?message",
   "recruit.set_break_free": "*message", "recruit.add_pipeline": "", "recruit.set_recruit_logic": "@items n ?n",
   "turn.set_bracket": "move|item|switch|run|recruit value",
   "turn.set_choice": "tie|order|speed_tie ?random|first|slot",
   "turn.set_effect_order": "?*move|ability|passive|item|status|field",
   "turn.move_source": "passive|item|status|field|side by",
   "turn.add_phase": "end_of_turn|residual|weather|status|expire at", "turn.remove_phase": "i",
   "turn.move_phase_to": "i i", "turn.set_phase_sources": "i ?*passive|item|status|field",
   "turn.set_phase_each": "i ?battler|once|side", "turn.reset": "turn|effect_order|phases|order",
   "turn.add_format": "new ?@formats at", "turn.rename_format": "@formats new", "turn.remove_format": "@formats",
   "turn.move_format": "@formats by", "turn.set_sides": "@formats few few",
   "turn.set_place": "@formats layout|stands i n n",
   "turn.set_format_field": "@formats range|party_max|on_target_fainted value",
   "record.set_move_slots": "few", "record.set_party_size": "few",
   "record.add_engine_role": "exp|held_item|friendship|status|ball|ot_id|personality|nickname at",
   "record.add_custom_role": "new 1|4|8|16|32 ?few ?n at", "record.remove_role": "role",
   "record.move_role_to": "role i",
   "record.move_role": "role by", "record.rename_role": "role new", "record.set_role": "role count|default|width ?n",
   "record.set_stored": "role bool", "record.set_transfer_default": "stat ?n ?role",
   "resources.add_resource": "new battler|move|side ?word ?stat ?new at", "resources.remove_resource": "@resources",
   "resources.move_resource": "@resources by", "resources.rename_resource": "@resources new",
   "resources.set_scope": "@resources battler|move",
   "resources.set_resource": "@resources label|stat|max|raises|persist value",
   "resources.set_cost": "@moves @resources value", "resources.reset_cost": "@moves",
   "species_fields.add_field": "new 1|8|16|32|5 ?n at", "species_fields.remove_field": "@species_fields",
   "species_fields.rename_field": "@species_fields new", "species_fields.move_field": "@species_fields by",
   "species_fields.set_width": "@species_fields 1|8|16|32|5", "species_fields.set_default": "@species_fields value",
   "species_fields.set_value": "@species @species_fields value",
   "species_fields.set_values": "@species_fields *red|blue|green",
   "species_fields.rename_value": "@species_fields red|blue|green new",
   "progression.set_policy": "learn|exp_policy|full|when_full|choose ?ask|replace_first|skip|all|participants",
   "progression.add_entry": "role random_range|constant|derived at", "progression.remove_entry": "i",
   "progression.move_entry_to": "i i", "progression.set_role": "i role",
   "progression.set_way": "i random_range|constant|derived",
   "progression.set_random": "i 0|1|x|level 5|31|2|level", "progression.set_order": "i ?ascending|any|word",
   "progression.set_constant": "i n", "progression.set_derived": "i expr ?pair", "progression.reset_generation": "",
   "transformation.set_cancel": "*level_up|item|trade", "transformation.set_blocked": "?expr",
   "transformation.set_learn": "?bool", "transformation.set_form_role": "?role",
   "transformation.add_context": "new ?*day|night|dusk ?pair ?value", "transformation.remove_context": "@context",
   "transformation.enable_training": "expr", "transformation.disable_training": "",
   "transformation.set_training": "gain|total|each|cap|step value",
   "transformation.set_yield_field": "stat ?@species_fields",
   "field_effects.add_effect": "new ?steps|turns|word at", "field_effects.remove_effect": "@field_effects",
   "field_effects.rename_effect": "@field_effects new", "field_effects.move_effect": "@field_effects by",
   "field_effects.set_unit": "@field_effects steps|word",
   "field_effects.set_stack": "@field_effects refuse|replace|add|longest",
   "field_effects.set_expiry": "@field_effects word", "field_effects.set_persists": "@field_effects bool",
   "field_effects.set_item_field_effect": "@items @field_effects n",
   "step_effects.add_effect": "new n at", "step_effects.remove_effect": "@step_effects",
   "step_effects.rename_effect": "@step_effects new", "step_effects.move_effect": "@step_effects by",
   "step_effects.set_every": "@step_effects n", "step_effects.set_damage": "@step_effects expr",
   "step_effects.set_message": "@step_effects damage|fainted|wiped|survived ?message",
   "step_effects.set_script": "@step_effects ?word",
   "field_actions.add_action": "new word menu|tile|object|word ?word at",
   "field_actions.remove_action": "@field_actions",
   "field_actions.rename_action": "@field_actions new", "field_actions.move_action": "@field_actions by",
   "field_actions.set_requires": "@field_actions expr", "field_actions.set_ask": "@field_actions bool",
   "field_actions.set_prompt": "@field_actions word", "field_actions.set_script": "@field_actions word",
   "combination.add_method": "new few at", "combination.remove_method": "@combine_methods",
   "combination.rename_method": "@combine_methods new", "combination.move_method": "@combine_methods by",
   "combination.set_label": "@combine_methods word", "combination.set_kind": "@combine_methods nursery|immediate|word",
   "combination.set_delivery": "@combine_methods immediate|egg",
   "combination.set_afterwards": "@combine_methods kept|consumed|x",
   "combination.set_held_items": "@combine_methods lost|bag|result", "combination.set_result_chooser":
   "@combine_methods first|player|random|best", "combination.set_allow_eggs": "@combine_methods bool",
   "combination.set_from_boxes": "@combine_methods bool", "combination.set_level": "@combine_methods expr",
   "combination.set_value": "@combine_methods odds|fee ?expr", "combination.set_count": "@combine_methods few few",
   "combination.set_slot_item": "@combine_methods slot ?@items",
   "combination.set_slot_quantity": "@combine_methods slot ?1|2|level",
   "combination.set_slot_afterwards": "@combine_methods slot ?kept|consumed|changed|x",
   "combination.set_slot_requires": "@combine_methods slot ?expr",
   "combination.rename_slot": "@combine_methods slot new",
   "combination.set_message": "@combine_methods unfit|refused|combined|x ?message",
   "combination.add_table": "@combine_methods t|u|new type|x|kind", "combination.remove_table": "@combine_methods t|u",
   "combination.rename_table": "@combine_methods t|u u|t|v",
   "combination.set_table": "@combine_methods t|u ?type|x ?bool ?inputs",
   "combination.set_cell": "@combine_methods t|u @types @types ?@types",
   "combination.add_rule": "@combine_methods rule at",
   "combination.remove_rule": "@combine_methods i", "combination.move_rule": "@combine_methods i by",
   "combination.set_rule": "@combine_methods i when|expression|table|result|x ?expr",
   "combination.set_chance": "@combine_methods i ?expr ?n", "combination.set_weight": "@combine_methods i ?1|5|level|x",
   "combination.set_moves": "@combine_methods ?few ?ordered|random|player|x ?bool ?bool",

   "combination.set_source": "@combine_methods learned|combine_moves|both|level_up|known|x bool few bool "
                                "?first|second|x",
   "combination.remove_source": "@combine_methods learned|combine_moves|both|level_up|known",
   "combination.add_list": "@combine_methods role at", "combination.remove_list": "@combine_methods role",
   "combination.move_list": "@combine_methods role by",
   "combination.set_list": "@combine_methods role limit|chooser|fill|amount|names|from|x value",
   "nursery.set_refusal": "recruit|storage|trade|bench new bool", "nursery.set_transfer_eggs": "allow|refuse|x",
   "nursery.enable_eggs": "role role @species_fields @step_effects", "nursery.disable_eggs": "",
   "nursery.set_egg": "cycles_field|step_effect|hatch_script|name|sprite|sprite_field ?word",
   "nursery.enable_nursery": "@combine_methods @step_effects", "nursery.disable_nursery": "",
   "nursery.add_nursery": "new @combine_methods @step_effects", "nursery.remove_nursery": "@nurseries",
   "nursery.rename_nursery": "@nurseries new", "nursery.move_nursery": "@nurseries by",
   "nursery.set_nursery": "slots|method|check|scale|gain|fee value ?@nurseries",
   "holders.set_announce": "passives|items @0 bool", "holders.add_handler": "holder @0 point code at",
   "holders.set_handler": "holder @0 i ?point ?code", "holders.remove_handler": "holder @0 i",
   "holders.move_handler": "holder @0 i by",
   "passive_slots.add_slot": "new bool at", "passive_slots.remove_slot": "@passive_slots",
   "passive_slots.rename_slot": "@passive_slots new", "passive_slots.move_slot": "@passive_slots by",
   "passive_slots.set_rolled": "@passive_slots bool", "pockets.add_pocket": "new ?word n at",
   "pockets.remove_pocket": "@pockets", "pockets.rename_pocket": "@pockets new", "pockets.move_pocket": "@pockets by",
   "pockets.set_label": "@pockets word", "pockets.set_sort": "@pockets added|index|name|x",
   "pockets.set_number": "@pockets capacity|quantity_max n", "pockets.move_items": "@pockets ?@pockets",
   "storage.enable": "n few", "storage.disable": "", "storage.set_field": "box_count|box_size n",
   "storage.set_names": "word|Box|Kiste-{n}|{n}", "storage.rename_box": "i word",
   "delayed_hits.add_hit": "new at", "delayed_hits.remove_hit": "@delayed_hits",
   "delayed_hits.rename_hit": "@delayed_hits new", "delayed_hits.move_hit": "@delayed_hits by",
   "delayed_hits.set_at_use": "@delayed_hits *stats|stages|level|types|target_defense|x",
   "delayed_hits.set_flag": "@delayed_hits typed|crit|x bool", "delayed_hits.set_accuracy": "@delayed_hits n",
   "delayed_hits.set_miss_message": "@delayed_hits message|word",
   "calls.add_list": "new n", "calls.add_method": "new ?@call_lists", "calls.remove": "call_lists|call_methods @0",
   "calls.rename": "call_lists|call_methods @0 new", "calls.move": "call_lists|call_methods @0 by",
   "calls.set_list": "@call_lists capacity|label|full value",
   "calls.set_method": "@call_methods list|chance|label|when value",
}
## Steps whose Python function takes the whole project first.
OF_PROJECT = {"inventory.add_use_handler", "recruit.set_recruit_logic", "field_effects.set_item_field_effect"}
## Steps whose result is compared too.
WITH_RESULT = {"battle.rename_entry", "battle.add_entry", "battle.move_entry"}


def step(random: Random, data: dict[str, Any], names: list[str]) -> list[Any]:
   """!A random step.
   @param random  the random numbers
   @param data    the battle with its structure
   @param names   the steps to choose from
   @return its name and arguments
   """
   name = random.choice(names)
   given: list[Any] = []
   for spec in STEPS[name].split():
      value = made(spec, random, data, given)
      given.append(int(value) if isinstance(value, str) and value.isdigit() and name.split(".")[0] in
                   ("record", "species_fields") and spec[:1] in "1" else value)
   return [name, *given]


def function_of(name: str) -> Callable[..., Any]:
   """!The Python editor's function for a step.
   @param name  the step
   @return a function that takes the project and the step's arguments
   """
   from capsule_studio.core import ai, battle, holders, inventory, species_growth, unowned_items
   from capsule_studio.core import structure as package
   import importlib

   module_name, function = name.split(".")
   module = {"ai": ai, "battle": battle, "holders": holders, "inventory": inventory, "species_growth": species_growth,
             "unowned_items": unowned_items}.get(module_name) or \
      importlib.import_module(f"{package.__name__}.{module_name}")
   special = SPECIAL.get(name)
   if special is not None:
      return lambda project, *a: special(module, project, *a)
   found = getattr(module, function)
   first = next(iter(inspect.signature(found).parameters))
   return lambda project, *a: found(project if first == "project" else project.battle, *a)


def set_rule(module: Any, project: Any, key: str, text: str) -> Any:
   """!Sets or clears one of the two rules that choose who meets a wild creature.
   @param module   the editor's core.encounter_rules module
   @param project  the project
   @param key      "when", or the other rule's key
   @param text     the rule; blank clears it
   @return what the edit gives
   """
   sets = module.set_lead if key == "when" else module.set_hook_lead
   clears = module.clear_lead if key == "when" else module.clear_hook_lead
   return sets(project.battle, text) if text.strip() else clears(project.battle)


## Steps that Python has under another name or with another order of arguments.
SPECIAL: dict[str, Callable[..., Any]] = {
   "pockets.set_label": lambda m, p, n, v: m.set_field(p.battle, n, "label", v),
   "pockets.set_sort": lambda m, p, n, v: m.set_field(p.battle, n, "sort", v),
   "pockets.set_number": lambda m, p, n, key, v: m.set_field(p.battle, n, key, v),
   "holders.add_handler": lambda m, p, key, n, point, code, at: m.add_handler(p.battle, key, n, point, code,
                                                                              m.point_choices(p, key), at),
   "holders.set_handler": lambda m, p, key, n, i, point, code: m.set_handler(p.battle, key, n, i, point, code,
                                                                             m.point_choices(p, key)),
   "species_growth.add_form": lambda m, p, s, n, w, on: m.add_form(p.battle, s, n, w, on),
   "ai.remove_rule": lambda m, p, n, which, i: m.remove_rule(p.battle, n, i, which),
   "ai.move_rule": lambda m, p, n, which, i, by: m.move_rule(p.battle, n, i, by, which),
   "ai.set_rule_arg": lambda m, p, n, which, i, key, v: m.set_rule_arg(p.battle, n, i, key, v, which),
   "unowned_items.set_roll": lambda m, p, n, empty: m.set_roll(p.battle, n, empty),
   "stats.set_flag": lambda m, p, *a: m.set_stat(p.battle, *a),
   "stats.set_text": lambda m, p, *a: m.set_stat(p.battle, *a),
   "chart.set_q8": lambda m, p, n, v: m.set_tier(p.battle, n, "q8", v),
   "chart.set_message": lambda m, p, n, v: m.set_tier(p.battle, n, "message", v),
   "stages.set_label": lambda m, p, n, v: m.set_stage(p.battle, n, "label", v),
   "stages.set_stat": lambda m, p, n, v: m.set_stage(p.battle, n, "stat", v),
   "stages.set_range": lambda m, p, n, low, high: m.set_stage(p.battle, n, "range", [low, high]),
   "categories.set_mode": lambda m, p, mode, usual: m.set_mode(p.battle, mode, usual),
   "encounter_rules.set_rule": lambda m, p, key, text: set_rule(m, p, key, text),
   "recruit.enable": lambda m, p: m.enable(p.battle),
   "recruit.set_checks": lambda m, p, v: m.set_field(p.battle, "checks", v),
   "recruit.set_rate": lambda m, p, v: m.set_field(p.battle, "rate", v),
   "recruit.set_item_role": lambda m, p, v: m.set_field(p.battle, "item_role", v),
   "recruit.set_owned": lambda m, p, v: m.set_field(p.battle, "owned", v),
   "recruit.add_pipeline": lambda m, p: m.add_pipeline(p.ruleset),
   "recruit.set_recruit_logic": lambda m, p, i, b, r: m.set_recruit_logic(p, i, b, rate=r),
   "turn.set_sides": lambda m, p, n, a, b: m.set_sides(p.battle, n, [a, b]),
   "record.set_stored": lambda m, p, n, on: m.set_stored(p.battle, n, on),
   "species_fields.set_width": lambda m, p, n, v: m.set_field(p.battle, n, "width", v),
   "species_fields.set_default": lambda m, p, n, v: m.set_field(p.battle, n, "default", v),
   "transformation.set_cancel": lambda m, p, v: m.set_transformation(p.battle, "cancel", v),
   "transformation.set_blocked": lambda m, p, v: m.set_transformation(p.battle, "blocked", v),
   "transformation.set_learn": lambda m, p, v: m.set_transformation(p.battle, "learn", v),
   "transformation.set_form_role": lambda m, p, v: m.set_transformation(p.battle, "form_role", v),
   "combination.rename_slot": lambda m, p, n, k, role: m.set_slot(p.battle, n, k, role=role),
   "combination.set_slot_requires": lambda m, p, n, k, t: m.set_slot(p.battle, n, k, requires=t, clear_requires=not t),
   "combination.set_rule": lambda m, p, n, k, key, v: m.set_rule(p.battle, n, k, **{key: v}),
   "combination.set_list": lambda m, p, n, role, key, v: m.set_list(p.battle, n, role, **{key: v}),
}
