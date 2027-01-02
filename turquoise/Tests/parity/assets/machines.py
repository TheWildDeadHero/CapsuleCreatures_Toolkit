"""!Compares animation script banks with their runs, and the lists of machine extensions."""
from __future__ import annotations

import contextlib
import json
import random
import re
from collections.abc import Callable, Iterator
from pathlib import Path

from .common import Case, Json, Samples, damaged

## Banks and extension lists asked for each round.
TEXTS, BINARIES, LISTS = 60, 40, 80
LINES = ("delay 0", "delay 3", "delay 300", "end", "wait_visual", "wait_sound", "jump loop", "call sub", "return", "set_arg 1 5",
         "set_arg 8 1", "jump_if_arg_eq 1 5 loop", "create_sprite T:ball 2 [1, 2, 3]", "create_task K:orbit 1 []",
         "create_sound_task S:tone 1 [1]", "play_se 3 -5", "load_gfx 7", "unload_gfx 7", "set_blend 1 2 3 4 5",
         "set_blend 4 0 0 0 0", "blend_off", "bg_show 1 1", "bg_show 4 1", "bg_scroll 2 -3 4", "nop", "sub:", "loop:", "mark 5",
         "mark 70000", "burst [1,2]", "burst [1 2]", "burst []", "jump 2", "jump 0x10", "jump -1", "jump 9999", "create_sprite K:ball 2 []",
         "create_sprite ball 2 []", "create_sprite T: 2 []", "delay", "delay 1 2", "delay x", "wait", ".script late", ".script main",
         '.entry "two words" loop', '.entry "x y" sub', ".entry gone nowhere", ".symbol template ball 3", ".symbol template ball 4",
         ".symbol thing ball", ".symbol task", ".opcode 0x41 burst v", ".opcode 0x30 low b", ".opcode 0x42 end b", ".opcode 0x43 odd bz",
         ".opcode 0x40 other s", ".indexed", "# a comment", "", "delay 5 # five", "delay 0x1F", "delay 256", "create_task K:orbit 1 [1,2,3,4,5,6,7,8]",
         "create_task K:orbit 1 [1,2,3,4,5,6,7,8,9]", "set_arg 2 40", "jump_if_arg_eq 9 0 loop", ".manifest ext.json", ".manifest none.json")
START = '.opcode 0x40 mark "s"\n.opcode 0x41 burst "v"\n.script main\nloop:\n   set_arg 1 5\nsub:\n   delay 1\n'
## Words Python's own errors have, which no editor shows on purpose.
PYTHON_WORDS = re.compile(r"invalid literal|unpack|index out of range|not in tuple|Errno|codec|NoneType|has no attribute|not iterable|"
                          r"unhashable|not subscriptable|argument must be|expected|JSON|int too large|required|not supported between|unsupported operand|^'\w*'$")


class Machines:
   """!The Python editor's animation scripts and machine extensions."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and finds the engine's banks and manifests.
      @param samples  the samples
      """
      from capsule_studio.core import anim_script, vm_ext
      self.samples, self.scripts, self.extensions = samples, anim_script, vm_ext
      self.texts = [p.read_text(encoding="utf-8") for p in sorted(samples.theirs.rglob("*.canim"))]
      found = [p for p in sorted(samples.engine.rglob("*.json")) if '"capsule.vm-ext/1"' in p.read_text(encoding="utf-8", errors="replace")]
      self.manifests = [(p.name, json.loads(p.read_text(encoding="utf-8"))) for p in found]
      for source in ("script_natives_sources.cpp",):
         samples.write(f"machines/{source}", (samples.engine / "tests/data/vm_ext" / source).read_bytes())
      for name in ("ext.json", "anim_alias_vm_ext.json"):
         samples.write(f"machines/{name}", next(m for n, m in self.manifests if n.startswith("anim_alias")))
      self.usage = [json.loads((samples.engine / "tests/data/vm_ext/script_usage.json").read_text(encoding="utf-8"))]
      self.folder, self.count = samples.theirs / "machines", 0

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  how often banks and lists are asked for
      @return them
      """
      for _ in range(rounds):
         for i in range(TEXTS):
            yield self.bank(rng, "canim", (self.texts[i] if i < len(self.texts) else self.text(rng)).encode())
         for _ in range(BINARIES):
            yield self.bank(rng, "bin", self.binary(rng))
         for _ in range(LISTS):
            yield self.listed(rng)
      yield self.game()

   def text(self, rng: random.Random) -> str:
      """!A script made of random lines, or one of the engine's with a few changed.
      @param rng  the random source
      @return the text
      """
      if rng.random() < 0.6:
         good = [line for line in LINES if not line.startswith(".") and len(line) > 4] if rng.random() < 0.6 else list(LINES)
         return START + "\n".join("   " + rng.choice(good) for _ in range(rng.randrange(1, 14))) + "\n   end\n"
      lines = rng.choice(self.texts).split("\n")
      for _ in range(rng.randrange(1, 4)):
         at = rng.randrange(len(lines))
         if rng.random() < 0.5:
            lines[at] = rng.choice(LINES)
         else:
            del lines[at]
      return "\n".join(lines)

   def binary(self, rng: random.Random) -> bytes:
      """!A bank with some bytes changed.
      @param rng  the random source
      @return its bytes
      """
      tool = self.scripts.bank_tool()
      data = bytearray(tool.assemble(self.texts[-1] if rng.random() < 0.7 else START + "create_sprite T:ball 1 [1, 2]\n end\n",
                                     indexed=rng.random() < 0.5, base=self.folder))
      for _ in range(rng.choice((0, 1, 1, 2, 5))):
         data[rng.randrange(8 if rng.random() < 0.9 else 0, len(data))] = rng.choice((0, 1, 4, 5, 12, 64, 200, 255, rng.randrange(256)))
      return bytes(data[:rng.randrange(len(data))] if rng.random() < 0.05 else data)

   def bank(self, rng: random.Random, ending: str, content: bytes) -> Case:
      """!A bank and some runs of its scripts.
      @param rng      the random source
      @param ending   the file's
      @param content  its bytes
      @return the case
      """
      self.count += 1
      path = self.samples.write(f"machines/bank{self.count}.{ending}", content)
      lives = {n: [rng.randrange(1, 40), rng.choice((None, 0, 2, 9)), rng.choice((0, -1, 3))]
               for n in ("ball", "orbit", "tone", "ghost", "flash") if rng.random() < 0.4}
      runs = [{"script": rng.randrange(5), "life": rng.choice((1, 5, 30)), "sound": rng.choice((0, 0, 12)), "limit": rng.choice((1, 90, 200)),
               "lives": lives} for _ in range(3)]
      return ({"call": "asset script bank", "path": self.samples.asked(path), "runs": runs},
              judged(lambda: self.described(path, runs)))

   def described(self, path: Path, runs: list[Json]) -> Json:
      """!A bank as the probe describes it.
      @param path  the file
      @param runs  the settings of its runs
      @return its contents and the runs
      """
      s = self.scripts
      with contextlib.chdir(path.parent):   # the editor looks for a text's manifests in the current folder
         bank = s.load_bank(path)
      lanes = s.COMMAND_LANES
      commands = judged(lambda: [[c.address, c.name, s.command_text(bank, c), c.size, c.operands,
                                  lanes.get(c.name, "game" if c.op >= 0x40 else "control")] for c in s.listing(bank)])
      return [bool(bank.flags & 1), bank.scripts, bank.symbols, [[k, *v] for k, v in sorted(bank.opcodes.items())], commands,
              s.problems(bank), [self.ran(bank, run) for run in runs]]

   def ran(self, bank: Json, run: Json) -> Json:
      """!A run of a script.
      @param bank  the bank
      @param run   its settings
      @return its frames, commands and visuals
      """
      s = self.scripts
      done = s.run_script(bank, run["script"], {n: s.Lifetime(*v) for n, v in run["lives"].items()}, s.Lifetime(run["life"]),
                          run["sound"], run["limit"])
      states = [[t.frame, t.pc, t.waiting, t.frames_to_wait, t.active, t.args, t.stack, t.visual_count, t.sound_count, t.ran, t.error]
                for t in done.states]
      return [states, [[e.frame, e.lane, e.address, e.name, e.text, e.note] for e in done.events],
              [[v.lane, v.name, v.made, v.finished, v.address] for v in done.visuals],
              [v.name for v in done.alive_at(len(done.states) // 2)]]

   # -- extensions ------------------------------------------------------------------------------------------------

   def listed(self, rng: random.Random) -> Case:
      """!A list of one or more manifests, some of them damaged.
      @param rng  the random source
      @return the case
      """
      self.count += 1
      chosen = rng.sample(self.manifests, rng.choice((1, 1, 1, 2, 3)))
      paths = []
      for name, data in chosen:
         made = damaged(rng, data, ()) if rng.random() < 0.7 else data
         if rng.random() < 0.3:
            made = damaged(rng, made, ())
         if rng.random() < 0.3 and isinstance(made.get("dispatch"), dict) and name.startswith("script_natives"):
            made = {**made, "dispatch": {**made["dispatch"], "sources": ["../script_natives_sources.cpp"]}}
         paths.append(self.samples.write(f"machines/{self.count}/{name}", made))
      usage = []
      for i in range(rng.choice((0, 1, 1, 2))):
         names = [str(o.get("name")) for _n, m in chosen for o in m.get("ops", [])]
         record: Json = rng.choice((self.usage[0], {"schema": "capsule.vm-usage/1", "vm": rng.choice(("anim", "battle", "script")), "bank": "b",
                                                    "ops": {rng.choice(names + ["odd", "delay"]): rng.randrange(5) for _ in range(4)}},
                                    {"schema": "capsule.vm-usage/1", "vm": "battle", "table": "ai", "ops": {"x": 1}}))
         usage.append(self.samples.write(f"machines/{self.count}/usage{i}.json", damaged(rng, record, ()) if rng.random() < 0.3 else record))
      sizes = self.samples.write(f"machines/{self.count}/sizes.txt", self.sizes(rng, chosen).encode()) if rng.random() < 0.5 else None
      text = rng.choice(("", "a", "JUMP", "game", "zz"))
      asked = self.samples.asked
      return ({"call": "asset extensions", "manifests": [asked(p) for p in paths], "usage": [asked(p) for p in usage],
               "sizes": sizes and asked(sizes), "text": text}, judged(lambda: self.shown(paths, usage, sizes, text)))

   def sizes(self, rng: random.Random, chosen: list[Json]) -> str:
      """!A listing of symbol sizes.
      @param rng     the random source
      @param chosen  the manifests' names and data
      @return its text
      """
      names = [str(o.get("symbol", o.get("name"))) for _n, m in chosen for o in m.get("ops", [])]
      owners = [r for _n, m in chosen for v in m.get("dispatch", {}).get("owners", {}).values() for r in ([v] if isinstance(v, str) else v)]
      spaces = owners + ["game", "(anonymous namespace)", "a::(anonymous namespace)", "game::deep"]
      return "\n".join(rng.choice((
         f"0800{i:04x} {rng.randrange(1, 900):08x} {rng.choice('tTwWdB')} {rng.choice(spaces)}::{rng.choice(names)}(int, a::b*) [clone .part.0]",
         f"0800{i:04x} {rng.randrange(1, 900):08x} t {rng.choice(names)}.constprop.0", f"         U {rng.choice(names)}", ""))
                       for i in range(60)) + "\n"

   def shown(self, paths: list[Path], usage: list[Path], sizes: Path | None, text: str) -> Json:
      """!A list as the probe describes it.
      @param paths  the manifests
      @param usage  the usage records
      @param sizes  the size listing
      @param text   a text to look for
      @return its rows, checks, progress, report and the rows with the text
      """
      ext = self.extensions.load(paths, usage, sizes)
      rows = [[r.table, r.id, r.name, r.kind, r.manifest, r.owner, r.tier, r.waits, r.size, r.symbol, r.reason, r.operands, r.steps,
               r.parity, r.glitch, r.uses, r.gba_bytes, r.implemented, r.milestone, r.owner_bytes] for r in ext.rows]
      progress = [[s.table, s.ops, s.generic, s.aliases, s.alias_percent, s.natives, s.proven, s.unused] for s in ext.summary()]
      return [rows, ext.errors, ext.warnings, progress, self.extensions.report_text(ext),
              [r.name for r in ext.filtered(None, ("native", "alias"), text)]]

   def game(self) -> Case:
      """!The files of a game's script machine.
      @return the case
      """
      for name in ("game/b/x/natives_vm_ext.json", "game/b.c/natives_vm_ext.json", "game/z/natives_vm_ext.json", "build/k/scripts_usage.json"):
         self.samples.write(f"machines/{name}", {})
      folders = [self.folder / "game", self.folder / "build"]
      manifests, usage = self.extensions.game_files(folders)
      return ({"call": "asset extension game", "engine": str(self.samples.engine), "folders": [self.samples.asked(f) for f in folders]},
              [[str(manifests[0]), self.samples.asked(manifests[1])], [self.samples.asked(u) for u in usage]])


def judged(run: Callable[[], Json]) -> Json:
   """!A result, or a refusal with the words of the error it comes from.
   @param run  the function
   @return the result as JSON holds it
   """
   try:
      return json.loads(json.dumps(run()))
   except Exception as error:   # every refusal, whatever its class
      return {"error": str(error), "kind": type(error).__name__}


def agrees(ours: Json, theirs: Json) -> bool:
   """!Whether two answers mean the same.
   @param ours    Turquoise's answer
   @param theirs  the Python editor's
   @return whether they agree
   """
   if isinstance(theirs, dict) and "error" in theirs:
      return isinstance(ours, dict) and "error" in ours and (
         ours["error"] == theirs["error"] or bool(PYTHON_WORDS.search(theirs["error"])))
   if isinstance(theirs, list) and isinstance(ours, list):
      return len(ours) == len(theirs) and all(agrees(a, b) for a, b in zip(ours, theirs))
   return bool(ours == theirs)
