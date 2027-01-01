"""!Random `battle` commands about a battle's structure: what creatures become, species fields, the bag and holders."""
from __future__ import annotations

import random
from typing import TYPE_CHECKING, Any

if TYPE_CHECKING:
   from compare_battle_commands import Battle

## The moments a creature can change on.
TRIGGERS = ("level", "item_use", "trade", "battle_end", "step", "script", "x")
## The lists whose entries handle points.
HANDLER_LISTS = ("moves", "passives", "items", "statuses", "volatiles", "weathers", "side_conditions", "species")


def section(battle: Battle, key: str) -> dict[str, Any]:
   """!A section of the structure.
   @param battle  the battle
   @param key     its key
   @return it; empty when it is none
   """
   found = battle.structure.get(key)
   return found if isinstance(found, dict) else {}


def names_in(rows: Any) -> list[str]:
   """!The names of a list's entries.
   @param rows  the list
   @return them; one word when there are none
   """
   names = [str(r.get("name")) for r in rows if isinstance(r, dict)] if isinstance(rows, list) else []
   return [n for n in names if n and not n.startswith("-")] or ["none"]


def growth(battle: Battle) -> list[str]:
   """!Commands about transformations, forms and training.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   grown = [
      e["name"] for e in battle.rows("species")
      if isinstance(e, dict) and isinstance(e.get("name"), str) and (e.get("transforms") or e.get("forms"))
   ]
   species = pick(grown) if grown and battle.rng.random() < 0.7 else battle.pick("species")
   own = next((e for e in battle.rows("species") if isinstance(e, dict) and e.get("name") == species), {})
   form = pick([*names_in(own.get("forms")), "base", battle.name()])
   contexts = names_in(section(battle, "transformation").get("context_values"))
   context = pick([*contexts, "time_of_day", "x"])
   stat = pick([*names_in(battle.structure.get("stats")), "x"])
   field = pick([*names_in(battle.structure.get("species_fields")), "none", "x"])
   triggers = pick([",".join(battle.rng.sample(TRIGGERS, battle.rng.randrange(1, 3))), "level", "item_use", ""])
   when = pick([
      "level >= 16", "level >= 5 and time_of_day == night", "item == item_mana_drop", "level", "", "nothing",
      "level >= 900", "0", "1", f"{context} == 1"
   ])
   index = pick(["0", "0", "1", "2", "-1", "x"])
   value = pick(["null", when, species, battle.pick("species"), triggers, "true", "false", "[]", '["level"]', "5"])
   item = battle.pick("items")
   formulas = [n for part in ("formulas", "stat_formulas") for n in (battle.ruleset.get(part) or {})] or ["x"]
   preview = [
      "transform", "preview", species,
      pick(TRIGGERS), *maybe("--item", item),
      *maybe("--context", f"{context}={pick(['0', '1', 'night', 'day', 'wild', 'x'])}"),
      *maybe(f"level={pick(['5', '16', '40', '99', '400', 'x'])}", chance=0.7),
      *maybe(pick(["form=1", "stat_genes.attack=5", "stat_training.attack=9", "friendship=200", "x=1", "x"]))
   ]
   return pick([["transform", "list", species], preview, preview, *[[
      "transform", "add", species,
      battle.pick("species"), when, *maybe("--on", triggers), *maybe("--takes-item"),
      *maybe("--also", battle.pick("species")), *maybe("--at", index)
   ]] * 2, ["transform", "remove", species, index], ["transform", "move", species, index,
                                                     pick(["up", "down"])],
                *[["transform", "set", species, index,
                   pick(["into", "when", "on", "takes_item", "also"]), value]] * 2,
                ["form", "add", species,
                 battle.name(), *maybe("--when", when, chance=0.5), *maybe("--on", triggers)],
                ["form", "remove", species, form, *maybe("--force", chance=0.6)],
                ["form", "rename", species, form, battle.name()],
                [
                   "form", "set", species, form,
                   pick(["types", "base", "passives", "front", "back", "when", "on"]),
                   pick([value, '["Fire"]', '{"attack": 9}'])
                ], ["yield", species], ["yield", species, stat],
                ["yield", species, stat, pick(["0", "2", "3", "99", "null", "x", "1.5"])], ["transformation", "show"],
                ["training", "show"],
                [
                   "transformation", "set", "cancel",
                   pick(['["level"]', "level", "[]", "null", '["item_use"]', '["x"]', "level,trade"])
                ], ["transformation", "set", "blocked",
                    pick([when, "level >= 90", "null"])],
                ["transformation", "set", "learn",
                 pick(["true", "false", "null", "1"])],
                ["transformation", "set", "form_role",
                 pick(["form", "null", "level", "x", "personality"])],
                [
                   "transformation", "context", "add",
                   pick(["mood", "weather", "time_of_day", "Bad Name", "level",
                         "x"]), *maybe("--values", pick(["calm,wild", "a", "", "a,a"]), chance=0.5),
                   *maybe("--range", pick(["0,5", "5,0", "0", "a,b", "0,99999"])),
                   *maybe("--default", pick(["1", "wild", "x", "9"]))
                ], ["transformation", "context", "remove", context],
                [
                   "transformation", "context", "set", context,
                   pick(["values", "range", "default"]),
                   pick(['["wild", "calm"]', "[0, 3]", "1", "null", "calm", "night", "[]", '["morning", "night"]'])
                ], ["training", "on", pick([*formulas, "x"])], ["training", "off"],
                [
                   "training", "set",
                   pick(["gain", "stat_cap", "total_cap", "point"]),
                   pick([*formulas, "null", "0", "50", "255", "300", "510", "99999", "x"])
                ], ["training", "yield", stat, field],
                [
                   "training", "preview",
                   battle.pick("species"), "--level",
                   battle.level(), *maybe("--values", pick(["0", "1,2,3", "0,0,0,0,0,0", "0,0,0,0,0", "0,0,0,0", "x"]))
                ]])


def fields(battle: Battle) -> list[str]:
   """!Commands about species fields.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   rows = [r for r in battle.rows("species_fields") if isinstance(r, dict)]
   name = pick([*names_in(rows), battle.name()])
   named = [r for r in rows if isinstance(r.get("values"), list)]
   if named and battle.rng.random() < 0.4:
      name = str(pick(named).get("name"))
   values = next((r["values"] for r in named if r.get("name") == name), []) or ["x"]
   value = pick(["0", "1", "3", "255", "-1", "null", "true", "x", "1.5", *(str(v) for v in values)])
   small = pick(["0", "1", "2", "-1", "50"])
   return pick([["list"], *[[
      "add",
      pick(["rarity", "Bad", "color_group", name, "x1"]), "--width",
      pick(["1", "4", "8", "16", "17", "0"]), *maybe("--default", pick(["0", "1", "300", "-1"])), *maybe("--at", small)
   ]] * 2, ["remove", name], ["rename", name, pick([
      "renamed", "race", "level", "Bad Name", ""
   ])], [
      "move", name,
      pick(["up", "down"])
   ], ["set", name, pick(["width", "default"]), value
       ], ["set", name, "width", pick(["4", "8", "2", "20"])
           ], [
              "value",
              battle.pick("species")
           ], [
              "value",
              battle.pick("species"),
              name
           ], *[["value", battle.pick("species"), name, value]] * 2, [
              "values",
              name
           ], *[["values", name,
                 pick(["a,b,c", "", "a,a", "one, two", ",".join(map(str, values[::-1])), "a b", "1"])]] * 2,
                *[["rename-value", name,
                   pick([*(str(v) for v in values), "x"]),
                   pick(["renewed", "", str(values[0])])]] * 2])


def bag(battle: Battle) -> list[str]:
   """!Commands about pockets, items, shops, holders and point handlers.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   pocket, item, shop = battle.pick("pockets"), battle.pick("items"), battle.pick("shops")
   at = maybe("--at", pick(["0", "1", "-1", "99"]))
   values = {
      "pocket": [pocket, "none", "null", "5"],
      "price": ["0", "100", "-1", "9999999", "x", "2.5", "true", "null", '"7"'],
      "use": ["none", "field", "battle", "both", "x", "1"],
      "target": ["none", "member", "move_slot", "battler", "x"],
      "other": ["1"]
   }
   field = pick([*values, "key", "consumed", "holdable", "allow_eggs"])
   holders = pick(["passives", "items"])
   owners = pick(HANDLER_LISTS)
   owner = battle.pick(owners)
   point = pick([*(battle.ruleset.get("points") or {"damage": 0}), "x", ""])
   code = pick([
      "{ modify by 1; }", "{ modify by 3 / 2; }", "{ if (hp < 5) { modify by 2; } }", "{ }", "",
      "{ modify by nothing; }", "modify", "{ fail; }"
   ])
   index = pick(["0", "0", "1", "2", "-1"])
   handlers = pick([["list"], *[["add", point, *maybe(code, chance=0.6), *maybe("--at", index)]] * 3,
                    ["set", index, *maybe("--point", point, chance=0.5), *maybe("--code", code, chance=0.6)],
                    ["remove", index], ["move", index, pick(["up", "down"])]])
   return pick(
      [["pocket", "list"],
       [
          "pocket", "add",
          battle.name(), *maybe("--label", pick(["Key Items", "", "é"])),
          *maybe("--capacity", pick(["1", "30", "0", "900", "x"])), *at
       ], ["pocket", "remove", pocket, *pick([[], ["--unpocket"], ["--move-to", battle.pick("pockets")]])],
       ["pocket", "rename", pocket,
        battle.name()], ["pocket", "move", pocket, pick(["up", "down"])], *[[
           "pocket", "set", pocket,
           pick(["label", "capacity", "quantity_max", "sort"]),
           pick(["name", "none", "id", "5", "99", "0", "999", "Bag", "x", ""])
        ]] * 2,
       ["item-field",
        item], ["item-field",
                item, field],
       *[["item-field", item, field, pick(values.get(field, ["true", "false", "1", "null"]))]] * 4,
       ["item-logic",
        item], *[["item-logic", item, "--add", pick(["use_field", "use_battle", "x"])]] * 2, ["shop", "list"],
       ["shop", "add", battle.name()], ["shop", "remove", shop], ["shop", "rename", shop,
                                                                  battle.name()],
       *[["shop", "item", shop, pick(["add", "remove"]), item, *at]] * 2, ["holder", holders, "list"],
       ["holder", holders, "announce", battle.pick(holders),
        pick(["on", "off", "x"])], *[["handler", owners, owner, *handlers]] * 5])


def species_fields(battle: Battle) -> list[str]:
   """!Commands about species fields.
   @param battle  the battle
   @return a command line
   """
   return ["species-field", *fields(battle)]


def test_saves(battle: Battle) -> list[str]:
   """!Commands about test saves.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   folder = next((p / "testsaves"
                  for p in [battle.path.parent, *battle.path.parent.parents[:3]] if (p / "testsaves").is_dir()), None)
   names = [p.stem for p in folder.glob("*.json")] if folder is not None else []
   if not names or battle.rng.random() < 0.06:
      return ["testsave", "new", pick(["one", "two", "One Bag", "a/b", ".x", "three.json", ""])]
   name = pick(names) if battle.rng.random() < 0.97 else "missing"
   item, species = battle.pick("items"), battle.pick("species")
   effects = [*names_in(battle.structure.get("step_effects")), "x"]
   nurseries = names_in(battle.structure.get("nurseries"))
   home = maybe("--in", pick([*nurseries, "x"]))
   slot, small = pick(["0", "1", "2", "3", "31", "500", "-1"]), pick(["0", "1", "2", "5", "99", "-1"])
   level = pick(["1", "5", "100", "127", "200", "300", "0"])
   return [
      "testsave",
      *pick([["list"], *[["show", name, *maybe("--json")]] * 2, *[["check", name]] * 2,
             *[["put", name, item, *maybe(small, chance=0.6)]] * 3, ["take", name, item, *maybe(small)],
             *[["export", name, "out.sav", *maybe("--platform", pick(["gba", "windows", "x"]))]] * 3,
             *[["box", name, "put", species, *maybe(level), *maybe("--slot", slot)]] * 2, ["box", name, "remove", slot],
             ["box", name, "current", small
              ], ["step", name, pick(effects), pick(["0", "1", "3", "50", "-1"])], *[[
                 "nursery", name, slot, *maybe(species, chance=0.9), *maybe("--level", level),
                 *maybe("--gained", pick(["5", "0", "5000000000"])), *maybe("--clear", chance=0.15), *home
              ]] * 2,
             [
                "nursery-result", name, *maybe(species, chance=0.9), *maybe("--level", level),
                *maybe("--hatch", pick(["3", "0", "99999"])), *maybe("--clear", chance=0.15), *home
             ], ["egg", name, slot, *maybe(pick(["3", "20", "999999"]), chance=0.8), *maybe("--clear", chance=0.2)],
             ["game", name, "show"], ["game", name, "clear"],
             [
                "game", name, "set",
                pick(["1", "3", "70000"]),
                pick(["8", "40", "0"]), *maybe("--hex", pick(["0102", "ff 00", "1", "zz", ""]))
             ], ["game", name, "poke", small, pick(["aa", "01 02 03", "x"])],
             ["game", name, "from-image", pick(["out.sav", "missing.sav"])]])
   ]


def checks(battle: Battle) -> list[str]:
   """!Commands that check a battle and its formulas.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   formulas = [(n, f) for part in ("formulas", "stat_formulas")
               for n, f in (battle.ruleset.get(part) or {}).items() if isinstance(f, dict)] or [("damage_base", {})]
   name, formula = pick(formulas)
   words = formula.get("args") or [
      "level", "power", "attack", "defense", "base", "gene", "training", "awaken", "trait_pct", "health", "scale", "n"
   ]
   values = [f"{w}={pick(['1', '5', '40', '100', '0', '-3', '999999'])}" for w in words]
   return pick([["validate", *maybe("--platform", pick(["gba", "desktop", "x"]))], ["formula"],
                *[["formula", name, *values, *maybe(pick(["x=y", "zzz", "level=3"]), chance=0.15)]] * 3,
                ["formula", pick([name, "none"]), *values[:2]]])


def messages(battle: Battle) -> list[str]:
   """!Commands about the battle's messages.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   given = battle.battle.get("messages")
   keys = [k for k in given if isinstance(k, str) and not k.startswith("-")] if isinstance(given, dict) else []
   own = [k for k in keys if k.startswith("game_") or k not in keys[:33]] or ["mine"]
   key = pick([
      pick(keys or ["x"]),
      pick(own),
      pick(["hit_count", "reward", "mine", "Bad Key", "crit", "x", "stat_up2", " spaced "])
   ])
   text = pick(
      ["{user} did it!", "{target} {move}", "{value} of {@exp}", "é", "\\x", "", "{", "{@none}", "☃", "Plain."])
   return [
      "message", *pick(
         [["list"], ["show", key], ["show", key], *[["set", key, text]] * 3, *[["add", key, *battle.maybe(text)]] * 3,
          *[["remove", key]] * 2, *[["rename", pick(own), pick([key, "renamed", "other_one"])]] * 3])
   ]


def migration(battle: Battle) -> list[str]:
   """!Commands about data of older versions.
   @param battle  the battle
   @return a command line
   """
   return battle.rng.choice([["migrate"], ["migrate"], ["migrate"], ["validate"]])


def age(structure: dict[str, Any], rng: random.Random) -> None:
   """!Turns the stages and the chart of a structure into those of an older version.
   @param structure  the structure
   @param rng        random numbers
   """
   rules, stats = structure.setdefault("rules", {}), structure.get("stats")
   if rng.random() < 0.8 and isinstance(rules, dict):
      stages = structure.get("stages") if isinstance(structure.get("stages"), list) else []
      tables = {s.get("kind", "stat"): s["table"] for s in stages if isinstance(s, dict) and "table" in s}
      for key, kind in (("stat_stages", "stat"), ("accuracy_stages", "accuracy"), ("crit_odds", "crit")):
         if kind in tables or rng.random() < 0.4:
            rules[key] = tables.get(kind, [[1, 1]] * (5 if kind == "crit" else 13))
      structure["stage_names"] = rng.choice([{"accuracy": "Aim", "evasion": 3}, {}, [], {"critical": "Luck"}])
      if rng.random() < 0.8:
         structure.pop("stages", None)
      elif stages:
         structure["stages"] = rng.sample(stages, rng.randrange(len(stages) + 1))
      for stat in stats if isinstance(stats, list) else []:
         if isinstance(stat, dict) and rng.random() < 0.5:
            stat["stage"] = rng.choice([True, False, 1])
   if rng.random() < 0.8:
      types = [t for t in (structure.get("chart") or {}).get("matchups", {})] or ["A", "B"]
      structure["chart"] = {
         a: {
            d: rng.choice([0, 0.25, 0.5, 1, 2, 4, 2.0, "ko", 3, "x", True, 1.0])
            for d in types if rng.random() < 0.5
         }
         for a in types
      }
