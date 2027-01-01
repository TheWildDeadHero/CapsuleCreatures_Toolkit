#!/usr/bin/env python3
"""!Compares the native field profile with the Python editor's: what the build refuses in damaged profiles, and random
edits of the frame, its parts, the fade, the warp, the steps and the scripts.

   python3 compare_field_profiles.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import sys
from pathlib import Path
from typing import Any

from parity_tools import compare, damaged, native_results

## Edits one after the other in a call.
SERIES = 12
## Names of functions, right and wrong; none.
NAMES = ["deep", "a_b", " spaced ", "a b", "", "hook:x", "Upper", "é", None, None]
## Values that damage a profile.
WORDS = [
   "hook:deep", "hook_if:deep", "hook_warp:deep", "hook_script:deep", "hook_event:x", "hook_metatile:deep",
   "hook_movement:x", "hook:", "part:deep", "end", "release", "script_running", "!script_running", "!hook_if:x", "map",
   "event", "check", "linear", "stepped", "slide", "engine", {
      "first": []
   }, {
      "first": [{
         "else": []
      }]
   }, {
      "when": "script_running",
      "do": ["release"]
   }, {
      "else": ["end"]
   }, {
      "check": "hook:x"
   }, {
      "event": "hook_event:x"
   }, "delta", "hold", "3", "04", True, 255, 256
]
## A profile with every section.
FULL = {
   "schema":
   "capsule.field/1",
   "parts": {
      "deep": ["map", "hook:one"],
      "shown": ["screen"]
   },
   "frame": [
      "take_event", {
         "first": [{
            "when": "script_running",
            "do": ["release", "end"]
         }, {
            "when": "!hook_if:busy",
            "do": []
         }, {
            "else": ["part:deep", "hook:two"]
         }]
      }, "sprites", "end"
   ],
   "fade": {
      "style": "stepped",
      "delta": 2,
      "hold": 1,
      "alternate": True
   },
   "warp": {
      "door_enter": "walk_up",
      "leave": ["hook:one"],
      "covered_until": ["hook_if:busy"],
      "load_frames": 3,
      "on_load_frame": {
         "1": "hook:two",
         "3": "hook:one"
      },
      "arrive_with": "engine",
      "arrive": ["hook:three"],
      "fade_in": {
         "when": "hook_if:slow",
         "step": 1
      },
      "exit_door": "walk_down",
      "exit_hook": "hook_if:left",
      "field_runs": True,
      "starting": "hook_warp:went"
   },
   "step_events": {
      "order": ["spotter", {
         "on_step": "hook_script:step"
      }, {
         "event": "hook_event:own"
      }, "trigger"],
      "no_step_on": ["ledge"]
   },
   "scripts": {
      "start": "hook_start:began",
      "end": "hook:ended",
      "stop": "hook_if:stops",
      "release": "hook:closes",
      "spotters_stop": True
   },
   "field_cells": {
      "metatile": "hook_metatile:tile",
      "movement": "hook_movement:moves"
   },
   "intent":
   "hook_intent:walk"
}


def random_edit(rng: random.Random) -> dict[str, Any]:
   """!An edit with its arguments, by their Python names. @param rng  random numbers @return it"""
   pick = rng.choice
   at = [rng.randrange(4) for _ in range(rng.randrange(5))]
   part = pick([None, None, None, "deep", "shown", "gone"])
   name = pick(NAMES)
   word = name if name is not None else "deep"
   condition = pick(["script_running", "!field_locked", "hook_if:x"])
   item = pick(["map", "hook:x", "part:deep", "end", {"first": [{"when": condition, "do": []}]}])
   key = pick([
      "door_enter", "exit_door", "leave", "covered_until", "arrive", "arrive_with", "exit_hook", "start", "end", "stop",
      "none"
   ])
   edits = [{
      "edit": "insert_item",
      "at": at,
      "item": item,
      "part": part
   }] * 3 + [{
      "edit": "add_branch",
      "at": at,
      "condition": pick([condition, None]),
      "part": part
   }, {
      "edit": "set_condition",
      "at": at,
      "condition": condition,
      "part": part
   }, {
      "edit": "remove",
      "at": at,
      "part": part
   }, {
      "edit": "move",
      "at": at,
      "step": pick([1, -1]),
      "part": part
   }, {
      "edit": "move",
      "at": at,
      "step": pick([1, -1]),
      "part": part
   }, {
      "edit": "add_part",
      "name": word
   }, {
      "edit": "remove_part",
      "name": pick(["deep", "shown", "a_b", "x"])
   }, {
      "edit": "set_fade_style",
      "style": pick([None, "linear", "stepped", "other"])
   }, {
      "edit": "set_fade_value",
      "key": pick(["frames", "delta", "hold", "none"]),
      "value": rng.randrange(4)
   }, {
      "edit": "set_fade_value",
      "key": pick(["alternate", "from_shown", "first_at_once"]),
      "value": pick([True, False])
   }, {
      "edit": "set_warp_choice",
      "key": pick(["door_enter", "exit_door"]),
      "value": pick(["toward", "walk_up", "door_data", "walk_down"])
   }, {
      "edit": "set_warp_hooks",
      "key": pick(["leave", "covered_until", "arrive"]),
      "names": [n for n in (pick(NAMES) for _ in range(rng.randrange(3))) if n is not None]
   }, {
      "edit": "set_warp_hook",
      "key": pick(["arrive_with", "exit_hook"]),
      "name": name
   }, {
      "edit": "set_warp_starting",
      "name": name
   }, {
      "edit": "set_load_frames",
      "frames": pick([0, 1, 2, 5, 12, 255, 256, -1])
   }, {
      "edit": "set_load_frame_hook",
      "frame": rng.randrange(12),
      "name": name
   }, {
      "edit": "set_field_runs",
      "on": pick([0, 1])
   }, {
      "edit": "set_fade_in",
      "name": name,
      "step": pick([0, 1, 3, 16, 17])
   }, {
      "edit": "add_step_item",
      "item": pick(["spotter", "on_frame", "event", "expiry", "trigger", "frame_trigger", "nothing"]),
      "hook": None
   }, {
      "edit": "add_step_item",
      "item": pick(["on_step", "check", "event", "expiry"]),
      "hook": name
   }, {
      "edit": "remove_step_item",
      "index": rng.randrange(6)
   }, {
      "edit": "move_step_item",
      "index": rng.randrange(5),
      "step": pick([1, -1])
   }, {
      "edit": "set_no_step_on",
      "kinds": rng.sample(["counter", "push", "ledge", "slide"], rng.randrange(4))
   }, {
      "edit": "set_script_hook",
      "key": pick(["start", "end", "stop", "release", "gone"]),
      "name": name
   }, {
      "edit": "set_cell_hook",
      "key": pick(["metatile", "movement", "gone"]),
      "name": name
   }, {
      "edit": "set_spotters_stop",
      "on": pick([0, 1])
   }, {
      "edit": "set_intent",
      "name": name
   }]
   edit = pick(edits)
   return edit if key != "none" or "key" not in edit else {**edit, "key": key}


def main() -> int:
   """!Runs the comparison. @return 1 when something differed"""
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=300)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine)
   sys.path[:0] = [str(args.toolkit / "editor"), str(args.engine / "tools")]
   sys.dont_write_bytecode = True
   from capsule_studio.core import field_profile as fp   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)
   files = [args.engine / fp.ENGINE_DEFAULT, *sorted((args.engine / "tests/data/field_profiles").glob("*.json"))]
   profiles = [json.loads(file.read_text(encoding="utf-8")) for file in files] + [FULL, FULL, FULL]
   calls: list[dict[str, Any]] = [{"call": "field_check", "profile": profile} for profile in profiles]
   for _ in range(args.rounds * 5):
      profile = damaged(rng.choice(profiles), rng, WORDS)
      calls.append({
         "call": "field_check",
         "profile": damaged(profile, rng, WORDS) if rng.random() < 0.2 and profile else profile
      })
   calls += [{
      "call": "field_edits",
      "profile": rng.choice(profiles),
      "edits": [random_edit(rng) for _ in range(SERIES)]
   } for _ in range(args.rounds)]

   def shown(data: dict[str, Any]) -> list[Any]:
      """!What the panel shows of a profile. @param data  the profile @return it"""
      rows = lambda part=None: [
         [list(r.path), r.label, r.kind in (fp.KIND_CHOICE, fp.KIND_BRANCH, fp.KIND_ELSE)]   # noqa: E731
         for r in fp.rows(data, part)
      ]
      return [
         rows(), [rows(p) for p in fp.part_names(data)], [list(step) for step in fp.step_order(data)],
         fp.no_step_on(data),
         fp.intent(data),
         fp.warp_starting(data),
         list(fp.scripts(data).values())[:4],
         list(fp.cell_hooks(data).values())
      ]

   def wanted(call: dict[str, Any]) -> dict[str, Any]:
      """!Runs a call with the Python editor. @param call  the call @return what it gives"""
      try:
         if call["call"] == "field_check":
            return {"ok": fp.check(call["profile"])}
         data, given = copy.deepcopy(call["profile"]), []
         for edit in call["edits"]:
            values = {k: v for k, v in edit.items() if k != "edit"}
            if "at" in values:
               values["at"] = tuple(values["at"])
            if "on" in values:
               values["on"] = bool(values["on"])
            before = copy.deepcopy(data)
            try:
               result = getattr(fp, edit["edit"])(data, **values)
            except fp.FieldProfileError as e:
               result, data = str(e), before   # as a document takes it back
            given.append([list(result) if isinstance(result, tuple) else result, copy.deepcopy(data), shown(data)])
         return {"ok": given}
      except (AttributeError, KeyError, TypeError, IndexError, ValueError) as e:
         return {"crash": repr(e)}

   return min(1, compare(calls, native_results(args.native, args.engine, calls), wanted))


if __name__ == "__main__":
   sys.exit(main())
