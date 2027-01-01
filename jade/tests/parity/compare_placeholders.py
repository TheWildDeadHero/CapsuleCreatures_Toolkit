#!/usr/bin/env python3
"""!Compares the placeholders and terms of scripts with core/placeholders.py (see parity.py for how to run it)."""
from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## Edited copies per round and game.
RUNS = 60
## Edits of one run.
STEPS = 6
## Names tried.
NAMES = ("player", "berries", "fresh", "Bad Name", "", "a", "x" * 30)
## Values tried for bindings.
VALUES = (1, 7, 24, 25, 0, "", "nothing", "berries", "berry", "species", None, True)


def run(project: Any, step: list[Any]) -> Any:
   """!Runs one edit on the Python side.
   @param project  the ScriptProject
   @param step     the edit
   @return its answer
   """
   from capsule_studio.core import placeholders as model
   from capsule_studio.core.document import DocumentError
   calls = {"markup": model.set_markup, "add": model.add_placeholder, "set": model.set_placeholder,
            "remove": model.remove_placeholder, "move": model.move_placeholder, "rename": model.rename_placeholder,
            "term": model.set_term, "drop_term": model.remove_term}
   try:
      with model.edit(project, step[0]):
         return calls[step[0]](project, *step[1:])
   except DocumentError as e:
      return f"error: {e}"


def edited(path: Path, steps: list[Any]) -> dict[str, Any]:
   """!What edits leave, as the probe gives it.
   @param path   the scripts manifest
   @param steps  the edits
   @return answers, texts, manifest, placeholders and terms
   """
   from capsule_studio.core import placeholders as model
   from capsule_studio.core import scripts
   project = scripts.ScriptProject.open(path)
   answers = [run(project, step) for step in steps]
   return {"answers": answers, "on": model.declared(project), "problem": model.compiled(project)[1],
           "texts": {name: project.texts.get(name, "") for name in project.sources},
           "manifest": [json.dumps(v, ensure_ascii=False) for v in project.manifest.values()],
           "rows": [[r["name"], r["kind"], r["value"], r["extra"], r["cells"], r["uses"]] for r in model.rows(project)],
           "terms": [[t["concept"], t["one"], t["many"], t["bindings"], t["uses"]] for t in model.term_rows(project)]}


def random_step(both: parity.Both, manifest: dict[str, Any]) -> list[Any]:
   """!An edit.
   @param both      the random numbers
   @param manifest  the scripts manifest
   @return the edit
   """
   pick = both.random.choice
   name = pick([*NAMES, *(manifest.get("placeholders") or {})])
   concept = pick(["berry", "fresh", "Bad", "", *(manifest.get("terms") or {})])
   kind = pick(["name", "var", "term", "record", "thing"])
   extra = pick([None, {}, {"form": pick(["one", "many", "few"])}, {"slot": pick([0, 5, 6, -1])}, {"what": 1}])
   return pick([["markup", pick([True, False])], ["add", name, kind, pick(VALUES), extra],
                ["set", name, kind, pick(VALUES), extra], ["remove", name], ["move", name, pick([-1, 1])],
                ["rename", name, pick(NAMES)],
                ["term", concept, pick(["word", "", "a much longer word than fits in 24"]),
                                                pick([None, "", "words"])], ["drop_term", concept]])


def compare(both: parity.Both) -> None:
   """!Runs the comparison.
   @param both  both sides
   """
   for path in sorted(both.engine.glob("**/data/**/scripts.json")):
      game = json.loads(path.read_text(encoding="utf-8"))
      if game.get("schema") != "capsule.scripts/1":
         continue
      both.check("scripts.placeholders", lambda p=path: edited(p, []), path=str(path), steps=[], note=str(path))
      for _ in range(both.rounds * RUNS):
         steps = [random_step(both, game) for _ in range(both.random.randint(1, STEPS))]
         with tempfile.TemporaryDirectory() as folder:
            copy = Path(folder) / path.name
            manifest = dict(game)
            if isinstance(manifest.get("battle"), str):
               manifest["battle"] = str((path.parent / manifest["battle"]).resolve())
            copy.write_text(json.dumps(manifest), encoding="utf-8")
            for name in game["sources"]:
               if (path.parent / name).is_file():
                  (copy.parent / name).parent.mkdir(parents=True, exist_ok=True)
                  shutil.copy(path.parent / name, copy.parent / name)
            both.check("scripts.placeholders", lambda c=copy, s=steps: edited(c, s), path=str(copy), steps=steps)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
