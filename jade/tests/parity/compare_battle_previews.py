#!/usr/bin/env python3
"""!Compares what the battle panels work out to show: derived roles, transfers (see parity.py for how to run it)."""
from __future__ import annotations

import os
import sys
from collections.abc import Callable
from typing import Any

import battle_data
import parity

## Tries per battle, preview and round.
TRIES = 6


def record_values(both: parity.Both, compiled: dict[str, Any]) -> dict[str, Any]:
   """!Random values for some roles of a record.
   @param both      both sides
   @param compiled  the battle whose record it is
   @return the values by role
   """
   from capsule_studio.core import engine

   random, found = both.random, {}
   stored = [r for r in compiled["layout"]["ids"] if engine.tool("battle_compiler").role_info(compiled["layout"], r)]
   for name in random.sample(stored, min(5, len(stored))):
      top = engine.tool("battle_compiler").role_max_value(compiled["layout"], name)
      found[name] = random.choice([0, 1, top, random.randint(0, top), random.randint(0, top),
                                   random.randrange(1 << 16) if random.random() < 0.1 else top])
   for role in ("stat_genes", "stat_training", "stat_awaken"):
      found.pop(role, None)
      if role in stored:
         most = engine.tool("battle_compiler").role_max_value(compiled["layout"], role)
         found[role] = {stat["name"]: random.randint(0, most) for stat in compiled["stats"] if random.random() < 0.8}
   if random.random() < 0.5:
      found["moves"] = [random.randrange(9) for _ in range(random.randrange(5))]
   if "level" in stored:
      found["level"] = random.randrange(1, 101)
   return found


def compare(both: parity.Both) -> None:
   """!Asks both sides for the same previews.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.structure import record_preview
   from capsule_studio.core.workspace import Workspace

   only = os.environ.get("ONLY", "")
   projects = []
   for path in battle_data.battle_files(both):
      try:
         project = core.BattleProject.open(path, Workspace())
      except DocumentError:
         continue
      compiled = project.compile()[0]
      if compiled is not None:
         projects.append((path, project, compiled))

   def check(name: str, run: Callable[[], Any], **arguments: Any) -> None:
      """!Compares one preview if it is among the wanted ones."""
      if name.startswith(only):
         battle_data.check(both, "battle." + name, run, (DocumentError,), **arguments)

   for path, project, compiled in projects:
      for _ in range(TRIES * both.rounds):
         species = both.random.choice([None, *(s["name"] for s in compiled["species"])])
         values = record_values(both, compiled)

         def derived() -> dict[str, Any]:
            """!The derived roles."""
            text = record_preview.value_text
            return {"roles": record_preview.input_roles(project),
                    "rows": [[r["index"], r["role"], r["state"], text(r["value"]), text(r["rederived"])]
                             for r in record_preview.derived_rows(project, species, values)]}

         check("derived", derived, path=str(path), species=species, values=values)
         sender_path, _sender, sent_from = both.random.choice([(None, project, compiled), *projects])
         sent_species = both.random.choice([None, *(s["name"] for s in sent_from["species"])])
         sent_values = record_values(both, sent_from)

         def transfer() -> dict[str, Any]:
            """!A record sent from one game to another."""
            result = record_preview.transfer_preview(project, sent_species, sent_values, sender_path)
            return {key: result[key] for key in ("record", "received", "flags", "rederived", "bytes")}

         check("transfer", transfer, path=str(path), species=sent_species, values=sent_values,
               sender=None if sender_path is None else str(sender_path))


if __name__ == "__main__":
   sys.exit(parity.main(compare))
