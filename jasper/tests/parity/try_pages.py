#!/usr/bin/env python3
"""!Uses pages of the Studio at random on copies of real games: no click may end the program or raise an error."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

## The keys of the project manifest that name the pages' files, where they are not the page's id.
FILE_KEYS = {"world": "maps"}


def games_of(engine: Path) -> list[Path]:
   """!The project manifests of the engine's own games."""
   return sorted(engine.glob("apps/*/project.json")) + sorted(engine.glob("apps/*/reference/project.json"))


def run(probe: Path, engine: Path, project: Path, page: str, tab: str, seed: int, steps: int) -> str:
   """!One walk through a copy of a game; gives what went wrong, or an empty text."""
   with tempfile.TemporaryDirectory() as folder:
      game = project.parent if project.parent.name != "reference" else project.parent.parent
      copy = Path(folder) / "apps" / game.name
      shutil.copytree(game, copy)

      # A game may use files of the samples and tests beside it.
      for shared in ("samples", "tests/data"):
         if shared + "/" in project.read_text(encoding="utf-8"):
            shutil.copytree(engine / shared, Path(folder) / shared)

      file = copy / project.relative_to(game)
      request = {"call": "page.use", "file": str(file), "engine": str(engine), "page": page, "tab": tab,
                 "seed": seed, "steps": steps}
      done = subprocess.run([probe], input=json.dumps(request) + "\n", capture_output=True, text=True, cwd=folder,
                            check=False)

      if done.returncode != 0:
         return f"ended with {done.returncode}: {done.stderr[-2000:]}"

      answer = json.loads(done.stdout)

      if "ok" in answer and os.environ.get("VERBOSE"):
         print(project.parent.parent.name, seed, answer["ok"])
      return str(answer.get("error", ""))


def main() -> int:
   """!Runs every page and seed asked for."""
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--page", default="assets")
   parser.add_argument("--tab", default="", help="stay on this tab")
   parser.add_argument("--seeds", type=int, default=5)
   parser.add_argument("--first", type=int, default=1)
   parser.add_argument("--steps", type=int, default=300)
   parser.add_argument("--game", default="", help="a part of the game's path")
   options = parser.parse_args()
   bad = 0
   walks = 0

   for project in games_of(options.engine.resolve()):
      key = FILE_KEYS.get(options.page, options.page)

      if options.game not in str(project) or f'"{key}"' not in project.read_text(encoding="utf-8"):
         continue

      for seed in range(options.first, options.first + options.seeds):
         walks += 1
         said = run(options.probe.resolve(), options.engine.resolve(), project, options.page, options.tab, seed,
                    options.steps)

         if said:
            bad += 1
            print(f"{project.parent.parent.name} seed {seed}: {said[:600]}")

   print(f"{walks} walks, {bad} with problems")
   return 1 if bad else 0


if __name__ == "__main__":
   sys.exit(main())
