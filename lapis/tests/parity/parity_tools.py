"""!What the comparison scripts share: damaged copies of JSON data, and running many calls of both programs."""
from __future__ import annotations

import copy
import json
import random
import re
import subprocess
import tempfile
from collections.abc import Callable, Iterable
from pathlib import Path
from typing import Any

## Values that take the place of others in damaged data.
VALUES = [None, True, False, 0, 1, 2, 3, 7, 16, 255, 256, 70000, -1, 1.5, "", "x", "a b", "end", "#336699", "#12345g",
          "sprite:X", "font:normal", "no/such.png", "/x.png", [], [1], [1, 2], [[]], {}, {"x": 1}, "é", "auto", "both"]
## A line of a difference shown.
SHOWN_WIDTH = 200
## Unknown keys that are single letters.
LETTERS = re.compile(r"unknown key\(s\) .(, .)*$")
## Differences shown.
SHOWN_DIFFERENCES = 5


def places(data: Any, at: tuple[Any, ...] = ()) -> Iterable[tuple[Any, ...]]:
   """!Every value's place in JSON data.
   @param data  the data
   @param at    where it is
   @return paths of keys and indices
   """
   if at:
      yield at
   if isinstance(data, dict):
      for key, value in data.items():
         yield from places(value, (*at, key))
   elif isinstance(data, list):
      for i, value in enumerate(data[:40]):
         yield from places(value, (*at, i))


def damaged(data: Any, rng: random.Random, words: Iterable[Any] = ()) -> Any:
   """!A copy with one thing changed: a value replaced, removed, repeated, or an unknown key added.
   @param data   the data
   @param rng    random numbers
   @param words  more values to use
   @return the copy
   """
   out = copy.deepcopy(data)
   *path, last = rng.choice(list(places(out)))
   holder = out
   for key in path:
      holder = holder[key]
   what = rng.random()
   if what < 0.2:
      del holder[last]
   elif what < 0.27 and isinstance(holder, dict):
      holder[rng.choice(["extra", "editor", "_note", "ext",
                         *(w for w in words if isinstance(w, str))])] = rng.choice(VALUES)
   elif what < 0.33 and isinstance(holder, list):
      holder.insert(last, copy.deepcopy(holder[last]))
   elif what < 0.45 and isinstance(holder[last], int) and not isinstance(holder[last], bool):
      holder[last] += rng.choice([-1, 1, 8, -8, 100])
   else:
      holder[last] = copy.deepcopy(rng.choice([*VALUES, *words]))
   return out


def native_results(native: str, engine: Path, calls: list[dict[str, Any]]) -> list[Any]:
   """!Runs calls with the native program.
   @param native  the program
   @param engine  the engine checkout
   @param calls   the calls
   @return a result per call: {"ok": ...} or {"error": ...}
   """
   with tempfile.TemporaryDirectory() as holder:
      file = Path(holder) / "calls.json"
      file.write_text(json.dumps(calls), encoding="utf-8")
      done = subprocess.run([native, "--engine", str(engine), "developer", "compile", str(file)], capture_output=True,
                            text=True)
   if done.stderr:
      print(done.stderr[:2000])
   return [json.loads(line) for line in done.stdout.split("\n") if line]


def compare(calls: list[dict[str, Any]], results: list[Any], wanted: Callable[[dict[str, Any]], Any]) -> int:
   """!Compares the native results with the engine's.
   @param calls    the calls
   @param results  the native results
   @param wanted   runs a call with the engine: {"ok"}, {"error"} or {"crash"} (an error without a message of its own:
                   the native program only has to refuse the call)
   @return how many differ
   """
   different, crashes = 0, 0
   for i, call in enumerate(calls):
      expected = wanted(call)
      if LETTERS.search(str(expected.get("error"))):   # a text where an object belongs, read letter by letter
         expected = {"crash": True}
      found = results[i] if i < len(results) else None
      if "crash" in expected:
         crashes += 1
         same = found is not None and "error" in found
      else:
         same = expected == found
      if not same:
         different += 1
         if different <= SHOWN_DIFFERENCES:
            shown = {k: v for k, v in call.items() if k != "manifest"}
            print(f"{json.dumps(shown, ensure_ascii=False)[:SHOWN_WIDTH]}")
            for path in _different_places(expected, found):
               print(f"   {path}")
   print(f"{len(calls) - different} of {len(calls)} calls give the same ({crashes} without a message)")
   return different


def _different_places(wanted: Any, found: Any, at: str = "") -> list[str]:
   """!Where two results differ.
   @param wanted  the engine's
   @param found   the native one
   @param at      where they are
   @return a few lines
   """
   if isinstance(wanted, dict) and isinstance(found, dict) and set(wanted) == set(found):
      return [line for k in wanted for line in _different_places(wanted[k], found[k], f"{at}.{k}")][:3]
   if isinstance(wanted, list) and isinstance(found, list) and len(wanted) == len(found):
      return [line for i, w in enumerate(wanted) for line in _different_places(w, found[i], f"{at}[{i}]")][:3]
   if wanted == found:
      return []
   if isinstance(wanted, list) and isinstance(found, list):
      at += f" ({len(wanted)} and {len(found)} entries)"
      first = next((i for i, (w, f) in enumerate(zip(wanted, found)) if w != f), min(len(wanted), len(found)))
      wanted, found = wanted[first:first + 1], found[first:first + 1]
   if isinstance(wanted, str) and isinstance(found, str):
      first = next((i for i, (w, f) in enumerate(zip(wanted, found)) if w != f), min(len(wanted), len(found)))
      wanted, found = wanted[max(0, first - 40):], found[max(0, first - 40):]
   return [f"{at}: engine {str(wanted)[:SHOWN_WIDTH]}", f"{at}: native {str(found)[:SHOWN_WIDTH]}"]
