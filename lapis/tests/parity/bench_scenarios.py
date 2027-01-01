"""!Made up bench scenarios and commands about them, for the scripts that compare the two editors."""
from __future__ import annotations

import json
import random
from collections.abc import Callable
from typing import Any

## Odd values for any key of a scenario.
ODD: tuple[Any, ...] = (None, True, -1, 0, 1, 256, 65536, 4294967296, 1 << 70, 1.5, "", "x", "none", [], {}, [None], {
   "a": 1
}, ["first"])
## The questions a scenario answers.
QUESTIONS = ("learn_move", "switch_target", "choice")


def chosen(rng: random.Random, values: dict[str, Callable[[], Any]], chance: float) -> dict[str, Any]:
   """!Some keys of an object, in any order.
   @param rng     random numbers
   @param values  what makes the value of each key
   @param chance  how likely each is
   @return the object
   """
   keys = [k for k in values if rng.random() < chance]
   rng.shuffle(keys)
   return {k: values[k]() for k in keys}


def resources(battle: Any, wrong: float) -> dict[str, Any]:
   """!Resources with a value, or one for each move.
   @param battle  the battle
   @param wrong   how often a name or a kind is wrong
   @return the object
   """
   rng = battle.rng
   out: dict[str, Any] = {}
   for _ in range(rng.randrange(1, 3)):
      name = battle.pick("resources", wrong)
      row = next((r for r in battle.rows("resources") if isinstance(r, dict) and r.get("name") == name), {})
      is_list = (row.get("scope") == "move") != (rng.random() < wrong)
      out[name] = [rng.choice([0, 1, 5, 300 if wrong else 2]) for _ in range(4)] if is_list else rng.randrange(20)
   return out


def member(battle: Any, wrong: float) -> dict[str, Any]:
   """!A member of a party.
   @param battle  the battle
   @param wrong   how often a name is wrong
   @return the member
   """
   rng = battle.rng
   return {
      "species":
      battle.pick("species", wrong),
      "level":
      rng.randrange(5, 60),
      **chosen(
         rng, {
            "seed":
            lambda: rng.randrange(1 << 32),
            "trait":
            lambda: battle.pick("traits", wrong),
            "item":
            lambda: rng.choice([None, battle.pick("items", wrong)]),
            "hp":
            lambda: rng.randrange(1, 90),
            "status":
            lambda: rng.choice([None, battle.pick("statuses", wrong)]),
            "status_counter":
            lambda: rng.randrange(4),
            "passive_slot":
            lambda: rng.randrange(4 if wrong else 1),
            "experience":
            lambda: rng.randrange(5000),
            "moves":
            lambda: [
               rng.choice([battle.pick("moves", wrong), battle.pick("moves", wrong), None]) for _ in range(
                  rng.randrange(1, 5))
            ],
            "resources":
            lambda: resources(battle, wrong)
         }, 0.2)
   }


def poke(battle: Any, wrong: float) -> dict[str, Any]:
   """!A poke.
   @param battle  the battle
   @param wrong   how often a name is wrong
   @return the poke
   """
   rng = battle.rng
   old = {"status_turns": lambda: 2, "escalation": lambda: 1} if rng.random() < wrong else {}
   return {"party": rng.randrange(2), "member": 0, **chosen(rng, {
      "hp": lambda: rng.randrange(1, 60), "status": lambda: rng.choice([None, battle.pick("statuses", wrong)]),
      "status_counter": lambda: rng.randrange(5), "status_aux": lambda: rng.randrange(3),
      "item": lambda: rng.choice([None, battle.pick("items", wrong)]),
      "volatiles": lambda: [battle.pick("volatiles", wrong) for _ in range(rng.randrange(1, 3))],
      "counters": lambda: {battle.pick("volatiles", wrong): rng.randrange(1, 5)},
      "stages": lambda: {battle.pick("stages", wrong): rng.randrange(-7 if wrong else -2, 8 if wrong else 3)},
      "resources": lambda: resources(battle, wrong), **old}, 0.25)}


def choice(battle: Any, wrong: float) -> Any:
   """!What a battler does in a turn.
   @param battle  the battle
   @param wrong   how often a name is wrong
   @return the choice
   """
   rng = battle.rng
   return rng.choice(["first", "first", "run", {"move": rng.randrange(4)}, {"move": battle.pick("moves", wrong)},
                      {"move": rng.randrange(4), "target": rng.randrange(4)}, {"switch": rng.randrange(3)},
                      {"item": battle.pick("items", wrong), "member": 0}])


def scenario(battle: Any, wrong: float = 0.08) -> dict[str, Any]:
   """!A scenario that is mostly right.
   @param battle  the battle
   @param wrong   how often a name is wrong
   @return the scenario
   """
   rng = battle.rng
   parties: list[dict[str, Any]] = []
   for side in range(2):
      own: dict[str, Any] = {
         "side":
         side,
         **chosen(
            rng, {
               "controller": lambda: rng.choice(["ai", "human"]),
               "flags": lambda: rng.sample(["unowned", "no_escape"], rng.randrange(3)),
               "ai": lambda: battle.pick("ai_profiles", wrong),
               "bag": lambda: {
                  battle.pick("items", wrong): rng.randrange(1, 4)
               }
            }, 0.3)
      }
      if battle.rows("parties") and rng.random() < 0.4:
         own["data"] = battle.pick("parties", wrong)
      else:
         own["members"] = [member(battle, wrong) for _ in range(rng.randrange(1, 4))]
      parties.append(own)
   return {
      "schema":
      "capsule.bench/1",
      "seed":
      rng.randrange(1 << 32),
      "parties":
      parties,
      **chosen(
         rng, {
            "name":
            lambda: rng.choice(["Duel", "é", ""]),
            "description":
            lambda: "Words",
            "expect":
            lambda: "x.expected.txt",
            "rng":
            lambda: "default",
            "format":
            lambda: battle.pick("formats", wrong),
            "no_escape":
            lambda: rng.random() < 0.5,
            "field":
            lambda: chosen(rng, {
               "weather": lambda: rng.choice([None, battle.pick("weathers", wrong)]),
               "weather_turns": lambda: 5
            }, 0.7),
            "pokes":
            lambda: [poke(battle, wrong) for _ in range(rng.randrange(1, 3))],
            "choices":
            lambda: [rng.choice([choice(battle, wrong), [choice(battle, wrong)]]) for _ in range(rng.randrange(1, 5))],
            "answers":
            lambda: [{
               rng.choice(QUESTIONS): rng.randrange(4)
            } for _ in range(3)],
            "stop":
            lambda: rng.choice(["end", {
               "turns": rng.randrange(1, 6)
            }, {
                                   "steps": 40
                                }]),
            "step_limit":
            lambda: 3000,
            "trace":
            lambda: {
               t: rng.random() < 0.6
               for t in ("rng", "vm", "events")
            },
            "owner_texts":
            lambda: rng.random() < 0.7
         }, 0.35)
   }


def broken(data: Any, rng: random.Random) -> Any:
   """!Changes one thing of a scenario in place.
   @param data  the scenario
   @param rng   random numbers
   @return the scenario
   """
   places: list[tuple[Any, Any]] = []

   def look(at: Any) -> None:
      """!Collects the places below a value.
      @param at  the value
      @return nothing
      """
      for key, value in list(at.items()) if isinstance(at, dict) else list(enumerate(at)):
         places.append((at, key))
         if isinstance(value, (dict, list)):
            look(value)
   look(data)
   at, key = rng.choice(places)
   roll = rng.random()
   if roll < 0.6:
      at[key] = rng.choice(ODD)
   elif roll < 0.8:
      del at[key]
   elif isinstance(at, dict):
      at[rng.choice(["extra", "pp", "status_turns", "item", "switch"])] = at[key]
   else:
      at.append(rng.choice(ODD))
   return data


def text_of(data: Any, rng: random.Random) -> str:
   """!A scenario's file, seldom one that cannot be read.
   @param data  the scenario
   @param rng   random numbers
   @return its text
   """
   text = json.dumps(data, indent=rng.choice([None, 2, 3]), ensure_ascii=rng.random() < 0.5)
   return text[:len(text) // 2] if rng.random() < 0.03 else text
