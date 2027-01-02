"""!Templates, new games and copies of samples, with made-up manifests and with the engine's own."""
from __future__ import annotations

import json
import random
import re
from pathlib import Path
from typing import Any

from .case import HERE, Case, JsonDict, dumped, spoiled

## Names a new game may be given.
NAMES = (None, "Test", "My Game 2", "Größe", "___", "a.b-c", "A very long name of a game, longer than a title", "")
## Files a made-up template may give, with what is in them.
FILES = {"battle.json": {"schema": "capsule.battle/1", "id": "b", "name": "B", "editor": 3},
         "assets.json": {"schema": "capsule.assets/1", "name": "x", "assets": []},
         "sub/other.json": {"schema": "capsule.assets/1", "name": "y", "assets": [], "editor": {"a": 1}},
         "plain.json": [1, 2], "notes.txt": "a note\n", "broken.json": "{"}
## Parts of a template.
PARTS = ("structure", "logic", "content")
## Texts in a made-up sample's manifests: paths that stay, that lead into the shared folder, and that lead out.
PATHS = ("data/world.json", "../shared/battle.json", "../../shared/battle.json", "../shared/sub/other.json", "a:b",
         "../reference/project.json", "x/../y", "text", "/nowhere")
## Lines of its sources.
LINES = ('#include "map.h"', '#include "../../outside.h"', '  # include "../data/x.h"', "#include <vector>", "int a;")


## The words for JSON that can't be read, which differ.
BROKEN = re.compile(r"(Expecting|not valid JSON)[^)]*\)")
## The words for a file that is no text.
UNREADABLE = re.compile(r"cannot read \([^)]*\)")


def seen(answer: Any) -> Any:
   """!An answer without the words for broken files.
   @param answer  the answer
   @return what is compared
   """
   return json.loads(UNREADABLE.sub("cannot read", BROKEN.sub("broken", json.dumps(answer))))


def _content(value: Any) -> str:
   """!A file's text.
   @param value  its text, or its JSON value
   @return the text
   """
   return value if isinstance(value, str) else dumped(value)


def _template(rng: random.Random, folder: str) -> dict[str, Any]:
   """!A made-up template.
   @param rng     the random source
   @param folder  its folder
   @return its files
   """
   chosen = rng.sample(sorted(FILES), rng.randint(1, len(FILES)))
   parts: dict[str, list[str]] = {}
   for name in chosen:
      parts.setdefault(rng.choice(PARTS), []).append(name)
   manifest: Any = {"schema": "capsule.template/1", "id": rng.choice(("start", "a-b_2", "Bad", "x")), "name": " Start ",
                    "description": "What it is", "version": rng.randint(1, 3), "parts": parts}
   if rng.random() < 0.4:
      manifest = spoiled(rng, manifest)
   return {f"{folder}/template.json": dumped(manifest), **{f"{folder}/{n}": _content(FILES[n]) for n in chosen
                                                           if rng.random() < 0.97}}


def _strings(rng: random.Random) -> Any:
   """!A manifest with paths in it.
   @param rng  the random source
   @return it
   """
   return {"a": rng.choice(PATHS), "list": [rng.choice(PATHS), {"b": rng.choice(PATHS)}], "n": 1}


def _sample(rng: random.Random) -> dict[str, Any]:
   """!A made-up sample beside a shared folder.
   @param rng  the random source
   @return their files
   """
   files = _template(rng, "apps/shared")
   manifest: Any = {"schema": "capsule.sample/1", "id": rng.choice(("game", "game", "game", "other")), "name": "Sample",
                    "description": "Shows things", "version": 1}
   if rng.random() < 0.7:
      manifest["shared"] = [{"from": "../shared", "to": rng.choice(("data/shared", "shared", "reference", "../x"))}]
   if rng.random() < 0.3:
      manifest = spoiled(rng, manifest)
   project = {"schema": "capsule.project/1", "name": "sample", **_strings(rng)}
   if rng.random() < 0.5:
      project["rom"] = {"title": "OLD", "code": "ABCD", "maker": "01"}
   if rng.random() < 0.3:
      project["libraries"] = rng.choice((["test_kit"], ["battle_kit", "odd"], "test_kit", []))
   files["apps/game/sample.json"] = dumped(manifest)
   files["apps/game/reference/project.json"] = dumped(project)
   files["apps/game/data/map.json"] = dumped(_strings(rng))
   files["apps/game/src/game.cpp"] = "\n".join(rng.choices(LINES, k=3))
   files["apps/game/build/x.txt"] = "left out"
   return files


def cases(rng: random.Random, count: int, engine: Path) -> list[Case]:
   """!The cases.
   @param rng     the random source
   @param count   how many
   @param engine  the engine's folder
   @return them
   """
   from capsule_studio.core import samples, templates

   def template(folder: Path, parts: Any, is_applied: bool) -> Any:
      """!Reads a template, and copies it when asked to."""
      t = templates.load(folder / "template", templates.ENGINE)
      if is_applied:
         return [str(p) for p in templates.apply(t, folder / "game", parts)]
      return [t.id, t.name, t.description, t.version, t.label(), t.files()]

   def new_game(folder: Path, values: JsonDict) -> Any:
      """!Makes a game from a made-up template or one of the toolkit's."""
      t = templates.load(folder / "template",
                         templates.ENGINE) if "template" in values else templates.find(values["id"])
      return str(templates.new_game(folder / "game", t, values["name"]))

   def sample(folder: Path, name: Any) -> Any:
      """!Copies a sample."""
      s = samples.load(folder / "apps/game")
      return [s.label(), s.description, str(samples.copy(s, folder / "game", name))]

   real = sorted(p.parent for p in (engine / "apps").glob("*/sample.json"))
   made = []
   for k in range(count):
      way, name = rng.random(), rng.choice(NAMES)
      taken: dict[str, Any] = {"game/old.txt": "x"} if rng.random() < 0.05 else {}
      if way < 0.35:
         values: JsonDict = {"template": HERE + "template"}
         parts = rng.choice((None, ["logic"], ["content", "structure"], ["odd"]))
         is_applied = rng.random() < 0.6
         if is_applied:
            values.update(target=HERE + "game", parts=parts)
            taken.update({f"game/{n}": "x" for n in FILES if rng.random() < 0.03})
         made.append(Case("template", values, lambda f, p=parts, a=is_applied: template(f, p, a),
                          _template(rng, "template") | taken, seen))
      elif way < 0.6:
         values = {"target": HERE + "game", "name": name}
         files = dict(taken)
         if rng.random() < 0.6:
            values["template"] = HERE + "template"
            files |= _template(rng, "template")
         else:
            values["id"] = rng.choice(("blank", "starter"))
         made.append(Case("new game", values, lambda f, v=values: new_game(f, v), files, seen))
      elif way < 0.9 or not real:
         values = {"sample": HERE + "apps/game", "target": HERE + "game", "name": name}
         made.append(Case("sample", values, lambda f, n=name: sample(f, n), _sample(rng) | taken, seen))
      else:
         app = real[k % len(real)]

         def copied(folder: Path, app: Path = app, name: Any = name) -> Any:
            """!Copies one of the engine's samples."""
            s = samples.load(app)
            return [s.label(), s.description, str(samples.copy(s, folder / "game", name))]
         made.append(Case("sample", {"sample": str(app), "target": HERE + "game", "name": name}, copied, dict(taken)))
   return made
