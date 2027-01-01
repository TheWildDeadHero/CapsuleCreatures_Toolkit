"""!Random `battle` commands about how battles work: the battle's context, conditions, stages, the chart's tiers,
resources, field effects and actions, combinations, calls."""
from __future__ import annotations

import json
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
   from compare_battle_commands import Battle


def section(battle: Battle, key: str) -> dict[str, Any]:
   """!A section of the structure.
   @param battle  the battle
   @param key     its key
   @return it; empty when it is none
   """
   found = battle.structure.get(key)
   return found if isinstance(found, dict) else {}


def words_of(value: Any) -> list[str]:
   """!The texts of a list that can stand on a command line.
   @param value  the list
   @return them; one word when there are none
   """
   found = [v for v in value if isinstance(v, str) and v and not v.startswith("-")] if isinstance(value, list) else []
   return found or ["none"]


def names_of(rows: Any) -> list[str]:
   """!The names of a list's entries.
   @param rows  the list
   @return them; one word when there are none
   """
   return words_of([r.get("name") for r in rows if isinstance(r, dict)] if isinstance(rows, list) else [])


def context(battle: Battle) -> list[str]:
   """!Commands about the battle's context.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   key = pick(["encounter_methods", "map_kinds", "battle_kinds", "times_of_day", *["battle_kinds"] *
               2, "x"] if rng.random() < 0.9 else ["battle_kinds"])
   names = words_of(section(battle, "battle_context").get(key))
   if key == "times_of_day" and names == ["none"]:
      names = ["light", "dark", "night", "day"]
   name = pick([*names, *names, "x"])
   new = pick(["fresh", "", " spaced ", "Bad!", "wild", pick(names)])
   changed = [new if n == name else n for n in names]
   return [
      "context",
      *pick([["show"
              ], *[["set", key, *pick([changed, changed, names[1:], [*names, new], [], names[::-1], ["x", "x"]])]] * 4,
             *[["rename", key, name, new]] * 4, *[["uses", key, name]] * 2, ["clear", key],
             ["from-world", pick(["world/world.json", "data/world.json", "nothing.json", "battle.json"])],
             ["check", pick(["world/world.json", "data/world.json", "nothing.json", "battle.json"])]])
   ]


def stages(battle: Battle) -> list[str]:
   """!Commands about the stages.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   rows = [r for r in battle.structure.get("stages") or [] if isinstance(r, dict)]
   names = words_of([r.get("name", r.get("stat")) for r in rows])
   name = pick([*names, *names, *names, "x"])
   stat = pick([*battle.names("stats"), "x"])
   kind = pick(["stat", "stat", "accuracy", "evasion", "crit", "x"])
   formula = pick([*(battle.ruleset.get("formulas") or {}), "x", ""])
   new = pick(["fresh", "", " spaced ", "Bad!", "acc2", pick(names)])
   # pylint: disable-next=unnecessary-lambda-assignment
   entry = lambda: pick(["3/2", "2/3", "1/16", "1/1", "0/1", " 5 / 4 ", "x", "[3,2]", "[1,0]", "1/0", "7", "[true,1]"])
   spread = lambda: pick([["-6", "6"], ["0", "4"], ["-2", "3"], ["-15", "15"], ["1", "2"], ["-16", "0"], ["0", "0"],
                          ["x", "1"]])   # pylint: disable=unnecessary-lambda-assignment
   field = pick(
      [["label", pick(["Attack", "", " Ed ", "null", "12", "é"])], ["stat", pick([stat, stat, "null"])],
       ["range", pick(["[-6,6]", "[0,4]", "[-2,3]", "[1,2]", "null", "5", "[0,0]"])], ["range", "[-3,3]"],
       ["table", pick(["null", "[]", '["1/2","1/1","3/2"]', "[[1,2],[1,1],[2,1]]", '["1/2","x","3/2"]', "x"])],
       ["formula", pick([formula, "null"])], ["x", "1"]])
   return [
      "stage", *pick(
         [["list"], *[[
            "add", kind, *battle.maybe("--name", new),
            *battle.maybe("--stat", stat, chance=0.9 if kind == "stat" else 0.05), *battle.maybe("--range", *spread()),
            *battle.maybe("--label", new), *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
         ]] * 4, *[["remove", name]] * 4, [
            "move", name, pick(["up", "down"])
         ], ["move", name, pick(["up", "down"])], *[["rename", name, new]] * 3, *[["set", name, *field]] * 6,
          *[["mode", name, pick(["table", "formula", "none", "x"]), *battle.maybe(formula, chance=0.7)]] * 3,
          *[["entry", name, str(rng.randrange(-7, 8)), entry()]] * 4,
          ["preview", name, *battle.maybe("--value", pick(["1", "255", "-7", "0", "x"]))], ["preview", name]])
   ]


def tiers(battle: Battle) -> list[str]:
   """!Commands about the chart's tiers.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   names = names_of(section(battle, "chart").get("tiers"))
   name = pick([*names, *names, *names, "x"])
   new = pick(["fresh", "", " spaced ", "Bad!", "third", pick(names)])
   # pylint: disable-next=unnecessary-lambda-assignment
   number = lambda: pick(["256", "128", "300", "512", "0", "65535", "65536", "-1", "85", "1024", "x"])
   message = lambda: pick([
      "no_effect", "super_effective", "not_very_effective", "x", "",
      pick([*(battle.battle.get("messages") or {
         "x": 0
      })])
   ])   # pylint: disable=unnecessary-lambda-assignment
   field = pick([["q8", pick([number(), number(), "null", "1.5", "true"])], ["q8", number()],
                 ["decisive", pick(["zero", "ko", "null", "x", "1"])],
                 ["message", pick([message(), message(), "null"])],
                 ["shade", pick(["#aabbcc", "#AABBCC", "null", "red", "#12345", "5"])], ["x", "1"]])
   option = pick([["combine", pick(["exponent", "product", "q8", "null", "x"])],
                  ["default", pick([name, name, "null", "5"])],
                  ["types_per_species", pick(["1", "2", "3", "4", "0", "5", "null", "x"])],
                  ["added_types", pick(["0", "1", "2", "4", "null", "-1"])], ["above",
                                                                              pick([message(), "null"])],
                  ["below", pick([message(), "null"])], ["x", "1"]])
   return [
      "tier", *pick([["list"], ["list"], *[[
         "add", new, *battle.maybe("--q8", number(), chance=0.6),
         *battle.maybe("--decisive", pick(["zero", "ko", "x"])), *battle.maybe("--message", message(), chance=0.2),
         *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
      ]] * 4, *[["remove", name, *battle.maybe("--to", pick([*names, "x"]), chance=0.7)]] * 4,
                     *[["move", name, pick(["up", "down"])]] * 2, *[["rename", name, new]] * 3,
                     *[["set", name, *field]] * 6, *[["option", *option]] * 5])
   ]


def plain_names(battle: Battle) -> list[str]:
   """!Commands about the move flags and the tags.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   word, key = pick([("flag", "move_flags"), ("tag", "tags")])
   names = words_of(battle.structure.get(key))
   name = pick([*names, *names, *names, "x"])
   new = pick(["fresh", "", " spaced ", "Bad!", "é", pick(names)])
   extra = [["weather-suppress"], ["weather-suppress", pick([name, "none"])]] if word == "tag" else [["list"]]
   return [
      word, *pick(
         [["list"], *[["add", new, *battle.maybe("--at", pick(["0", "2", "99", "-1"]))]] * 3, *[["remove", name]] * 3,
          *[["rename", name, new]] * 3, *[["move", name, pick(["up", "down"])]] * 2, *extra])
   ]


def categories(battle: Battle) -> list[str]:
   """!Commands about the move categories.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   names = names_of(battle.structure.get("categories"))
   name = pick([*names, *names, *names, "x"])
   kind = pick([*battle.names("types"), "x"])
   new = pick(["fresh", "", " spaced ", "Bad!", "psychic", pick(names)])
   stat = lambda: pick([*battle.names("stats"), "none", "x"])   # pylint: disable=unnecessary-lambda-assignment
   # pylint: disable-next=unnecessary-lambda-assignment
   damage = lambda: pick([[stat(), stat()], ["attack", "defense"], ["none", "none"]])
   pair = damage()
   return [
      "category", *pick(
         [["list"], *[[
            "add", new, *battle.maybe("--offense", pair[0], chance=0.7),
            *battle.maybe("--defense", pair[1], chance=0.7), *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
         ]] * 3, *[["damage", name, *damage()]] * 3, *[["remove", name]] * 2, *[["rename", name, new]] * 2,
          ["move", name, pick(["up", "down"])
           ], *[["mode", pick(["type", "type", "move", "x"]), *battle.maybe("--default", name, chance=0.4)]] * 3,
          *[["type", kind, name]] * 3,
          *[["hit", pick(["on", "on", "off", "x"]), *battle.maybe("--default", name, chance=0.4)]] * 2,
          *[["hit-type", kind, name]] * 3])
   ]


## The kinds of conditions and the structure's lists of them.
CONDITIONS = {
   "status": "statuses",
   "weather": "weathers",
   "volatile": "volatiles",
   "side_condition": "side_conditions",
   "field_condition": "field_conditions"
}


def condition_value(battle: Battle, key: str) -> str:
   """!A value for a field of a condition, right more often than wrong.
   @param battle  the battle
   @param key     the field
   @return its text
   """
   pick = battle.rng.choice
   flag = pick([*words_of(battle.structure.get("move_flags")), "x"])
   tag = pick([*words_of(battle.structure.get("tags")), "x"])
   kinds = [pick([*battle.names("types"), "x"]) for _ in range(2)]
   # pylint: disable-next=unnecessary-lambda-assignment
   listed = lambda names: json.dumps(pick([names, names[:1], [], [names[0], names[0]], names[0]]))
   numbers = ["[1, 3]", "[0, 0]", "[2, 2]", "[5, 2]", "[1, 300]", "[1]", "[true, 2]", "[1, 200]", "[0, 7]"]
   share = [
      "1/8", "1/16", "0", "", " 1/4 ", "1.5", "300", "x", "[1, 8]", "0/3", "0.0001", "true", "false", "1/0", "-1/8"
   ]
   fields = {
      "residual":
      share,
      "skip":
      share,
      "cure":
      share,
      "escalating": ["true", "false", "15", "4", "0", "256", '{"cap": 3}', '{"cap": 15}', '{"x": 3}', "x", "1.5"],
      "turns": [*numbers, "5", "0", "256", "true", "x"],
      "immune_types": [listed(kinds)],
      "thawed_by_move": [flag, "5"],
      "thawed_by_hit": [kinds[0], "5"],
      "cured_on_switch": ["true", "false", "1"],
      "color": ["5", "0", "256", "x"],
      "tags": [listed([tag, tag, "y"])],
      "layers": ["1", "3", "0", "255", "256"],
      "duration": [*numbers, "turn", "until_switch", "x", "5"],
      "counts": ["before_move", "end_of_turn", "x", "5"],
      "counter": ["true", "false", "x"],
      "word": ["true", "false", "0"],
      "clears_on": ['["switch"]', '["faint", "switch"]', "[]", '["switch", "faint", "battle_end"]', '["x"]', "switch"],
      "passes": ["true", "false"],
      "hud": ["true", "false"],
      "chain": [
         '{"den": 3, "cap": 4}', '{"den": 255, "cap": 8}', '{"den": 1, "cap": 1}', '{"den": 2}', "x",
         '{"den": 2, "cap": 8, "kept_by": ' + json.dumps(flag) + "}", '{"den": 3, "cap": 2, "x": 1}'
      ],
      "bound_to": ["source", "", "x", "5"],
   }
   return pick([*fields.get(key, ["1"]) * 2, "null"])


def conditions(battle: Battle) -> list[str]:
   """!Commands about the records of conditions.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   kind = pick([*CONDITIONS])
   names = names_of(battle.structure.get(CONDITIONS[kind]))
   name = pick([*names, *names, *names, "x"])
   new = pick(["fresh", "", " spaced ", "Bad!", "Mist", pick(names)])
   shared = ["tags", "turns"]
   key = pick({
      "status": [
         "residual", "escalating", "skip", "cure", *shared, "immune_types", "thawed_by_move", "thawed_by_hit",
         "cured_on_switch", "color"
      ],
      "weather": ["residual", "immune_types", *shared],
      "side_condition": ["layers", *shared],
      "field_condition":
      shared,
      "volatile": [
         "duration", "duration", "counts", "counts", "counter", "word", "clears_on", "passes", "skip", "chain", "hud",
         "tags", "bound_to"
      ]
   }[kind] * 3 + ["x"])
   slot = pick(["start", "already", "end", "skip", "inflict", "cure", "hurt", "tick", "label", "Bad", "own_slot", ""])
   text = pick(["{name} is hurt!", "Plain", "{x}", "", "é", "{amount}", "{source} binds {name}!", "{status}"])
   message = pick([*(battle.battle.get("messages") or {}), "no_effect", "missed", "x", ""])
   return [
      "condition", *pick([["budget"], *[[kind, *line] for line in [["list"], ["show", name], *[[
         "add", new, *battle.maybe("--copy", name, chance=0.5), *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
      ]] * 3, *[["remove", name]] * 3, *[["rename", name, new]] * 3, ["move", name, pick(
         ["up", "down"])], *[["set", name, key, condition_value(battle, key)]] * 10, *[[
            "text", name, slot, *pick([[text], [text], ["--message", message], ["--clear"], [], [text, "--clear"]])
         ]] * 5]]])
   ]


def listed_names(battle: Battle, key: str) -> tuple[str, str]:
   """!A name of a list of the structure, and one for a new entry.
   @param battle  the battle
   @param key     the list
   @return the two; not always right
   """
   pick = battle.rng.choice
   names = names_of(battle.structure.get(key))
   return pick([*names, *names, *names, "x"]), pick(["fresh", "fresh", "", " spaced ", "Bad!", pick(names)])


def delayed_hits(battle: Battle) -> list[str]:
   """!Commands about the delayed hits.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   name, new = listed_names(battle, "delayed_hits")
   parts = ["stats", "stages", "level", "types", "target_defense"]
   message = pick([*(battle.battle.get("messages") or {}), "failed", "missed", "x", ""])
   return [
      "delayed-hit",
      *pick([["list"], *[["add", new, *battle.maybe("--at", pick(["0", "2", "99", "-1"]))]] * 3, ["remove", name],
             *[["rename", name, new]] * 2, ["move", name, pick(["up", "down"])],
             *[["at-use", name, *pick([parts, [], rng.sample(parts, 2), ["stats", "x"], ["level", "level"]])]] * 2,
             *[["flag", name, pick(["typed", "crit", "x"]),
                pick(["on", "off", "maybe"])]] * 2,
             *[["accuracy", name, pick(["0", "90", "100", "101", "-1", "x"])]] * 2, *[["miss", name, message]] * 2])
   ]


def field_effects(battle: Battle) -> list[str]:
   """!Commands about the timed field effects.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   name, new = listed_names(battle, "field_effects")
   field = pick([["label", pick(["Ward", "", "a label that is far too long", "é", "{x}", name])],
                 ["unit", pick(["steps", "minutes", "x"])], ["stack", pick(["refresh", "add", "refuse", "x"])],
                 ["expiry", pick(["It wore off.", "", " It ended. ", "x" * 201, "say \"so\""])],
                 ["persists", pick(["on", "off", "x"])], ["x", "1"]])
   return [
      "field-effect", *pick(
         [["list"], *[[
            "add", new, *battle.maybe("--unit", pick(["steps", "minutes", "x"])),
            *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
         ]] * 3, *[["remove", name]] * 2, *[["rename", name, new]] * 3,
          ["move", name, pick(["up", "down"])], *[["set", name, *field]] * 4,
          *[["item", pick([*battle.names("items"), "x"]), name,
             pick(["100", "0", "65535", "65536", "5"])]] * 2])
   ]


def encounters(battle: Battle) -> list[str]:
   """!Commands about who leads and what runs in an encounter.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   when = pick(["level >= 5", "1", "hp > 0", "level >", "nothing", "", "  ", "stat.speed > 10", "flag.x", "1 / 0"])
   return [
      "encounter", *pick([
         *[["show"]] * 2, *[["lead", when]] * 4, *[["hook-lead", when]] * 4, ["lead-clear"], ["hook-lead-clear"],
         *[["add-global", pick(["Calm Air", "", " spaced ", "fresh", "x"])]] * 3
      ])
   ]


def field_actions(battle: Battle) -> list[str]:
   """!Commands about the field actions.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   name, new = listed_names(battle, "field_actions")
   move = str(pick([*battle.names("moves"), "x"])).lower().replace(" ", "_")
   script = pick([
      *(str(a.get("script")) for a in battle.structure.get("field_actions") or [] if isinstance(a, dict)), "field_wade",
      "no_script", ""
   ])
   requires = pick([
      f"knows.{move}", "level >= 5", "", "1", f"knows.{move} && flag.badge_1", "flag.nothing", "level >",
      "passive == passive.x", "0", "  level > 1 "
   ])
   kind = pick(["none", "behavior", "object", "tag", "x"])
   field = pick([["label", pick(["Wade", "", "a label that is far too long", "é"])], *[["requires", requires]] * 2,
                 ["ask", pick(["on", "off", "x"])], ["prompt", pick(["Use it?", "", "x" * 121, "a\nb"])],
                 ["script", script], ["x", "1"]])
   return [
      "field-action", *pick([["list"], ["choices"], *[[
         "add", new, script, *battle.maybe("--target", kind), *battle.maybe("--name", pick(
            ["water", "bush", "dark", ""])), *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
      ]] * 3, ["remove", name], *[["rename", name, new]] * 2, ["move", name, pick(["up", "down"])
                                                               ], *[["set", name, *field]] * 4,
                             *[["target", name, kind, *battle.maybe(pick(["water", "bush", ""]), chance=0.8)]] * 2,
                             *[["check", name, requires]] * 2, *[[
                                "preview",
                                pick([*battle.names("parties"), "x"]),
                                *battle.maybe("--set", pick(["flag.badge_1=1", "flag.badge_1", "var.x=-2", "x=y"]))
                             ]] * 2])
   ]


def resources(battle: Battle) -> list[str]:
   """!Commands about the resources and what moves cost.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   name, new = listed_names(battle, "resources")
   stat = pick([*names_of(battle.structure.get("stats")), "x"])
   formula = pick(["pp_max", "ep_regen", "x", "mp_cost", "null"])
   role = pick(["current_hp", "pp", "pp_ups", "current_mp", "current_ep", "hatch_counter", "egg", "bond", "null", "x"])
   move = pick([*battle.names("moves"), *battle.names("moves"), "x"])
   field = pick([["label", pick(["Mana", "", "null", "a label that is far too long", "é", "1", name])],
                 ["stat", pick([stat, stat, "null"])], ["base",
                                                        pick(["fresh", "pp", "power", "", "null", " mana "])],
                 ["max", formula], ["raises", role], *[["persist", role]] * 2,
                 ["empty", pick(["faint", "none", "null", "x"])],
                 *[["regen", pick(["2", "-3", "0", "40000", "1.5", "true", " 4 ", "null", formula])]] * 2, ["x", "1"]])
   amount = pick(["0", "1", "3", "255", "256", "65535", "-1", "null", "1.5", " 2 ", formula])
   options = [
      *battle.maybe("--label", pick(["Mana", ""])), *battle.maybe("--stat", stat),
      *battle.maybe("--base", pick(["fresh", "pp", "power"])), *battle.maybe("--at", pick(["0", "2", "99", "-1"]))
   ]
   return [
      "resource",
      *pick([["list"], *[["add", new, pick(["battler", "move", "move", "x"]), *options]] * 4, *[["remove", name]] * 2,
             *[["rename", name, new]] * 3, ["move", name, pick(
                ["up", "down"])], *[["scope", name, pick(["battler", "move", "x"])]] * 2, *[["set", name, *field]] * 7,
             ["cost", move], ["cost", move, name], ["cost", move, "--reset"], *[["cost", move, name, amount]] * 4,
             *[["base", move, name, pick(["0", "5", "255", "256", "x"])]] * 2])
   ]


def calls(battle: Battle) -> list[str]:
   """!Commands about the contact lists and the call methods.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   section_now = section(battle, "calls")
   lists, methods = names_of(section_now.get("lists")), names_of(section_now.get("methods"))
   one, method = pick([*lists, *lists, "x"]), pick([*methods, *methods, *methods, "x"])
   new = pick(["fresh", "call_back", "", "Bad", "x" * 25, pick([*lists, *methods])])
   value = pick([
      "10", "0", "", "callee.level >= 5", "callee.bond + 1", "caller.level * 2", "alike < 2", "calls + contacts",
      "nothing", "callee.level +", " 007 ", "99999999999", "flag.line_cut", "var.charm", "coming"
   ])
   small = pick(["1", "20", "0", "-1", "254", "255", "x", " 5 ", "100", "70000"])
   steps = names_of(battle.structure.get("step_effects"))
   scripts = ["call_rings", "call_arrives", "call_lost", "no_script"]
   of_list = pick([["label", pick(["Book", "", "a label that is far too long", "é"])], ["capacity", small],
                   *[["accepts", value]] * 2, ["x", "1"]])
   of_method = pick([["label", pick(["Ask", "", "a label that is far too long"])], ["list", one],
                     *[["direction", pick(["incoming", "outgoing", "x"])]] * 2, ["check",
                                                                                 pick([*steps, "x", ""])],
                     ["arrives",
                      pick(["on", "off",
                            "x"])], *[[pick(["requires", "odds", "fee", "after", "arrive_odds", "rest"]), value]] * 6,
                     *[[pick(["out_of", "arrive_out_of"]), small]] * 2, ["x", "1"]])
   place = pick(["0", "1", "2", "5", "-1", "x"])
   changed = pick([
      *[[
         "add", method,
         pick(["answered", "unanswered", "arrived", "lost", "x"]),
         pick(["bond", "mark", "egg", "x"]), value
      ]] * 3, *[["set", method, place, value]] * 2, *[["remove", method, place]] * 2, ["add", method, "lost"]
   ])
   species = battle.names("species") or ["x"]
   read = [
      w for _ in range(rng.randrange(3)) for w in
      ("--read",
       pick(["calls=3", "contacts=2", "alike=1", "coming=1", "flag.line_cut=1", "var.charm=20", "x=1", "x", "calls=x"]))
   ]
   options = [
      *battle.maybe("--level", battle.level()),
      *battle.maybe("--role", pick(["bond=70", "mark=3", "bond=x", "x=1", "level=7"])),
      *battle.maybe("--caller", pick(species), chance=0.6), *battle.maybe("--caller-level", "40"), *read
   ]
   return [
      "calls",
      *pick([["show"], *[["add-list", new, *battle.maybe("--capacity", small)]] * 2,
             *[["add-method", new, *battle.maybe("--list", one)]] * 2, ["remove-list", one], ["remove-method", method],
             *[["rename-list", one, new]] * 2, *[["rename-method", method, new]] * 2,
             [f"move-{pick(['list', 'method'])}",
              pick([one, method]), pick(["up", "down"])], *[["set-list", one, *of_list]] * 4,
             *[["set-method", method, *of_method]] * 9, *[["change", *changed]] * 5,
             *[["script", pick(["ring", "arrive", "lose", "x"]), *battle.maybe(pick(scripts), chance=0.8)]] * 2,
             *[["preview", method, pick([*species, "x"]), *options]] * 6])
   ]


## The groups of commands.
GROUPS: dict[str, Callable[[Battle], list[str]]] = {
   "context": context,
   "stages": stages,
   "tiers": tiers,
   "names": plain_names,
   "categories": categories,
   "conditions": conditions,
   "delayed": delayed_hits,
   "effects": field_effects,
   "encounters": encounters,
   "actions": field_actions,
   "resources": resources,
   "calls": calls
}
