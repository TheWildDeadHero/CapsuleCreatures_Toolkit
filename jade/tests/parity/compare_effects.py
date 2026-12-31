#!/usr/bin/env python3
"""!Compares Jade's effect logic with the engine's tools/effect_compiler.py (see parity.py for how to run it)."""
from __future__ import annotations

import json
import re
import sys
from typing import Any

import battle_data
import parity

## The file name in messages.
FILE = "test.ceffect"
## Changed sources per file and round.
CHANGED = 40
## Runs of each point handler per file.
RUNS = 3
## What a source is taken apart into.
PIECES = re.compile(r'"[^"\n]*"|[A-Za-z_][\w.]*|\d+(?:\.\d+)?|[^\s\w]|\s+|.', re.DOTALL)
## Pieces put into changed sources.
WORDS = ("holder", "other", "user", "target", "value", "none", "0", "1", "3.5", "99999", "-", "*", "/", "<<", ">>", "%",
         "not",
         "and", "or", ";", "{", "}", "(", ")", "if", "else", "let", "repeat", "max", "for", "in", "call", "yield",
         "stop",
         "fail", "return", "ask", "into", "point", "sub", "when", "damage", "heal", "modify", "by", "add", "set",
         "block",
         "immune", "move.type", "field.weather", "holder.hp", "holder.max_hp", "x", "4294967296", "2147483647", "abs",
         "min", "pick", "odds", "scale", "clamp", "between", "rand", "is_foe", "holder.taken.from", "side(holder)",
         "\u00e9",
         "holder.role(level)", "input.0", "input.a.b", "dealt", "crit", "on", "per_foe", "#", '"', "tags", "quiet",
         "foes")


def structures(both: parity.Both) -> list[tuple[dict[str, Any], list[str]]]:
   """!Every structure with the sources written for it.
   @param both  both sides
   @return (structure, sources) each
   """
   import battle_compiler as bc
   import effect_compiler as ec

   folder = both.engine / "tests" / "data" / "effects"
   found = []
   for name in ("examples", "vm"):
      source = folder / ("vm_ops.ceffect" if name == "vm" else "examples.ceffect")
      structure = json.loads((folder / f"{name}_structure.json").read_text(encoding="utf-8"))
      found.append((structure, [source.read_text(encoding="utf-8")]))
   given: list[dict[str, Any]] = []
   first = ec.Catalog.__init__

   def record(self: Any, structure: dict[str, Any] | None = None) -> None:
      """!Notes the structure of a catalog."""
      given.append(json.loads(json.dumps(structure or {})))
      first(self, structure)

   ec.Catalog.__init__ = record   # type: ignore[method-assign]
   for path in battle_data.battle_files(both):
      sources = [p.read_text(encoding="utf-8") for p in sorted(path.parent.rglob("*.ceffect"))]
      given.clear()
      if sources:
         try:
            bc.compile_battle(path)
         except Exception:   # a part of a battle, or one that needs its game
            pass
         if given:
            found.append((given[-1], sources))
   ec.Catalog.__init__ = first   # type: ignore[method-assign]
   return found


def compare(both: parity.Both) -> None:
   """!Compares reading, writing, compiling and running effect logic.
   @param both  both sides
   @return None
   """
   import effect_compiler as ec

   known = (ec.EffectError,)

   def compiled(text: str, structure: dict[str, Any]) -> list[Any]:
      """!Messages, instructions and functions of a source."""
      tree, positions = ec.parse_positions(text, FILE)
      compiler = ec.Compiler(tree, ec.Catalog(structure), FILE, positions).run()
      messages = [f"{d.code} {d}" for d in compiler.diagnostics]
      if compiler.errors():
         return [messages, None, None]
      bank = ec.Bank(compiler)
      return [messages, ec.disassemble(bank), ec.emit_pure_cpp(bank.points)]

   def changed(text: str) -> str:
      """!A source with one to three pieces changed."""
      pieces = PIECES.findall(text)
      for _ in range(both.random.randint(1, 3)):
         i = both.random.randrange(len(pieces))
         kind = both.random.randrange(4)
         if kind == 0:
            del pieces[i]
         elif kind == 1:
            pieces.insert(i, both.random.choice(WORDS) + " ")
         elif kind == 2:
            pieces[i] = both.random.choice(WORDS)
         else:
            pieces[i] = both.random.choice(pieces)
      return "".join(pieces)

   def look(text: str, structure: dict[str, Any]) -> None:
      """!Compares one source."""
      battle_data.check(both, "effect.parse", lambda: ec.parse(text, FILE), known, text=text)
      battle_data.check(both, "effect.format", lambda: ec.format(ec.parse(text, FILE)), known, text=text)
      battle_data.check(both, "effect.compile", lambda: compiled(text, structure), known, text=text,
                        structure=structure)

   for structure, sources in structures(both):
      for text in sources:
         look(text, structure)
         for _ in range(both.rounds * CHANGED):
            look(changed(text), structure)
         for owner in ec.parse(text, FILE)["owners"]:
            for handler in (h for h in owner.get("handlers", []) if "point" in h):
               for _ in range(RUNS):
                  run_point(both, handler, structure, known)


def run_point(both: parity.Both, handler: dict[str, Any], structure: dict[str, Any], known: Any) -> None:
   """!Compares a run of a point handler.
   @param both       both sides
   @param handler    its tree
   @param structure  the names
   @param known      the tools' own errors
   @return None
   """
   import effect_compiler as ec

   salt, value = both.random.randrange(1000), both.random.randrange(-300, 70000)

   def read(kind: str, index: int, subject: int, argument: int) -> int:
      """!A made-up battle."""
      return (salt * (index + 1) * 7919 + subject * 31 + argument * 17 + (kind == "has")) % 211 - 40

   battle_data.check(both, "effect.point",
                     lambda: ec.run_pure(ec.pure_ir(handler, ec.Catalog(structure)), value, read), known,
                     handler=handler, structure=structure, salt=salt, value=value)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
