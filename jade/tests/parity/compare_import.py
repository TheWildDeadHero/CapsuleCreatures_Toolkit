#!/usr/bin/env python3
"""!Compares Jade's import of maps and tilesets from another world, and its map groups, with the Python editor's
core modules importer and mapgroups (see parity.py for how to run it)."""
from __future__ import annotations

import sys
from pathlib import Path
from typing import Any

import edits as runner
import parity
from worlds import Twins

## Worlds maps are imported from and into, in the engine.
WORLDS = ["apps/sandbox_map/data", "tests/data/field", "tests/data/field_options", "tests/data/doors_overrides",
          "tests/data/cell_interactions", "tests/data/world_tree", "apps/sandbox_bestiary/data"]
## Edits of the groups per run.
EDITS = 40


def compare_import(both: parity.Both, path: Path, source_path: Path) -> None:
   """!Imports random maps and tilesets of a world into another one.
   @param both         both sides
   @param path         the world they go into
   @param source_path  the world they are from
   @return None
   """
   from capsule_studio.core import importer
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.world import Project
   r = both.random
   with Twins(both, path) as twins:
      source = Project.open(source_path)
      # The Python editor can't import a map whose dictionary is every metatile, and takes {"replace": tags} for a tag.
      names = [n for n in source.map_names()
               if source.map(n).data.get("metatiles") != "all" and not isinstance(source.map(n).data.get("tags"), dict)]
      maps = r.sample(names, r.randrange(1, min(len(names), 5) + 1)) if names else []
      tilesets = r.sample(source.tileset_names(), r.randrange(min(len(source.tileset_names()), 2) + 1))
      if r.random() < .05:
         maps.append("nowhere")
      outcome: list[Any] = []
      try:
         plan = importer.plan(twins.project, source, maps, tilesets)
         outcome.append(plan_lines(plan))
         outcome.append(twins.project.import_from(source_path, maps, tilesets))
      except DocumentError as e:
         outcome.append(str(e))
      twins.check("import.run", outcome, source=str(source_path), maps=maps, tilesets=tilesets)


def plan_lines(plan: dict[str, Any]) -> list[str]:
   """!A plan as the Python editor's dialog shows it (ui/world_import.py).
   @param plan  importer.plan()'s
   @return the lines
   """
   lines = [f"tileset {name}: " +
            ("already here, reused" if reused else "imported" + (f" as {new}" if new != name else ""))
            for name, (new, reused) in plan["tilesets"].items()]
   lines += [f"map {name}: imported" + (f" as {new}" if new != name else "") for name, new in plan["maps"].items()]
   if plan["behaviors"]:
      lines.append("behaviors added: " + ", ".join(plan["behaviors"]))
   if plan["classes"]:
      lines.append("vehicle classes added: " + ", ".join(plan["classes"]))
   lines += [f"{key.replace('_', ' ')} added: " + ", ".join(names) for key, names in plan["names"].items() if names]
   return lines + [n for n in plan["notes"] if "reused" not in n and "imported as" not in n]


def compare_groups(both: parity.Both, path: Path) -> None:
   """!Edits a world's map groups in both editors.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import mapgroups
   r = both.random
   with Twins(both, path) as twins:
      world = twins.project.world
      calls = {
         "add": lambda p, n: none(mapgroups.add_group(world, p, n)),
         "rename": lambda p, n: none(mapgroups.rename_group(world, p, n)),
         "remove": lambda p: mapgroups.remove_group(world, p),
         "move_map": lambda *a: mapgroups.move_map(world, *a),
         "move_group": lambda *a: none(mapgroups.move_group(world, *a))}
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         paths = [list(p) for p in group_paths(world.data)]
         some, other = r.choice([*paths, ["nowhere"]]), r.choice([*paths, []])
         index, name = r.choice([None, 0, 1, 5]), r.choice(["town", "caves", "a/b", "", "north", "south"])
         edits.append(r.choice([["add", other, name], ["add", other, name], ["rename", some, name], ["remove", some],
                                ["move_map", r.choice([*twins.project.map_names(), "x"]), other, index],
                                ["move_group", some, other, index]]))
         outcome += runner.run(world, edits[-1:], calls)
      outcome.append([mapgroups.group_of(world.data, n) for n in twins.project.map_names()])
      twins.check("import.groups", outcome, edits=edits)


def none(_result: Any) -> None:
   """!Drops what an edit returns: Jade's gives nothing."""


def group_paths(data: dict[str, Any]) -> list[tuple[str, ...]]:
   """!The paths of all groups.
   @param data  the world's manifest
   """
   from capsule_studio.core import mapgroups
   found: list[tuple[str, ...]] = []

   def walk(items: list[Any], parent: tuple[str, ...]) -> None:
      for group in items:
         found.append((*parent, group["name"]))
         walk(group.get("groups", []), found[-1])
   walk(mapgroups.groups_of(data), ())
   return found


def compare(both: parity.Both) -> None:
   """!Compares the sample worlds, each with the others.
   @param both  both sides
   @return None
   """
   paths = [both.engine / folder / "world.json" for folder in WORLDS]
   for path in paths:
      for _ in range(both.rounds):
         compare_import(both, path, both.random.choice(paths))
         compare_groups(both, path)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
