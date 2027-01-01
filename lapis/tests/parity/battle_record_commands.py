"""!Random `battle` commands about a creature's record and what runs a battle: passive slots, formats, the turn, how
creatures learn, gain and are made, recruiting, storage."""
from __future__ import annotations

import os
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING, Any

from battle_system_commands import names_of, section, words_of

if TYPE_CHECKING:
   from compare_battle_commands import Battle

## Small numbers, some of them wrong.
SMALL = ("0", "1", "2", "3", "-1", "9", "x")
## Phases of the end of a turn.
PHASES = ("battlers", "weather", "sides", "field", "regen", "delayed", "battlers", "regen", "x")
## Where effects come from.
SOURCES = ("status", "volatile", "side", "field", "weather", "passive", "item")


def passive_slots(battle: Battle) -> list[str]:
   """!Commands about passive slots.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   names = names_of(battle.structure.get("passive_slots"))
   name = pick([*names, *names, "first", "hidden", "x"])
   force = maybe("--force", chance=0.6)
   return [
      "passive-slot", *pick(
         [["list"],
          *[["add", pick(["extra", "secret", "Bad", name, ""]), *maybe("--fixed"), *maybe("--at", pick(SMALL))]] * 3,
          *[["remove", name, *force]] * 2, *[["rename", name, pick(["renamed", "other", name, "Bad"])]] * 2,
          *[["move", name, pick(["up", "down"]), *force]] * 2, *[["rolled", name, pick(["on", "off"])]] * 2])
   ]


def formats(battle: Battle) -> list[str]:
   """!Commands about formats.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   name, small = battle.pick("formats"), pick(SMALL)
   value = pick([
      "null", "adjacent", "all", '"all"', "6", "3", "0", "99", "end", "replace_now", "replace_end", "redirect", "x",
      "true"
   ])
   where = [pick(["0", "8", "120", "239", "-5", "999", "40000", "x"]), pick(["0", "80", "159", "300", "-1"])]
   return [
      "format", *pick(
         [["list"],
          *[["add", battle.name(), *maybe("--copy", battle.pick("formats"), chance=0.5), *maybe("--at", small)]] * 2,
          ["remove", name], *[["rename", name, battle.name()]] * 2, ["move", name, pick(["up", "down"])],
          *[["sides", name, *[pick(["1", "2", "3", "0", "9"]) for _ in range(pick([1, 2, 2, 2, 3]))]]] * 2,
          *[[pick(["place", "stand"]), name, small, *where]] * 2, ["stands", name, *maybe("--clear", chance=0.9)],
          *[["set", name, pick(["range", "party_max", "on_target_fainted", "x"]), value]] * 3])
   ]


def turn(battle: Battle) -> list[str]:
   """!Commands about the turn.
   @param battle  the battle
   @return a command line
   """
   pick, rng, maybe = battle.rng.choice, battle.rng, battle.maybe
   given = section(battle, "turn")
   order = words_of(given.get("effect_order")) if given.get("effect_order") else list(SOURCES)
   shuffled = rng.sample(order, len(order))
   source, small = pick([*order, "x"]), pick(SMALL)
   word = pick(["null", "random_byte", "position", "foes_first", "speed", "send_out", "x"])
   return [
      "turn", *pick([["show"], *[[
         "bracket",
         pick(["move", "item", "switch", "run", "x"]),
         pick(["0", "6", "-7", "priority", "null", "99", "x", "1.5"])
      ]] * 2, *[["set", pick(["tie", "switching.send_out", "switching.switch_in", "x"]), word]] * 2, *[[
         "order", *pick([[source, "up"], [source, "down"], ["--set", *shuffled], ["--set", *shuffled[1:]],
                         ["--default"], [], [source], ["--default", "--set", "x"]])
      ]] * 3, *[["phase", "add", pick(PHASES), *maybe("--at", small)]] * 2, ["phase", "remove", small],
                     ["phase", "move", small, pick(["up", "down"])
                      ], *[["phase", "sources", small, *rng.sample(order, pick([0, 1, 2]))]] * 2,
                     *[["phase", "each", small, pick(["null", "battler", "once", "x"])]] * 2,
                     ["reset",
                      pick(["brackets", "tie", "end", "end_of_turn", "effect_order", "switching", "x"])]])
   ]


def policies(battle: Battle) -> list[str]:
   """!Commands about learning and experience.
   @param battle  the battle
   @return a command line
   """
   pick = battle.rng.choice
   words = [
      "null", "skip", "request", "replace_oldest", "last_n_by_level", "first_n", "faced", "active", "party",
      "human_side", "opposing_sides", "never", "owner_id", "x"
   ]
   return pick([["learning", "show"], ["exp", "show"],
                *[["learning", "set", pick(["on_full", "default_moves", "x"]),
                   pick(words)]] * 2,
                *[["exp", "set", pick(["share", "receivers", "outsider", "x"]),
                   pick(words)]] * 3])


def generation(battle: Battle) -> list[str]:
   """!Commands about how new records are made.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   given = battle.structure.get("generation")
   entries = given.get("entries", given) if isinstance(given, dict) else given
   count = len(entries) if isinstance(entries, list) else 5
   index = pick([*map(str, range(count)), *map(str, range(count)), str(count), "-1", "x"])
   layout = section(battle, "monster_layout")
   roles = [
      str(r.get("role")) for part in ("roles", "boxed", "fields")
      for r in (layout.get(part) if isinstance(layout.get(part), list) else []) if isinstance(r, dict)
   ]
   role = pick([
      *roles, "seed", "trait", "stat_genes", "passive_selector", "owner_id", "level", "experience", "personality",
      "held_item", "x"
   ])
   expression = pick([
      "seed_lo % 100", "seed_lo", "level * 2", "species_key_lo", "SHINY", "seed_hi ^ seed_lo", "nothing", "seed_lo %",
      "", "clamp(level, 1, 5)", "bond + 1"
   ])
   return [
      "generation", *pick(
         [["show"], *[[
            "add", role, *maybe("--way", pick(["random", "constant", "derived", "x"]), chance=0.7),
            *maybe("--at", pick(SMALL))
         ]] * 3, ["remove", index], ["move", index, pick(["up", "down"])], ["role", index, role],
          *[["way", index, pick(["random", "constant", "derived"])]] * 2, *[[
             "random", index,
             pick(["0", "1", "5", "max", "x"]),
             pick(["max", "last", "31", "15", "0", "x", "99999999999"])
          ]] * 2, ["order", index, pick(["high_first", "low_first", "null", "x"])
                   ], *[["constant", index, pick(["0", "5", "70", "-1", "99999999", "x"])]] * 2,
          *[["derived", index, expression, *maybe("--range", pick(["0", "3"]), pick(["10", "99", "1"]))]] * 2, *[[
             "preview", index, *maybe(pick(["seed_lo=250", "level=5", "x=1", "x", "seed_lo=a"]), chance=0.6),
             *maybe("--element", pick(["0", "2", "99"])), *maybe("--species", battle.pick("species"))
          ]] * 2, ["reset"]])
   ]


def recruit(battle: Battle) -> list[str]:
   """!Commands about recruiting.
   @param battle  the battle
   @return a command line
   """
   pick, rng, maybe = battle.rng.choice, battle.rng, battle.maybe
   messages = words_of(list(section_of(battle.battle, "messages")))
   fields = names_of(battle.structure.get("species_fields"))
   statuses = names_of(battle.structure.get("statuses"))
   words = {
      "checks": pick(["1", "3", "8", "0", "9", "x", " 4 "]),
      "rate": pick([*fields, "none", "x", ""]),
      "owned": pick(["refuse", "allow", "x"]),
      "item_role": pick(["held_item", "ball", "level", "none", "x", "seed"])
   }
   key = pick([*words, *words, "x"])
   moment = pick(["check", "recruited", "refused", "blocked", "no_room", "to_party", "to_storage", "broke_free", "x"])
   inputs = [
      f"{pick(['target_hp', 'bonus', 'recruit_rate', 'status_bonus', 'turn', 'rate_bonus', 'x'])}="
      f"{pick(['1', '45', '0x10', '100', '-1', '99999', 'x', ''])}"
      for _ in range(rng.randrange(3))
   ]
   return [
      "recruit",
      *pick([["show"], ["show"], *[["enable", *maybe("--checks", pick(["1", "4", "9", "0"]))]] * 2, ["disable"],
             ["pipeline"], *[["set", key, words.get(key, "1")]] * 3,
             *[["status-bonus",
                pick([*statuses, "none", "x"]),
                pick(["0", "25", "255", "256", "default", "x", "-1"])]] * 2,
             ["keep", *rng.choices(["hp", "status", "resources", "x"], weights=[4, 4, 4, 1], k=rng.randrange(4))],
             [
                "refusal-consumes",
                *rng.choices(["refused", "blocked", "no_room", "x"], weights=[4, 4, 4, 1], k=rng.randrange(4))
             ], *[["message", moment, pick([*messages, "none", "x"])]] * 2,
             ["break-free", *rng.choices([*messages, "x"], k=rng.randrange(4))
              ], *[["odds", *inputs, *maybe("--species", battle.pick("species"))]] * 3, *[[
                 "item",
                 battle.pick("items"),
                 pick(["0", "10", "255", "256", "-1"]), *maybe("--rate", pick(["5", "-255", "-256", "300"]))
              ]] * 2])
   ]


def section_of(data: dict[str, Any], key: str) -> dict[str, Any]:
   """!An object of a manifest.
   @param data  the manifest
   @param key   the object's key
   @return it; empty when it is none
   """
   found = data.get(key)
   return found if isinstance(found, dict) else {}


def storage(battle: Battle) -> list[str]:
   """!Commands about the storage boxes.
   @param battle  the battle
   @return a command line
   """
   pick, rng, maybe = battle.rng.choice, battle.rng, battle.maybe
   count = section(battle, "storage").get("box_count")
   names = [
      pick(["Den", "Pond", "Long name of a box", "", "é", "Box {n}"])
      for _ in range(count if isinstance(count, int) and 0 < count < 20 and rng.random() < 0.8 else 2)
   ]
   return [
      "storage", *pick([
         *[["show", *maybe("--platform", pick(["gba", "desktop", "gba_sram", "x", ""]))]] * 2, *[[
            "enable", *maybe("--boxes", pick(["1", "2", "16", "17", "0", "40"])),
            *maybe("--size", pick(["1", "30", "99", "0", "600"]))
         ]] * 2, ["disable"],
         *[["set", pick(["box_count", "box_size"]),
            pick(["1", "3", "9", "16", "30", "0", "-1", "99", "x"])]] * 3,
         ["names", pick(["Box {n}", "Den {n}", "Same", "", "A very long name {n}"])], ["names", "--list", *names],
         ["names", *maybe("P {n}", "--list", "a")
          ], *[["rename", pick(SMALL), pick(["Den", " Pond ", "", "Too long a name for a box"])]] * 2
      ])
   ]


def step_effects(battle: Battle) -> list[str]:
   """!Commands about the step effects.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   names = names_of(battle.structure.get("step_effects"))
   name = pick([*names, *names, *names, "blight", "x"])
   messages = words_of(list(section_of(battle.battle, "messages")))
   values = {
      "label": pick(["Poison", "", name, " Long ", "A label that is too long"]),
      "every": pick(["1", "4", "256", "65535", "65536", "0", "x", " 7 "]),
      "damage": pick(["faint", "survive", "x"]),
      "script": pick(["", "hatch_egg", " x ", "poisoned"])
   }
   key = pick(list(values))
   return [
      "step-effect", *pick(
         [["list"], ["handlers"], *[[
            "add",
            pick(["bond", "drain", "Bad", "member", name, "", " spaced "]),
            *maybe("--every", pick(["1", "9", "0", "70000"])), *maybe("--at", pick(SMALL))
         ]] * 3, *[["remove", name]] * 2,
          *[["rename", name, pick(["renamed", "other", name, "Bad", ""])]] * 3,
          *[["move", name, pick(["up", "down"])]] * 2, *[["set", name, key, values[key]]] * 4, *[[
             "message", name,
             pick(["hurt", "survived", "fainted", "x"]), *maybe(pick([*messages, "x", ""]), chance=0.8)
          ]] * 3])
   ]


def nursery(battle: Battle) -> list[str]:
   """!Commands about eggs and the nurseries.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   structure = battle.structure
   steps = [*names_of(structure.get("step_effects")), "x"]
   methods = [*names_of(structure.get("combine_methods")), "x"]
   fields = [*names_of(structure.get("species_fields")), "x"]
   homes = [*(names_of(structure.get("nurseries")) or ["nursery"]), "nursery", "x"]
   layout = section(battle, "monster_layout")
   roles = [
      *[str(r.get("custom")) for r in layout.get("roles") or [] if isinstance(r, dict) and "custom" in r], "level", "x"
   ]
   eggs = {
      "role": pick(roles),
      "counter": pick(roles),
      "cycles_field": pick(fields),
      "step_effect": pick(steps),
      "hatch_script": pick(["hatch_egg", "", "x"]),
      "name": pick(["Egg", "Ovum", "", "A name too long"]),
      "sprite": pick(["sprite:Egg", "", "x"]),
      "sprite_field": pick([*fields, ""]),
      "x": "1"
   }
   egg = pick(list(eggs))
   value = pick([
      "on", "off", "held.level", "50 * levels_gained", "", "count * 2 + slot", "held.x", "level *",
      "held.species + held.base", "held.same", "level_avg + held.has_type.x", " 7 "
   ])
   keys = {
      "slots": pick(["1", "2", "3", "4", "9", "0", "x"]),
      "method": pick(methods),
      "check": pick(steps),
      "odds_scale": pick(["100", "50", "0", "70000", "x"]),
      "gain": value,
      "fee": value
   }
   key = pick([*keys, "gain", "fee", "fee"])
   home = maybe("--in", pick(homes), chance=0.4)
   system = pick(
      ["rules", "recruit", "lead", "transformation", "field_actions", "items", "combine_methods", "step_effects"])
   entries = [*names_of(structure.get(system)), *names_of(battle.battle.get(system)), "x"
              ] if system.endswith("s") and system != "rules" else ["x"]
   word = pick(["on", "on", "off", "x"])
   return [
      "nursery", *pick(
         [["show"], ["show"], *[["eggs", "set", egg, eggs[egg]]] * 3, ["eggs", "off"],
          *[["eggs", "on", pick(roles), pick(roles), pick(fields),
             pick(steps)]] * 2, ["eggs", pick(["on", "set"]), "x"], ["on", pick(methods),
                                                                     pick(steps)], ["off"],
          *[["add", pick(["farm", "nursery_2", "Bad", "", pick(homes)]),
             pick(methods), pick(steps)]] * 3, ["remove", pick(homes)],
          *[["rename", pick(homes), pick(["farm", "coop", "Bad", pick(homes)])]] * 2,
          *[["move", pick(homes), pick(["up", "down"])]] * 2, *[["set", key, keys[key], *home]] * 5, *[[
             "fee",
             pick(["0", "3", "-1"]),
             pick(["1", "40", "300"]),
             pick(["1", "2"]), *maybe("--species", battle.pick("species"), chance=0.7), *home
          ]] * 4,
          *[["allow", system, *([pick(entries)] if len(entries) > 1 or battle.rng.random() < 0.1 else []), word]] * 4,
          ["transfer", pick(["refuse", "hatch", "x"])]])
   ]


def stats(battle: Battle) -> list[str]:
   """!Commands about the stats.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   names = names_of(battle.structure.get("stats"))
   name, other = pick([*names, *names, "x"]), pick([*names, "x"])
   formulas = ["hp", "stat", "other", "pool", "x", ""]
   new = pick(["luck", "grit", "Bad", "", other, " spaced ", "a.b", "stage", "atk", "def"])
   key = pick(["label", "formula", "pool", "order", "odds", "stage", "trait", "transfer", "short", "x"])
   value = pick(["true", "false", "null", "x", "1", '""', " Text ", other, "hp", "other"
                 ]) if key in ("label", "formula", "transfer", "short",
                               "x") else pick(["true", "true", "false", "false", "null", "1", "x"])
   flags = [flag for flag in ("--pool", "--order", "--odds", "--no-stage", "--no-trait") if battle.rng.random() < 0.2]
   return [
      "stat", *pick([["list"], *[[
         "add", new, *maybe("--label", pick(["Luck", "", " Grit "])), *maybe("--formula", pick(formulas)),
         *maybe("--at", pick(SMALL)), *maybe("--base", pick(["0", "70", "300", "-1", "x"])), *flags
      ]] * 4, *[["remove", name]] * 2, *[["move", name, pick(["up", "down"])]] * 2,
                     *[["rename", name, new]] * 3, *[["set", name, key, value]] * 5,
                     ["stages", *maybe(other, *maybe("Text", chance=0.8), chance=0.7)]])
   ]


def roles(battle: Battle) -> list[str]:
   """!Commands about the record.
   @param battle  the battle
   @return a command line
   """
   pick, maybe = battle.rng.choice, battle.maybe
   layout = battle.structure.get("monster_layout")
   entries = layout.get("roles") if isinstance(layout, dict) else layout
   held = [
      e if isinstance(e, str) else str(e.get("custom", e.get("role"))) for e in entries or []
      if isinstance(e, (str, dict))
   ]
   custom = [str(e["custom"]) for e in entries or [] if isinstance(e, dict) and "custom" in e]
   name = pick([*held, *custom, *custom, "x"])
   own = pick([*custom, *custom, name])
   new = pick(["bond", "marks", "Bad", "", "seed", "friendship", "form", "level", name, " spaced ", "a.b"])
   registered = pick([
      "owner_id", "stat_training", "stat_awaken", "trait", "held_item", "nickname", "text_language", "pp_ups",
      "passive_selector", "friendship", "x", name
   ])
   force = maybe("--force", chance=0.5)
   number = pick(
      ["1", "2", "4", "8", "12", "16", "32", "33", "0", "-1", "null", "x", "1.5", "true", "255", "256", "70"])
   size = pick(["1", "3", "5", "8", "16", "32", "33", "0"])
   values = [
      f"{pick(['seed', 'seed', 'level', 'experience', 'trait', 'x', *custom, *held])}="
      f"{pick(['1', '5', '12345', '0xFFFF', '-1', '99999999', 'x', '', '010'])}"
      for _ in range(battle.rng.randrange(4))
   ]
   species = maybe("--species", battle.pick("species"), chance=0.6)
   engine = Path(os.environ["CAPSULE_ENGINE"])
   senders = [
      str(engine / "samples/starter/battle.json"),
      *(str(p) for p in sorted((engine / "tests/data").rglob("battle*.json")))
   ]
   stats = [*names_of(battle.structure.get("stats")), "x"]
   per_stat = maybe("--role", pick(["stat_genes", "stat_training", "stat_awaken", "level"]), chance=0.5)
   return pick(
      [["role", "list"], ["layout"], *[[
         "role", "add", new, "--custom", *maybe("--width", size, chance=0.9),
         *maybe("--count", pick(["1", "3", "0", "256"])), *maybe("--default", pick(["0", "3", "200", "-1"])),
         *maybe("--at", pick(SMALL))
      ]] * 4, *[[
         "role", "add", registered, *maybe("--width", size), *maybe("--count", pick(["1", "8", "13"])),
         *maybe("--at", pick(SMALL)), *maybe("--default", "1", chance=0.05)
      ]] * 3, *[["role", "remove", name, *force]] * 3,
       *[["role", "move", name, pick(["up", "down", *SMALL, "99"])]] * 2, *[["role", "rename", own, new, *force]] * 4,
       *[["role", "set", name, pick(["width", "count", "default", "x"]), number]] * 4,
       *[["role", "stored", own, pick(["on", "off", "off"]), *force]] * 3,
       *[["role", "preview", *values, *species]] * 3, *[[
          "role", "import", *values, *species, *maybe("--from", pick([*senders, *senders, "missing.json"]), chance=0.5)
       ]] * 4, ["transfer", "list"],
       *[["transfer", "set",
          pick(stats), pick(["0", "3", "31", "32", "255", "256", "-1", "x"]), *per_stat]] * 2,
       ["transfer", "clear", pick(stats), *per_stat], *[[
          "layout", *maybe("--party-size", pick(["1", "3", "5", "6", "7", "0"]), chance=0.6),
          *maybe("--move-slots", pick(["1", "3", "4", "6", "8", "9", "0"]), chance=0.6)
       ]] * 3])


## The groups of commands.
GROUPS: dict[str, Callable[[Battle], list[str]]] = {
   "passive_slots": passive_slots,
   "formats": formats,
   "turn": turn,
   "policies": policies,
   "generation": generation,
   "recruit": recruit,
   "storage": storage,
   "step_effects": step_effects,
   "nursery": nursery,
   "stats": stats,
   "roles": roles
}
