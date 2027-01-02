"""!Compares whole compiles of samples and of damaged copies."""
from __future__ import annotations

import copy
import json
import random
import re
from pathlib import Path
from typing import Any

from . import damage, probe, values

SCHEMA = "capsule.battle/1"
## Requests the port's program answers in one run.
BATCH = 60
MOST_CHANGES = 3


class Compiling:
   """!The engine's compiler and the port's on the same manifests."""

   def __init__(self, engine: Path, program: Path) -> None:
      """!Finds the samples.
      @param engine   the engine checkout
      @param program  the port's development program
      """
      import battle_compiler
      import text_encoder
      self.compiler, self.program = battle_compiler, program
      self.page = str(text_encoder.DEFAULT_PATH)
      self.samples = [p for p in sorted(engine.rglob("*.json")) if self.is_battle(p)]
      self.crashes: dict[str, int] = {}
      self.refused = 0

   @staticmethod
   def is_battle(path: Path) -> bool:
      """!Whether a file is a battle manifest that compiles or not, but is one.
      @param path  the file
      @return True when it is
      """
      try:
         data = json.loads(path.read_text(encoding="utf-8"))
      except (OSError, ValueError):
         return False
      return isinstance(data, dict) and data.get("schema") == SCHEMA

   def documents(self, path: Path) -> dict[Path, Any]:
      """!A sample's files.
      @param path  its battle manifest
      @return the manifests and effect files by full path
      """
      found = {path.resolve(): json.loads(path.read_text(encoding="utf-8"))}
      data = found[path.resolve()]
      for name in [data.get("structure"), data.get("ruleset")]:
         other = (path.parent / name).resolve()
         found[other] = json.loads(other.read_text(encoding="utf-8"))
      for name in data.get("effects", []):
         other = (path.parent / name).resolve()
         found[other] = other.read_text(encoding="utf-8")
      return found

   def damaged(self, rng: random.Random, path: Path) -> dict[Path, Any]:
      """!A sample's files with some of them changed.
      @param rng   the source of randomness
      @param path  its battle manifest
      @return the changed files
      """
      files = self.documents(path)
      for _ in range(rng.randint(1, MOST_CHANGES)):
         name = rng.choice(list(files))
         if isinstance(files[name], str):
            files[name] = damage.damage_code(rng, files[name])
         else:
            key = rng.choice([k for k in files[name] if isinstance(files[name][k], (dict, list)) and files[name][k]])
            damage.damage(rng, files[name][key] if rng.randrange(8) else files[name])
      return files

   def compiled(self, path: Path, files: dict[Path, Any]) -> tuple[str, Any]:
      """!The engine's answer.
      @param path   the battle manifest
      @param files  open files
      @return ("ok", values), ("error", words) or ("crash", words)
      """
      try:
         return "ok", values.battle(self.compiler.compile_battle(path, sources=copy.deepcopy(files)))
      except self.compiler.ManifestError as e:
         return "error", str(e)
      except Exception as e:   # noqa: BLE001 - the engine's compiler stops at some damage
         return "crash", f"{type(e).__name__}: {e}"

   def run(self, rng: random.Random, count: int) -> list[str]:
      """!Compares every sample and then damaged ones.
      @param rng    the source of randomness
      @param count  how many damaged ones
      @return what differs
      """
      cases = [(p, {}) for p in self.samples]
      cases += [(p, self.damaged(rng, p)) for p in rng.choices(self.samples, k=count)]
      wrong: list[str] = []
      for i in range(0, len(cases), BATCH):
         batch = cases[i:i + BATCH]
         answers = probe.ask(self.program, [
            {"call": "battle", "path": str(p), "page": self.page, "documents": {str(k): v for k, v in files.items()}}
            for p, files in batch])
         for (path, files), answer in zip(batch, answers, strict=True):
            wrong += [f"{path.parent.name}: {line}" for line in self.compare(path, files, answer)]
      return wrong

   def compare(self, path: Path, files: dict[Path, Any], answer: dict[str, Any]) -> list[str]:
      """!Compares one answer.
      @param path    the battle manifest
      @param files   open files
      @param answer  the port's answer
      @return what differs
      """
      kind, value = self.compiled(path, files)
      if kind == "crash":
         word = value.split(":")[0]
         self.crashes[word] = self.crashes.get(word, 0) + 1
         return [] if "error" in answer else [f"the engine stops ({value[:200]}), the port accepts"]
      if kind == "error":
         self.refused += 1
         said = answer.get("error")
         value = re.sub(r"(?<=, )(True|False)(?=\])", lambda m: str(int(m[0] == "True")),
                        value)   # the port has numbers
         return [] if said == value else [f"\n   Python: {value[:600]}\n   Swift:  {str(said)[:600]}"]
      if "error" in answer:
         return [f"only the port refuses: {answer['error'][:600]}"]
      return list(values.differences(value, values.ported(answer["ok"])))[:4]
