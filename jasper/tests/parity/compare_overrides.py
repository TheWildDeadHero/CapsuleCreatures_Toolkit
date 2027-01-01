#!/usr/bin/env python3
"""!Compares the edits of a map's override sets with the Python editor's core/override_sets.py (see parity.py for how to
run it)."""
from __future__ import annotations

import sys
from pathlib import Path
from typing import Any

import edit_run
import edits as runner
import parity
from worlds import Twins

## Edits of a map's sets per round.
EDITS = 30
## Worlds compared, in the engine.
WORLDS = ("apps/sandbox_map/data", "apps/sandbox_bestiary/data", "tests/data/field_options",
          "tests/data/doors_overrides",
          "tests/data/cell_interactions", "tests/data/maps")


def quiet(_result: Any) -> None:
   """!Drops a result Jasper does not give.
   @param _result  the result
   """


def shown(image: Any) -> str | None:
   """!A picture as Jasper's probes give it.
   @param image  (width, height, pixels) or None
   @return its size and checksum
   """
   return None if image is None else edit_run.digest(image)


def compare_sets(both: parity.Both, path: Path) -> None:
   """!Edits the override sets of a map in both editors and compares the files saved.
   @param both  both sides
   @param path  the world file
   """
   from capsule_studio.core import override_sets as sets
   r = both.random
   with Twins(both, path) as twins:
      project = twins.project
      # The Python editor doesn't compile maps with a kind (it leaves the world's kinds out); Jasper does.
      name = r.choice([n for n in project.map_names() if "kind" not in project.map(n).data])
      doc = project.map(name)
      calls = {
         "add_set": lambda n, c, k, m: quiet(sets.add_set(project, name, n, c, k, m)),
         "remove_set": lambda n: sets.remove_set(project, name, n),
         "rename_set": lambda a, b: len(sets.rename_set(project, name, a, b)),
         "set_persist": lambda *a: sets.set_persist(doc, *a),
         "paint": lambda n, at, k, m, e: quiet(sets.paint(doc, n, at, k, m, e)),
         "erase": lambda *a: sets.erase(doc, *a)}
      metatiles = list(doc.data["metatiles"]) if isinstance(doc.data.get("metatiles"), list) else []
      made: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         own = r.choice([*sets.set_names(doc), *sets.set_names(doc), "gate", "bridge"])
         cells = [[r.randrange(12), r.randrange(12)] for _ in range(r.randint(1, 4))]
         metatile, layer = r.choice([*metatiles, None]), r.randrange(len(doc.data["layers"]))
         made.append(r.choice([
            ["add_set", r.choice(["gate", "bridge", "2x", *sets.world_names(project)]), cells[0], layer, metatile],
            ["remove_set", own], ["rename_set", own, r.choice(["gate", "door_a", "a b"])],
            ["set_persist", own, r.choice(["map", "flag", "var", "x"]), r.choice(["seen", None, "LEVER"]),
             r.choice([None, 0, 5, 40000])],
            ["paint", own, cells, layer, metatile, None], ["paint", own, cells, layer, None, [1, 2, 0x1003, 4]],
            ["erase", own, cells, layer]]))
         outcome += runner.run(doc, made[-1:], calls)
      outcome.append([f"{d.level}: {d.message}" for d in sets.diagnostics(project, name)])
      outcome += [shown(sets.render(project, name, n, applied=applied)) for n in sets.set_names(doc)
                  for applied in (True, False)]
      twins.check("world.overrides", outcome, map=name, edits=made)


def compare(both: parity.Both) -> None:
   """!Compares edits of the sample worlds' override sets.
   @param both  both sides
   """
   for folder in WORLDS:
      for _ in range(both.rounds):
         compare_sets(both, both.engine / folder / "world.json")


if __name__ == "__main__":
   sys.exit(parity.main(compare))
