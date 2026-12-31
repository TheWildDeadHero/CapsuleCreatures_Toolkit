#!/usr/bin/env python3
"""!Compares the game's block in a test save and the save images around it with core/game_block.py and the engine's
save_layout.py (see parity.py for how to run it)."""
from __future__ import annotations

import json
import random
import sys
import tempfile
from pathlib import Path
from typing import Any

import edit_run
import parity

## Edit runs per round, and steps in each.
RUNS = 25
STEPS = 25
## Schema of a test save.
SCHEMA = "capsule.testsave/1"
## Hex texts, some of them damaged.
TEXTS = ("", "00", "0102ff", "01 02\n0A", "0", "zz", "00" * 20, "ff" * 40, "abcd0000")
## Damaged blocks.
DAMAGED = (None, 3, {}, {"version": 1, "size": 0}, {"version": -1, "size": 4, "bytes": "01"},
           {"version": True, "size": 2}, {"version": 70000, "size": 2, "bytes": "010203"},
           {"version": 1, "size": 3, "bytes": "0"},
           {"size": 3})


def images(engine: Any, r: random.Random) -> list[bytes]:
   """!Save images, whole and damaged.
   @param engine  the engine's save_layout module
   @param r       random numbers
   @return their bytes
   """
   out = []
   for n in range(6):
      parts = {name: r.randbytes(r.randint(0, 30)) for name in engine.SECTIONS if r.random() < 0.5}
      if "game" in parts:   # a section cut short: its size says more bytes than follow
         parts["game"] = engine.game_payload(r.randbytes(r.randint(8, 40)), r.randint(0, 9))[:r.randint(1, 14)]
      if n % 2:
         parts["game"] = engine.game_payload(r.randbytes(r.randint(1, 20)), r.randint(0, 9))
      out.append(engine.assemble(parts, r.randint(1, 5)))
   broken = bytearray(out[-1])
   broken[r.randrange(len(broken))] ^= 1
   return [*out, bytes(broken), out[0][:20], b"", out[1] + b"tail"]


def operations() -> dict[str, edit_run.Operation]:
   """!The edits of the Python editor.
   @return them by name
   """
   from capsule_studio.core import game_block as g
   from capsule_studio.core.document import DocumentError

   def damage(save: Any, value: Any) -> None:
      save.data["game"] = value

   def sound(save: Any) -> Any:
      """!Refuses a damaged block by its problem, as ProjectJade does; Python stops with errors of its own."""
      g.block_of(save)
      for problem in g.check_game(save):
         raise DocumentError(problem)
      return save
   def set_bytes(save: Any, at: int, text: str) -> None:
      data = g._unhex(text)
      g.set_bytes(sound(save), at, data)

   def shown(save: Any) -> list[Any]:
      return [g.check_game(save), (g.lines(save) or [None])[0], [row for _at, row in g.hex_rows(save)]]
   return {"set": lambda save, version, size, text: g.set_game(save, version, size, g._unhex(text)),
           "set_bytes": set_bytes, "clear": g.clear_game, "damage": damage, "shown": shown,
           "take": lambda save, path: (g.from_image(save, path), None)[1],
           "image": lambda save, text: g.with_game(bytes.fromhex(text), sound(save)).hex()}


def compare(both: parity.Both) -> None:
   """!Compares everything.
   @param both  both sides
   """
   from capsule_studio.core import game_block
   r = both.random
   with tempfile.TemporaryDirectory() as name:
      folder = Path(name).resolve()
      files = []
      for n, image in enumerate(images(game_block.tool(), r)):
         files.append(folder / f"save{n}.sav")
         files[-1].write_bytes(image)
      files.append(folder / "both.sav")   # two copies at their slots, as the medium holds them
      files[-1].write_bytes(files[1].read_bytes().ljust(512, b"\xff") + files[3].read_bytes())
      files.append(folder / "none.sav")
      game = folder / "game"
      game.mkdir()
      (game / "save.json").write_text(json.dumps({"schema": SCHEMA, "pockets": {}}))

      def step() -> list[Any]:
         return r.choice((
            ["set", r.choice((0, 1, 65535, 65536, -1)), r.choice((0, 1, 3, 30, 64)), r.choice(TEXTS)],
            ["set_bytes", r.randint(-1, 40), r.choice(TEXTS)], ["clear"] if r.random() < 0.3 else ["shown"],
            ["damage", r.choice(DAMAGED)], ["take", str(r.choice(files))], ["shown"],
            ["image", (r.choice(files[:-1])).read_bytes().hex()]))
      for _ in range(RUNS * both.rounds):
         steps = [step() for _ in range(STEPS)]
         edit_run.check(both, "saves.game_block", game, "save.json", SCHEMA, steps, operations())


if __name__ == "__main__":
   sys.exit(parity.main(compare))
