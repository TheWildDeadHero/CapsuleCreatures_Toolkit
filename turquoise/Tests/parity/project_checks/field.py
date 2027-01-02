"""!Field profiles: random changes of the engine's own one, what is shown of it and what the build says."""
from __future__ import annotations

import json
import random
from pathlib import Path
from typing import Any

from .case import Case, dumped, spoiled

## Names typed for hooks and parts.
NAMES = ("a", "hud", "draw_menu", "Bad", "two words", "x:y", "", " pad ", "9x", None)
## Conditions typed.
CONDITIONS = ("transitioning", "!script_running", "script_running", "hook_if:hud", "!hook_if:a", "nope", "")
## Items added to lists.
ITEMS = ("fade", "map", "release", "end", "hook:hud", "hook:a", "part:draw_menu", "part:a", "nope", "field")
## What a profile starts with besides the frame.
SECTIONS: dict[str, list[Any]] = {
   "parts": [{"a": ["map", {"first": [{"when": "previewing", "do": ["fade"]}, {"else": []}]}], "draw_menu": []}],
   "fade": [{"style": "linear", "frames": 8}, {"style": "stepped", "delta": 2, "hold": 3, "alternate": True}],
   "warp": [{"door_enter": "walk_up", "leave": ["hook:x"], "covered_until": ["hook_if:y"], "load_frames": 5,
             "on_load_frame": {"2": "hook:z"}, "fade_in": {"when": "hook_if:slow", "step": 2}, "field_runs": True},
            {"arrive_with": "hook:load", "exit_hook": "hook_if:bye", "starting": "hook_warp:begin"}],
   "step_events": [{"order": ["spotter", {"on_step": "hook_script:walk"}, {"event": "hook_event:mine"},
                              {"check": "hook:grass"}, "trigger"], "no_step_on": ["push", "slide"]}],
   "scripts": [{"start": "hook_start:s", "end": "hook:e", "stop": "hook_if:q", "spotters_stop": True},
               {"release": "hook:close", "end": "hook:close"}, {"release": "hook_if:hud"}],
   "field_cells": [{"metatile": "hook_metatile:tile", "movement": "hook_movement:walk"}, {"metatile": "hook:hud"},
                   {"movement": "hook_movement:hud"}, {"tile": "hook_metatile:tile"}],
   "intent": ["hook_intent:keys"]}


def paths(data: dict[str, Any], rng: random.Random, field_profile: Any, part: str | None) -> list[int]:
   """!A path, mostly to a node that exists.
   @param data           the profile
   @param rng            the random source
   @param field_profile  the Python editor's module
   @param part           the part, or None
   @return the path
   """
   try:
      rows = field_profile.rows(data, part)
   except Exception:   # a spoiled profile
      rows = []
   if not rows or rng.random() < 0.1:
      return [rng.randrange(4) for _ in range(rng.randrange(4))]
   return list(rng.choice(rows).path)


def step(data: dict[str, Any], rng: random.Random, fp: Any) -> list[Any]:
   """!A random change.
   @param data  the profile as it starts
   @param rng   the random source
   @param fp    the Python editor's module
   @return [what, values...]
   """
   what = rng.choice(tuple(CHANGES))
   part = rng.choice((None, None, "a", "draw_menu"))
   at = paths(data, rng, fp, part)
   values: dict[str, list[Any]] = {
      "insert": [at, rng.choice(ITEMS), part], "choice": [at, rng.choice(CONDITIONS), part],
      "branch": [at, rng.choice((*CONDITIONS, None, None)), part], "condition": [at, rng.choice(CONDITIONS), part],
      "remove": [at, part], "move": [at, rng.choice((-1, 1)), part],
      "add part": [rng.choice(NAMES[:-1])], "remove part": [rng.choice(("a", "draw_menu", "zz"))],
      "style": [rng.choice((None, "linear", "stepped", "odd"))],
      "fade": rng.choice(([rng.choice(("frames", "delta", "hold", "odd")), rng.choice((0, 3, 300))],
                          [rng.choice(("alternate", "from_shown")), rng.random() < 0.5])),
      "warp choice": [rng.choice(("door_enter", "exit_door", "odd")),
                      rng.choice(("toward", "walk_up", "door_data", "walk_down"))],
      "warp hooks": [rng.choice(("leave", "covered_until", "arrive", "odd")),
                     [n or "" for n in rng.sample(NAMES[:4], rng.randrange(3))]],
      "warp hook": [rng.choice(("arrive_with", "exit_hook", "odd")), rng.choice(NAMES)],
      "load frames": [rng.choice((0, 1, 5, 255, 256, -1))], "load hook": [rng.randrange(7), rng.choice(NAMES)],
      "field runs": [rng.random() < 0.5], "fade in": [rng.choice(NAMES), rng.choice((0, 1, 16, 17))],
      "starting": [rng.choice(NAMES)], "script hook": [rng.choice(("start", "end", "stop", "release", "odd")), rng.choice(NAMES)],
      "cell hook": [rng.choice(("metatile", "movement", "odd")), rng.choice(NAMES)],
      "spotters": [rng.random() < 0.5], "intent": [rng.choice(NAMES)],
      "add step": [rng.choice(("spotter", "on_frame", "event", "expiry", "on_step", "check", "odd")),
                   rng.choice(NAMES)],
      "remove step": [rng.randrange(6)], "move step": [rng.randrange(6), rng.choice((-1, 1))],
      "no step": [rng.sample(("slide", "ledge", "push", "counter", "none"), rng.randrange(3))]}
   return [what, *values[what]]


## What each change does in the Python editor: (its module, the profile, values).
CHANGES: dict[str, Any] = {
   "insert": lambda fp, d, at, item, part: fp.insert_item(d, tuple(at), item, part),
   "choice": lambda fp, d, at, when, part: fp.insert_item(d, tuple(at), fp.new_choice(when), part),
   "branch": lambda fp, d, at, when, part: fp.add_branch(d, tuple(at), when, part),
   "condition": lambda fp, d, at, when, part: fp.set_condition(d, tuple(at), when, part),
   "remove": lambda fp, d, at, part: fp.remove(d, tuple(at), part),
   "move": lambda fp, d, at, by, part: fp.move(d, tuple(at), by, part),
   "add part": lambda fp, d, name: fp.add_part(d, name), "remove part": lambda fp, d, name: fp.remove_part(d, name),
   "style": lambda fp, d, style: fp.set_fade_style(d, style), "fade": lambda fp, d, k, v: fp.set_fade_value(d, k, v),
   "warp choice": lambda fp, d, k, v: fp.set_warp_choice(d, k, v),
   "warp hooks": lambda fp, d, k, v: fp.set_warp_hooks(d, k, v),
   "warp hook": lambda fp, d, k, v: fp.set_warp_hook(d, k, v),
   "load frames": lambda fp, d, n: fp.set_load_frames(d, n),
   "load hook": lambda fp, d, n, name: fp.set_load_frame_hook(d, n, name),
   "field runs": lambda fp, d, on: fp.set_field_runs(d, on),
   "fade in": lambda fp, d, name, n: fp.set_fade_in(d, name, n),
   "starting": lambda fp, d, name: fp.set_warp_starting(d, name),
   "script hook": lambda fp, d, k, name: fp.set_script_hook(d, k, name),
   "cell hook": lambda fp, d, k, name: fp.set_cell_hook(d, k, name),
   "spotters": lambda fp, d, on: fp.set_spotters_stop(d, on), "intent": lambda fp, d, name: fp.set_intent(d, name),
   "add step": lambda fp, d, item, hook: fp.add_step_item(d, item, hook),
   "remove step": lambda fp, d, n: fp.remove_step_item(d, n),
   "move step": lambda fp, d, n, by: fp.move_step_item(d, n, by),
   "no step": lambda fp, d, kinds: fp.set_no_step_on(d, kinds)}


def cases(rng: random.Random, count: int, _engine: Path) -> list[Case]:
   """!The cases.
   @param rng    the random source
   @param count  how many
   @return them
   """
   from capsule_studio.core import field_profile, project

   def run(root: Path, steps: Any) -> Any:
      """!Does the changes and tells what is shown then.
      @param root   the case's folder
      @param steps  the changes, or "own"
      @return the answer
      """
      doc = project.open_project(root / "reference/project.json")
      if steps == "own":
         field_profile.create(doc)
         doc.save()
         steps = []
      profile = field_profile.open_profile(doc)
      if profile is None:
         return None
      refused, answers = [], []
      for what, *values in steps:
         try:
            with profile.edit("x") as data:
               answers.append(CHANGES[what](field_profile, data, *values))
         except Exception as error:   # every refusal, whatever its class
            refused.append(str(error))
      data = profile.data
      profile.save()
      parts = [None, *field_profile.part_names(data)]
      return [refused, answers, [[[list(r.path), r.depth, r.kind, r.label] for r in field_profile.rows(data, p)]
                                 for p in parts],
              [list(i) for i in field_profile.step_order(data)], field_profile.no_step_on(data),
              field_profile.check(data)]

   default = field_profile.engine_default()
   out = []
   for _ in range(count):
      data = json.loads(json.dumps(default))
      for key, choices in SECTIONS.items():
         if rng.random() < 0.5:
            data[key] = rng.choice(choices)
      if rng.random() < 0.25:
         data = spoiled(rng, data)
      steps: Any = [step(data, rng, field_profile) for _k in range(rng.randrange(5))]
      manifest: dict[str, Any] = {"schema": "capsule.project/1", "name": "demo", "field": "reference/field.json"}
      files: dict[str, str | bytes] = {"reference/field.json": dumped(data)}
      if rng.random() < 0.1:
         steps = "own"
         if rng.random() < 0.8:
            del manifest["field"]
         if rng.random() < 0.7:
            files = {}
      files["reference/project.json"] = dumped(manifest)
      out.append(Case("field", {"path": "@/reference/project.json", "steps": steps}, lambda r, s=steps: run(r, s),
                      files))
   return out
