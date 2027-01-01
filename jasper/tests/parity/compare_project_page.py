#!/usr/bin/env python3
"""!Compares ProjectJasper's Project page with the Python editor's (editor/capsule_studio/core).

Both get the same random changes: of field profiles, code pages and build settings. The texts of the engine's sample
games, and the characters a page lacks for them, are compared too.

   python3 jasper/tests/parity/compare_project_page.py --engine ENGINE --probe BUILD/jasper_probe
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## A request to the probe, and the Python editor's answer.
Asked = tuple[JsonDict, Any]

## The toolkit's folder with the Python editor (this file is in jasper/tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
## Names of hooks and parts asked for, wrong ones too.
NAMES = ("cover", "arrive_a", "b2", "", "9lives", "two words", "Größe", "tail", "head", "class")
## Characters and texts a page is given.
CHARACTERS = ("é", "e\u0301", "A", " ", "7", "ab", "’", "日", "q\u0323", "", "\n", "É", "…")
## Values build settings are given.
VALUES = (0, 1, 2, 3, 7, 8, 16, 32, 33, 64, 128, 255, 256, 1024, 4096, 16384, 65536, 1 << 20, -1, "0x4014", "0x2000",
          "12", "0x", "many", 2.0, True)
## Changes made one after the other before starting from the first data again.
CHAIN = 25
## Outputs of the build's check of an exclusion manifest.
FINDINGS = ("warning: module x: gone\nexclude_check: 0 errors\n", "error: op y: used\nnote: fine\n", "", "warning:\n")
## Symbols of a linked program.
SYMBOLS = ("_ZN7capsule3seq4playEv", "_ZN7capsule5clock3nowEv", "main", "_ZN7capsule6battleL5tableE", "memcpy",
           "_ZN12_GLOBAL__N_14nameE", "_ZN7capsule4text12_GLOBAL__N_15drawEiPKc", "_ZTVN7capsule5video6WindowE",
           "_ZNK7capsule9overworld6Runner4stepEv", "_ZZN7capsule3seq4playEvE5count", "_ZN7capsule4gameE",
           "_ZGVN7capsule5audio5mixerE", "_ZN7capsule7storage3BoxILi4EE3putEh", "_ZThn4_N7capsule6growth1A1fEv",
           "_ZN7capsule3vmt3runEv", "_Z5helpi", "_ZN7capsuleL1xE", "_ZN7capsule8bestiary4SeenC1Ev", "_ZN", "_Znwj",
           "_ZN7capsule6screen5ArenaD2Ev", "_ZSt4swapIiEvRT_S1_", "_ZN7capsule4core99")
## Lines of a CMake cache.
CACHE_LINES = ("# A comment", "//Help", "CAPSULE_GBA_MEMORY_CHECKS:BOOL=OFF", "CAPSULE_GBA_MEMORY_CHECKS:BOOL=yes",
               "CAPSULE_GBA_STACK_RESERVE:STRING=1024", "CAPSULE_GBA_STACK_RESERVE:STRING=0x400",
               "CAPSULE_GBA_STACK_RESERVE:STRING=lots", "CAPSULE_SCREEN_ARENA_BYTES:STRING=",
               "CAPSULE_PLATFORM:STRING=gba",
               "CAPSULE_SCREEN_ARENA_BYTES:STRING=8192", "CMAKE_TOOLCHAIN_FILE:FILEPATH=/opt/devkitpro/cmake/GBA.cmake",
               "A-ADVANCED:INTERNAL=1", "\"odd name\":STRING=x", "EMPTY:STRING=", "", "no entry")
## Lines of a build log; {a}, {b} and {n} become numbers.
LOG_LINES = ("[3/9] GBA memory (game{n}): EWRAM {a} of 262144 B (0 B free); IWRAM code + data 31000 of 32768 B, "
             "stack {b} B (reserve 2048 B)", "ld: GBA memory: IWRAM leaves too little stack.", "ninja: build stopped",
             "GBA memory (g{n}): EWRAM {a} of 262144 B (0 B free); IWRAM code + data {a} of 32768 B, stack {b} B "
             "(reserve 512 B) - DOES NOT FIT", "x: GBA memory: EWRAM is {a} B over; ", "GBA memory (half")
## Mismatches printed.
MAX_SHOWN = 5
## Characters of an answer printed.
SHOWN_LENGTH = 700


def outcome(work: Callable[[], Any]) -> Any:
   """!What a change gives, or its refusal.
   @param work  the change
   @return the answer
   """
   try:
      return work()
   except (Exception, SystemExit) as error:   # every refusal, whatever its class
      return {"error": str(error)}


class Editor:
   """!The Python editor's code behind the page."""

   def __init__(self, engine: Path) -> None:
      """!Loads the editor's modules.
      @param engine  the engine checkout
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      from capsule_studio.core import codepage, document, field_profile, project
      ## The modules compared with.
      self.field, self.pages, self.project, self.document = field_profile, codepage, project, document
      ## The engine checkout.
      self.engine = engine

   # -- field profiles --------------------------------------------------------------------

   def field_read(self, data: JsonDict, part: str | None) -> list[Any]:
      """!What the Field frame tab shows of a profile.
      @param data  the profile
      @param part  the part the tree shows, or None
      @return the values the probe answers with
      """
      f = self.field
      fade, warp, steps = f.fade(data), f.warp(data), f.step_order(data)
      load = warp.get(f.LOAD_FRAMES, 0)
      slow = warp.get(f.FADE_IN, {})
      fade_in = [f.hook_name(slow[f.FADE_IN_WHEN]) if slow else None, slow.get(f.FADE_IN_STEP, 1) if slow else 1]
      return [[[list(row.path), row.label] for row in f.rows(data, part)],
              [(fade or {}).get("style", ""), [list(s) for s in steps], f.no_step_on(data), f.intent(data),
               f.warp_starting(data), load, fade_in, list(f.scripts(data).values()),
               list(f.cell_hooks(data).values())]]

   def paths(self, data: JsonDict, part: str | None) -> list[list[int]]:
      """!Every path of the frame, and some that name nothing.
      @param data  the profile
      @param part  the part, or None
      @return paths
      """
      return [list(row.path) for row in self.field.rows(data, part)] + [[], [99], [0, 0, 5]]

   def field_change(self, rng: random.Random, data: JsonDict) -> tuple[Asked, JsonDict]:
      """!A random change of a profile.
      @param rng   the random source
      @param data  the profile, which stays
      @return ((request, answer), the profile after it)
      """
      f = self.field
      stages, conditions = f.vocabulary()
      steps, hooked, kinds = f.step_vocabulary()
      part = rng.choice([None, None, *f.part_names(data)])
      at, name, number = rng.choice(self.paths(data, part)), rng.choice(NAMES), rng.randrange(-1, 9)
      hook, on = name or None, rng.random() < 0.5
      condition = rng.choice([*conditions, "!" + conditions[0], f"hook_if:{name}", "nonsense"])
      item = rng.choice([*stages, f"hook:{name}", f"part:{name}", "end", f.new_choice(condition)])
      names = [rng.choice(NAMES[:3]) for _ in range(rng.randrange(3))] + ([name] if rng.random() < 0.2 else [])
      d = copy.deepcopy(data)
      warp_key = rng.choice(list(f.warp_choices()))
      # The Python editor adds after an item that isn't there; the tab never asks for that.
      place = at if at != [99] else []
      choices: dict[str, tuple[JsonDict, Callable[[], Any]]] = {
         "insert": ({"at": place, "item": item, "part": part},
                    lambda: list(f.insert_item(d, tuple(place), item, part))),
         "branch": ({"at": at, "name": condition if on else None, "part": part},
                    lambda: list(f.add_branch(d, tuple(at), condition if on else None, part))),
         "condition": ({"at": at, "name": condition, "part": part},
                       lambda: f.set_condition(d, tuple(at), condition, part)),
         "remove": ({"at": at, "part": part}, lambda: f.remove(d, tuple(at), part)),
         "move": ({"at": at, "part": part, "number": 1 if on else -1},
                  lambda: list(f.move(d, tuple(at), 1 if on else -1, part))),
         "add part": ({"name": name}, lambda: f.add_part(d, name)),
         "remove part": ({"name": name}, lambda: f.remove_part(d, name)),
         "intent": ({"name": hook}, lambda: f.set_intent(d, hook)),
         "starting": ({"name": hook}, lambda: f.set_warp_starting(d, hook)),
         "load frames": ({"number": number}, lambda: f.set_load_frames(d, number)),
         "load hook": ({"number": number, "name": hook}, lambda: f.set_load_frame_hook(d, number, hook)),
         "field runs": ({"on": on}, lambda: f.set_field_runs(d, on)),
         "spotters": ({"on": on}, lambda: f.set_spotters_stop(d, on)),
         "fade in": ({"name": hook, "number": number}, lambda: f.set_fade_in(d, hook, number)),
         "warp hooks": ({"key": (key := rng.choice(("leave", "covered_until", "arrive"))), "names": names},
                        lambda: f.set_warp_hooks(d, key, names)),
         "warp hook": ({"key": (one := rng.choice(("arrive_with", "exit_hook"))), "name": hook},
                       lambda: f.set_warp_hook(d, one, hook)),
         "warp choice": ({"key": warp_key, "name": (value := rng.choice([*f.warp_choices()[warp_key], "sideways"]))},
                         lambda: f.set_warp_choice(d, warp_key, value)),
         "style": ({"name": (style := rng.choice([None, *f.fade_styles()]))}, lambda: f.set_fade_style(d, style)),
         "fade number": ({"key": (field := rng.choice(("frames", "delta", "hold"))), "number": number},
                         lambda: f.set_fade_value(d, field, number)),
         "fade flag": ({"key": (flag := rng.choice(("alternate", "from_shown", "first_at_once"))), "on": on},
                       lambda: f.set_fade_value(d, flag, on)),
         "add step": ({"key": (step := rng.choice([*steps, *hooked])), "name": hook},
                      lambda: f.add_step_item(d, step, hook)),
         "remove step": ({"number": abs(number)}, lambda: f.remove_step_item(d, abs(number))),
         "move step": ({"number": abs(number), "on": on}, lambda: f.move_step_item(d, abs(number), 1 if on else -1)),
         "no step": ({"names": (ticked := [k for k in kinds if rng.random() < 0.3])},
                     lambda: f.set_no_step_on(d, ticked)),
         "script hook": ({"key": (moment := rng.choice(("start", "end", "stop", "release"))), "name": hook},
                         lambda: f.set_script_hook(d, moment, hook)),
         "cell hook": ({"key": (edit := rng.choice(("metatile", "movement", "other"))), "name": hook},
                       lambda: f.set_cell_hook(d, edit, hook)),
      }
      call = rng.choice(list(choices))
      values, work = choices[call]
      request = {"call": "field", "do": call, "data": data, **values}

      def answer() -> list[Any]:
         """!Makes the change and reads the profile again."""
         made = work()
         return [d, made, *self.field_read(d, values.get("part")), f.check(d)]
      answered = outcome(answer)
      return (request, answered), data if isinstance(answered, dict) else d

   # -- code pages ------------------------------------------------------------------------

   def page_change(self, rng: random.Random, data: JsonDict) -> tuple[Asked, JsonDict]:
      """!A random change of a code page.
      @param rng   the random source
      @param data  the page, which stays
      @return ((request, answer), the page after it)
      """
      doc = self.document.Document(copy.deepcopy(data), None, self.pages.SCHEMA)
      call, text = rng.choice(("set", "set", "unset", "alias", "remove alias")), rng.choice(CHARACTERS)
      code, target = rng.choice((rng.randrange(0x20, 0x90), rng.randrange(0xFA))), rng.choice(("'", "...", "é", "日"))

      def answer() -> JsonDict:
         """!Makes the change."""
         if call == "set":
            self.pages.set_code(doc, code, text)
         elif call == "unset":
            self.pages.unset_code(doc, code)
         else:
            self.pages.set_alias(doc, text, target if call == "alias" else None)
         return doc.data
      answered = outcome(answer)
      request = {"call": "code page", "do": call, "code": code, "text": text, "target": target, "data": data}
      return (request, answered), data if set(answered) == {"error"} else answered

   def game_texts(self, path: Path, page: JsonDict) -> Asked:
      """!A game's texts and what a page lacks for them.
      @param path  its project.json
      @param page  the page
      @return (request, answer)
      """
      def answer() -> list[Any]:
         """!Reads the texts."""
         project, checked = self.pages.open_project(path), self.pages.check(page)
         return [[list(use) for use in self.pages.texts(project)],
                 [[c, uses] for c, uses in self.pages.missing(project, checked).items()],
                 "".join(self.pages.font_problems(project, checked))]
      return {"call": "game texts", "path": str(path), "engine": str(self.engine), "page": page}, outcome(answer)

   # -- build settings --------------------------------------------------------------------

   def setting_change(self, rng: random.Random, build: JsonDict) -> tuple[Asked, JsonDict]:
      """!A random change of a build setting.
      @param rng    the random source
      @param build  the project's "build", which stays
      @return ((request, answer), the "build" after it)
      """
      p = self.project
      doc = self.document.Document({"schema": p.SCHEMA, "build": copy.deepcopy(build)}, None, p.SCHEMA)
      key, value = rng.choice(list(p.settings_tool().BY_KEY)), rng.choice([None, *VALUES])

      def answer() -> list[Any]:
         """!Makes the change and reads the settings again."""
         p.clear_setting(doc, key) if value is None else p.set_setting(doc, key, value)
         return [doc.data.get("build"), [list(x) for x in p.problems(doc)],
                 [[r.key, r.value, r.given, r.error] for r in p.rows(doc)]]
      answered = outcome(answer)
      request = {"call": "build settings", "build": build, "key": key, "value": value}
      return (request, answered), build if isinstance(answered, dict) else answered[0] or {}


def without_place(answer: Any) -> Any:
   """!Cuts the path off a refusal of one that names nothing: Jasper names its first wrong part.
   @param answer  an answer
   @return the answer without it
   """
   if isinstance(answer, dict) and str(answer.get("error", "")).startswith("no node at"):
      return {"error": "no node"}
   return answer


def random_names(rng: random.Random, names: list[str], share: float) -> list[str]:
   """!Some of a list's names, in any order.
   @param rng    the random source
   @param names  the list
   @param share  how likely each is taken
   @return the names
   """
   taken = [name for name in names if rng.random() < share]
   rng.shuffle(taken)
   return taken


class Builds:
   """!Made-up build folders, and what the Python editor reads from them."""

   def __init__(self, engine: Path, folder: Path) -> None:
      """!Loads the editor's modules.
      @param engine  the engine checkout
      @param folder  an empty folder
      """
      from capsule_studio.core import exclusion, gba_memory
      ## The modules compared with.
      self.usage, self.memory = exclusion, gba_memory
      ## The engine checkout.
      self.engine = engine
      ## Where the builds go.
      self.folder = folder
      ## Folders made.
      self.count = 0

   def new_folder(self) -> Path:
      """!A folder for one build.
      @return it
      """
      self.count += 1
      made = self.folder / f"build{self.count}"
      (made / "usage").mkdir(parents=True)
      return made

   def exclusions(self, rng: random.Random, share: float) -> JsonDict:
      """!A random exclusion manifest.
      @param rng    the random source
      @param share  how likely each item is in it
      @return the manifest
      """
      tool = self.usage.tools()[1]
      lists = {"modules": sorted(tool.EXCLUDABLE_MODULES), "script_ops": list(tool.script_ops()),
               **{key: list(names) for key, (_category, names) in self.usage.effect_lists().items()}}
      made = {"schema": tool.SCHEMA, "game": "tiny", "generated_from": "usage/tiny.json"}
      for key, names in lists.items():
         made[key] = [{"name": n, "reason": f"why {n}"} for n in random_names(rng, names, share)]
      return made

   def ask_usage(self, rng: random.Random) -> Asked:
      """!What a random build says a game uses.
      @param rng  the random source
      @return (request, answer)
      """
      e, build = self.usage, self.new_folder()
      tool = e.tools()[1]
      modules = sorted({*tool.EXCLUDABLE_MODULES, "core", "video", "overworld", "battle", "text", "clock"})
      used = {"script.op": {op: rng.randrange(1, 9) for op in random_names(rng, list(tool.script_ops()), 0.4)}}
      for _key, (category, names) in e.effect_lists().items():
         used[category] = {n: rng.randrange(1, 9) for n in random_names(rng, list(names), 0.4)}
      report = {"schema": e.tools()[0].RECORD_SCHEMA, "game": "tiny", "used": used,
                "modules": {m: {"used": rng.random() < 0.5, "by": random_names(rng, ["base", "map", "script.op"], 0.5)}
                            for m in random_names(rng, modules, 0.8)}}
      (build / "usage" / "tiny.json").write_text(json.dumps(report), encoding="utf-8")
      if rng.random() < 0.8:
         (build / "usage" / "tiny.exclude.json").write_text(json.dumps(self.exclusions(rng, 0.3)), encoding="utf-8")
      if rng.random() < 0.5:
         (build / "usage" / "tiny.exclude-check.txt").write_text(rng.choice(FINDINGS), encoding="utf-8")
      if rng.random() < 0.7:
         lines = [f"{rng.randrange(1 << 27):08x} {rng.randrange(1, 4096):08x} {rng.choice('TtDdBbRrW')} {name}"
                  for name in random_names(rng, list(SYMBOLS), 0.7)]
         (build / "capsule_tiny.nm").write_text("\n".join([*lines, "03000000 a __absolute", "junk"]) + "\n",
                                                encoding="utf-8")
      manifest = self.exclusions(rng, 0.2) if rng.random() < 0.6 else None
      chosen = {key: [i["name"] for i in value] for key, value in self.exclusions(rng, 0.2).items()
                if isinstance(value, list)}

      def answer() -> list[Any]:
         """!Reads the build."""
         read = e.read_build(build, "tiny")
         effect = {key: names for key, names in chosen.items() if key in e.effect_lists()}
         return [[[r.name, r.used_by, r.excludable, r.suggested, r.game_code, r.excluded, r.gba_bytes]
                  for r in e.module_rows(read, manifest)],
                 [[r.name, r.emitted, r.suggested, r.excluded] for r in e.op_rows(read, manifest)],
                 [[r.key, r.name, r.uses, r.suggested, r.excluded, r.core] for r in e.effect_rows(read, manifest)],
                 [list(f) for f in read.findings],
                 e.build_manifest(read, chosen["modules"], chosen["script_ops"], manifest, effect)]
      request = {"call": "build usage", "engine": str(self.engine), "build": str(build), "game": "tiny",
                 "manifest": manifest, "chosen": chosen}
      return request, outcome(answer)

   def ask_memory(self, rng: random.Random) -> Asked:
      """!The memory settings of a random build folder and what a random log says.
      @param rng  the random source
      @return (request, answer)
      """
      m, build = self.memory, self.new_folder()
      cache = "".join(line + "\n" for line in random_names(rng, list(CACHE_LINES), 0.4))
      (build / "CMakeCache.txt").write_text(cache, encoding="utf-8")
      log = "".join(rng.choice(LOG_LINES).format(a=rng.randrange(300000), b=rng.randrange(-500, 4000), n=k % 3) + "\n"
                    for k in range(rng.randrange(8)))
      change, size = rng.choice(("checks", "reserve", "arena")), rng.choice((0, 1, 1024, 4096, 5000, 32768, 40000))
      arena = rng.choice((0, 4096, 65536))

      def answer() -> list[Any]:
         """!Reads the folder and the log, then changes the cache. A failure logged twice counts once here."""
         s, (reports, notes) = m.settings(build), m.parse_log(log)
         programs = [[r.name, r.ewram_free, r.stack, r.reserve, r.fits, r.problems(), m.arena_share(r, arena)]
                     for r in reports]
         value = {"checks": "ON" if size else "OFF", "reserve": str(size), "arena": str(size) if size else ""}[change]
         m.set_cache(build, {"checks": m.CHECKS, "reserve": m.RESERVE, "arena": m.ARENA}[change], value)
         changed = (build / "CMakeCache.txt").read_text(encoding="utf-8")
         (build / "CMakeCache.txt").write_text(cache, encoding="utf-8")
         return [[s.checks, s.reserve, s.arena, s.gba], programs, list(dict.fromkeys(notes)), changed]
      request = {"call": "build memory", "engine": str(self.engine), "build": str(build), "log": log, "do": change,
                 "bytes": size, "arena": arena}
      return request, outcome(answer)


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Jasper's Project page with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=500)
   parser.add_argument("--seed", type=int, default=1)
   options = parser.parse_args()
   rng = random.Random(options.seed)
   editor = Editor(options.engine.resolve())
   page = json.loads(editor.pages.encoder().DEFAULT_PATH.read_text(encoding="utf-8"))
   asked: list[Asked] = []
   last_page = page
   for change, start in ((editor.field_change, editor.field.engine_default()), (editor.page_change, page),
                         (editor.setting_change, {})):
      data = start
      for k in range(options.rounds):
         data = data if k % CHAIN else start
         one, data = change(rng, data)
         asked.append(one)
         last_page = data if change == editor.page_change else last_page
   small = {**page, "ranges": [{"first": "0x20", "chars": "".join(map(chr, range(0x20, 0x5B)))}]}
   for path in sorted(editor.engine.glob("**/reference/project.json")):
      asked += [editor.game_texts(path, used) for used in (page, small, last_page)]
   with tempfile.TemporaryDirectory() as folder:
      builds = Builds(options.engine.resolve(), Path(folder))
      asked += [ask(rng) for ask in (builds.ask_usage, builds.ask_memory) for _ in range(options.rounds // 10)]
      return compare(asked, options.probe)


def compare(asked: list[Asked], probe: Path) -> int:
   """!Asks the probe the same and prints what differs.
   @param asked  the requests with the Python editor's answers
   @param probe  the probe
   @return process exit status
   """
   lines = "".join(json.dumps(request, ensure_ascii=False) + "\n" for request, _answer in asked)
   done = subprocess.run([str(probe.resolve())], input=lines, capture_output=True, text=True,
                         encoding="utf-8", check=False)
   # The probe puts what worked under "ok"
   answers = [found.get("ok", found) for found in map(json.loads, filter(None, done.stdout.split("\n")))]
   if len(answers) != len(asked):
      print(f"the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}")
      return 1
   # Written as text, so the order of the keys counts too
   bad = [(q, a, b) for (q, a), b in zip(asked, answers)
          if json.dumps(without_place(a)) != json.dumps(without_place(b))]
   refused = sum(1 for _q, a in asked if isinstance(a, dict) and set(a) == {"error"})
   print(f"{len(asked)} asked, {refused} refused, {len(bad)} mismatches")
   for q, a, b in bad[:MAX_SHOWN]:
      a, b = json.dumps(a, ensure_ascii=False), json.dumps(b, ensure_ascii=False)
      start = max(0, next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), 0) - 60)
      about = {k: str(v)[-80:] for k, v in q.items() if k not in ("data", "engine", "page")}
      print(f"   {about}\n   python:    {a[start:start + SHOWN_LENGTH]}\n   jasper:    {b[start:start + SHOWN_LENGTH]}")
   return 1 if bad else 0


if __name__ == "__main__":
   sys.exit(main())
