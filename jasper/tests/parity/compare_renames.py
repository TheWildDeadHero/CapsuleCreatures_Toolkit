#!/usr/bin/env python3
"""!Compares renames across the files of a game: a name of the scripts that battle data uses, and names of the battle
data that scripts, the bestiary and bench scenarios use. Python saves after each one; Jasper keeps the documents open
and saves once. Undone, no file differs from the game's (see parity.py for how to run it)."""
from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import battle_steps
import parity

## A parsed JSON object.
JsonDict = dict[str, Any]
## Games renamed in per round.
GAMES = 12
## Renames in one game.
RENAMES = 6
## The steps of the battle data whose result both editors give in the same way.
BATTLE_STEPS = ["battle.rename_entry", "field_effects.rename_effect", "step_effects.rename_effect",
                "field_actions.rename_action", "combination.rename_method", "nursery.rename_nursery", "calls.rename",
                "conditions.rename_record", "stats.rename_stat", "stages.rename_stage", "record.rename_role",
                "resources.rename_resource", "field_effects.remove_effect", "field_actions.remove_action",
                "combination.remove_method", "nursery.remove_nursery", "calls.remove", "step_effects.remove_effect"]
## Those that give the places changed.
WITH_PLACES = {"field_effects.rename_effect", "step_effects.rename_effect", "field_actions.rename_action",
               "combination.rename_method", "nursery.rename_nursery", "calls.rename"}


def add_bestiary(game: Path, battle: Path) -> None:
   """!Gives a game a bestiary that names species and moves of its battle data.
   @param game    the project manifest
   @param battle  the battle manifest
   @return None
   """
   data = json.loads(battle.read_text(encoding="utf-8"))
   species, moves = ([entry["name"] for entry in data[key]] for key in ("species", "moves"))
   made = {
      "schema": "capsule.bestiary/1", "entries": [{"key": f"e{i}", "species": name} for i, name in enumerate(species)],
      "parameters": [{"name": "partner", "kind": "species", "default": species[0]},
                     {"name": "friends", "kind": "list", "of": "species", "default": []}],
      "functions": [{"kind": "research",
                     "tasks": [{"name": f"use {name}", "counter": "used", "move": name} for name in moves]}],
      "values": {f"e{i}": {"partner": name, "friends": species[:2]} for i, name in enumerate(species)}}
   from capsule_studio.core.document import Document
   Document(made, path=battle.parent / "bestiary.json", schema=made["schema"]).save()   # as the editor writes it
   project = json.loads(game.read_text(encoding="utf-8"))
   project["bestiary"] = (battle.parent / "bestiary.json").relative_to(game.parent.parent).as_posix()
   game.write_text(json.dumps(project, indent=2) + "\n", encoding="utf-8")


def files_of(folder: Path) -> dict[str, bytes]:
   """!Every file of a folder.
   @param folder  the folder
   @return what each holds
   """
   return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()}


def rename(scripts: Path, battle: Path, step: list[Any]) -> Any:
   """!Renames on the Python side and saves.
   @param scripts  the scripts manifest
   @param battle   the battle manifest
   @param step     the rename
   @return its answer
   """
   from capsule_studio.core import scripts as script_core
   from capsule_studio.core.battle import BattleProject
   from capsule_studio.core.document import DocumentError
   try:
      if step[0] == "scripts.rename":
         edited = script_core.ScriptProject.open(scripts)
         count = edited.rename(*step[1:])
         edited.save()
         return count
      project = BattleProject.open(battle)
      with project.battle.edit(step[0]):
         result = battle_steps.function_of(step[0])(project, *step[1:])
      project.save_all()
   except (DocumentError, script_core.ScriptsError) as e:
      return {"refused": str(e)}
   if step[0] in WITH_PLACES:
      return [place if place.startswith(("scripts: ", "structure: ")) or step[0] != "field_actions.rename_action"
              else f"scripts: {place}" for place in result]
   return result if step[0] == "battle.rename_entry" else None


def random_step(both: parity.Both, scripts: Path, battle: Path) -> list[Any]:
   """!A rename of something the game has.
   @param both     both sides
   @param scripts  the scripts manifest
   @param battle   the battle manifest
   @return the step
   """
   from capsule_studio.core import battle as core
   from capsule_studio.core import scripts as script_core
   pick = both.random.choice
   if both.random.random() < .4:
      outline = script_core.ScriptProject.open(scripts).check().outline
      names = [i["name"] for kind in ("script", "flag", "var", "script") for i in outline.items[kind]]
      return ["scripts.rename", pick([*names, "missing"]), pick(["fresh", "brand_new", "third_one", pick(names)])]
   project = core.BattleProject.open(battle)
   data = {**core.merged(project.battle), "ruleset points": list(project.ruleset.data.get("points") or {})}
   if both.random.random() < .5:
      kind = pick(["species", "moves", "species", "moves", "items", "parties", "passives"])
      return ["battle.rename_entry", kind, pick(data[kind])["name"],
              pick(["Zeta", "Omega Two", pick(data[kind])["name"]])]
   return battle_steps.step(both.random, data, BATTLE_STEPS)


def compare(both: parity.Both) -> None:
   """!Runs the comparison.
   @param both  both sides
   @return None
   """
   from capsule_studio.core import project, samples
   for _ in range(GAMES * both.rounds):
      folder = Path(tempfile.mkdtemp())
      games = [folder / side for side in ("python", "jasper", "undone")]
      made = Path(samples.copy(samples.load(both.engine / "apps/sandbox_map"), games[0]))
      files = project.game_files(project.open_project(made))
      add_bestiary(made, files["battle"])
      for game in games[1:]:
         shutil.copytree(games[0], game)
      start = files_of(games[0])
      paths = {key: files[key].resolve().relative_to(games[0].resolve()) for key in ("scripts", "battle")}
      steps: list[Any] = []
      answers: list[Any] = []
      for _ in range(RENAMES):
         given = [games[0] / paths[key] for key in ("scripts", "battle")]
         try:
            step = random_step(both, *given)
            answer = rename(*given, step)
         except (AttributeError, IndexError, KeyError, TypeError):   # an argument the editor's fields never give
            for name, data in files_of(games[0]).items():
               if start[name] != data and not steps:
                  (games[0] / name).write_bytes(start[name])
            continue
         steps.append(step)
         answers.append(answer)
      for game, undo in ((games[1], False), (games[2], True)):
         outcome = json.loads(json.dumps(answers).replace(str(games[0]), str(game)))
         both.check("renames.run", lambda o=outcome: o, note=str(steps), steps=steps, undo=undo,
                    **{key: str(game / path) for key, path in paths.items()})
         expected, given_files = start if undo else files_of(games[0]), files_of(game)
         for name in sorted(expected.keys() | given_files.keys()):
            if expected.get(name) != given_files.get(name):
               both.failures.append(f"{name} differs, undo {undo}, after {steps}")
            else:
               both.counts["files alike"] = both.counts.get("files alike", 0) + 1
      shutil.rmtree(folder)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
