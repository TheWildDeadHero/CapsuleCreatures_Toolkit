#!/usr/bin/env python3
"""!Compares Jasper's animation tools with the engine's tools/anim_bank.py and the Python editor's core/anim_script,
anim_affine, anim_scanline and anim_scene (see parity.py for how to run it): banks byte by byte, scripts frame by
frame, affine animations step by step, scanline tables, pictures, and the refusals."""
from __future__ import annotations

import copy
import re
import sys
from pathlib import Path
from typing import Any

import edit_run
import parity
from parity import Json

## Random script texts per round.
SCRIPTS = 80
## Damaged banks per round.
DAMAGED_BANKS = 80
## Random affine files per round.
AFFINE_FILES = 60
## Random scanline effects per round.
EFFECTS = 40
## Bytes of a pixel without alpha.
RGB = 3
## Words that stand for a mistake in a script.
WRONG_WORDS = ("x", "-1", "70000", "0x", "012", "0b11", "1_0", "[1, 2, 3]", "[]", "[x]", "T:", "T:ball", "K:other",
               "\"a b\"",
               ".label", "300", "-40000", "[1,2,3,4,5,6,7,8,9]")
## Lines that are mistakes of their own.
WRONG_LINES = (".opcode 0x41 twice \"b\"", ".opcode 0x41 other", ".opcode 0x10 low \"b\"", ".opcode 0x42 end \"\"",
               ".opcode 0x43 bad \"q\"", ".opcode", ".symbol", ".symbol thing x", ".symbol task a 1",
               ".symbol task a 2",
               ".script", ".entry \"e\"", ".entry \"e\" nowhere", ".entry \"e\" L0 more", "L0:", "nonsense 1",
               "jump nowhere",
               ".manifest none.json", ".indexed", "delay", "delay 1 2", ".opcode 0x140 far \"b\"", "two words:")


def random_script(both: parity.Both, *, has_mistakes: bool) -> str:
   """!A script text with every command.
   @param both          both sides
   @param has_mistakes  whether something may be wrong with it
   @return the text
   """
   rng = both.random
   lines = [".opcode 0x40 mark \"b\"", ".opcode 0x41 twist \"cswhaTKSCDv\"", ".symbol template ball 0",
            ".symbol task orbit", ".symbol sound_task beep 4", ".symbol callback done", ".symbol data numbers 7",
            ".script main"]
   count = rng.randrange(3, 25)
   labels = [f"L{i}" for i in range(4)]
   places = sorted(rng.sample(range(count), min(count, len(labels))))
   labels = labels[:len(places)]
   if rng.random() < 0.3:
      lines.insert(0, ".indexed")

   def args() -> str:
      """!An argument list."""
      return "[" + ", ".join(str(rng.randrange(-5, 40)) for _ in range(rng.randrange(0, 9))) + "]"

   for i in range(count):
      if i in places:
         lines += [f"{labels[places.index(i)]}:", f".entry \"at {i}\" {labels[places.index(i)]}"]
      label = rng.choice(labels)
      command = rng.choice([
         "end", f"delay {rng.randrange(0, 6)}", "wait_visual", "wait_sound", f"jump {label}", f"call {label}", "return",
         f"set_arg {rng.randrange(0, 9)} {rng.randrange(-3, 3)}", f"jump_if_arg_eq {rng.randrange(0, 9)} 0 {label}",
         f"create_sprite T:{rng.choice(['ball', 'cube'])} 2 {args()}", f"create_task K:orbit 1 {args()}",
         f"create_sound_task S:beep 0 {args()}", "load_gfx 0x0003", "unload_gfx 3", "play_se 7 -64",
                            "set_blend 1 2 3 4 5",
         f"set_blend {rng.randrange(0, 6)} 0 0 0 0", "blend_off", f"bg_show {rng.randrange(0, 5)} 1",
         f"bg_scroll {rng.randrange(0, 5)} -2 3", "nop", f"mark {i}",
         f"twist -3 -300 70000 9 {label} T:ball K:orbit S:beep C:done D:numbers {args()}",
                            f"jump {rng.randrange(0, 40)}"])
      lines.append(f"   {command}" + rng.choice(["", "   # why", "#"]))
   if has_mistakes:
      at = rng.randrange(8, len(lines) + 1)
      if rng.random() < 0.5:
         lines.insert(at, rng.choice(WRONG_LINES))
      else:
         words = lines[at - 1].split()
         words[rng.randrange(len(words))] = rng.choice(WRONG_WORDS)
         lines[at - 1] = " ".join(words)
   return "\n".join(lines) + "\n"


def run(bank: str, script: int, lives: dict[str, list[int | None]], default: list[int | None], sound: int,
        frames: int) -> Json:
   """!Runs a script with the Python editor.
   @param bank     the bank as hexadecimal digits
   @param script   the script
   @param lives    lifetimes by symbol: frames, argument, offset
   @param default  the lifetime of the others
   @param sound    frames a sound plays
   @param frames   frame limit
   @return the states, events and visuals
   """
   from capsule_studio.core import anim_script as core
   tool = core.bank_tool()
   s = core.run_script(tool.read_bank(bytes.fromhex(bank)), script, {k: core.Lifetime(*v) for k, v in lives.items()},
                       core.Lifetime(*default), sound, frames)
   return {"states": [[t.frame, t.pc, t.waiting, t.frames_to_wait, t.active, t.args, t.stack, t.visual_count,
                       t.sound_count, t.ran, t.error] for t in s.states],
           "events": [[e.frame, e.lane, e.address, e.name, e.text, e.note] for e in s.events],
           "visuals": [[v.lane, v.name, v.made, v.finished, v.address] for v in s.visuals],
           "alive": [len(s.alive_at(t.frame)) for t in s.states]}


def compare_bank(both: parity.Both, text: str, folder: Path) -> None:
   """!Compares a script text: the bank, its text again, its problems and its runs.
   @param both    both sides
   @param text    the text
   @param folder  where its manifests are
   @return None
   """
   from capsule_studio.core import engine
   tool = engine.tool("anim_bank")
   rng = both.random
   indexed = rng.random() < 0.3

   def assemble() -> Json:
      """!The bank and the counts."""
      usage: dict[str, int] = {}
      data = tool.assemble(text, indexed=indexed, base=folder, usage=usage)
      return {"bank": data.hex(), "usage": usage}

   both.check("anim.assemble", assemble, text=text, folder=str(folder), indexed=indexed,
              exact_errors=".manifest" not in text)
   try:
      bank = assemble()["bank"]
   except (ValueError, OSError):
      return
   compare_read(both, bank)
   for script in range(-1, len(tool.read_bank(bytes.fromhex(bank)).scripts)):
      lives: dict[str, list[int | None]] = {}
      for name in ("ball", "orbit", "beep"):
         if rng.random() < 0.6:
            lives[name] = [rng.randrange(1, 20), rng.choice([None, 0, 2]), rng.randrange(-3, 3)]
      settings: dict[str, Any] = {"lifetimes": lives, "default": [rng.randrange(1, 12), None, 0],
                                  "sound": rng.choice([0, 7]), "frames": rng.choice([5, 60])}
      both.check("anim.run", lambda s=script, given=settings: run(bank, s, given["lifetimes"], given["default"],
                                                                  given["sound"], given["frames"]),
                 bank=bank, script=script, **settings)


def compare_read(both: parity.Both, bank: str, *, exact_errors: bool = True) -> None:
   """!Compares reading a bank.
   @param both          both sides
   @param bank          the bank as hexadecimal digits
   @param exact_errors  whether refusals must use the same words
   @return None
   """
   from capsule_studio.core import engine
   tool = engine.tool("anim_bank")

   def read() -> Json:
      """!The problems and the text."""
      found = tool.read_bank(bytes.fromhex(bank))
      return {"problems": tool.check_bank(found), "text": tool.disassemble(found)}

   both.check("anim.read", read, exact_errors=exact_errors, bank=bank)


def affine(data: Json, source: str) -> Json:
   """!Everything the Python editor makes of an affine file.
   @param data    its content
   @param source  the name for the export's remark
   @return the problems, the header, the steps and pictures
   """
   from capsule_studio.core import anim_affine as core
   out: dict[str, Json] = {"problems": core.check_data(data)}
   if out["problems"]:
      # Python's own words for a value that is no number; Jasper names the value.
      if any("int() argument" in problem for problem in out["problems"]):
         raise TypeError("a value is no number")
      out["problems"] = [re.sub(r"invalid literal for int\(\) with base 10: (.*)$", r"\1 is no whole number", problem)
                         for problem in out["problems"]]
      return out
   out["source"] = core.export_cpp(data, source)
   runs = [core.simulate(a["cmds"]) for a in data["anims"]]
   out["steps"] = [[[s.step, s.cmd, s.delay, s.loop, s.x_scale, s.y_scale, s.rotation, s.matrix.pa, s.matrix.pb,
                     s.matrix.pc, s.matrix.pd, s.ended, s.problem] for s in run] for run in runs]
   if not runs:
      return out
   out["pictures"] = [edit_run.digest(core.render_sprite(runs[0][-1].matrix, shape, double))
                      for shape in core.SHAPES for double in (True, False)]
   return out


def random_affine(both: parity.Both) -> Json:
   """!A random affine file.
   @param both  both sides
   @return its content
   """
   from capsule_studio.core import anim_affine as core
   rng = both.random
   anims = []
   for i in range(rng.randrange(1, 4)):
      cmds = [core.frame(rng.choice([0, 256, 128, -256, 300]), rng.choice([0, 256, 512]), rng.randrange(-128, 128),
                         rng.choice([0, 0, 5]))]
      for _ in range(rng.randrange(0, 8)):
         cmds.append(rng.choice([core.frame(rng.randrange(-40, 40), rng.randrange(-40, 40), rng.randrange(-20, 20),
                                            rng.randrange(0, 9)), core.loop(rng.randrange(0, 4)), core.end()]))
      cmds.append(rng.choice([core.end(), core.jump(rng.randrange(0, len(cmds)))]))
      anims.append({"name": rng.choice(["spin", "a_b__c", "Big", f"n{i}"]) + str(i), "cmds": cmds})
   return {"schema": core.SCHEMA, "anims": anims}


def scanline(effect: dict[str, Any], frames: int) -> Json:
   """!A scanline effect's tables and last picture.
   @param effect  its settings
   @param frames  frames
   @return them, or its problems
   """
   from capsule_studio.core import anim_scanline as core
   e = core.Effect(**effect)
   out: dict[str, Json] = {"problems": e.problems()}
   if not out["problems"]:
      tables = core.tables(e, frames)
      out["tables"] = tables
      rgb = core.render(e.register, tables[-1])
      rgba = b"".join(rgb[i:i + RGB] + b"\xff" for i in range(0, len(rgb), RGB))
      out["picture"] = edit_run.digest((core.SCREEN_WIDTH, core.SCREEN_HEIGHT, rgba))
   return out


def compare(both: parity.Both) -> None:
   """!Compares banks, scripts, affine files, scanline effects and the scenes.
   @param both  both sides
   @return None
   """
   from capsule_studio.core import anim_affine, anim_scanline, anim_scene
   rng = both.random
   for path in sorted(both.engine.rglob("*.canim")):
      compare_bank(both, path.read_text(encoding="utf-8"), path.parent)
   for line in WRONG_LINES:
      compare_bank(both, f".opcode 0x41 first \"b\"\n.symbol task a 1\n.script main\nL0:\n   end\n{line}\n",
                   both.engine)
   both.check("anim.scenes", lambda: [[s.index, s.name, s.first, s.frames] for s in anim_scene.scenes()])
   from capsule_studio.core import engine
   tool = engine.tool("anim_bank")
   both.check("anim.affine", lambda: affine(anim_affine.sample(), "a.json"), data=anim_affine.sample(), source="a.json")
   for _ in range(both.rounds):
      for i in range(SCRIPTS):
         compare_bank(both, random_script(both, has_mistakes=i % 2 == 1), both.engine)
      for _damage in range(DAMAGED_BANKS):
         bank = bytearray(tool.assemble(random_script(both, has_mistakes=False)))
         for _byte in range(rng.randrange(1, 4)):
            bank[rng.randrange(len(bank))] = rng.randrange(256)
         compare_read(both, bytes(bank[:rng.choice([len(bank), len(bank) - 5, 30])]).hex(), exact_errors=False)
      for i in range(AFFINE_FILES):
         data = random_affine(both)
         if i % 2:
            data = both.damage(copy.deepcopy(data))
         # Python's check stops on a command that is no object, where Jasper names it.
         if any(not isinstance(c, dict)
                for a in (data["anims"] if isinstance(data["anims"], list) else []) if isinstance(a, dict)
                for c in (a.get("cmds") if isinstance(a.get("cmds"), list) else [])):
            continue
         try:
            affine(data, "")
         except TypeError:
            continue
         both.check("anim.affine", lambda given=data: affine(given, ""), exact_errors=False, data=data, source="")
      for _effect in range(EFFECTS):
         effect = {"register": rng.choice([*anim_scanline.REGISTERS, "x"]),
                   "source": rng.choice([*anim_scanline.SOURCES]),
                   "start_line": rng.randrange(0, 80), "end_line": rng.randrange(60, 163), "frequency": rng.randrange(0,
                      40),
                   "amplitude": rng.randrange(0, 256), "delay": rng.randrange(0, 4), "base": rng.randrange(-256, 257),
                   "period": rng.randrange(0, 40), "speed": rng.randrange(-30, 30), "radius": rng.randrange(0, 241),
                   "growth": rng.randrange(-20, 20)}
         if (effect["register"], effect["source"]) == ("blend", "diamond"):
            continue   # weights below 0, on which Python's drawing stops
         both.check("anim.scanline", lambda e=effect: scanline(e, 6), effect=effect, frames=6)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
