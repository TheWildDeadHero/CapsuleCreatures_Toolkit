#!/usr/bin/env python3
"""!Opens damaged worlds in both editors and compares the problems every tab of the World page tells.

   CAPSULE_ENGINE=ENGINE python3 drive_damaged_worlds.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

The native editor has to open each of them and to tell every problem the Python one tells; it can tell more, since it
checks more when a page is shown, and since the Python editor cannot show some of these worlds at all.
Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`. CASE: a part of a case's name.
"""
from __future__ import annotations

import html
import json
import re
import shutil
import sys
from collections import Counter
from pathlib import Path
from typing import Any, Callable

from panel_driver import NativeWindow
from panel_steps import AnsweredWindow, started
from world_games import SANDBOX, TEST_MAPS, world_window

## The world's file, and the file of one of its maps.
WORLD, MAP = "world.json", "a map"
## The value of a key that is taken out.
GONE = object()
## What the values of keys are replaced with, by file.
DAMAGES: dict[str, dict[str, list[Any]]] = {
   WORLD: {
      "behaviors": ["x", [1], [{"name": "a"}, {"name": "a"}], [{"name": "normal", "push": "sideways"}], GONE],
      "vehicle_classes": ["x", [{"name": "foot", "speeds": {"walk": 3}}], [5]],
      "elevations": ["x", [{"level": 99}], [{"level": 3, "meets": "maybe"}]],
      "darkness_levels": ["x", [{"radius": "a"}], [1]],
      "map_kinds": ["x", [1], ["town", "town"]],
      "map_tags": ["x", [3]],
      "object_kinds": ["x", [3]],
      "fade_rules": ["x", [{"from": "nowhere"}], [{"out": "pink"}]],
      "flight_points": ["x", [{"name": "a"}], [{"name": "a", "map": "nowhere", "x": 0, "y": 0}], [7]],
      "door_animations": ["x", [1], [{"tileset": "q", "metatile": "z", "door": "d"}]],
      "draw_order": ["x", {"bias": "a"}, {"row_pixels": 3}],
      "interactions": ["x", [1], [{"behavior": "nothing", "script": "a"}]],
      "worlds": ["x", [1], [{"name": "a", "regions": "x"}]],
      "map_groups": ["x", [1], [{"name": "a", "maps": ["nowhere"]}]],
      "encounter_methods": ["x", [1], [{"name": "walk", "trigger": "q"}]],
      "encounter_conditions": ["x", [1]],
      "battle_data": [5, "nowhere.json"],
      "scripts": [5, "nowhere.json"],
      "step_hooks": ["x", [1], [{"name": "a", "period": 3}]],
      "locations": ["x", {"a": 1}, [1]],
      "banner_styles": ["x", {"box": 1}],
      "transition": [5, "spin"],
      "tilesets": ["x", {"a": "nowhere.json"}, {"a": 5}],
      "maps": ["x", {"a": "nowhere.json"}, {"a": 5}],
      "start": ["x", {"map": "nowhere"}],
      "object_view": ["x"],
      "rule_modules": ["x"],
   },
   MAP: {
      "layers": ["x", [1], [], [{"bg": 9}]],
      "chunks": ["x", [1], [{"at": [0, 0]}], [{"at": "q", "cells": [], "layers": []}]],
      "metatiles": ["x", [1], ["no/such"]],
      "tilesets": ["x", ["nowhere"], [1]],
      "warps": ["x", [1], [{"at": [1, 1]}], [{"at": "q", "to": "nowhere", "warp": 0}]],
      "triggers": ["x", [1], [{"at": [1, 1], "script": "zz"}]],
      "signs": ["x", [1], [{"at": [1, 1], "script": 5}]],
      "objects": ["x", [1], [{"name": "a"}], [{"name": "a", "at": [1, 1], "sprite": "s", "movement": "fly"}]],
      "override_sets": ["x", {"a": 1}, [1], {"a": {"cells": "x"}}],
      "border": ["x", {"w": 0, "h": 0}],
      "darkness": ["x", 99],
      "tags": ["x", ["zz"]],
      "kind": ["zz"],
      "location": ["zz"],
      "encounters": ["nowhere.json", 5],
      "schema": ["capsule.map/9"],
      "backdrop": ["red"],
   },
   "tilesets/test.json": {
      "sheets": ["x", [1], [{"name": "t"}]],
      "metatiles": [
         "x",
         [1],
         [{"name": "a", "tiles": ["t:999"]}],
         [{"name": "a", "tiles": ["q:0", "q:0", "q:0", "q:0"]}],
      ],
      "animations": [
         "x",
         [1],
         [{"name": "a"}],
         [{"name": "a", "tiles": "t:0", "count": 1, "frames": "zz", "period": 4}],
      ],
   },
   "tilesets/fixed.json": {
      "place": ["x", {"sheet": "zz"}],
      "palettes": ["x", [1], [["red"]]],
   },
}
## Files that are no JSON, that are not there, and that hold something else.
BROKEN = {"text": '{"a": [1, }', "gone": None, "list": "[1]"}
## The games: what makes one, the map that is damaged, and the files that are broken.
GAMES: dict[str, tuple[Callable[[Path], Path], str, tuple[str, ...]]] = {
   "sandbox": (SANDBOX, "maps/cave.json", (WORLD, "maps/cave.json", "encounters/meadow.json")),
   "test_maps": (TEST_MAPS, "maps/crowd.json", ()),
}
## The labels of a Python panel that tell problems.
TELLING = ("problems", "errors", "problem", "battle")
## The ends of the native ids that do.
TOLD_IDS = ("problem", "problems", "battle")
## Lines that say what to do instead of what is wrong.
NO_PROBLEMS = ("No problems", "No event problems", "No object problems", "a route needs at least one step")
## What the Python editor says of a world it stumbles over: the problem is its own.
STUMBLES = re.compile(r"object has no attribute|unsupported operand|argument types|not subscriptable|not iterable|"
                      r"indices must be|not supported between|validator failed|No engine with")

## The cases where the native editor tells the cause and the Python one a consequence of it.
TELLS_THE_CAUSE = {
   "sandbox.cave.text": "the map's file is no JSON, where the Python editor tells of warps to a map without any",
   "test_maps.test.animations.0": "the animations are no list, where the Python editor looks at the letters of a text",
}


def damage(world: Path, file: str, key: str | None, value: Any) -> None:
   """!Damages a game.
   @param world  the world's file
   @param file   the damaged file, from the world's folder
   @param key    the key whose value is replaced, or None for the whole file
   @param value  the value; None for a file takes it away
   @return None
   """
   path = world.parent / file
   if key is None:
      if value is None:
         path.unlink()
      else:
         path.write_text(value, encoding="utf-8")
      return
   data = json.loads(path.read_text(encoding="utf-8"))
   if value is GONE:
      data.pop(key, None)
   else:
      data[key] = value
   path.write_text(json.dumps(data, indent=2), encoding="utf-8")


def cases() -> dict[str, tuple[Callable[[Path], Path], str, str | None, Any]]:
   """!Every case.
   @return {name: (what makes the game, the damaged file, the key, the value)}
   """
   out: dict[str, tuple[Callable[[Path], Path], str, str | None, Any]] = {}
   for game, (make, one_map, files) in GAMES.items():
      for file, keys in DAMAGES.items():
         path = one_map if file == MAP else file
         if "/" in file and game == "sandbox":
            continue   # the tileset is the test maps'
         for key, values in keys.items():
            out.update({f"{game}.{Path(path).stem}.{key}.{n}": (make, path, key, v) for n, v in enumerate(values)})
      for file in files:
         out.update({f"{game}.{Path(file).stem}.{kind}": (make, file, None, text) for kind, text in BROKEN.items()})
   return out


def told(text: str, root: Path) -> list[str]:
   """!The problems in what an editor says.
   @param text  the text; the Python editor's with its marks
   @param root  the game's folder
   @return the lines
   """
   plain = html.unescape(re.sub("<[^>]*>", "\n", text)).replace(str(root.resolve()), "GAME").replace(str(root), "GAME")
   lines = (line.strip() for line in plain.split("\n"))
   return [line for line in lines if line and not any(words in line for words in NO_PROBLEMS)]


def python_says(world: Path, root: Path) -> dict[str, list[str]] | None:
   """!What the Python editor says of a world.
   @param world  the world's file
   @param root   the game's folder
   @return {panel: problems}, or None when it cannot show the world
   """
   try:
      window = AnsweredWindow(world, world_window)
      window.settle()
   except Exception:   # it stumbles in many ways
      return None
   if window.window.project is None:
      window.window.hide()
      return None
   says: dict[str, list[str]] = {}
   for panel in window.window.panels:
      window.window.tabs.setCurrentWidget(panel)
      window.settle()
      labels = (getattr(panel, name, None) for name in TELLING)
      texts = [label.text() for label in labels if hasattr(label, "text")]
      says[panel.panel_id] = [line for text in texts for line in told(text, root)]
   window.window.hide()
   window.window.deleteLater()
   window.settle()
   return says


def problems_of(element: dict[str, Any]) -> list[str]:
   """!The problems an element and those in it tell.
   @param element  the element
   @return the texts
   """
   is_told = element["kind"] == "Problem" or element["id"].endswith(TOLD_IDS)
   own = [element["label"]] if is_told and element["label"] else []
   return own + [text for child in element["children"] for text in problems_of(child)]


def native_says(driver: Path, world: Path, root: Path) -> dict[str, list[str]] | None:
   """!What the native editor says of a world.
   @param driver  the example that drives its page
   @param world   the world's file
   @param root    the game's folder
   @return {tab: problems}, or None when it cannot show the world
   """
   window = NativeWindow(driver, world, "world")
   try:
      tabs = window.send(form="tabs")["result"]
      if not tabs:
         return None
      says: dict[str, list[str]] = {}
      for tab in [child["id"] for child in tabs["children"]]:
         window.send(id="tabs", value=tab)
         shown = window.send(form="tabs")["result"]
         own = next(child for child in shown["children"] if child["id"] == tab)
         says[tab.split("\x1d")[-1]] = [line for text in problems_of(own) for line in told(text, root)]
      return says
   except (RuntimeError, BrokenPipeError):   # the driver ends where no page opens
      return None
   finally:
      window.process.kill()
      window.process.wait()


def main() -> int:
   """!Runs the cases.
   @return 0 when the native editor tells all the Python one does
   """
   arguments, app = started(__doc__)
   chosen = {name: case for name, case in cases().items()
             if not arguments.cases or any(word in name for word in arguments.cases)}
   counts: Counter[str] = Counter()
   for name, (make, file, key, value) in chosen.items():
      root = arguments.work / "damaged"
      shutil.rmtree(root, ignore_errors=True)
      world = make(root)
      damage(world, file, key, value)
      first, second = python_says(world, root), native_says(arguments.driver, world, root)
      if first is None:
         counts["worlds only the native editor shows" if second else "worlds neither shows"] += 1
         continue
      if second is None:
         print(f"DIFFERENT {name}: only the Python editor shows it")
         counts["bad"] += 1
         continue
      for panel, lines in first.items():
         found = second.get(panel, [])
         missing = [line for line in lines if line not in found and not STUMBLES.search(line)]
         counts["tabs"] += 1
         counts["tabs where the native editor tells more"] += any(line not in lines for line in found)
         if missing and name in TELLS_THE_CAUSE:
            counts["tabs where the native editor tells the cause"] += 1
         elif missing:
            counts["bad"] += 1
            print(f"DIFFERENT {name} {panel}:\n      python: {missing[:3]}\n      native: {found[:3]}"[:900])
   shutil.rmtree(arguments.work / "damaged", ignore_errors=True)
   told_more = ", ".join(f"{count} {name}" for name, count in counts.items() if name not in ("tabs", "bad"))
   print(
      f"{counts['tabs'] - counts['bad']} of {counts['tabs']} tabs tell the same problems of "
      f"{len(chosen)} worlds ({told_more})"
   )
   del app
   return 1 if counts["bad"] else 0


if __name__ == "__main__":
   sys.exit(main())
