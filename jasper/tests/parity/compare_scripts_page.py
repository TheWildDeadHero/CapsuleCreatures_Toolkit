#!/usr/bin/env python3
"""!Compares ProjectJasper's Scripts page with the Python editor's (editor/capsule_studio/core).

Both get the same sources, the engine's sample scripts: the outline of each, the words completion offers at random
places, and the sources after random renames, declarations and changes of placeholders.

   python3 jasper/tests/parity/compare_scripts_page.py --engine ENGINE --probe BUILD/jasper_probe
"""
from __future__ import annotations

import argparse
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]

## The toolkit's folder with the Python editor (this file is in jasper/tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
## Keys that name other files; the copies the check works on stand alone.
FILE_KEYS = ("assets", "world", "battle", "bestiary", "save_history")
## Placeholders and terms given to manifests, so every sample has some.
MARKUP = {"placeholders": {"hero": {"name": 7}, "coins": {"var": "coins"}, "rival": {"term": "rival"}},
          "terms": {"rival": "Rowan", "creature": {"one": "Creature", "many": "Creatures"}}}
## A script that uses them.
MARKED = '\nscript marked_texts { msgbox "Hi {hero}, {@creature:many} {coins}"; msgbox "{hero} \\"{@rival}\\""; }\n'
## Names renames and declarations ask for: free ones, keywords, wrong ones.
NEW_NAMES = ("fresh", "fresh_2", "script", "9lives", "two words", "", "marked_texts", "Größe", "prompt", "hero")
## Pieces typed at the end of a cut-off source.
TYPED = ("", "", " ", "\n", "if flag(", "call ", "goto ", "route 1 ", "route self { fa", "movement m { face ",
         "msg \"a\" ",
         "warp ", "set_warp dynamic ", "flag seen : ", "var x : u8 ", "map_scripts town { on_frame ", "}", "};", "lo",
         "override apply ", "face ", "mart shop { ", "when ", "set ", "x // y", "/* z")
## A text, or a whole comment.
SKIPPED = re.compile(r'"(?:\\.|[^"\\])*(?:"|$)|//[^\n]*\n|/\*.*?\*/', re.DOTALL)
## Mismatches printed.
MAX_SHOWN = 5
## Characters of an answer printed.
SHOWN_LENGTH = 700


class Editor:
   """!The Python editor's scripts code on copies of the engine's samples."""

   def __init__(self, engine: Path, folder: Path) -> None:
      """!Copies the samples.
      @param engine  the engine checkout
      @param folder  an empty folder for the copies
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      from capsule_studio.core import placeholders, script_words, scripts
      ## The modules compared with.
      self.scripts, self.words, self.placeholders = scripts, script_words, placeholders
      ## The engine checkout.
      self.engine = engine
      ## The copies' manifests.
      self.games = []
      ## The check of each copy.
      self.checks = {}
      for k, path in enumerate(sorted(engine.glob("**/scripts.json"))):
         manifest = json.loads(path.read_text(encoding="utf-8"))
         if manifest.get("schema") != "capsule.scripts/1" or not manifest.get("sources"):
            continue
         copied = folder / f"game{k}" / "scripts.json"
         copied.parent.mkdir(parents=True)
         for rel in manifest["sources"]:
            text = (path.parent / rel).read_text(encoding="utf-8")
            (copied.parent / rel).parent.mkdir(parents=True, exist_ok=True)
            (copied.parent / rel).write_text(text + (MARKED if rel == manifest["sources"][0] else ""), encoding="utf-8")
         kept = {k: v for k, v in manifest.items() if k not in FILE_KEYS}
         copied.write_text(json.dumps({**kept, **MARKUP}), encoding="utf-8")
         self.games.append(copied)
         self.checks[copied] = scripts.ScriptProject.open(copied).check()

   def request(self, path: Path, call: str, **values: Any) -> JsonDict:
      """!A request to the probe.
      @param path    the manifest
      @param call    what to do
      @param values  its values
      @return the request
      """
      return {"call": "scripts page", "engine": str(self.engine), "path": str(path), "do": call, **values}

   def outline(self, path: Path) -> tuple[JsonDict, Any]:
      """!A sample's outline and summary.
      @param path  its manifest
      @return (request, answer)
      """
      found = self.checks[path]
      listed = [[kind, i["name"], i["file"], i["line"], i["detail"]]
                for kind, items in found.outline.items.items() for i in items]
      return self.request(path, "outline"), [found.summary(), listed]

   def completions(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!The words at a random place.
      @param rng  the random source
      @return (request, answer)
      """
      path = rng.choice(self.games)
      text = rng.choice(list(self.scripts.ScriptProject.open(path).texts.values()))
      text = text[:rng.randrange(len(text) + 1)] + rng.choice(TYPED)
      # The Python editor offers words inside comments too; Jasper doesn't.
      if re.search(r"//|/\*", SKIPPED.sub(" ", text)):
         return self.request(path, "complete", text=text), []
      return self.request(path, "complete", text=text), \
         self.words.completions(text, self.words.check_names(self.checks[path]))

   def change(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A random change: its refusal, or the manifest and sources after it.
      @param rng  the random source
      @return (request, answer)
      """
      path = rng.choice(self.games)
      project = self.scripts.ScriptProject.open(path)
      new = rng.choice(NEW_NAMES)
      declared = [i["name"] for items in self.checks[path].outline.items.values() for i in items]
      call = rng.choice(("rename", "rename", "declare", "rename placeholder", "remove placeholder", "move placeholder",
                         "term", "remove term"))
      old = rng.choice(declared + ["missing"]) if call == "rename" else rng.choice(("rival", "hero", "coins",
                                                                                    "creature"))
      lifetime = rng.choice(self.scripts.lifetimes())
      source, step = rng.choice(project.sources), rng.choice((-1, 1))
      try:
         if call == "rename":
            project.rename(old, new)
         elif call == "declare":
            project.declare(source, "var", new, lifetime, "u16", 1, 9)
         else:
            with self.placeholders.edit(project, call):
               if call == "rename placeholder":
                  self.placeholders.rename_placeholder(project, old, new)
               elif call == "remove placeholder":
                  self.placeholders.remove_placeholder(project, old)
               elif call == "move placeholder":
                  self.placeholders.move_placeholder(project, old, step)
               elif call == "term":
                  self.placeholders.set_term(project, new or old, old, new or None)
               else:
                  self.placeholders.remove_term(project, old)
         answer = [json.dumps(project.manifest, indent=2), [project.texts[s] for s in project.sources]]
      except Exception as error:   # every refusal, whatever its class
         answer = {"error": str(error)}
      return self.request(path, call, old=old, new=new, lifetime=lifetime, source=source, step=step), answer


def without_reason(answer: Any) -> Any:
   """!Cuts what a name may hold off a refusal; the Python editor doesn't say it for renames.
   @param answer  an answer
   @return the answer without it
   """
   if isinstance(answer, dict) and "is not a valid name (" in answer.get("error", ""):
      return {"error": answer["error"].split(" (letters")[0]}
   return answer


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Jasper's Scripts page with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=300)
   parser.add_argument("--seed", type=int, default=1)
   options = parser.parse_args()
   rng = random.Random(options.seed)
   with tempfile.TemporaryDirectory() as folder:
      editor = Editor(options.engine.resolve(), Path(folder))
      asked = [editor.outline(path) for path in editor.games]
      asked += [editor.completions(rng) for _ in range(options.rounds)]
      asked += [editor.change(rng) for _ in range(options.rounds)]
      lines = "".join(json.dumps(request, ensure_ascii=False) + "\n" for request, _answer in asked)
      done = subprocess.run([str(options.probe.resolve())], input=lines, capture_output=True, text=True,
                            encoding="utf-8", check=False)
   # The probe puts what worked under "ok"
   answers = [found.get("ok", found) for found in map(json.loads, filter(None, done.stdout.split("\n")))]
   if len(answers) != len(asked):
      print(f"the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}")
      return 1
   bad = [(q, a, b) for (q, a), b in zip(asked, answers) if without_reason(a) != without_reason(b)]
   refused = sum(1 for _q, a in asked if isinstance(a, dict))
   print(f"{len(asked)} asked, {refused} refused, {len(bad)} mismatches")
   for q, a, b in bad[:MAX_SHOWN]:
      start = max(0, next((i for i, (x, y) in enumerate(zip(str(a), str(b))) if x != y), 0) - 60)
      about = {k: str(v)[-80:] for k, v in q.items() if k not in ("call", "engine")}
      end = start + SHOWN_LENGTH
      print(f"   {about}\n   python:    {str(a)[start:end]}\n   jasper:    {str(b)[start:end]}")
   return 1 if bad else 0


if __name__ == "__main__":
   sys.exit(main())
