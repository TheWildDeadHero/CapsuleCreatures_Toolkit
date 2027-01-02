"""!Build settings: the rows and problems shown, and random changes."""
from __future__ import annotations

import random
from pathlib import Path
from typing import Any

from .case import Case, dumped

## Values given to settings.
VALUES = (0, 1, 2, 3, 64, 256, 4096, 6400, 8192, 16384, 65536, 0x4317, 0x4014, -1, "0x4317", "0X10", "12", " 7 ", "x",
          "",
          "1_000", 1.5, True, None, [], 10**12, "auto", "on", "off")
## Owners of memory budgets.
OWNERS = ("script", "capsule::map", "(global)", "9x", "a b", "game::Room_2")


def build(rng: random.Random, keys: list[str], defaults: dict[str, int]) -> Any:
   """!A random "build".
   @param rng       the random source
   @param keys      the settings
   @param defaults  their defaults
   @return the value
   """
   if rng.random() < 0.05:
      return rng.choice((None, [], "x", 3))
   made: dict[str, Any] = {k: defaults[k] + rng.choice((0, 0, 1, 16, -1)) if rng.random() < 0.6 else rng.choice(VALUES)
                           for k in rng.sample(keys, rng.randrange(5))}
   if rng.random() < 0.3:
      budgets: Any = {"ewram_bytes": rng.choice((1000, 262144, -1, "x")), "iwram_bytes": rng.choice((100, 40000))}
      if rng.random() < 0.6:
         budgets["owners"] = {rng.choice(OWNERS): {"ewram_bytes": rng.choice((1, 0, "x")),
                                                   **({"odd": 1} if rng.random() < 0.2 else {})} for _ in range(2)}
      made["memory_budgets"] = rng.choice((budgets, budgets, budgets, [], {"odd": 2}))
   if rng.random() < 0.1:
      made["no_such_setting"] = 1
   return made


def cases(rng: random.Random, count: int, _engine: Path) -> list[Case]:
   """!The cases.
   @param rng    the random source
   @param count  how many
   @return them
   """
   from capsule_studio.core import project
   tool = project.settings_tool()
   keys = [s.key for s in tool.SETTINGS]
   defaults = {s.key: s.default for s in tool.SETTINGS}
   waits = {name: field for name, *field in ((f[0], *f[1:]) for f in tool.WAITCNT_FIELDS)}

   def change(folder: Path, steps: list[Any]) -> Any:
      """!Does the steps and tells what is shown then.
      @param folder  the case's folder
      @param steps   [kind, key, value]
      @return the answer
      """
      doc = project.open_project(folder / "reference/project.json")
      refused = []
      for kind, key, value in steps:
         try:
            if kind == "set":
               project.set_setting(doc, key, value)
            elif kind == "clear":
               project.clear_setting(doc, key)
            elif kind == "undo":
               doc.undo()
            else:
               project.set_waitcnt_fields(doc, {key: value})
         except Exception as error:   # every refusal, whatever its class
            refused.append(str(error))
      try:
         rows = [[r.key, r.value, r.given, r.error, r.shown] for r in project.rows(doc)]
      except Exception as error:   # as above
         rows = [str(error)]
      doc.save()
      return [refused, rows, [[s == "error", t] for s, t in project.problems(doc)]]

   out = []
   for _ in range(count):
      data: dict[str, Any] = {"schema": "capsule.project/1", "name": "demo"}
      if rng.random() < 0.8:
         data["build"] = build(rng, keys, defaults)
      steps = []
      for _k in range(rng.randrange(4)):
         kind = rng.choice(("set", "set", "clear", "wait", "undo"))
         if kind == "wait":
            name = rng.choice([*waits, "ws9"])
            steps.append([kind, name, rng.choice((1, 2, 3, 4, 8, "on", "off", "none", 5, None))])
         else:
            steps.append([kind, rng.choice([*keys, "odd"]), rng.choice(VALUES)])
      out.append(Case("settings", {"path": "@/reference/project.json", "steps": steps},
                      lambda folder, s=steps: change(folder, s), {"reference/project.json": dumped(data)}))
   return out
