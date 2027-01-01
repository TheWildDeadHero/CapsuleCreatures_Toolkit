#!/usr/bin/env python3
"""!Compares what Jade does with the field's settings of a world and with the profile of the runner's frame with the
Python editor's core modules map_field and field_profile and the engine's field_compiler (see parity.py for how to run
it)."""
from __future__ import annotations

import copy
import json
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import edits as runner
import parity
from worlds import Twins

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits of a world per run, and of a profile.
EDITS = 40
## Damaged profiles checked per profile and round.
CHECKS = 40
## Worlds compared, in the engine.
WORLDS = ["apps/sandbox_map/data", "apps/sandbox_bestiary/data", "tests/data/field", "tests/data/field_options",
          "tests/data/doors_overrides", "tests/data/maps"]
## Profiles compared, in the engine.
PROFILES = ["src/overworld/field_default.json", "tests/data/field_profiles/warps.json",
            "tests/data/field_profiles/reordered.json", "tests/data/field_profiles/steps.json"]
## The world's lists of names.
LISTS = ["object_kinds", "map_tags", "map_kinds"]
## Names given to things.
NAMES = ["bush", "rock", "dark", "cave", "town", " indoors ", "", "surf"]
## Names given to hooks.
HOOKS = ["game_step", "music", "a b", "x:y", "Upper", "slow", "ready", "", None]


def quiet(_result: Any) -> None:
   """!Drops a result Jade does not give."""


# -- the world and its maps ---------------------------------------------------------------------------------------


def write_battle(folder: Path, data: JsonDict) -> None:
   """!Gives a world a game with battle data whose field actions are used on its names.
   @param folder  the world's folder
   @param data    the world
   """
   def write(name: str, content: JsonDict) -> None:
      """!Writes a file of the game."""
      (folder / name).parent.mkdir(exist_ok=True)
      (folder / name).write_text(json.dumps(content, indent=1) + "\n", encoding="utf-8")
   write("reference/project.json", {"schema": "capsule.project/1", "battle": "battle.json"})
   write("battle.json", {"schema": "capsule.battle/1", "ruleset": "rules.json", "structure": "structure.json"})
   write("rules.json", {"schema": "capsule.ruleset/2"})
   actions = [{"name": f"use_{i}", "target": {"object": n}, "script": "x"}
              for i, n in enumerate([*data.get("object_kinds", []), "bush"])]
   actions += [{"name": f"tag_{i}", "target": {"tag": n}, "script": "x"} for i,
               n in enumerate(data.get("map_tags", []))]
   write("structure.json", {"schema": "capsule.structure/1", "field_actions": actions})


def world_edit(both: parity.Both, data: JsonDict) -> runner.Edit:
   """!A random edit of the field's settings.
   @param both  both sides
   @param data  the world
   """
   r = both.random
   key = r.choice(LISTS)

   def name(of: str) -> str:
      """!A name of a list, or another."""
      return r.choice([*data.get(of, []) * 3, *NAMES])
   kinds, maps = name("map_kinds"), r.choice([*data.get("maps", {}), "nowhere"])
   flight = r.choice([*[f["name"] for f in data.get("flight_points", [])] * 2, "home", "2x", "harbor"])
   value = {"label": r.choice(["Home", "", flight, "x" * 17]), "map": maps, "x": r.randrange(-9, 9), "y": 40000,
            "facing": r.choice(["down", "up", "north"]), "name": "x"}
   field = r.choice(list(value))
   side = r.choice(["from", "to", "out", "in", "over"])
   tags = data.get("map_tags", [])
   return r.choice([
      ["add_name", key, r.choice(NAMES)], ["add_name", key, r.choice(NAMES)], ["remove_name", key, name(key)],
      ["rename_name", key, name(key), name(key)], ["rename_name", key, name(key), r.choice(["fern", "deep", "coast"])],
      ["add_level", r.choice([8, 16, 300]), r.randrange(17)],
      ["set_level", r.randrange(6), r.choice(["lit", "brightness", "x"]),
       r.choice([0, 4, 16, 90, 256])], ["remove_level"],
      ["add_rule"], ["set_rule", r.randrange(3), side, r.choice([None, "black", "white", "red", kinds])],
      ["remove_rule", r.randrange(3)], ["move_rule", r.randrange(3), r.choice([-1, 1])],
      ["add_flight", flight, maps, [r.randrange(20), 3], r.choice([None, "Port", flight]),
       r.choice(["down", "left", "x"])],
      ["set_flight", flight, field, value[field]], ["remove_flight", flight],
      ["map_darkness", r.randrange(-1, 6)], ["map_tags",
                                             r.sample(tags, r.randrange(len(tags) + 1)) if tags else ["odd"]],
      ["map_escape", r.random() < .5], ["map_kind", r.choice([None, "", kinds])]])


def compare_worlds(both: parity.Both, path: Path) -> None:
   """!Edits a world's field settings in both editors and compares the files saved.
   @param both  both sides
   @param path  the world file
   """
   from capsule_studio.core import map_field as model
   with Twins(both, path) as twins:
      for copied in twins.paths:
         write_battle(copied.parent, twins.project.world.data)
      project = twins.project
      world, name = project.world, both.random.choice(project.map_names())
      doc = project.map(name)
      calls = {
         "add_name": lambda *a: model.add_name(project, *a), "remove_name": lambda *a: model.remove_name(project, *a),
         "rename_name": lambda *a: model.rename_name(project, *a),
         "add_level": lambda *a: model.add_darkness_level(world, *a),
         "set_level": lambda *a: model.set_darkness_level(world, *a),
         "remove_level": lambda: quiet(model.remove_darkness_level(project)),
               "add_rule": lambda: model.add_fade_rule(world),
         "set_rule": lambda *a: model.set_fade_rule(world, *a), "remove_rule": lambda i: model.remove_fade_rule(world,
                                                                                                                i),
         "move_rule": lambda *a: model.move_fade_rule(world, *a),
         "add_flight": lambda n, m, at, label, facing: model.add_flight_point(world, n, m, *at, label, facing),
         "set_flight": lambda *a: model.set_flight_point(world, *a),
         "remove_flight": lambda n: model.remove_flight_point(world, n),
         "map_darkness": lambda n: model.set_darkness(doc, world, n), "map_tags": lambda t: model.set_tags(doc, world,
                                                                                                           t),
         "map_escape": lambda on: model.set_escape_point(doc, world, on),
         "map_kind": lambda k: model.set_map_kind(doc, world, k)}
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         edits.append(world_edit(both, world.data))
         outcome += runner.run(doc if edits[-1][0].startswith("map_") else world, edits[-1:], calls)
      outcome += [model.lines(project), model.check(world)]
      project.save_all()
      twins.check("field.map", [*outcome, list(project.followed_battle)], map=name, edits=edits)


# -- the profile --------------------------------------------------------------------------------------------------


def places(data: Any) -> list[tuple[Any, Any]]:
   """!Every place in a manifest a value stands in.
   @param data  the manifest
   @return each container and key
   """
   found = []
   for key, value in list(data.items() if isinstance(data, dict) else enumerate(data)):
      found.append((data, key))
      if isinstance(value, (dict, list)):
         found += places(value)
   return found


def damage(both: parity.Both, data: JsonDict) -> None:
   """!Changes a value of a profile at random.
   @param both  both sides
   @param data  the profile, changed in place
   """
   r = both.random
   holder, key = r.choice(places(data))
   values = ["end", "release", "fade", "hook:music", "hook:Bad", "hook_if:ready", "part:tail", "part:none", "field",
             "x", 3, -1,
             True, None, [], {}, {"first": []}, {"first": [{"else": []},
                                                           {"else": []}]}, "!script_running", "script_running",
             {"first": [{"when": "!previewing",
                         "do": ["release"]}]}, "hook_event:music", "stepped", "linear", 300, "event",
             {"on_step": "hook_script:music"}, {"check": "hook:music"}, "walk_up", "slide"]
   if isinstance(holder, dict) and r.random() < .3:
      extra = r.choice(["fade", "warp", "scripts", "intent", "field_cells", "step_events", "parts", "odd", "else",
                        "leave", "stop", "end"])
      holder[extra] = r.choice([*values, {"tail": ["music", "hook:tail"]}, {"tail": ["field"]},
                                {"style": "stepped", "delta": 2},
                                {"load_frames": 3, "on_load_frame": {"2": "hook:music", "9": "hook:x"}},
                                {"fade_in": {"when": "hook_if:slow", "step": 1}, "starting": "hook_warp:go"},
                                {"order": ["event", "trigger", "event"]}, {"start": "hook_start:go",
                                                                           "stop": "hook_if:ready"},
                                {"release": "hook:music"}, {"metatile": "hook_metatile:tile"},
                                {"movement": "hook_movement:walk", "metatile": "hook:music"}])
   elif r.random() < .2:
      del holder[key]
   else:
      holder[key] = r.choice(values)


def compare_checks(both: parity.Both, path: Path) -> None:
   """!Checks damaged profiles on both sides.
   @param both  both sides
   @param path  the profile
   """
   from capsule_studio.core import field_profile
   compiler = field_profile.compiler()
   for i in range(CHECKS):
      data = json.loads(path.read_text(encoding="utf-8"))
      for _ in range(both.random.randrange(4) if i else 0):
         damage(both, data)

      def checked() -> list[Any]:
         found = compiler.check_profile(copy.deepcopy(data), "profile")
         return [found.hooks, found.typed, found.uses_intent, found.steps_fade]
      both.check("field.check", checked, note=f"{path.name} {i}", data=data)


def profile_edit(both: parity.Both, data: JsonDict) -> runner.Edit:
   """!A random edit of a profile.
   @param both  both sides
   @param data  the profile
   """
   from capsule_studio.core import field_profile as model
   r = both.random
   part = r.choice([None, None, *data.get("parts", {}), *(["ghost"] if r.random() < .1 else [])])
   rows = model.rows(data, part) if part != "ghost" else []
   at = r.choice([[], [99], *[list(row.path) for row in rows] * 2])
   hook, condition = r.choice(HOOKS), r.choice(["previewing", "!transitioning", "hook_if:ready"])
   item = r.choice(["map", "banner", "hook:music", "part:tail", model.new_choice(condition)])
   steps, _hooked, moves = model.step_vocabulary()
   value = r.choice([0, 1, 3, 20, True, False])
   return r.choice([
      ["insert", at, item, part], ["insert", at, item, part], ["add_branch", at, r.choice([None, condition]), part],
      ["set_condition", at, condition, part], ["remove", at, part], ["move", at, r.choice([-1, 1]), part],
      ["add_part", r.choice(["tail", "head", "Bad", " end_part "])], ["remove_part",
                                                                      r.choice(["tail", "head", "ghost"])],
      ["fade_style", r.choice([None, "linear", "stepped", "odd"])],
      ["fade_value", r.choice(["frames", "delta", "hold", "alternate", "from_shown", "x"]), value],
      ["warp_choice", *r.choice([("door_enter", "walk_up"), ("door_enter", "toward"), ("exit_door", "x"), ("y", "x")])],
      ["warp_hooks", r.choice(["leave", "covered_until", "arrive", "x"]),
       [h for h in r.sample(HOOKS, r.randrange(3)) if h]],
      ["warp_hook", r.choice(["arrive_with", "exit_hook", "x"]), hook], ["load_frames", r.choice([0, 2, 5, 256])],
      ["load_frame_hook", r.randrange(6), hook], ["field_runs", r.random() < .5], ["fade_in", hook, r.randrange(18)],
      ["warp_starting", hook], ["intent", hook], ["add_step", r.choice([*steps, "on_step", "check"]), hook],
      ["remove_step", r.randrange(5)], ["move_step", r.randrange(5), r.choice([-1, 1])],
      ["no_step_on", r.sample([*moves, *moves, "odd"], r.randrange(3))],
      ["script_hook", r.choice(["start", "end", "stop", "release", "x"]), hook],
      ["cell_hook", r.choice(["metatile", "movement", "x"]), hook], ["spotters_stop", r.random() < .5]])


def compare_edits(both: parity.Both, path: Path) -> None:
   """!Edits a profile in both editors.
   @param both  both sides
   @param path  the profile
   """
   from capsule_studio.core import field_profile as model
   from capsule_studio.core.document import Document
   data = json.loads(path.read_text(encoding="utf-8"))
   doc = Document(copy.deepcopy(data), schema="capsule.field/1")
   names = {"insert": "insert_item", "add_branch": "add_branch", "set_condition": "set_condition", "remove": "remove",
            "move": "move", "add_part": "add_part", "remove_part": "remove_part", "fade_style": "set_fade_style",
            "fade_value": "set_fade_value", "warp_choice": "set_warp_choice", "warp_hooks": "set_warp_hooks",
            "warp_hook": "set_warp_hook", "load_frames": "set_load_frames", "load_frame_hook": "set_load_frame_hook",
            "field_runs": "set_field_runs", "fade_in": "set_fade_in", "warp_starting": "set_warp_starting",
            "intent": "set_intent", "add_step": "add_step_item", "remove_step": "remove_step_item",
            "move_step": "move_step_item", "no_step_on": "set_no_step_on", "script_hook": "set_script_hook",
            "cell_hook": "set_cell_hook", "spotters_stop": "set_spotters_stop"}

   def caller(name: str) -> Any:
      """!What makes an edit."""
      def call(*given: Any) -> Any:
         given = tuple(tuple(g) if i == 0 and isinstance(g, list) and name in list(names)[:5] else g
                       for i, g in enumerate(given))
         return getattr(model, names[name])(doc.data, *given)
      return call
   calls = {name: caller(name) for name in names}
   edits: list[runner.Edit] = []
   outcome: list[Any] = []
   for _ in range(EDITS):
      edits.append(json.loads(json.dumps(profile_edit(both, doc.data))))
      outcome += runner.run(doc, edits[-1:], calls)
   outcome += [doc.data, shown(doc.data)]
   both.check("field.edits", lambda: outcome, note=path.name, data=data, edits=edits)


def shown(data: JsonDict) -> list[Any]:
   """!What the panel shows of a profile.
   @param data  the profile
   """
   from capsule_studio.core import field_profile as model
   scripts, cells = model.scripts(data), model.cell_hooks(data)
   return [[[r.path, r.depth, r.label] for r in model.rows(data)],
           [[n, [[r.path, r.depth, r.label] for r in model.rows(data, n)]] for n in model.part_names(data)],
           model.step_order(data), model.no_step_on(data), [scripts[k] for k in ("start", "end", "stop", "release")],
           [cells[k] for k in ("metatile", "movement")],
           scripts["spotters_stop"], model.intent(data), model.warp_starting(data), model.check(data)]


def compare_create(both: parity.Both) -> None:
   """!Gives a game its own profile in both editors.
   @param both  both sides
   """
   from capsule_studio.core import field_profile as model
   from capsule_studio.core.document import Document
   with tempfile.TemporaryDirectory() as folder:
      sides = [Path(folder) / side / "reference" / "project.json" for side in ("python", "jade")]
      for path in sides:
         path.parent.mkdir(parents=True)
         path.write_text(json.dumps({"schema": "capsule.project/1", "id": "x"}), encoding="utf-8")
      doc = Document.open(sides[0], "capsule.project/1")
      outcome = runner.run(doc, [["create"], ["create"]], {"create": lambda: str(model.create(doc))})
      doc.save()
      opened = model.open_profile(doc)
      outcome.append(opened.data if opened is not None else None)
      told = json.loads(json.dumps(outcome).replace("/python/", "/jade/"))
      both.check("field.create", lambda: told, note="new profile", path=str(sides[1]))
      # Jade writes the new file as every save does; the Python editor only lays it out so at the next save.
      for name in ("project.json", "field.json"):
         if json.loads(sides[0].with_name(name).read_bytes()) != json.loads(sides[1].with_name(name).read_bytes()):
            both.failures.append(f"new profile: {name} differs")
      shutil.rmtree(sides[1].parent)


def compare(both: parity.Both) -> None:
   """!Compares the sample worlds and profiles.
   @param both  both sides
   """
   compare_create(both)
   for _ in range(both.rounds):
      for folder in WORLDS:
         compare_worlds(both, both.engine / folder / "world.json")
      for name in PROFILES:
         compare_checks(both, both.engine / name)
         compare_edits(both, both.engine / name)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
