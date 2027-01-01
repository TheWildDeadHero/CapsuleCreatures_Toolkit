#!/usr/bin/env python3
"""!Compares the Project page's logic with core/project.py, gba_memory.py, exclusion.py and codepage.py (see parity.py
for how to run it)."""
from __future__ import annotations

import copy
import json
import shutil
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

import parity

## Edited copies per round.
RUNS = 150
## Edits of one run.
STEPS = 5
## Raw values tried for settings.
VALUES = (32, 64, 33, "0x4014", "0X4017", "0x_40", "16", "+16", "1_024", "007", "x", "", 1024, 1028, 1030, 70000, -1,
          0xA000, 24664, True, None, 1.5, [], 2**70)
## Values tried in a build folder's cache.
CACHE_VALUES = ("ON", "off", "OFF", "", "2048", "0x100", "99999", "-1", "x", "1024", "1026", "32768", "TRUE")
## Names a C++ compiler gives symbols.
SYMBOLS = ("_ZN7capsule6script3runEv", "_ZN7capsule5rules4testEi", "_ZGVN7capsule3seq1aE", "_ZTVN7capsule6growth1bE",
           "_ZZN7capsule7storage4openEvE1x", "_ZNK7capsule5audio5Mixer4playEv", "_Z3fooi", "_ZL5g_foo", "main",
           "_ZSt4moveIRiEOT_", "_ZNSt6vectorE", "_ZN12_GLOBAL__N_13fooEv", "_ZN7capsule12_GLOBAL__N_13barEv",
           "_ZN5pocket3runERN7capsule2ui4KeysE", "___ZN7capsule7combine4makeEv_from_arm", "_ZN7capsuleL6g_saveE",
           "_ZN7capsule", "_ZN99abc", "_ZTI", ".text._ZN7capsule6battle4turnEv")


def steps_of(run: Callable[[list[Any]], object], steps: list[Any], refusals: tuple[type[Exception], ...]) -> list[Any]:
   """!Runs edits; a refusal is an answer too.
   @param run       runs one
   @param steps     the edits
   @param refusals  the exceptions that are refusals
   @return an answer for each
   """
   answers: list[Any] = []
   for step in steps:
      try:
         run(step)
         answers.append(None)
      except refusals as e:
         answers.append(f"error: {e}")
   return answers


def settings(data: dict[str, Any], steps: list[Any]) -> dict[str, Any]:
   """!Edits of the build settings, as the probe gives them.
   @param data   the project manifest
   @param steps  the edits
   @return what they answer and leave
   """
   from capsule_studio.core import project
   from capsule_studio.core.document import Document, DocumentError
   doc = Document(data, Path("project.json"), project.SCHEMA)
   calls = {"set": lambda key, raw: project.set_setting(doc, key, raw),
            "clear": lambda key: project.clear_setting(doc, key),
            "wait": lambda name, choice: project.set_waitcnt_fields(doc, {name: choice})}
   answers = steps_of(lambda step: calls[step[0]](*step[1:]), steps, (DocumentError,))
   return {"answers": answers, "data": doc.data, "problems": project.problems(doc),
           "rows": [[r.key, r.value, r.shown, r.given, r.error] for r in project.rows(doc)]}


def compare_settings(both: parity.Both) -> None:
   """!Compares the build settings.
   @param both  both sides
   """
   from capsule_studio.core import project
   tool = project.settings_tool()
   pick = both.random.choice
   keys = [s.key for s in tool.SETTINGS]
   budgets = {"iwram": 1000, "owners": {"capsule::audio": {"ewram": 5}, "(global)": {"iwram_code": "0x10"}}}
   for _ in range(both.rounds * RUNS):
      build: Any = {key: pick(VALUES) for key in keys if pick([True, False, False])}
      if pick([True, False]):
         build["memory_budgets"] = copy.deepcopy(budgets)
         if pick([True, False]):
            both.damage(build["memory_budgets"])
      data = {"schema": project.SCHEMA, "build": pick([build, build, build, build, None, 3])}
      if data["build"] is None and pick([True, False]):
         del data["build"]
      steps = []
      for _ in range(both.random.randint(0, STEPS)):
         name, _shift, _width, choices = pick(tool.WAITCNT_FIELDS)
         steps.append(pick([["set", pick(keys), pick(VALUES)], ["clear", pick(keys)], ["wait", name, pick(choices)],
                            ["wait", name, 5]]))
      both.check("project.settings", lambda d=copy.deepcopy(data), s=steps: settings(d, s), data=data, steps=steps)


def compare_memory(both: parity.Both) -> None:
   """!Compares build folders and memory reports.
   @param both  both sides
   """
   from capsule_studio.core import gba_memory
   pick = both.random.choice

   def edited(path: str, steps: list[Any]) -> list[Any]:
      answers = steps_of(lambda step: gba_memory.set_cache(path, *step), steps, (gba_memory.GbaMemoryError,))
      s = gba_memory.settings(path)
      return [answers, s.checks, s.reserve, s.arena, s.gba, (Path(path) / "CMakeCache.txt").read_text()]

   def rows(reports: list[Any]) -> list[Any]:
      return [[r.name, r.ewram_used, r.ewram_bytes, r.iwram_used, r.iwram_bytes, r.stack, r.reserve, r.fits,
               r.problems(), gba_memory.arena_share(r, 32768)] for r in reports]

   names = [gba_memory.CHECKS, gba_memory.RESERVE, gba_memory.ARENA]
   for _ in range(both.rounds * RUNS // 3):
      with tempfile.TemporaryDirectory() as folder:
         cache = ["# made", "CMAKE_NM:FILEPATH=/nowhere", "", "//help"]
         cache += [f"{name}:STRING={pick(CACHE_VALUES)}" for name in names if pick([True, False])]
         cache += pick([[], ["CAPSULE_GBAFIX:FILEPATH=x"], ["CMAKE_TOOLCHAIN_FILE:PATH=C:/x/Gba.cmake"],
                        ["CMAKE_TOOLCHAIN_FILE:PATH=/opt/devkitARM/x.cmake"],
                        ["CMAKE_TOOLCHAIN_FILE:PATH=/gba/x.cmake"]])
         steps = [[pick(names), pick(CACHE_VALUES)] for _ in range(both.random.randint(0, STEPS))]
         text = "\n".join(cache) + "\n"
         for side in ("python", "jade"):
            (Path(folder) / side).mkdir()
            (Path(folder) / side / "CMakeCache.txt").write_text(text)
         both.check("project.build_folder", lambda f=folder, s=steps: edited(f"{f}/python", s), path=f"{folder}/jade",
                    steps=steps, note=text)
         both.check("project.build_folders", lambda f=folder: [str(p) for p in gba_memory.build_folders(f)],
                    path=folder)
   number = both.random.randint
   for _ in range(both.rounds * RUNS // 3):
      report = gba_memory.Report("a game", number(1, 300000), 262144, number(0, 40000), 32768, number(-5, 9000), 2048)
      text = "\n".join(["[1/2] Linking", report.line(), "x: error: GBA memory: IWRAM code + data leave no stack. ;",
                        "GBA memory: EWRAM is too full", report.line().replace("EWRAM", "?")])
      both.check("project.memory_log", lambda t=text: [rows(gba_memory.parse_log(t)[0]), gba_memory.parse_log(t)[1]],
                 text=text)
      symbols = {"__sbss_end__": 0x02000000 + number(1, 300000), "__iheap_start": 0x03000000 + number(0, 40000),
                 "__sp_usr": 0x03007F00}
      listing = "\n".join(f"{at:08x} {pick('ABT')} {name}" for name,
                          at in symbols.items() if pick([True] * 9 + [False]))
      both.check("project.memory_symbols",
                 lambda t=listing: rows([gba_memory.report_from_symbols(t, "game", 2048)]), text=listing, reserve=2048)


def compare_usage(both: parity.Both) -> None:
   """!Compares what a build used and the manifest of what a game leaves out.
   @param both  both sides
   """
   from capsule_studio.core import exclusion, project
   usage, exclude = exclusion.tools()
   memory = usage.sibling("usage_memory")
   for name in SYMBOLS:
      both.check("project.scopes", lambda n=name: memory.namespace_path(n), name=name)
   pick = both.random.choice
   modules = usage.engine_modules()
   lists: dict[str, list[str]] = {"modules": list(exclude.EXCLUDABLE_MODULES) + ["script"],
                                  "script_ops": exclude.script_ops(),
                                  **{key: list(names) for key, (_c, names) in exclude.EFFECT_LISTS.items()}}

   def some(names: list[str]) -> list[str]:
      return both.random.sample(names, both.random.randint(0, min(len(names), STEPS)))

   def manifest() -> dict[str, Any]:
      return {"schema": exclude.SCHEMA, "game": "game", "generated_from": pick(["usage/game.json", "x"]),
              **{key: [{"name": n, **pick([{}, {"reason": "why"}, {"reason": ""}])} for n in some(names)]
                 for key, names in lists.items()}}

   def read(folder: str, chosen: dict[str, list[str]], filters: list[list[Any]]) -> dict[str, Any]:
      doc = project.open_project(Path(folder) / "reference" / "project.json")
      build = exclusion.read_build(folder, exclusion.game_name(doc))
      old = exclusion.read_manifest(doc)
      out = {"modules": [[m.name, m.used_by, m.excludable, m.suggested, m.game_code, m.gba_bytes]
                         for m in exclusion.module_rows(build, old)],
             "ops": [["script_ops", o.name, o.emitted, o.suggested] for o in exclusion.op_rows(build, old)],
             "effects": [[e.key, e.name, e.uses, e.suggested] for e in exclusion.effect_rows(build, old)],
             "findings": build.findings}
      effects = exclusion.effect_rows(build, old)
      out["core"] = [e.name for e in effects if e.core]
      out["filtered"] = [[f"{exclusion.effect_kind(e)} {e.name}"
                          for e in exclusion.filter_effect_rows(effects, text, kind or "", state or "")]
                         for text, kind, state in filters]
      made = exclusion.build_manifest(build, chosen["modules"], chosen["script_ops"], old,
                                      {k: v for k, v in chosen.items() if k in exclude.EFFECT_LISTS})
      path, added = exclusion.save(doc, made)
      return {**out, "saved": [added, path.read_text(encoding="utf-8"), doc.data]}

   for _ in range(both.rounds * RUNS // 3):
      with tempfile.TemporaryDirectory() as folder:
         base = Path(folder) / "python"
         (base / "usage").mkdir(parents=True)
         (base / "reference").mkdir()
         used = {"script.op": {n: pick([0, 3]) for n in some(lists["script_ops"])},
                 "effect.op": {n: 2 for n in some(lists["effect_ops"])}}
         by = {m: pick([[], ["script"], ["script", "text"]]) for m in modules}
         report = {"schema": usage.REPORT_SCHEMA, "game": "game", "used": used,
                   "modules": {m: {"used": bool(v), "by": v} for m, v in by.items()}}
         (base / "usage" / "game.json").write_text(json.dumps(report))
         manifest_file = pick([None, None, "reference/exclude.json", "other.json", 3])
         (base / "reference" / "project.json").write_text(json.dumps(
            {"schema": project.SCHEMA, "name": pick(["game"] * 9 + [None]), "exclude": manifest_file}
            if manifest_file else {"schema": project.SCHEMA, "name": "game"}))
         for name, wanted in ((manifest_file, True), ("usage/game.exclude.json", pick([True, False]))):
            if isinstance(name, str) and wanted:
               made = manifest()
               if pick([True] + [False] * 5):
                  both.damage(made)
               (base / name).write_text(json.dumps(made))
         if pick([True, False]):
            (base / "usage" / "game.exclude-check.txt").write_text(
               "error: a\nwarning: b: c\nnote: d\nexclude_check: 1\n")
         if pick([True, False]):
            (base / "deep").mkdir()
            (base / "deep" / "capsule_game.nm").write_text("\n".join(
               f"{both.random.randrange(2**28):08x} {both.random.randrange(500):08x} {pick('TtBdUaA')} {name}"
               for name in SYMBOLS) + "\n00000000 T short\n")
         shutil.copytree(base, Path(folder) / "jade")
         chosen = {key: some(names) for key, names in lists.items()}
         filters = [[pick(["", "", "move", " Push ", "x"]), pick([None, *exclusion.EFFECT_LIST_TITLES.values()]),
                     pick([None, *exclusion.EFFECT_STATES])] for _ in range(STEPS)]
         both.check("project.usage", lambda b=str(base), c=chosen, f=filters: read(b, c, f), exact_errors=False,
                    filters=filters,
                    folder=f"{folder}/jade", project=f"{folder}/jade/reference/project.json", chosen=chosen)


def compare_code_pages(both: parity.Both) -> None:
   """!Compares the texts of games and edits of code pages.
   @param both  both sides
   """
   from capsule_studio.core import codepage
   from capsule_studio.core.document import Document, DocumentError
   for path in sorted(both.engine.glob("**/reference/project.json")):
      doc = codepage.open_project(path)
      both.check("project.texts", lambda d=doc: codepage.texts(d), path=str(path))
      both.check("project.missing", lambda d=doc: [codepage.missing(d), next(iter(codepage.font_problems(d)), None)],
                 path=str(path))
   pages = [json.loads(p.read_text(encoding="utf-8")) for p in sorted(both.engine.glob("**/*.codepage.json"))]
   pick = both.random.choice
   letters = ("A", "é", "e\u0301", "ñ", "…", "ab", "", "\U0001F600", "{", "q\u0323")

   def edited(data: dict[str, Any], steps: list[Any]) -> list[Any]:
      page = Document(data, Path("page.json"), codepage.SCHEMA)
      calls = {"set": codepage.set_code, "unset": codepage.unset_code, "alias": codepage.set_alias}

      def run(step: list[Any]) -> None:
         with page.edit("step"):
            calls[step[0]](page, *step[1:])
      return [steps_of(run, steps, (DocumentError,)), json.dumps(page.data, ensure_ascii=False)]

   for _ in range(both.rounds * RUNS):
      data = copy.deepcopy(pick(pages))
      code = both.random.randrange(256)
      steps = [pick([["set", code, pick(letters)], ["unset", code],
                     ["set", both.random.randrange(-1, 252), pick(letters)],
                     ["unset", both.random.randrange(256)],
                     ["alias", pick(letters), pick([*letters, "A", "AB", None])]])
               for _ in range(both.random.randint(1, STEPS))]
      both.check("project.code_page", lambda d=copy.deepcopy(data), s=steps: edited(d, s), data=data, steps=steps)


def compare(both: parity.Both) -> None:
   """!Runs the comparison.
   @param both  both sides
   """
   compare_settings(both)
   compare_memory(both)
   compare_usage(both)
   compare_code_pages(both)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
