#!/usr/bin/env python3
"""!Compares Jade's battle compiler with the engine's tools/battle_compiler.py (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import re
import sys
from pathlib import Path
from typing import Any

import battle_data
import parity

## Damaged battles per file and round.
DAMAGED = 24
## What an expression is taken apart into.
PIECES = re.compile(r"[A-Za-z_][\w.]*|\d+|\s+|.")
## Pieces put into expressions.
WORDS = ("level", "0", "1", "count", "same_species", "result.level", "cand.type", "passive", "flag.x", "var.y", "(",
         ")",
         "+", "-", "*", "/", "&&", "==", "!", "species", "item", "trigger", "level_up", "99999999", "sp.nothing",
         "entry.best")


def texts_of(value: Any, found: list[tuple[Any, Any]]) -> list[tuple[Any, Any]]:
   """!The places of texts that may be expressions.
   @param value  the data
   @param found  gets them
   @return the places: a container and a key each
   """
   for key, inner in value.items() if isinstance(value, dict) else enumerate(value) if isinstance(value, list) else ():
      if isinstance(inner, str) and key in ("when", "value", "requires", "where", "expression", "expr", "level",
                                            "amount",
                                            "quantity", "weight", "accepts", "after", "rest", "hook_when", "blocked"):
         found.append((value, key))
      texts_of(inner, found)
   return found


def compare(both: parity.Both) -> None:
   """!Compares compiling whole and damaged battles.
   @param both  both sides
   @return None
   """
   import battle_compiler as bc
   known = (bc.ManifestError,)

   def compiled(path: Path, sources: dict[str, Any], platform: str | None,
                scripts: Path | None) -> list[str]:
      """!The C++ of a battle and of its numbers."""
      given = {Path(name): copy.deepcopy(data) for name, data in sources.items()}
      battle = bc.compile_battle(path, sources=given or None, platform=platform, scripts=scripts)
      return [bc.emit(path.name, battle), bc.emit_ids(path.name, battle)]

   def look(path: Path, sources: dict[str, Any], platform: str | None = None,
            scripts: Path | None = None) -> None:
      """!Compares one battle."""
      battle_data.check(both, "battle.compile", lambda: compiled(path, sources, platform, scripts), known,
                        path=str(path), sources=sources, platform=platform,
                        scripts=None if scripts is None else str(scripts))

   def change_text(data: Any) -> Any:
      """!Data with a piece of an expression changed."""
      places = texts_of(data, [])
      if places:
         holder, key = both.random.choice(places)
         pieces = PIECES.findall(holder[key]) or [""]
         pieces[both.random.randrange(len(pieces))] = both.random.choice(WORDS)
         holder[key] = "".join(pieces)
      return data

   manifests = sorted(p for folder in ("apps", "tests/data") for p in (both.engine / folder).rglob("*.json")
                      if '"capsule.scripts/1"' in p.read_text(encoding="utf-8")[:4000])
   for path in battle_data.battle_files(both):
      look(path, {})
      look(path, {}, "desktop")
      look(path, {}, scripts=both.random.choice(manifests))
      files = [path] + [p for p in sorted(path.parent.glob("*.json"))
                        if any(s in p.read_text(encoding="utf-8")[:4000]
                               for s in ("capsule.structure/1", "capsule.ruleset/2"))]
      for _ in range(both.rounds * DAMAGED):
         file = both.random.choice(files)
         data = json.loads(file.read_text(encoding="utf-8"))
         data = change_text(data) if both.random.randrange(3) == 0 else both.damage(data)
         look(path, {str(file.resolve()): data})


if __name__ == "__main__":
   sys.exit(parity.main(compare))
