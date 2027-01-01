"""!The battle data the comparisons of the battle compilers and editors use."""
from __future__ import annotations

from pathlib import Path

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
