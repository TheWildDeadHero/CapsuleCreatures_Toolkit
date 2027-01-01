"""!Copies of the engine's sample worlds for comparisons that save files."""
from __future__ import annotations

import json
import shutil
import tempfile
from pathlib import Path
from types import TracebackType
from typing import Any


## Folders of the engine a game only reads: they are linked. Everything else is copied, because saving a world also
## changes the files that follow it (a renamed map tag is renamed in the battle data the world names).
ONLY_READ = {"assets", "cmake", "docs", "include", "platform", "src", "submodules", "tools"}


def copy_world(engine: Path, world: Path, target: Path) -> Path:
   """!Copies a sample world's folder to where it has the same neighbors, so the relative paths of its manifests work
   and no save reaches the engine's own files.
   @param engine  the engine's folder
   @param world   the world file in it
   @param target  a folder to make
   @return the copy's world file
   """
   source, place = engine, target
   for part in world.parent.relative_to(engine).parts:
      place.mkdir(parents=True)
      for beside in source.iterdir():
         if beside.name != part and beside.name != ".git":
            copy_beside(beside, place / beside.name)
      source, place = source / part, place / part
   shutil.copytree(world.parent, place)
   return place / world.name


def copy_beside(source: Path, target: Path) -> None:
   """!Puts a neighbor of a world's folder beside its copy.
   @param source  a file or folder of the engine
   @param target  where it goes
   @return None
   """
   if source.name in ONLY_READ:
      target.symlink_to(source)
   elif source.is_dir():
      shutil.copytree(source, target, ignore=shutil.ignore_patterns("__pycache__"))
   else:
      shutil.copy2(source, target)


class Twins:
   """!Two copies of a sample world: Python edits and saves the first, Jasper the second."""

   def __init__(self, both: Any, world: Path) -> None:
      """!Makes the copies.
      @param both   both sides (parity.Both)
      @param world  the sample's world file
      """
      from capsule_studio.core.world import Project
      ## Both sides.
      self.both = both
      ## The sample.
      self.world = world
      self._folder = tempfile.TemporaryDirectory()
      ## Python's copy and Jasper's.
      self.paths = [copy_world(both.engine, world, Path(self._folder.name) / side) for side in ("python", "jasper")]
      ## Python's copy, open in its editor.
      self.project = Project.open(self.paths[0])

   def __enter__(self) -> Twins:
      return self

   def __exit__(self, kind: type[BaseException] | None, error: BaseException | None,
                trace: TracebackType | None) -> None:
      self._folder.cleanup()

   def check(self, call: str, outcome: list[Any], **given: Any) -> None:
      """!Saves Python's copy, has Jasper do the same to its own, and compares what both say and all files.
      @param call     Jasper's probe; it saves the world
      @param outcome  what Python said
      @param given    the probe's arguments besides the world's path
      """
      self.project.save_all()
      first, second = (p.parent for p in self.paths)
      sides = [f"{self._folder.name}/{side}/" for side in ("python", "jasper")]
      expected = json.loads(json.dumps(outcome).replace(*sides))
      self.both.check(call, lambda: expected, note=str(self.world), path=str(self.paths[1]), **given)
      self.compare_files(first, second, call)
      # The sample game some worlds take their battle data from.
      self.compare_files(*(Path(side) / "samples" for side in sides), call)

   def compare_files(self, first: Path, second: Path, call: str) -> None:
      """!Compares two folders byte for byte.
      @param first   Python's
      @param second  Jasper's
      @param call    the probe that ran, for a mismatch's report
      @return None
      """
      names = sorted({p.relative_to(folder) for folder in (first, second) for p in folder.rglob("*") if p.is_file()})
      for name in names:
         mine, twin = first / name, second / name
         if not mine.exists() or not twin.exists() or twin.read_bytes() != mine.read_bytes():
            self.both.failures.append(f"{self.world}: {name} differs after {call}")
         else:
            self.both.counts["files alike"] = self.both.counts.get("files alike", 0) + 1
