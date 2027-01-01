#!/usr/bin/env python3
"""!Compares the manifests of a game's own commands: rows, checks, reports and details (see parity.py for how to run
it)."""
from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path
from typing import Any

import battle_data
import parity

## Damaged manifests per file and round.
DAMAGED = 150
## A listing of a build as nm -S -C writes it.
LISTING = """08000100 00000040 T sample::wheels::spin(int)
08000140 00000010 t sample::wheels::(anonymous namespace)::turn()
08000150 0000000c W sample::beacons::light()
0800015c 00000020 t (anonymous namespace)::cmd_wait(capsule::battle::vm::Machine&)
0800017c 00000008 t cmd_wait(capsule::battle::vm::Machine&) [clone .part.0]
08000184 00000004 D sample::table
         U memcpy
"""


def fields(row: Any) -> list[Any]:
   """!A command as the probe gives it.
   @param row  the Python side's row
   @return its values, without the details
   """
   return [row.table, row.id, row.name, row.kind, row.manifest, row.owner, row.tier, row.waits, row.size, row.symbol,
           row.reason, row.operands, row.steps, row.parity, row.glitch, row.uses, row.gba_bytes, row.implemented,
           row.milestone, row.owner_bytes]


def compare(both: parity.Both) -> None:
   """!Loads every manifest of the engine, whole and damaged, with uses and sizes.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import vm_ext

   def details(row: Any) -> str:
      """!A command's lines as the Python panel shows them."""
      lines = [f"{row.name} ({row.id:#04x}) in {row.table} — {row.kind}, {row.manifest}",
               f"Owner {row.owner or '-'}, tier {row.tier}{', may wait' if row.waits else ''}",
               "Operands: " + (", ".join(row.operands) if row.operands else "none")]
      if row.kind == "native":
         lines += [f"Native: {row.symbol}", f"Reason: {row.reason}"]
         if row.implemented is not None:
            lines += [f"Implemented by the game: {'yes' if row.implemented else 'no (its generic stand-in)'}",
                      f"Milestone: {row.milestone or '-'}, class: {vm_ext.native_class(row.reason)}",
                      f"Owner's GBA bytes: {row.owner_bytes if row.owner_bytes is not None else '-'}"]
         if row.steps:
            lines += [f"Alias candidate ({row.parity}):"] + [f"   {s}" for s in row.steps]
      else:
         lines += ["Steps:"] + [f"   {s}" for s in row.steps]
      return "\n".join(lines + (["Glitch hooks: " + ", ".join(row.glitch)] if row.glitch else []))

   def check(manifests: list[Path], usage: list[Path], sizes: Path | None, text: str) -> None:
      """!Loads them on both sides."""
      def python() -> dict[str, Any]:
         """!What the Python side makes of them."""
         try:
            made = vm_ext.load(manifests, usage, sizes)
         except vm_ext.ExtensionError as e:
            if not isinstance(e.__context__, vm_ext.tool().ManifestError):   # Python's own words for a wrong type
               raise ValueError(str(e)) from None
            raise
         return {"errors": made.errors, "warnings": made.warnings, "report": vm_ext.report_text(made),
                 "rows": [[*fields(row), details(row)] for row in made.rows],
                 "summary": [[s.table, s.ops, s.generic, s.aliases, s.alias_percent, s.natives, s.proven, s.unused]
                             for s in made.summary()],
                 "filtered": [len(made.filtered(None, kinds, text)) for kinds in vm_ext.FILTERS.values()]}

      battle_data.check(both, "vm.load", python, (vm_ext.ExtensionError,), engine=str(both.engine),
                        manifests=[str(p) for p in manifests], usage=[str(p) for p in usage],
                        sizes=None if sizes is None else str(sizes), text=text)

   samples = both.engine / "tests" / "data" / "vm_ext"
   script = both.engine / "src" / "script" / "script_vm.json"
   natives, uses = samples / "script_natives_vm_ext.json", samples / "script_usage.json"
   files = [both.engine / "apps" / "sandbox_battle_vm" / "data" / "sandbox_vm_ext.json", natives, script,
            samples / "battle_alias_vm_ext.json", samples / "anim_alias_vm_ext.json"]
   with tempfile.TemporaryDirectory() as folder:
      listing, broken, counted = Path(folder) / "sizes.txt", Path(folder) / "broken.json", Path(folder) / "uses.json"
      listing.write_text(LISTING, encoding="utf-8")
      for file in files:
         check([file], [], None, "")
         check([file], [uses], listing, "e")
         check([file, file], [], None, "")
      check([script, natives], [uses, uses], listing, "wheel")
      check([script, natives], [], None, "END")
      for source in (samples / "script_natives_sources.cpp",):
         (Path(folder) / source.name).write_text(source.read_text(encoding="utf-8"), encoding="utf-8")
      for file in files:
         text = file.read_text(encoding="utf-8")
         for _ in range(DAMAGED * both.rounds if file != script else DAMAGED // 5):
            made, whole = json.dumps(both.damage(json.loads(text))), json.dumps(json.loads(text))
            if made.count("true") > whole.count("true") or "1.5" in made or \
                  '"dispatch": []' in made or '"args": []' in made or '"dispatch": ""' in made or \
                  any(f'"{key}": {start}' in made for start in ('"', '{{"x"')
                      for key in ("args", "operands", "expands", "ops", "sources", "glitch")):
               continue   # Python takes true for the number 1 and cuts fractions off; an empty list for
                          # no dispatch and a text for the list of its letters; Jade refuses them
            broken.write_text(made, encoding="utf-8")
            check([broken], [], None, "")
      for text in (uses.read_text(encoding="utf-8"),
                   json.dumps({"schema": "capsule.vm-usage/1", "vm": "battle", "bank": "b",
                                                                 "ops": {"wait": 2, "Else": 1}})):
         for _ in range(20 * both.rounds):
            made = json.dumps(both.damage(json.loads(text)))
            if "true" in made or "1.5" in made:
               continue
            counted.write_text(made, encoding="utf-8")
            check([natives, files[0]], [counted], listing, "")


if __name__ == "__main__":
   sys.exit(parity.main(compare))
