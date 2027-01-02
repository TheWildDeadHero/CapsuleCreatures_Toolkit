"""!Build plans: the steps, what is missing and what starts the game, on made-up computers."""
from __future__ import annotations

import os
import random
from pathlib import Path
from typing import Any
from unittest import mock

from .case import Case, dumped, placed

## Programs a made-up computer may have in its PATH.
PROGRAMS = ("cmake", "c++", "g++", "clang++", "mgba", "mgba-qt", "mGBA", "flycast", "lxdream", "flatpak", "wine",
            "NO$GBA.EXE", "mycc")
## Files it may have elsewhere.
PLACES = ("kit/devkitARM/bin/arm-none-eabi-g++", "kit/libgba/lib/libgba.a", "kit/tools/bin/gbafix", "kos/environ.sh",
          "home/.wine/drive_c/nocash/NO$GBA.EXE", "home/.local/share/flatpak/app/io.mgba.mGBA/x",
          "home/.local/share/flatpak/app/org.flycast.Flycast/x", "arm/bin/arm-none-eabi-g++", "emu/NO$GBA.EXE")
## Variables it may set.
VARIABLES = {"DEVKITPRO": ("@/kit", "@/none"), "DEVKITARM": ("@/arm",), "LIBGBA": ("@/none",),
             "KOS_ENVIRON": ("@/kos/environ.sh", "@/none"), "CXX": ("mycc -m32", "nope"),
             "CAPSULE_GBA_EMULATOR": ("mgba -3", "'my emu' -x \"a \\\"b\"", "odd 'quote", "tail\\", " "),
             "CAPSULE_DC_EMULATOR": ("flycast", "\"\""), "CAPSULE_NOCASH_GBA": ("@/emu/NO$GBA.EXE",),
             "CMAKE_BUILD_PARALLEL_LEVEL": ("7",)}
## Versions the made-up CMake tells.
VERSIONS = ("cmake version 3.28.1", "cmake version 3.23.9", "cmake version 4.0", "none", "3.24")
## Names of games.
NAMES = ("Test", "My Game", "it's", "Größe", "a.b", "")
## Files a build may have made.
OUTPUTS = ("capsule_{}", "capsule_{}.gba", "capsule_{}.cdi", "capsule_{}.elf", "bin/capsule_{}", "a/capsule_{}.elf",
           "a-b/capsule_{}.gba", "a/b/capsule_{}.gba")
## Cores of the made-up computer.
CORES = 6


def shown(build: Any) -> Any:
   """!A plan as the probe answers it.
   @param build  the BuildPlan
   @return the answer
   """
   def step(s: Any) -> Any:
      return [s.title, s.argv, s.shown(), str(s.cwd), s.env] if s is not None else None
   return [build.target.target_id, build.preset, build.name, str(build.out), [step(s) for s in build.steps],
           build.problems, step(build.run), build.run_problem, str(build.output() or "")]


def seen(answer: Any) -> Any:
   """!An answer without known differences: Python quotes a KeyError's text once more, and the words for broken JSON
   differ.
   @param answer  the answer
   @return what is compared
   """
   error = answer.get("error") if isinstance(answer, dict) else None
   if not isinstance(error, str):
      return answer
   if error.startswith("cannot read "):
      error = error.split(": ")[0]
   return {"error": error.strip('"')}


def cases(rng: random.Random, count: int, engine: Path) -> list[Case]:
   """!The cases.
   @param rng     the random source
   @param count   how many
   @param engine  the engine's folder
   @return them
   """
   from capsule_studio.core import game_build
   from capsule_studio.core import engine as engine_core

   def answer(folder: Path, values: dict[str, Any]) -> Any:
      """!Plans the build on the made-up computer.
      @param folder  the case's folder
      @param values  the case's values
      @return the answer
      """
      for name in (folder / "bin").iterdir():
         name.chmod(0o755)
      values = placed(values, folder)
      with mock.patch.dict(os.environ, values["environment"], clear=True), \
            mock.patch.object(os, "cpu_count", lambda: CORES), \
            mock.patch.object(engine_core, "root", lambda: engine), \
            mock.patch.object(game_build, "FLATPAK_APP_FOLDERS",
                              (Path("/var/lib/flatpak/app"), folder / "home/.local/share/flatpak/app")):
         return shown(game_build.plan(values["path"], values["target"], values["debug"], values["run"]))

   made = []
   for _ in range(count):
      name = rng.choice(NAMES)
      files: dict[str, str | bytes] = {"bin/other": "", "home/x": ""}
      for program in PROGRAMS:
         if rng.random() < (0.8 if program in ("cmake", "c++") else 0.2):
            files["bin/" + program] = f"#!/bin/sh\necho '{rng.choice(VERSIONS)}'\n"
      files.update({p: "x" for p in PLACES if rng.random() < 0.4})
      manifest = rng.choice(("{", "[]", "{}")) if rng.random() < 0.05 else dumped({"name": name})
      files["game/reference/project.json"] = manifest
      target = rng.choice(("desktop", "gba", "dreamcast", "gba", "desktop", "gba", "vita"))
      debug = rng.random() < 0.5
      preset = {"desktop": "desktop", "dreamcast": "dc"}.get(target, "gba") + ("-debug" if debug else "-release")
      files.update({f"game/build/{preset}/{o.format(name)}": "x" for o in OUTPUTS if rng.random() < 0.15})
      environment = {k: rng.choice(v) for k, v in VARIABLES.items() if rng.random() < 0.25}
      environment.update({"PATH": "@/bin", "HOME": "@/home"})
      values = {"environment": environment,
                "path": rng.choice(("@/game", "@/game/reference/project.json", "@/game", "@/kit")),
                "target": target, "debug": debug, "run": rng.random() < 0.7, "cores": CORES}
      made.append(Case("build", values, lambda folder, v=values: answer(folder, v), files, seen))
   return made
