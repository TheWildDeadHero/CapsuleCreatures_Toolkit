#!/usr/bin/env python3
"""!Compares what the Scripts page does (outline, declaring, renaming, settings, completion) with core/scripts.py and
core/script_words.py (see parity.py for how to run it).
"""
from __future__ import annotations

import json
import re
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## The engine's sample games whose scripts are edited.
GAMES = "samples/*/data/**/scripts.json"
## Edited copies per round and game.
RUNS = 25
## Edits of one run.
STEPS = 5
## Completions per round and source.
COMPLETIONS = 120
## Names tried for new declarations.
NAMES = ("fresh", "brand_new", "9lives", "if", "with space", "", "_x", "caf\u00e9", "flag")
## Settings tried, with their values.
SETTINGS: dict[str, tuple[Any, ...]] = {
   "game": ("base", "other", None), "games": (["base", "other"], [], "base", None), "stack_depth": (0, 1, 7, 33, None),
   "assets": (None, "nothing.json"), "world": (None, "nothing.json"), "object_base": (0, 1, 2, True, None),
   "warn_unused": (True, False, 1, None), "glitches": ({}, {"a": True}, {"a": 1}, [], None),
   "vm": ({}, {"vars": "wrap"}, {"vars": "x"}, {"y": "wrap"}, [], None), "nothing": (1,)}
## The engine's notes on when a step was added, which Jade leaves out.
MILESTONE = re.compile(r"\b[A-Z]\d+: ")


def run(project: Any, step: list[Any]) -> Any:
   """!Runs one edit on the Python side.
   @param project  the ScriptProject
   @param step     the edit
   @return its answer
   """
   from capsule_studio.core import scripts
   kind, *rest = step
   try:
      if kind == "declare_flag":
         return project.declare(rest[0], "flag", rest[1], rest[2])
      if kind == "declare_var":
         lo, hi = rest[4] or (None, None)
         return project.declare(rest[0], "var", rest[1], rest[2], rest[3], lo, hi)
      if kind == "rename":
         return project.rename(rest[0], rest[1])
      if kind == "rename_in":
         return project.rename_statement_name(rest[0], rest[1].split(), rest[3], rest[4], None, rest[2] or None)
      if kind == "text":
         project.set_text(rest[0], rest[1])
      elif kind == "set":
         project.set_setting(rest[0], rest[1])
      elif kind == "add":
         project.add_source(rest[0])
      else:
         project.remove_source(rest[0])
   except scripts.ScriptsError as e:
      return f"error: {e}"
   return None


def edited(path: Path, steps: list[Any]) -> dict[str, Any]:
   """!What edits leave, as the probe gives it.
   @param path   the scripts manifest
   @param steps  the edits
   @return answers, texts, manifest and outline
   """
   from capsule_studio.core import scripts
   project = scripts.ScriptProject.open(path)
   answers = [run(project, step) for step in steps]
   check = project.check()
   return {"answers": answers, "texts": {name: project.texts.get(name, "") for name in project.sources},
           "manifest": project.manifest, "summary": check.summary(),
           "names": [[kind, i["name"], i["file"], i["line"], i["detail"]] for kind in scripts.OUTLINE_KINDS
                     for i in check.outline.items[kind]], "overrides": check.override_sets}


def random_step(both: parity.Both, names: list[str], texts: dict[str, str]) -> list[Any]:
   """!An edit.
   @param both   the random numbers
   @param names  names the scripts declare
   @param texts  the sources
   @return the edit
   """
   pick = both.random.choice
   source = pick([*texts, "nothing.cscript"])
   lifetime = pick(["permanent", "daily", "area", "map", "session", "never"])
   kind = pick(["declare_flag", "declare_var", "rename", "rename", "rename", "rename_in", "text", "set", "add",
                "remove"])
   if kind == "declare_flag":
      return [kind, source, pick([*NAMES, pick(names)]), lifetime]
   if kind == "declare_var":
      return [kind, source, pick([*NAMES, pick(names)]), lifetime, pick(["u8", "u16", "u32", "u64"]),
              pick([None, [0, 9], [3, 2]])]
   if kind == "rename":
      return [kind, pick([*names, "missing"]), pick([*NAMES, *names[:3]])]
   if kind == "rename_in":
      return [kind, pick(["msgbox", "call", "set"]), "npc flag other var", pick(["", "nowait", "="]), pick(names),
              "renamed"]
   if kind == "text":
      text = texts.get(source, "")
      at = both.random.randrange(len(text) + 1)
      return [kind, source, text[:at] + pick([";", "{", "x", '"', "\n"]) + text[at:]]
   if kind == "set":
      key = pick(list(SETTINGS))
      return [kind, key, pick(SETTINGS[key])]
   return [kind, pick([source, "new.cscript", "sub/more.cscript", "other.txt"])]


def compare(both: parity.Both) -> None:
   """!Runs the comparison.
   @param both  both sides
   """
   from capsule_studio.core import script_words, scripts
   words = script_words
   both.check("scripts.words", lambda: {"keywords": words.keyword_words(), "templates": words.STATEMENT_TEMPLATES})
   for word in [*words.route_steps().words(), "nothing"]:
      both.check("scripts.help", lambda w=word: MILESTONE.sub("", words.word_help("script a { route 1 { ", w) or "")
                 or None, before="script a { route 1 { ", word=word)
   games = sorted(both.engine.glob("**/data/**/scripts.json"))
   for path in games:
      game = json.loads(path.read_text(encoding="utf-8"))
      if game.get("schema") != "capsule.scripts/1":
         continue
      both.check("scripts.project", lambda p=path: edited(p, []), path=str(path), steps=[], note=str(path))
      project = scripts.ScriptProject.open(path)
      check = project.check()
      declared = script_words.check_names(check)
      names = [n for kind in scripts.OUTLINE_KINDS for n in check.outline.names(kind)] or ["nothing"]
      for _ in range(both.rounds):
         for text in project.texts.values():
            for _ in range(COMPLETIONS // len(project.texts) + 1):
               cut = text[:both.random.randrange(len(text) + 1)]
               both.check("scripts.complete", lambda c=cut: script_words.completions(c, declared), text=cut,
                          names=declared)
         if len(project.texts) > 0:
            for _ in range(RUNS):
               steps = [random_step(both, names, project.texts) for _ in range(both.random.randint(1, STEPS))]
               with tempfile.TemporaryDirectory() as folder:
                  # The game's other files stay where they are; only the battle data's follower would write to them.
                  copy = Path(folder) / path.name
                  manifest = dict(game)
                  for key in ("assets", "world", "battle", "bestiary"):
                     if isinstance(manifest.get(key), str):
                        manifest[key] = str((path.parent / manifest[key]).resolve())
                  manifest.pop("battle", None)
                  copy.write_text(json.dumps(manifest), encoding="utf-8")
                  for name in project.texts:
                     (copy.parent / name).parent.mkdir(parents=True, exist_ok=True)
                     shutil.copy(path.parent / name, copy.parent / name)
                  both.check("scripts.project", lambda c=copy, s=steps: edited(c, s), path=str(copy), steps=steps)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
