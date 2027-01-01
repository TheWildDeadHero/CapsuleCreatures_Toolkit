#!/usr/bin/env python3
"""!Runs made up commands about a battle's logic with the Python editor and the native program on copies of the
engine's battles, and compares what they print, their exit status and the files they leave.

   python3 compare_battle_logic.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--seed N]
      [--game TEXT] [GROUP ...]

GROUP: which commands, one of GROUPS (default: all).
"""
from __future__ import annotations

import json
import random
import re
import sys
from collections.abc import Callable
from typing import Any

import bench_scenarios as made
from compare_battle_commands import WRONG, Battle, main

## The rules of each of a profile's lists, with their numbers.
RULES = {"rules": {"noise": ["max"], "damage": ["weight", "ko_bonus"], "avoid_useless": [], "status": ["score"],
                   "status_move": ["score"], "save_resources": ["whole_pool"], "pipeline": ["veto_below"], "hook": []},
         "switching": {"below": ["score"], "hook": []}, "items": {"below_hp": ["percent"], "hook": ["margin"]}}
## The option that names a list.
LIST_OPTIONS = {"rules": [], "switching": ["--switching"], "items": ["--items"]}


def ai(battle: Battle) -> list[str]:
   """!Commands about the AI profiles.
   @param battle  the battle
   @return a command line
   """
   rng, pick = battle.rng, battle.rng.choice
   profile = battle.pick("ai_profiles") if rng.random() < 0.85 else "default"
   party = battle.pick("parties")
   which = pick(["rules", "rules", "switching", "items"])
   option = LIST_OPTIONS[which] if rng.random() < 0.95 else pick(list(LIST_OPTIONS.values()))
   rows = next((p.get(which) for p in battle.rows("ai_profiles") if isinstance(p, dict) and p.get("name") == profile),
               [])
   index = str(rng.randrange(len(rows) + 1) if isinstance(rows, list) and rng.random() < 0.9 else pick([-1, 9]))
   rule = pick([*RULES[which], *RULES[which], "nothing"])
   numbers = [a for args in RULES[which].values() for a in args]
   value = pick(["0", "1", "5", "25", "100", "0x10", "010", "-3", "-32767", "40000", "x", "", " 7 "])
   own = [f"{a}={value}" for a in RULES[which].get(rule, []) if rng.random() < 0.6]
   at = battle.maybe(f"--at={pick(['0', '1', '9', '-2'])}")
   item = battle.maybe("--item", battle.pick("items"), chance=0.5 if which == "items" else 0.05)
   return [
      "ai", *pick([["list"], ["show", profile], ["rules", *option], ["hook"],
                   ["add", battle.name(), *battle.maybe("--like", profile, chance=0.6), *at], ["remove", profile],
                   ["rename", profile, battle.name()], ["move", profile, pick(["up", "down"])], ["default", profile],
                   ["party", party], ["party", party, profile], ["party", party, "--default"],
                   ["party", party, *battle.maybe(profile), *battle.maybe("--default")],
                   [
                      "rule", profile, "add", rule, *own, *battle.maybe(pick(["max", "=4", "score=1"]), chance=0.05),
                      *option, *at, *item
                   ], ["rule", profile, "add", rule, *own, *option, *item], ["rule", profile, "remove", index, *option],
                   ["rule", profile, "move", index, pick(["up", "down"]), *option],
                   ["rule", profile, "set", index,
                    pick([*numbers, "wrong"]),
                    pick([value, "default"]), *option], ["rule", profile, "item", index,
                                                         battle.pick("items")], ["migrate"]])
   ]


def migration(battle: Battle) -> list[str]:
   """!Commands about battles whose parties still have flags, which this puts there first.
   @param battle  the battle
   @return a command line
   """
   rng = battle.rng
   flags = ["damage", "avoid_useless", "status", "save_resources"]
   value: Any = rng.sample(flags, rng.randrange(4)) + (["odd"] if rng.random() < 0.05 else [])
   if battle.rows("ai_profiles") and rng.random() < 0.5:
      return ["set", "parties", battle.pick("parties"), "ai", json.dumps(value)]
   return ["ai", rng.choice(["migrate", "list"])]


## Kinds of owners, with the list of the entries that can have such logic.
KINDS = {"move": "moves", "passive": "passives", "item": "items", "status": "statuses", "weather": "weathers",
         "volatile": "volatiles", "side_condition": "side_conditions", "field_condition": "field_conditions"}
## Words to put into logic: right and wrong ones, everywhere.
LOGIC_WORDS = ("holder", "target", "user", "other", "move", "field", "damage;", "yield;", "heal", "if", "{", "}", "(",
               ")", ";", "0", "1", "99999", "1.5", "chance(1, 2)", "odds(1, 2)", "foes(holder)", "let", "x", "\"",
               "# é", "==", "+", "and", "not", "true", "none", "holder.alive", "move.power", "side(target)", "ask",
               "quiet", "when", "per_foe", "sub", "call", "point", "on", "stage", "text", "repeat 2 max 2", "\n", "\t")
## Whole handlers to put into an owner.
HANDLERS = ("on switch_in { damage_hp holder 1; }", "on switch_in per_foe when holder.alive { heal other 1; }",
            "phase hit { damage; }", "phase apply { inflict target Paralysis; }", "sub again { call again; }",
            "phase apply { let n = rand(4); repeat n max 4 { damage; } }", "point damage_power { modify by 1.5; }",
            "on end_of_turn { ask switch_target holder into who; }",
            "phase hit { for each in foes(user) { damage_hp each 1; } }", "on nothing { stop; }",
            "phase apply { chance 1/2 { heal user 1; } else { text Gone; } }", "# only words",
            "phase apply { set_types target Flame, Water; weather Rain 5; }",
            "on switch_in { let a = 1; let b = a + holder.hp; a = b; }", "phase hit { damage; damage; yield; damage; }")


def effect_files(battle: Battle) -> list[str]:
   """!The battle's effect sources.
   @param battle  the battle
   @return their paths from the battle
   """
   given = battle.battle.get("effects")
   given = [given] if isinstance(given, str) else given
   return [f for f in given if isinstance(f, str)] if isinstance(given, list) else []


def owners_of(battle: Battle) -> list[tuple[str, str, str]]:
   """!The owners the sources seem to have.
   @param battle  the battle
   @return kind, name and text of each
   """
   found = []
   for file in effect_files(battle):
      path = battle.path.parent / file
      text = path.read_text(encoding="utf-8") if path.is_file() else ""
      for block in re.split(r"\n(?=\w+ \"[^\"\n]*\" *\{)", text):
         head = re.match(r'(\w+) "([^"\n]*)" *\{', block)
         if head:
            end = block.rfind("\n}")
            found.append((head[1], head[2], block[:end + 2] if end > 0 else block))
   return found


def changed_text(rng: random.Random, text: str) -> str:
   """!A text with some of its words changed.
   @param rng   random numbers
   @param text  the text
   @return another text
   """
   if rng.random() < 0.4:
      end = text.rfind("}")
      return text[:end] + "   " + rng.choice(HANDLERS) + "\n" + text[end:]
   words = re.split(r"(\s+)", text)
   for _ in range(rng.choice([1, 1, 2, 4])):
      at = rng.randrange(len(words) + 1)
      words[at:at + rng.choice([0, 1, 1])] = rng.choice([[], [rng.choice(words or [""])],
                                                         [" ", rng.choice(LOGIC_WORDS), " "]])
   return "".join(words)


def effect(battle: Battle) -> list[str]:
   """!Commands about the effect logic.
   @param battle  the battle
   @return a command line
   """
   rng, pick = battle.rng, battle.rng.choice
   owners = owners_of(battle)
   kind, name, text = pick(owners) if owners else ("move", "Nothing", "")
   owner = pick([f"{kind}:{name}"] * 5 + [name, name, f"{pick([*KINDS])}:{name}", *WRONG[:4], "move:", ":"])
   new_kind = pick([*KINDS, *KINDS, "global", "odd", ""])
   new_name = battle.pick(KINDS.get(new_kind, "moves"))
   return pick([["effect", "list", *battle.maybe("--kind", new_kind)], ["effect", "show", owner],
                ["effect", "ast", owner], ["effect", "check"], ["effect", "format", *battle.maybe("--write")],
                ["effect", "remove", owner],
                [
                   "effect", "add", new_kind, new_name,
                   *battle.maybe("--file", pick([*effect_files(battle), "effects/new.ceffect"]))
                ], ["effect", "rename", owner, battle.pick(KINDS.get(kind, "moves"))],
                *[["effect", "set", owner, "--text", changed_text(rng, text)]] * 5])


def broken_effects(battle: Battle) -> list[str]:
   """!Commands about sources that something else changed.
   @param battle  the battle
   @return a command line
   """
   rng = battle.rng
   files = effect_files(battle)
   path = battle.path.parent / rng.choice(files) if files else None
   if path is not None and path.is_file() and rng.random() < 0.6:
      text = path.read_text(encoding="utf-8")
      owners = owners_of(battle)
      if owners and rng.random() < 0.3:
         text += "\n" + rng.choice(owners)[2] + "\n"
      own = rng.choice(owners)[2] if owners else text
      changed = text.replace(own, changed_text(rng, own))
      for folder in (battle.folder, battle.folder.parent.parent / "n" / battle.folder.name):
         (folder / path.relative_to(battle.folder)).write_text(changed, encoding="utf-8")
   return rng.choice([["effect", "check"], ["effect", "check"], ["effect", "check"], effect(battle)])


def hooks(battle: Battle) -> list[str]:
   """!Commands that show what handlers can answer.
   @param battle  the battle
   @return a command line
   """
   return ["hooks", *battle.maybe("--kind", battle.rng.choice([*KINDS, "global", "odd", ""]), chance=0.8)]


## Pipelines, and one that is none.
PIPELINES = ("damage", "damage", "damage", "speed", "accuracy", "crit", "self_hit", "effect_odds", "ai_score",
             "recruit_odds", "encounter_rate", "encounter_level", "combine_odds", "combine_fee", "nursery_gain",
             "nursery_fee", "nothing")
## Expressions of steps.
EXPRESSIONS = ("0", "1", "level + 1", "max(attack, 1)", "damage * 2", "staged(offense_raw, offense_stage)", "x", "1 +",
               "", "chance * 2 / 3", "min(damage, 65535)", "power << 30", "16", "0 - 5", " 7 ")
## Variables of steps.
VARIABLES = ("damage", "attack", "defense", "power", "chance", "out_of", "speed", "r", "new_value", "hit", "",
             "Bad Name")
## Bounds of ranges.
BOUNDS = ("0", "1", "255", "65535", "-5", "STAT_CAP", "LEVEL_MAX", "NOTHING", "99999999999", "x y")
## What points come from.
SOURCES = ("passive", "item", "status", "side", "volatile", "weather", "move", "user.passive", "target.item",
           "user.side", "target.volatile", "odd")


def pipeline(battle: Battle) -> list[str]:
   """!Commands about the ruleset's pipelines.
   @param battle  the battle
   @return a command line
   """
   rng, pick = battle.rng, battle.rng.choice
   name = pick(PIPELINES)
   given = battle.ruleset.get("pipelines")
   steps = given.get(name) if isinstance(given, dict) else None
   count = len(steps) if isinstance(steps, list) else 4
   index = str(rng.randrange(count + 1) if rng.random() < 0.9 else pick([-1, 99, "x"]))
   ranged = battle.maybe("--range", pick(BOUNDS), pick(BOUNDS))
   points = battle.ruleset.get("points")
   point = pick([*(points if isinstance(points, dict) else []), "nothing"])
   step = pick([["--let", pick(VARIABLES), "--expr", pick(EXPRESSIONS), *ranged],
                ["--point", point, "--on", pick(VARIABLES)], ["--roll",
                                                              pick(VARIABLES), "--span",
                                                              pick(EXPRESSIONS)], ["--let", "x"], ["--point", point],
                ["--let", "x", "--roll", "y"]])
   key = pick(["let", "expr", "range", "point", "on", "roll", "span", "wrong"])
   if key == "range":
      value = pick([f"[{pick(BOUNDS[:5])}, {pick(BOUNDS[:5])}]", '["STAT_CAP", 3]', "null", "[1]", "x"])
   else:
      value = pick([*EXPRESSIONS, *VARIABLES])
   return [
      "pipeline", *pick([["show"], ["show", name], ["show", name], ["reset", name],
                         ["step", "add", name, *step, *battle.maybe("--at", index)], ["step", "add", name, *step],
                         ["step", "remove", name, index], ["step", "move", name, index,
                                                           pick(["up", "down"])],
                         ["step", "set", name, index, key, value], ["step", "set", name, index, key, value]])
   ]


def point(battle: Battle) -> list[str]:
   """!Commands about the ruleset's points.
   @param battle  the battle
   @return a command line
   """
   rng, pick = battle.rng, battle.rng.choice
   given = battle.ruleset.get("points")
   name = pick([*(given if isinstance(given, dict) else []), "nothing"])
   sources = pick([
      ",".join(rng.sample(SOURCES[:-1], rng.randrange(4))),
      json.dumps(rng.sample(SOURCES, 2)), "odd", "item,item", "move, weather", "[1]", ""
   ])
   value = {"holder": pick(["user", "target", "self", "nobody"]), "sources": sources,
            "range": pick([f"[{pick(BOUNDS[:5])}, {pick(BOUNDS[:5])}]", '["STAT_CAP", 1]', "[1, true]", "x", "null"])}
   key = pick([*value])
   return ["point", *pick([
      ["list"], ["add", pick(["extra", "move_type", "Odd", name, "a1"]), *battle.maybe("--holder", value["holder"]),
                 *battle.maybe("--sources", sources, chance=0.7), *battle.maybe("--range", pick(BOUNDS), pick(BOUNDS))],
      ["remove", name], ["set", name, key, value[key]], ["set", name, key, value[key]]])]


def damage(battle: Battle) -> list[str]:
   """!Commands that compute a hit.
   @param battle  the battle
   @return a command line
   """
   rng, pick = battle.rng, battle.rng.choice
   words = ["damage", battle.pick("species", 0.02), battle.pick("species", 0.02), battle.pick("moves", 0.02)]
   for option, kind in (("--weather", "weathers"), ("--status", "statuses"), ("--passive", "passives"),
                        ("--item", "items"), ("--trait", "traits"), ("--defender-trait", "traits"),
                        ("--volatile", "volatiles"), ("--volatile", "volatiles"), ("--defender-volatile", "volatiles"),
                        ("--side", "side_conditions"), ("--defender-side", "side_conditions")):
      words += battle.maybe(option, battle.pick(kind, 0.02), chance=0.2)
   for option, values in (("--level", ["1", "5", "50", "100", "0",
                                       "300"]), ("--defender-level", ["1", "20", "99",
                                                                      "500"]), ("--roll", ["0", "3", "15", "99", "-1"]),
                          ("--genes", ["1", "15", "31", "99"]), ("--training", ["4", "80", "252", "9999"]),
                          ("--hp", ["1", "33", "50", "0", "200", "-7"]), ("--offense-stage", ["2", "-3", "99"]),
                          ("--defense-stage", ["1", "-6",
                                               "-99"]), ("--active", ["2", "3", "0",
                                                                      "7"]), ("--defender-active", ["2", "9"])):
      words += battle.maybe(option, pick(values), chance=0.15)
   return words + battle.maybe("--crit") + battle.maybe("--spread") + battle.maybe(
      "--trace", chance=0.9) + (["--x"] if rng.random() < 0.01 else [])


def bench(battle: Battle) -> list[str]:
   """!Commands about bench scenarios that need no build, some written by hand before.
   @param battle  the battle
   @return a command line
   """
   rng, pick = battle.rng, battle.rng.choice
   folder = battle.folder / "bench" if battle.path.parent != battle.folder else battle.path.parent / "bench"
   if rng.random() < 0.6:
      data: Any = made.scenario(battle)
      for _ in range(pick([0, 0, 1, 1, 2])):
         data = made.broken(data, rng)
      text = made.text_of(data, rng)
      name = pick(["a", "b", "c", "d é"]) + ".json"
      for game in (folder, battle.folder.parent.parent / "n" / battle.folder.name / folder.relative_to(battle.folder)):
         game.mkdir(exist_ok=True)
         (game / name).write_text(text, encoding="utf-8")
   name = pick(["a", "b.json", "bench/c.json", "d é", "new", "none"])
   parties = [w for _ in range(rng.randrange(4)) for w in ("--party", battle.pick("parties"))]
   return [
      "bench", *pick(
         [["validate"], ["validate"], ["validate"], ["validate", name], ["validate", name, "a"], ["list"],
          [
             "new",
             pick(["new", "n2.json", " n3 ", "a/b", ".x", "", "é"]), *battle.maybe("--format", battle.pick("formats")),
             *battle.maybe(*parties, chance=0.5), *battle.maybe("--seed", pick(["7", "-1", "x", "99999999999"]))
          ], ["generators"], ["owner-texts", name],
          ["owner-texts", name, pick(["on", "off", "maybe"])], ["migrate"], ["check", name, "--rng", "other"],
          ["run", name, "--rng", pick(["other", "Default"])], ["run", name, "--trace", "odd"]])
   ]


GROUPS: dict[str, Callable[[Battle], list[str]]] = {"ai": ai, "migration": migration, "effect": effect,
   "broken_effects": broken_effects, "hooks": hooks,
   "pipeline": pipeline, "point": point, "damage": damage, "bench": bench}

if __name__ == "__main__":
   sys.exit(main(GROUPS, __doc__))
