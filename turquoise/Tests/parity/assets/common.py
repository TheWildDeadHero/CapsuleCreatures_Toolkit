"""!What the comparisons of the Assets page share: the Python editor, the samples, and random damage."""
from __future__ import annotations

import copy
import json
import os
import random
import shutil
import sys
from collections.abc import Callable, Iterable, Iterator
from pathlib import Path
from typing import Any

## A parsed JSON object, and any JSON value.
JsonDict = dict[str, Any]
Json = Any
## A request to the probe with the Python editor's answer.
Case = tuple[JsonDict, Json]
## The toolkit's folder with the Python editor (this file is in turquoise/Tests/parity/assets).
EDITOR = Path(__file__).resolve().parents[4] / "editor"
SCHEMA = "capsule.assets/1"
## The engine's folders with sample manifests.
SAMPLES = ("apps", "samples", "tests/data")
## What damage puts in place of a value.
JUNK: tuple[Json, ...] = (None, True, False, -1, 0, 1, 3, 15, 16, 64, 255, 256, 70001, "", "x", "sprite:X", "#ff0000",
                          "auto", [], [1], {}, {"x": 1})
## The basis and factor of a digest, and the numbers it is counted in.
DIGEST_BASIS, DIGEST_PRIME, DIGEST_MASK = 0xCBF29CE484222325, 0x100000001B3, 0xFFFFFFFFFFFFFFFF
## Errors whose words both editors share; others are Python's own, as those of its JSON reader.
PYTHON_WORDS = ("is not in list", "not in list")
JSON_WORDS = ": Expecting "
WORDED = ("ValueError", "DocumentError", "ManifestError")


class Samples:
   """!The Python editor and two copies of the engine's sample manifests: one it changes, one Turquoise changes.

   @var paths
   The manifests, in Python's copy.
   """

   def __init__(self, engine: Path, folder: Path) -> None:
      """!Copies the samples.
      @param engine  the engine checkout
      @param folder  an empty folder for the copies
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      self.engine, self.theirs, self.ours = engine, folder / "python", folder / "turquoise"
      for name in SAMPLES:
         for root in (self.theirs, self.ours):
            shutil.copytree(engine / name, root / name)
      self.paths = [p for p in sorted(self.theirs.rglob("*.json")) if is_manifest(p)]

   def write(self, name: str, content: Json) -> Path:
      """!Writes a sample file in both copies.
      @param name     its path in the samples' folder
      @param content  its JSON, or its bytes
      @return the file in Python's copy
      """
      data = content if isinstance(content, bytes) else json.dumps(content).encode()
      for root in (self.ours, self.theirs):
         path = root / name
         path.parent.mkdir(parents=True, exist_ok=True)
         path.write_bytes(data)
      return path

   def asked(self, path: Path) -> str:
      """!A file of Python's copy as Turquoise is asked for it.
      @param path  the file
      @return its path in Turquoise's copy
      """
      return str(self.ours / path.relative_to(self.theirs))

   def without_roots(self, value: Json) -> Json:
      """!An answer without the folders of the copies.
      @param value  the answer
      @return a copy
      """
      text = json.dumps(value, ensure_ascii=False)
      return json.loads(text.replace(str(self.theirs), "/samples").replace(str(self.ours), "/samples"))

   def differing_files(self) -> list[str]:
      """!The files that are not byte for byte the same in both copies.
      @return their paths
      """
      names = {p.relative_to(root) for root in (self.theirs, self.ours) for p in root.rglob("*") if p.is_file()}
      return [str(n) for n in sorted(names) if not (self.theirs / n).is_file() or not (self.ours / n).is_file() or
              (self.theirs / n).read_bytes() != (self.ours / n).read_bytes()]


class Session:
   """!Changes of one document, made one after another by both editors."""

   def __init__(self, samples: Samples, path: Path, doc: Any, **more: Json) -> None:
      """!Starts with an opened document.
      @param samples  the samples
      @param path     the document's file
      @param doc      the Document
      @param more     more of the request
      """
      self.samples, self.doc = samples, doc
      self.request: JsonDict = {"call": "asset edits", "path": samples.asked(path), **more, "steps": []}
      self.answers: list[Json] = []

   def edit(self, name: str, run: Callable[[], Json], /, **values: Json) -> Json:
      """!A change.
      @param name    what the probe calls it
      @param run     the Python editor's
      @param values  its values
      @return what it gave
      """
      def change() -> Json:
         with self.doc.edit("change"):
            given = run()
         return given
      return self.ask(name, change, **values)

   def ask(self, name: str, run: Callable[[], Json], /, **values: Json) -> Json:
      """!A question that changes nothing by itself.
      @param name    what the probe calls it
      @param run     the Python editor's answer
      @param values  its values
      @return the answer
      """
      self.request["steps"].append({"do": name, **values})
      given = answer(run)
      images = {k: [w, h, digest(px)] for k, (w, h, px) in self.doc.pending.items()}
      self.answers.append([given, json.dumps(self.doc.data, ensure_ascii=False), images])
      return given

   @property
   def case(self) -> Case:
      """!The changes so far as a case."""
      return self.request, self.answers


def is_manifest(path: Path) -> bool:
   """!Whether a file is an asset manifest.
   @param path  the file
   @return True when it is
   """
   try:
      data = json.loads(path.read_text(encoding="utf-8"))
   except (OSError, ValueError):
      return False
   return isinstance(data, dict) and data.get("schema") == SCHEMA


def digest(numbers: Iterable[int]) -> str:
   """!A short name for a long list of numbers.
   @param numbers  the numbers
   @return it
   """
   made = DIGEST_BASIS
   for number in numbers:
      made = ((made ^ (number & DIGEST_MASK)) * DIGEST_PRIME) & DIGEST_MASK
   return str(made)


def answer(run: Callable[[], Json]) -> Json:
   """!A function's result, or its refusal.
   @param run  the function
   @return the result as JSON holds it
   """
   try:
      return json.loads(json.dumps(run()))
   except Exception as error:   # every refusal, whatever its class
      return refusal(error)


def refusal(error: Exception) -> JsonDict:
   """!An error as an answer.
   @param error  the error
   @return it
   """
   return {"error": str(error), "kind": type(error).__name__}


def places(value: Json) -> Iterator[tuple[Json, Any]]:
   """!Every place in a JSON value.
   @param value  the value
   @return (container, key or index) pairs
   """
   inside = value.items() if isinstance(value, dict) else enumerate(value) if isinstance(value, list) else ()
   for key, found in list(inside):
      yield value, key
      yield from places(found)


def damaged(rng: random.Random, value: Json, kept: tuple[str, ...] = ("key", "kind")) -> Json:
   """!A copy of a JSON value with one thing changed.
   @param rng    the random source
   @param value  the value
   @param kept   keys left as they are, mostly
   @return the copy
   """
   made = copy.deepcopy(value)
   found = [(c, k) for c, k in places(made) if k not in kept or rng.random() < 0.05]
   if not found:
      return made
   container, key = rng.choice(found)
   old, way = container[key], rng.random()
   if way < 0.15:
      del container[key]
   elif way < 0.3 and isinstance(container, list):
      container.insert(key, copy.deepcopy(old))
   elif way < 0.6 and isinstance(old, int) and not isinstance(old, bool):
      container[key] = old + rng.choice((-1, 1, 8, -8, 100))
   elif way < 0.65 and isinstance(container, dict):
      container["surprise"] = 1
   else:
      container[key] = copy.deepcopy(rng.choice(JUNK))
   return made


def same(ours: Json, theirs: Json) -> bool:
   """!Whether two answers mean the same: Python's own errors (a missing key, a wrong index) have no wording to keep.
   @param ours    Turquoise's answer
   @param theirs  the Python editor's
   @return whether they agree
   """
   if isinstance(theirs, dict) and "kind" in theirs and "error" in theirs:
      return isinstance(ours, dict) and "error" in ours and (
         theirs["kind"] not in WORDED or theirs["error"].endswith(PYTHON_WORDS) or "[Errno" in theirs["error"] or
         JSON_WORDS in theirs["error"] or ours["error"] == theirs["error"])
   if isinstance(theirs, str) and "[Errno" in theirs:   # the system's own words for a missing file
      return isinstance(ours, str) and ours.startswith(theirs.split("[Errno")[0])
   if isinstance(theirs, list) and isinstance(ours, list):
      return len(ours) == len(theirs) and all(same(a, b) for a, b in zip(ours, theirs))
   return bool(ours == theirs)
