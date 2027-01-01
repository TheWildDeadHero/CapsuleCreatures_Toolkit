"""!The battle data the comparisons of the battle compilers and editors use."""
from __future__ import annotations

from collections.abc import Callable
from pathlib import Path
from typing import Any

import parity


def battle_files(both: parity.Both) -> list[Path]:
   """!Every battle manifest of the engine and of the toolkit's templates.
   @param both  both sides
   @return the files
   """
   roots = [both.engine / "samples", both.engine / "apps", both.engine / "tests" / "data",
            both.toolkit / "editor" / "capsule_studio" / "templates"]
   return sorted(p for root in roots for p in root.rglob("*.json")
                 if '"capsule.battle/1"' in p.read_text(encoding="utf-8")[:4000])


def files_of(both: parity.Both, schema: str) -> list[Path]:
   """!Every manifest with a schema beside the battle manifests.
   @param both    both sides
   @param schema  the schema
   @return the files
   """
   folders = sorted({p.parent for p in battle_files(both)})
   return [p for folder in folders for p in sorted(folder.glob("*.json"))
           if f'"{schema}"' in p.read_text(encoding="utf-8")[:4000]]


def check(both: parity.Both, call: str, run: Callable[[], Any], known: tuple[type[Exception], ...],
          **arguments: Any) -> None:
   """!Compares one call; a refusal the tools make themselves must use the same words, while an exception Python raises
   on input its tools do not expect only has to be a refusal in Jade too.
   @param both       both sides
   @param call       the probe's name
   @param run        the same on the Python side
   @param known      the tools' own errors
   @param arguments  the probe's arguments
   @return None
   """
   try:
      result = run()
      both.check(call, lambda: result, **arguments)
   except Exception as e:   # reported to check() as it is
      error = e

      def refuse() -> None:
         """!Raises it again."""
         raise error

      both.check(call, refuse, exact_errors=isinstance(e, known), **arguments)
