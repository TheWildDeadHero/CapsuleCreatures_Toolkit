#!/usr/bin/env python3
"""!Compares the native commands for projects with the Python editor's: random `project`, `usage`, `exclude`, `new`,
`template`, `sample`, `build` (its lists and plans; nothing is built) and `gba-memory` commands, and the --project
option, on copies of the engine's games and of a small game with a build folder, some with damaged files.

   python3 compare_project_commands.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import json
import os
import random
import re
import shutil
import sys
from pathlib import Path
from typing import Any

from command_runs import CommandRuns
from parity_tools import damaged

## Games of the engine that are copied, with what they name outside their own folder.
GAMES = ["apps/sandbox_map", "apps/hello", "apps/starter_battle", "apps/sandbox_audio", "tests/exclude_build/game"]
SHARED = "samples/starter"
## Files that are not part of a game's data.
LEFT_OUT = ("build", "bench", "__pycache__")
## Commands of a round.
SERIES = 10
## The small game's name.
DEMO = "demo"
## Settings of the build and their values, right and wrong.
SETTINGS = [
   "vram_budget_cycles", "vram_streaming_slots", "waitcnt", "none", "", "debug_names", "scene_heap", "save_backend"
]
VALUES = [
   "1", "0", "5", "60000", "99999999", "-1", "0x4317", "0x", "on", "off", "true", "", "é", " 7 ", "1_000", "sram", "1.5"
]
WAITS = [
   "ws0_first=4", "ws0_first=3", "ws0_first=5", "ws0_second=1", "ws0_second=2", "prefetch=on", "prefetch=off", "sram=8",
   "ws1_first=2", "ws2_second=8", "none=1", "prefetch", "=", "phi=off", "prefetch=maybe"
]
## Uses of the engine a report can have.
USED = {
   "script.op": ["End", "Message", "Shop", "GiveItem", "Nothing"],
   "battle.feature": ["moves", "talents"],
   "effect.op": ["RecruitRate", "Push8", "KeepItem"],
   "effect.ref": ["map_kind", "hp", "caught"],
   "effect.hook": ["recruited", "none"],
   "seq.op": ["End"],
   "field.stage": ["map"]
}
## Symbols of a listing.
SYMBOLS = [
   "_ZN7capsule6script3runEv", "_ZN7capsule3seq4tickEv", "_ZN7capsule6battle5startEiPKc", "main",
   "_ZTVN7capsule5audio6PlayerE", "_ZN12_GLOBAL__N_13runEv", "_ZN7capsule3map12_GLOBAL__N_14drawEv", "memcpy"
]
FINDINGS = (
   "error: module seq is excluded but used: seq.op (the usage report)\nwarning: x: y\n"
   "note: script op Shop: no script emits it; it could be excluded\n"
   "exclude_check: 1 errors, 0 warnings, 1 suggestions\n"
)
## A plugin's manifest, and values that damage it.
PLUGIN = {
   "schema": "capsule.plugin/1",
   "id": "acme.cycle",
   "version": "2026.10.17.0690",
   "api": 3,
   "requires": {
      "capsule_studio": ">=2026.10.01.0000",
      "plugins": ["acme.base"]
   },
   "extension": {
      "module": "cycle.extension"
   },
   "connector": {
      "module": "cycle.connector"
   },
   "pure_python_deps": ["a-1.0-py3-none-any.whl"],
   "title": "Day cycle"
}
PLUGIN_WORDS = [
   "2026.13.01.0000", "2026.02.29.0000", ">=2026.1.1.0", "<2026.01.01.0000", ">=2099.01.01.0000, <2100.01.01.0000",
   "Acme", "acme", "acme.x", 0, 1, 4, [], {}, ["a.whl"], "cli", None
]
## A good plugin runs only in the Python editor: what each program says about it is no difference.
RUNS_PYTHON = re.compile(
   r"^capsule-studio: plugin not loaded: plugin (\S+): "
   r"((it is written in Python|.*__init__\.py not found|no plugin\.json|connector|"
   r"tools/connectors|cycle|.*\.py: \[Errno 2\]|.*connector\.py|ModuleNotFoundError|.*[Cc]onnector module).*)\n",
   re.MULTILINE)


class ProjectRuns(CommandRuns):
   """!Commands whose output has parts that differ on purpose."""

   def python(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!See CommandRuns. @param folder  where @param words  the command line @return status and output"""
      status, text = super().python(folder, words)
      return status, RUNS_PYTHON.sub("", text)

   def native(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!See CommandRuns. @param folder  where @param words  the command line @return status and output"""
      status, text = super().native(folder, words)
      return status, RUNS_PYTHON.sub("", text)


def main() -> int:
   """!Runs the comparison. @return 1 when something differed"""
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=30)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_TOOLKIT"] = str(args.toolkit)
   runs = ProjectRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)
   pick = rng.choice
   from capsule_studio.core import exclusion   # pylint: disable=import-outside-toplevel
   usage_tool, exclude_tool = exclusion.tools()
   game = [""]

   def write(path: Path, data: Any) -> None:
      """!Writes JSON. @param path  the file @param data  the data @return nothing"""
      path.parent.mkdir(parents=True, exist_ok=True)
      path.write_text(json.dumps(data, indent=pick([None, 1, 2]), ensure_ascii=pick([True, False])), encoding="utf-8")

   def write_build(build: Path) -> None:
      """!A build folder with a usage report, the build's suggestion, a check and a listing. @param build  where
      @return nothing"""
      used = {kind: {name: rng.randrange(1, 9) for name in rng.sample(names, rng.randrange(1, len(names) + 1))}
              for kind, names in USED.items() if rng.random() < 0.6}
      record = build / "usage" / DEMO / "scripts.json"
      usage_tool.write_record(record, DEMO, "script", used)
      report = build / "usage" / f"{DEMO}.json"
      usage_tool.main(["merge", str(record), "--game", DEMO, "--out", str(report)])
      if rng.random() < 0.8:
         offer = exclude_tool.generate(usage_tool.read_report(report), {}, exclude_tool.script_ops(),
                                       f"usage/{DEMO}.json")
         (build / "usage" / f"{DEMO}.exclude.json").write_text(exclude_tool.manifest_text(offer), encoding="utf-8")
      if rng.random() < 0.6:
         (build / "usage" / f"{DEMO}.exclude-check.txt").write_text(FINDINGS, encoding="utf-8")
      if rng.random() < 0.8:
         lines = [
            f"{0x08000000 + i * 64:08x} {rng.randrange(1, 64):08x} {pick('TtDdBbRrVW')} {pick(SYMBOLS)}"
            for i in range(12)
         ]
         (build / f"capsule_{DEMO}.nm").write_text("\n".join([*lines, "junk", "         U puts"]) + "\n",
                                                   encoding="utf-8")
      write_cache(build)

   def write_cache(build: Path) -> None:
      """!A configured build's CMakeCache.txt. @param build  where @return nothing"""
      lines = [
         "# This is the CMakeCache file.", "CAPSULE_GBA_MEMORY_CHECKS:BOOL=" + pick(["ON", "OFF"]),
         "CMAKE_BUILD_TYPE:STRING=Debug"
      ]
      lines += rng.sample(
         ["CAPSULE_GBA_STACK_RESERVE:STRING=4096", "CAPSULE_GBA_ARENA_BYTES:STRING=", "CAPSULE_PLATFORM:STRING=gba"], 2)
      (build / "CMakeCache.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")

   def prepare(folder: Path) -> None:
      """!A game, sometimes with damaged files. @param folder  where @return nothing"""
      if rng.random() < 0.5:
         game[0] = DEMO
         data = {"schema": "capsule.project/1", "name": DEMO, "sources": ["src/main.cpp"]}
         if rng.random() < 0.5:
            data["build"] = {"vram_budget_cycles": 60000}
         write(folder / DEMO / "reference/project.json", data)
         write_build(folder / DEMO / "build-gba")
         (folder / DEMO / "CMakeLists.txt").write_text("project(demo)\n", encoding="utf-8")
         if rng.random() < 0.6:
            (folder / DEMO / "CMakePresets.json").write_text(
               (args.toolkit / "editor/capsule_studio/templates/blank/CMakePresets.json").read_text(encoding="utf-8") if
               (args.toolkit / "editor/capsule_studio/templates/blank/CMakePresets.json").is_file() else "{}",
               encoding="utf-8")
      else:
         game[0] = pick(GAMES)
         shutil.copytree(args.engine / game[0], folder / game[0], ignore=shutil.ignore_patterns(*LEFT_OUT))
         shutil.copytree(args.engine / SHARED, folder / SHARED, ignore=shutil.ignore_patterns(*LEFT_OUT))
      project = folder / game[0] / "reference/project.json"
      data = json.loads(project.read_text(encoding="utf-8"))
      if rng.random() < 0.4:
         base = {**PLUGIN, "id": "acme.base", "requires": {}, "extension": {"module": "base"}}
         base.pop("connector")
         base.pop("pure_python_deps")
         data["plugins"] = pick([["plugins/base", "plugins/cycle"], ["plugins/base", "plugins/cycle"],
                                 ["plugins/cycle"], ["plugins/none"], "x", [3]])
         write(folder / game[0] / "plugins/base/plugin.json", base)
         (folder / game[0] / "plugins/base/base").mkdir()
         (folder / game[0] / "plugins/base/base/__init__.py").write_text("def register(ctx):\n   pass\n",
                                                                         encoding="utf-8")
         write(folder / game[0] / "plugins/cycle/plugin.json", damaged(PLUGIN, rng, PLUGIN_WORDS))
         if rng.random() < 0.7:
            (folder / game[0] / "plugins/cycle/wheels").mkdir()
            (folder / game[0] / "plugins/cycle/wheels/a-1.0-py3-none-any.whl").write_bytes(b"")
         if rng.random() < 0.2:
            (folder / game[0] / "plugins/cycle" / pick(["x.so", "y.DLL", "z-cp313.whl", "w.so.1"])).write_bytes(b"")
      if rng.random() < 0.3:
         data = damaged(data, rng, ["data/world.json", "build", "waitcnt", 60000, "0x4317"])
      write(project, data)
      jsons = [p for p in folder.rglob("*.json") if p.stat().st_size < 60000 and "plugins" not in p.parts]
      if rng.random() < 0.3:
         path = pick(jsons)
         write(path, damaged({"x": json.loads(path.read_text(encoding="utf-8"))}, rng).get("x"))
      elif rng.random() < 0.1:
         pick(jsons).write_text(pick(["{", "", "[1]", "3", '{"a": 1,}']), encoding="utf-8")

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line. @param _rng  random numbers @param folder  where @return its words"""
      manifest = f"{game[0]}/reference/project.json" if rng.random() < 0.95 else pick(["none.json", game[0], "."])
      build = pick([f"{game[0]}/build-gba", f"{game[0]}/build-gba", ".", "none"])
      report = pick([
         DEMO, DEMO, "none", f"{game[0]}/build-gba/usage/{DEMO}.json", f"{game[0]}/build-gba/usage/{DEMO}/scripts.json"
      ])
      worlds = [p.relative_to(folder).as_posix() for p in folder.rglob("world.json")] + ["none/world.json", manifest]
      new = pick(["mine", "other/deep", "", game[0], "a b", "é"])
      changes = [
         w for _ in range(rng.randrange(1, 4))
         for w in pick([["--set", f"{pick(SETTINGS)}={pick(VALUES)}"], ["--default", pick(SETTINGS)],
                        ["--waitcnt", pick(WAITS)], ["--waitcnt", pick(WAITS)], ["--set", pick(SETTINGS)]])
      ]
      before = ["--project", manifest] if rng.random() < 0.2 else []
      template = pick(["starter", "blank", "Blank", "none", ""])
      return before + pick(
         [["project", "build", manifest], ["project", "build", manifest, *changes],
          ["project", "build", manifest, *changes], ["project", "build", manifest, *changes],
          ["project", "files", manifest],
          [
             "project", "add-world", manifest, *pick(
                [[], ["--sandbox"], [pick(worlds)], [pick(worlds)], [pick(worlds), "--import"],
                 [pick(worlds), "--import", "--map", pick(["park", "cave", "none"])]]), *pick([[], ["--dry-run"]])
          ],
          [
             "usage", report, *pick([[], ["--build", build], ["--build", build]]), *pick([[], ["--json"]]),
             *pick([[], ["--link", f"{game[0]}/build-gba/capsule_{DEMO}.nm"], ["--link", manifest]])
          ], ["usage", report, "--build", build],
          [
             "exclude", manifest, *pick([[], ["--build", build]]), *pick([[], ["--write"]]),
             *pick([[], ["--find", "re"], ["--find", " MAP"]]),
             *pick([[], ["--kind", "read"], ["--kind", "op"], ["--kind", "x"]]),
             *pick([[], ["--state", "used"], ["--state", "unused"], ["--state", "suggested"], ["--state", "excluded"]])
          ], ["exclude", manifest, "--write"],
          ["new", new, "--template", template,
           *pick([[], ["--name", pick(["Moss & \"Stone\"", "", "x" * 40, "é"])]])], ["template", "list"],
          ["template", "show", template],
          ["template", "apply", template, new, *pick([[], ["--part", pick(["structure", "logic", "x"])]])],
          ["template", "recorded", pick([manifest, "mine/data/structure.json", "none.json"])], ["sample", "list"],
          [
             "sample", "copy",
             pick(["starter_battle", "sandbox_map", "hello", "none"]), new, *pick([[], ["--name", "My Game"]])
          ], ["sample", "check", pick([game[0], "mine", "none", manifest])],
          [
             "build",
             pick([manifest, game[0], game[0], "mine"
                   ]), *pick([["--list"], ["--dry-run"], ["--dry-run", "--debug"], ["--dry-run", "--run"]]),
             *pick([[], ["--target", pick(["desktop", "gba", "dreamcast", "all", "psp"])]]),
             *pick([[], [], ["--emulator", "mgba-qt -2"]])
          ], ["gba-memory", build, "show"], ["gba-memory", build, "report"],
          [
             "gba-memory", build, "set",
             pick(["checks", "reserve", "arena", "none"]),
             pick(["on", "off", "-", "2048", "-3", "x", "0x100", "99999999"])
          ]])

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
