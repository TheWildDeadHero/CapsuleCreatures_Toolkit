"""!Random `battle combine` commands, and test saves with creatures for their previews."""
from __future__ import annotations

import json
import random
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING, Any

from battle_system_commands import names_of

if TYPE_CHECKING:
   from compare_battle_commands import Battle

## The test save previews take creatures from.
SAVE = "boxed"
## How many creatures it holds.
BOXED = 6


def records(rows: Any) -> list[dict[str, Any]]:
   """!The objects of a list.
   @param rows  the list
   @return them
   """
   return [r for r in rows if isinstance(r, dict)] if isinstance(rows, list) else []


def write_save(folder: Path, file: str, rng: random.Random) -> None:
   """!Writes a test save with creatures that have moves and values of their own.
   @param folder  the game
   @param file    its battle manifest in there
   @param rng     random numbers
   @return nothing
   """
   path = folder / file
   battle = json.loads(path.read_text(encoding="utf-8"))
   species, moves = names_of(battle.get("species")), names_of(battle.get("moves"))
   boxes = []
   for slot in range(BOXED):
      own: dict[str, Any] = {
         "slot": slot,
         "species": rng.choice(species),
         "level": rng.randint(1, 100),
         "moves": rng.sample(moves, min(len(moves), rng.randint(0, 4)))
      }
      own |= {
         "skill": [rng.choice([0, 0, 1, 2, 3, 9]) for _ in range(4)],
         "skill_points": [rng.randint(0, 120) for _ in range(4)],
         "affinity": [rng.randint(0, 9) for _ in range(rng.randint(1, 4))],
         "stat_genes": {
            "vigor": rng.randint(0, 15),
            "power": rng.randint(0, 15)
         },
         "marks": [rng.randint(0, 3) for _ in range(3)]
      }
      boxes.append(own)
   rng.shuffle(boxes)
   home = next(
      (p for p in [path.parent, *path.parent.parents] if (p / "project.json").is_file() and folder in [p, *p.parents]),
      path.parent)
   for place in {home, path.parent, folder, folder / "reference"}:
      if place.is_dir():
         (place / "testsaves").mkdir(exist_ok=True)
         (place / "testsaves" / f"{SAVE}.json").write_text(json.dumps(
            {
               "schema": "capsule.testsave/1",
               "pockets": {},
               "boxes": boxes
            }, indent=2),
                                                           encoding="utf-8")


def previews(battle: Battle, method: dict[str, Any], name: str) -> list[str]:
   """!A preview of a method with inputs that mostly fit.
   @param battle  the battle
   @param method  the method
   @param name    its name on the command line
   @return the words after `combine`
   """
   pick, rng = battle.rng.choice, battle.rng
   inputs = method.get("inputs") if isinstance(method.get("inputs"), dict) else {}
   slots = records(inputs.get("slots")) or [{}, {}]
   count = inputs.get("count", 2)
   least = count[0] if isinstance(count, list) and count and isinstance(count[0], int) else len(slots)
   taken = slots[:rng.randint(min(least, len(slots)), len(slots))] if rng.random() < 0.93 else slots * 2
   items = [*battle.names("items"), "x"]
   words: list[str] = []
   for slot in taken:
      if ("item" in slot) != (rng.random() < 0.04):
         own = slot.get("item")
         fitting = [own] if isinstance(own, str) and own != "any" else own if isinstance(own, list) else items
         item = pick(fitting) if fitting and rng.random() < 0.9 else pick(items)
         words.append(f"item={item}{pick(['', '', ':99', ':3', ':1', ':0', ':x'])}")
      else:
         level = battle.level() if rng.random() < 0.3 else str(rng.randint(1, 60))
         words.append(
            pick([
               battle.pick("species", 0.02), f"{battle.pick('species', 0.01)}:{level}",
               f"{battle.pick('species', 0.01)}:{level}"
            ]))
   state = [
      w for _ in range(rng.randrange(4)) for w in (
         "--context",
         pick([
            "moon_phase=full", "moon_phase=new", "moon_phase=2", "flag.gate_open=1", "var.tally=40", "var.tally=x",
            "time_of_day=night", "time_of_day=x", "x=1", "x", "flag.gate_open=1, var.tally = 7", " = 3"
         ]))
   ]
   if rng.random() < 0.45:
      creatures = [s for s in taken if "item" not in s]
      numbers = [str(rng.randrange(BOXED)) for _ in creatures]
      kept = [w for w in words if w.startswith("item=")]
      return [
         "preview", name, *kept, "--save",
         pick([SAVE] * 9 + ["no_save"]), "--slots", ",".join(numbers) + pick(["", "", "", "", ",", ",77", ", x"]),
         *state
      ]
   return ["preview", name, *words, *state]


def combinations(battle: Battle) -> list[str]:
   """!Commands about the combination methods.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   methods = records(battle.structure.get("combine_methods"))
   method = pick(methods) if methods else {}
   name = method.get("name") if isinstance(method.get("name"), str) and rng.random() < 0.97 else "x"
   if rng.random() < 0.3:
      return ["combine", *previews(battle, method, name)]
   inputs = method.get("inputs") if isinstance(method.get("inputs"), dict) else {}
   roles = [str(s.get("role")) for s in records(inputs.get("slots"))] or ["first"]
   role, other = pick([*roles, *roles, "x"]), pick(roles)
   slot = pick([*[str(k) for k in range(len(roles))] * 2, "9", "-1", "x"])
   new = pick(["fresh", "another", "", "Bad Name", " spaced ", name, *names_of(methods)])
   new_role = pick(["lead", "helper", "count", "Bad", "", " spaced ", "entry", *roles, *roles])
   fields = [f.get("name")
             for f in records(battle.structure.get("species_fields")) if isinstance(f.get("name"), str)] or ["x"]
   field = pick(fields)
   values = next((f.get("values") for f in records(battle.structure.get("species_fields")) if f.get("name") == field),
                 None)
   value = pick([*(values if isinstance(values, list) and values else []), "3", "x"])
   species, kind, item = battle.pick("species"), battle.pick("types"), battle.pick("items")
   condition = pick([
      "", "level >= 10", f"species == sp.{species.lower()}", f"has_type.{kind.lower()}",
      "min(level, 5) > 2 && passive != 0", "level +", "nothing", "moon_phase == full", "flag.gate_open"
   ])
   expression = pick([
      "", "1", "5", " 007 ", "0", "50", "70000", "level_avg", f"{role}.level", f"{role}.level * 2 + count",
      f"{role}.species", f"{role}.{field}", "result.level * 3", f"result.{field}",
      f"result.has_type.{kind.lower()} * 4", "level_max / 2", "if(same_species, 30, 70)", f"{role}.item", "nothing",
      f"{role}.level +", f"{role}.stat.power", f"{role}.knows.tap", f"{field}.{value}", "moon_phase == full",
      "var.tally", f"level_sum / ({other}.level - {role}.level)"
   ])
   candidate = pick([
      "", f"cand.{field} > 2", f"cand.{field} != {role}.{field}", "cand.species != 3", f"cand.has_type.{kind.lower()}",
      "cand.nothing", "level_avg > 10"
   ])
   tables = [t for t in (method.get("tables") or {}) if t] if isinstance(method.get("tables"), dict) else []
   table = pick([*tables, *tables, *tables, "x"])
   own_key = method["tables"][table].get("key") if table in tables and isinstance(method["tables"][table],
                                                                                  dict) else "type"
   of_key = next((f.get("values") for f in records(battle.structure.get("species_fields")) if f.get("name") == own_key),
                 None) or battle.names("types") or ["x"]
   key_value = lambda: pick([*of_key, *of_key, "3", "x"])   # noqa: E731
   new_table = pick(["fresh_table", "", "Bad", " spaced ", *tables])
   rules = records(method.get("results"))
   rule = pick([*[str(k) for k in range(len(rules))] * 3, "9", "-1", "x"]) if rules else "0"
   matcher = lambda: pick([
      species, species, "any", "any", f"{field}={value}", f"type={kind}", f"item={item}", f"when={condition}", "x",
      f" {species} ", "when=min(level, 3) > 1"
   ])   # noqa: E731
   pick_parts = [
      *battle.maybe("--where", candidate), *battle.maybe("--order", pick([field, "index", "x"])),
      *battle.maybe("--choose", pick(["first", "last", "random", "every"])),
      *battle.maybe("--else", pick(["none", "first", "last"]))
   ]
   new_rule = pick([
      *[["recipe", ",".join(matcher() for _ in range(rng.choice([len(roles), len(roles), 2, 1]))), species]] * 3,
      *[["table", table, *pick_parts]] * 2, *[["expression", expression]] * 2, ["recipe", species], ["table"],
      ["other", "1"], []
   ])
   more = [
      *battle.maybe("--when", expression), *battle.maybe("--chance", expression),
      *battle.maybe("--out-of", pick(["50", "100", "0", "70000", "1"])),
      *battle.maybe("--weight", pick(["1", "3", "0", "", expression]))
   ]
   lists = [str(x.get("role")) for x in records(method.get("lists"))]
   own_list = pick([*lists, *lists, *lists, "x"])
   layout = battle.structure.get("monster_layout")
   custom = [
      r.get("name") for r in records(layout.get("roles") if isinstance(layout, dict) else layout)
      if isinstance(r.get("name"), str)
   ]
   any_list = pick(["skill", "skill_points", "affinity", "marks", "stat_genes", "stat_training", "bond", "x", *custom])
   parts = [
      *battle.maybe("--entries", pick(["values", "places"])),
      *battle.maybe("--amounts", pick(["skill_points", "affinity", "", "x"])),
      *battle.maybe("--from", pick([role, "", "x"])), *battle.maybe("--limit", pick(["0", "1", "2", "9", "-1"])),
      *battle.maybe("--chooser", pick(["ordered", "random", "player"])), *battle.maybe("--fill", pick(["on", "off"])),
      *battle.maybe("--amount",
                    pick(["", "entry.best / 2", "entry.sum + result.level", "entry.own", "entry.nothing", expression])),
      *battle.maybe("--names", pick(["moves", "numbers", "texts", "a,b,c,d", "", "a name that is far too long,b", "x"]))
   ]
   messages = [*(battle.battle.get("messages") or {}), "x"]
   set_key = pick([["label", pick(["Blend", "", name, "a label that is far too long", "é"])],
                   ["kind", pick(["nursery", "immediate", "x"])], ["delivery",
                                                                   pick(["immediate", "egg", "x"])],
                   ["afterwards", pick(["kept", "consumed", "changed"])],
                   ["held_items", pick(["lost", "bag", "result", "x"])], ["allow_eggs",
                                                                          pick(["on", "off", "x"])],
                   ["from_boxes", pick(["on", "off", "yes"])],
                   ["result_chooser", pick(["first", "player", "random", "best", "x"])], *[["level", expression]] * 2,
                   *[["odds", expression]] * 2, *[["fee", expression]] * 2, ["x", "1"]])
   slot_parts = [
      *battle.maybe("--role", new_role, chance=0.5), *battle.maybe("--requires", condition),
      *battle.maybe("--no-requires", chance=0.1),
      *pick([[], [], [], ["--item", pick([item, f"{item}, {battle.pick('items')}", "any", "", "x"])], ["--record"]]),
      *battle.maybe("--quantity", pick(["1", "2", "0", "", " 3 ", expression])),
      *battle.maybe("--afterwards", pick(["kept", "consumed", "changed", "method", "x"]))
   ]
   change_table = pick(
      [["add", new_table, pick([field, "type", "x"])], ["remove", table], *[["rename", table, new_table]] * 2,
       ["key", table, pick([field, "type", "x"])], ["symmetric", table, pick(["on", "off", "x"])], ["add", new_table],
       *[["cell", table, key_value(), key_value(), key_value()]] * 4, ["cell", table,
                                                                       key_value(),
                                                                       key_value()], ["cell", table, "1"]])
   change_rule = pick([
      *[["add", *new_rule, *more]] * 5,
      ["remove", rule], ["remove"], *[["move", rule, pick(["up", "down", "x"])]] * 2, *[["when", rule, expression]] * 2,
      ["when", rule], *[["chance", rule, expression, *battle.maybe("--out-of", "40")]] * 2,
      *[["weight", rule, pick(["1", "", "4", expression])]] * 2, *[["pick", rule, *pick_parts]] * 3, ["pick"]
   ])
   return [
      "combine", *pick(
         [["list"], ["show", name], *[[
            "add", new, *battle.maybe("--count", pick(["1", "3", "4", "5", "0", "x"])),
            *battle.maybe("--at", pick(["0", "1", "-1", "99"]))
         ]] * 2, *[["remove", name]] * 2, *[["rename", name, new]] * 3, ["move", name,
                                                                         pick(["up", "down"])
                                                                         ], *[["set", name, *set_key]] * 6,
          *[["count", name, pick(["1", "2", "3", "4", "0"]), *battle.maybe(pick(["2", "3", "4", "9"]))]] * 2,
          *[["slot", name, slot, *slot_parts]] * 6, *[["table", name, *change_table]] * 5,
          *[["rule", name, *change_rule]] * 7,
          [
             "moves", name, *battle.maybe("--limit", pick(["0", "2", "4", "9", "-1"])),
             *battle.maybe("--chooser", pick(["ordered", "random", "player"])),
             *battle.maybe("--fill", pick(["on", "off"])), *battle.maybe("--push", pick(["on", "off"]))
          ], *[[
             "source", name,
             pick(["known", "combine_moves", "shared_level_up", "teachable_known"]),
             pick(["on", "on", "off", "remove"]), *battle.maybe("--limit", pick(["1", "3", "99", "-1"])),
             *battle.maybe("--all"), *battle.maybe("--from", role)
          ]] * 3, *[[
             "lists", name, *pick([["add", any_list, *parts], ["remove", own_list],
                                   ["move", own_list, pick(["up", "down"])], ["move", own_list],
                                   *[["set", own_list, *parts]] * 3, ["remove", own_list, *parts]])
          ]] * 4, *[[
             "message", name,
             pick(["unfit", "incompatible", "refused", "no_room", "combined", "not_enough", "x"]),
             *battle.maybe(pick(messages), chance=0.8)
          ]] * 2])
   ]


## The groups of commands.
GROUPS: dict[str, Callable[[Battle], list[str]]] = {"combine": combinations}
