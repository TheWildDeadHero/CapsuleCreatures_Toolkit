#!/usr/bin/env python3
"""!Compares the native animation tools (script banks and their player, affine animations, per-line effects) with the
Python ones on the engine's scripts, on made up ones and on damaged copies.

   compare_animation.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import os
import random
import sys
from pathlib import Path
from typing import Any

from parity_tools import compare, damaged, native_results

## Lines that damaged scripts get.
LINES = ["   delay 0", "   delay 3", "   jump show", "   call show", "   return", "   end", "   nop", "   wait_sound",
         "   play_se 3 -1", "   play_se 3 200", "   set_arg 9 1", "   set_arg 2 -7", "   jump_if_arg_eq 2 -7 show",
         "   jump_if_arg_eq 1 0 nowhere", "   create_sound_task S:hum 1 [1,2]", "   create_sprite T:ball 1 []",
         "   create_sprite K:ball 1 []", "   create_task K:x 0 [1,2,3,4,5,6,7,8,9]", ".indexed", ".script second",
         ".script show", "again:", "again: x", ".entry \"a b\" again", ".entry a", ".symbol template ball 7",
         ".symbol template ball 0", ".symbol nothing x", ".symbol task", ".opcode 0x40 shake \"bs\"",
         "   shake 1 2", ".opcode 3 x", ".opcode 0x41 y \"q\"", ".opcode 0x40 other", ".opcode 0x42 end", "   shake",
         "   bg_show 5 1", "   set_blend 7 0 0 0 0", "   blend_off", "   unload_gfx 010", "   load_gfx 0x1F",
         "   jump 0", "   jump 9999", "   jump -1", "   foo", "   delay", "   delay 1 2", "   delay x", ".script",
         "   wait_visual", ".symbol data é", ".symbol data d 70000", "   call again", ".opcode -5 n"]


def text_calls(rng: random.Random, engine: Path, rounds: int) -> list[dict[str, Any]]:
   """!Calls with script texts.
   @param rng     random numbers
   @param engine  the engine checkout
   @param rounds  how many damaged copies of each text
   @return the calls
   """
   out = []
   for file in [*engine.rglob("apps/**/*.canim"), engine / "tests/data/anim/test_bank.canim"]:
      text = file.read_text(encoding="utf-8")
      out.append({"call": "canim", "text": text})
      for _ in range(rounds):
         lines = text.splitlines()
         for _ in range(rng.randint(1, 4)):
            at = rng.randrange(len(lines) + 1)
            if rng.random() < 0.7:
               lines.insert(at, rng.choice(LINES))
            elif at < len(lines):
               del lines[at]
         out.append({
            "call": "canim",
            "text": "\n".join(lines),
            "indexed": rng.random() < 0.3,
            "life": rng.randint(-1, 40),
            "busy": rng.choice([0, 0, 5]),
            "script": rng.choice([0, 0, 1, 9])
         })
   folder = engine / "tests/data/vm_ext"
   own = (folder / "anim_alias_bank.canim").read_text(encoding="utf-8")
   named = [own, own.replace("anim_alias_vm_ext", "missing"), own.replace("anim_alias_vm_ext.json", "../assets.json"),
            own.replace("mark 1", "mark"), own.replace("setturn", "setturns"), own.replace(".manifest", ".manifest x")]
   out += [{"call": "canim", "text": text, "folder": str(folder)} for text in named]
   return out


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=200)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine)
   sys.path[:0] = [str(args.toolkit / "editor"), str(args.engine / "tools")]
   from capsule_studio.core import anim_affine, anim_scanline, anim_script   # pylint: disable=import-outside-toplevel
   import anim_bank   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)

   calls = text_calls(rng, args.engine, args.rounds)
   for call in list(calls):
      try:
         data = bytearray(anim_bank.assemble(call["text"], base=Path(call.get("folder", ""))))
      except Exception:   # pylint: disable=broad-exception-caught
         continue
      for _ in range(rng.randint(1, 3)):
         data[rng.randrange(len(data))] = rng.choice([0, 1, 4, 64, 255, rng.randrange(256)])
      if rng.random() < 0.2:
         del data[rng.randrange(len(data)):]
      calls.append({"call": "canim", "bytes": data.hex(), "life": 3})
   sample = anim_affine.sample()
   calls.append({"call": "affine"})
   for _ in range(args.rounds * 3):
      data = sample
      for _ in range(rng.randint(1, 2)):
         data = damaged(data, rng, ["frame", "loop", "jump", "end", "12", -128, 127, 40000, 32767])
      calls.append({"call": "affine", "data": data})
   for _ in range(args.rounds):
      calls.append({"call": "scanline", "register": rng.choice(list(anim_scanline.REGISTERS)),
                    "source": rng.choice(list(anim_scanline.SOURCES)), "start_line": rng.choice([0, 0, 5, 200, -1]),
                    "end_line": rng.choice([160, 161, 162, 60]), "frequency": rng.choice([1, 4, 7, 0, 300]),
                    "amplitude": rng.choice([6, -9, 0, 200]), "delay": rng.choice([0, 1, 3]),
                    "base": rng.choice([0, -4, 90]), "period": rng.choice([17, 1, 0, 40]),
                    "speed": rng.choice([1, -2, 0]), "radius": rng.choice([20, 0, 300]),
                    "growth": rng.choice([1, -5, 9])})

   def script(call: dict[str, Any]) -> Any:
      """!A script bank read and run.
      @param call  the call
      @return the result
      """
      if "bytes" in call:
         data = bytes.fromhex(call["bytes"])
      else:
         data = anim_bank.assemble(call["text"], indexed=call.get("indexed", False),
                                   base=Path(call.get("folder", "")))
      bank = anim_bank.read_bank(data)
      try:
         text = anim_bank.disassemble(bank)
      except (ValueError, IndexError) as e:
         text = str(e)
      problems = anim_bank.check_bank(bank)
      s = anim_script.run_script(bank, call.get("script", 0), anim_script.SANDBOX_LIFETIMES,
                                 anim_script.Lifetime(call.get("life", 1)), call.get("busy", 0))
      states = [f"{t.frame} {t.pc} {int(t.waiting)} {t.frames_to_wait} {int(t.active)} [{','.join(map(str, t.args))}] "
                f"[{','.join(map(str, t.stack))}] {t.visual_count} {t.sound_count} [{','.join(map(str, t.ran))}] "
                f"{t.error}" for t in s.states]
      return {"bytes": data.hex(), "problems": problems, "text": text, "cpp": anim_bank.to_cpp(data, "bank"),
              "states": states,
              "events": [f"{e.frame} {e.lane} {e.address} {e.name} {e.text} {e.note}" for e in s.events],
              "visuals": [f"{v.lane} {v.name} {v.made} {-1 if v.finished is None else v.finished} {v.address}"
                          for v in s.visuals]}

   def affine(call: dict[str, Any]) -> Any:
      """!An affine file checked, written and run.
      @param call  the call
      @return the result
      """
      data = call.get("data", sample)
      problems = anim_affine.check_data(data)
      try:
         cpp = anim_affine.export_cpp(data, "x.json")
      except anim_affine.AffineError as e:
         cpp = str(e)
      steps: list[Any] = []
      anims = data.get("anims")
      for a in anims if isinstance(anims, list) else []:
         cmds = a.get("cmds") if isinstance(a, dict) else []
         try:
            shown = []
            for t in anim_affine.simulate(cmds if isinstance(cmds, list) else []):
               m = t.matrix
               _w, _h, px = anim_affine.render_sprite(m, "ball", t.step % 2 == 0)
               total = sum((i + 1) * b for i, b in enumerate(px) if b)
               shown.append(f"{t.step} {t.cmd} {t.delay} {t.loop} {t.x_scale} {t.y_scale} {t.rotation} {m.pa} {m.pb} "
                            f"{m.pc} {m.pd} {int(t.ended)} {t.problem} {total}")
            steps.append(shown)
         except anim_affine.AffineError as e:
            steps.append(str(e))
      return {"problems": problems, "cpp": cpp, "steps": steps}

   def scanline(call: dict[str, Any]) -> Any:
      """!A per-line effect computed and drawn.
      @param call  the call
      @return the result
      """
      e = anim_scanline.Effect(**{k: v for k, v in call.items() if k != "call"})
      if e.problems():
         return e.problems()
      tables = anim_scanline.tables(e, 12)
      return [tables, sum((i + 1) * b for i, b in enumerate(anim_scanline.render(e.register, tables[-1])))]

   kinds = {"canim": script, "affine": affine, "scanline": scanline}

   def wanted(call: dict[str, Any]) -> Any:
      """!What the Python editor gives.
      @param call  the call
      @return the result
      """
      try:
         return {"ok": kinds[call["call"]](call)}
      except (anim_bank.BankError, UnicodeError) as e:
         return {"error": str(e)}
      except Exception:   # pylint: disable=broad-exception-caught
         return {"crash": True}

   # What makes the Python editor fail without a message is left out: the native one may show such data.
   calls = [call for call in calls if "crash" not in wanted(call)]
   return min(1, compare(calls, native_results(args.native, args.engine, calls), wanted))


if __name__ == "__main__":
   sys.exit(main())
