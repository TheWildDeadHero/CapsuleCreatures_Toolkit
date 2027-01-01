#!/usr/bin/env python3
"""!Compares test saves: their edits, checks and images, and the shapes of the scripts' storage (see parity.py for how
to run it)."""
from __future__ import annotations

import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import battle_data
import parity

## Edits per save, and saves per battle and round.
STEPS = 14
SAVES = 4
## Damaged saves per battle and round.
DAMAGED = 6
## How often a step is one that is refused.
WRONG = 0.06
## Lines that change what the scripts store.
ADDED = ("flag added_{0};\n", "var added_{0} : u16;\n", "var added_{0} : u8 0..9;\n", "flag a_{0};\nvar b_{0} : u32;\n",
         "")


def step(both: parity.Both, names: dict[str, list[str]]) -> list[Any]:
   """!A random edit of a test save.
   @param both   both sides
   @param names  the battle's items, species, step effects and nurseries
   @return the edit: its name and what it takes
   """
   random = both.random

   def name(key: str) -> Any:
      """!A name of a list, now and then an unknown one."""
      return "Nothing" if not names[key] or random.random() < WRONG else random.choice(names[key])

   home = name("nurseries") if random.random() < 0.6 else None
   return random.choice([
      ["put", name("items"), random.choice([1, 2, 9, 99, 0])], ["put", name("items"), random.randrange(1, 30)],
      ["take", name("items"), random.choice([1, 2, 5])], ["box", name("species"), random.choice([1, 5, 50, 100, 0])],
      ["box", name("species"), random.randrange(1, 60)], ["unbox", random.randrange(6)],
      ["egg", random.randrange(6), random.choice([None, 0, 10, 255, 70000])],
      ["current", random.choice([0, 1, 2, 90])], ["steps", name("effects"), random.choice([0, 1, 2, 3, 200])],
      ["leave", home, random.randrange(3), name("species"), random.choice([1, 9, 90, 300]),
       random.choice([0, 7, 5000])],
      ["fetch", home, random.randrange(2)],
      ["result", home, name("species") if random.random() < 0.8 else None, random.choice([None, None, 0, 40, 9999999])],
      ["game", random.randrange(5), random.randrange(1, 12), "0a 0B0c"]])


def compare(both: parity.Both) -> None:
   """!Asks both sides for the same test saves.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core import engine, game_block, inventory, save_shapes
   from capsule_studio.core.document import Document, DocumentError
   from capsule_studio.core.structure import nursery, step_effects, storage
   from capsule_studio.core.workspace import Workspace

   random = both.random
   known = (DocumentError, engine.tool("battle_compiler").ManifestError)

   def take(save: Any, doc: Any, given: list[Any]) -> None:
      """!Makes an edit on the Python side."""
      what, *rest = given
      actions = {
         "put": lambda: inventory.put(save, doc, *rest), "take": lambda: inventory.take(save, doc, *rest),
         "box": lambda: storage.put_creature(save, doc, *rest), "unbox": lambda: storage.remove_creature(save, *rest),
         "egg": lambda: nursery.set_boxed_hatch(save, doc, *rest),
         "current": lambda: storage.set_current_box(save, doc, *rest),
         "steps": lambda: step_effects.set_counter(save, doc, *rest),
         "leave": lambda: nursery.put_held(save, doc, *rest[1:], rest[0]),
         "fetch": lambda: nursery.take_held(save, rest[1], False, doc, rest[0]),
         "result": lambda: nursery.set_result(save, doc, rest[1], rest[2], name=rest[0]),
         "game": lambda: game_block.set_game(save, rest[0], rest[1], bytes.fromhex(rest[2]))}
      actions[what]()

   def edits(project: Any, start: dict[str, Any], given: list[list[Any]]) -> dict[str, Any]:
      """!Makes edits; what each of them refused, and the save."""
      save, results = Document(start, Path("/tmp/save.json"), inventory.TESTSAVE_SCHEMA), []
      for one in given:
         try:
            with save.edit("Step"):
               take(save, project.battle, one)
            results.append(None)
         except DocumentError as e:
            results.append(str(e))
      return {"results": results, "save": parity.json.dumps(save.data, ensure_ascii=False)}

   for path in battle_data.battle_files(both):
      project = core.BattleProject.open(path, Workspace())
      where = str(path)
      compiled = project.compile()[0]
      battle_data.check(both, "save.report", lambda: list(storage.save_report(project)), known, engine=str(both.engine),
                        path=where)
      if compiled is None:
         continue
      doc = project.battle
      names = {"items": compiled["names"]["items"], "species": [one["name"] for one in compiled["species"]],
               "effects": step_effects.effect_names(doc), "nurseries": nursery.nursery_names(doc)}
      for _ in range(SAVES * both.rounds):
         given = [step(both, names) for _ in range(STEPS)]
         start = {"schema": inventory.TESTSAVE_SCHEMA, "pockets": {}}
         made = edits(project, parity.json.loads(parity.json.dumps(start)), given)
         battle_data.check(both, "save.steps", lambda: made, known, engine=str(both.engine), path=where, save=start,
                           steps=given)
         data = parity.json.loads(made["save"])
         if len(names["nurseries"]) > 1:
            data.pop("game", None)   # Python's image then says the nurseries' records are in the form for one nursery
         battle_data.check(both, "save.image", lambda: inventory.image_of(
            Document(data, Path("/tmp/save.json"),
                     inventory.TESTSAVE_SCHEMA), project).hex(), known, engine=str(both.engine), path=where,
                           save=data)
         for _ in range(DAMAGED // SAVES + 1):
            broken = both.damage(parity.json.loads(made["save"]))
            broken["schema"] = inventory.TESTSAVE_SCHEMA
            if "true" not in parity.json.dumps(broken):   # Python takes true as the number 1
               battle_data.check(both, "save.problems", lambda: inventory.check(
                  Document(broken, Path("/tmp/save.json"),
                           inventory.TESTSAVE_SCHEMA), doc), known, engine=str(both.engine), path=where,
                                 save=broken)
   shapes(both, save_shapes, known)


def shapes(both: parity.Both, save_shapes: Any, known: tuple[type[Exception], ...]) -> None:
   """!Compares the shapes of every sample's scripts, also after their storage changed and was recorded.
   @param both         both sides
   @param save_shapes  the Python side
   @param known        the tools' own errors
   @return None
   """
   roots = [both.engine / "samples", both.engine / "apps", both.engine / "tests" / "data"]
   for source in sorted({p.parent for root in roots for p in root.rglob("scripts.json")}):
      where = str(source / "scripts.json")
      battle_data.check(both, "save.shapes", lambda: save_shapes.lines(where), known, engine=str(both.engine),
                        path=where)
      with tempfile.TemporaryDirectory() as folder:
         copies = [Path(folder) / side for side in ("python", "jade")]
         for copy in copies:
            shutil.copytree(source, copy)
         for beside in source.parent.glob("*.json"):
            shutil.copy(beside, folder)
         for _ in range(2 * both.rounds):
            data = parity.json.loads((copies[0] / "scripts.json").read_text(encoding="utf-8"))
            first = data["sources"][0] if data.get("sources") else None
            text = (copies[0] / first).read_text(encoding="utf-8") if first else ""
            number = both.random.randrange(10 ** 6)
            text = both.random.choice(ADDED).format(number) + both.random.choice([text,
                                                                                  text.replace("flag ", "// flag ", 1),
                                                                                 text.replace("var ", "// var ", 1)])
            for copy in copies if first else []:
               (copy / first).write_text(text, encoding="utf-8")
            battle_data.check(both, "save.record", lambda: save_shapes.record(copies[0] / "scripts.json"), (),
                              engine=str(both.engine),
                              path=str(copies[1] / "scripts.json"))
            battle_data.check(both, "save.shapes", lambda: save_shapes.lines(copies[0] / "scripts.json"), (),
                              engine=str(both.engine),
                              path=str(copies[1] / "scripts.json"))
         texts = [sorted((p.name, p.read_text(encoding="utf-8")) for p in copy.glob("*history*.json"))
                  for copy in copies]
         if texts[0] != texts[1]:
            both.failures.append(f"history files of {source} differ")


if __name__ == "__main__":
   sys.exit(parity.main(compare))
