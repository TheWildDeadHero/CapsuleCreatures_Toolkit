#!/usr/bin/env python3
"""!Compares how a game is built with core/game_build.py (see parity.py for how to run it)."""
from __future__ import annotations

import itertools
import json
import os
import shlex
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any
from unittest import mock

import parity

## Commands split into words and joined again.
COMMANDS = ("mgba -f", "'C:/Program Files/x' a", '"a b" c', r"a\ b", r'"a\"b" \x', "", "a''b", "é ü", "$x `y`", "a'b'c",
            r"'a\b'", "x=1,2:3/4@5%+-._")
## The game's project manifest.
GAME = {"schema": "capsule.project/1", "name": "my game"}
## Made-up computers in a round: Jade is started on each, since a program's environment is fixed at its start.
COMPUTERS = 40
## Variables of this computer that Jade's own start needs.
KEPT = ("DOTNET_ROOT", "DOTNET_CLI_TELEMETRY_OPTOUT")


def step(s: Any) -> Any:
   """!A step as Jade's probe answers it.
   @param s  the Step, or None
   @return the answer
   """
   return None if s is None else [s.title, s.argv, str(s.cwd), list(s.env.values()), s.shown()]


def plans(path: Path, debug: bool, starter: list[str] | None) -> list[Any]:
   """!The builds of every target.
   @param path     the game's project manifest
   @param debug    whether they use the debug presets
   @param starter  an emulator's command, or None to look for one
   @return the plans as Jade's probe answers them
   """
   from capsule_studio.core import game_build
   found = []
   for plan in game_build.plans(path, None, debug, True, None):
      run = plan.run if starter is None else game_build.run_step(
         plan.target, plan.out, plan.name, game_build.starter(plan.target, starter))
      output = plan.output()
      found.append([plan.target.title, str(plan.out), plan.problems, [step(s) for s in plan.steps],
                    str(output) if output else None, step(run)])
   return found


def compare_computers(both: parity.Both) -> None:
   """!Plans builds on made-up computers, which have some of the toolchains and emulators and set some variables. The
   computers are those of ProjectTurquoise's comparison.
   @param both  both sides
   """
   sys.path.insert(0, str(both.toolkit / "turquoise" / "Tests" / "parity"))
   from project_checks import builds, case
   usual = both.jade
   program, *rest = shlex.split(usual.command)
   # The made-up computer's PATH does not have it.
   command = shlex.join([shutil.which(program) or program, *rest])
   for made in builds.cases(both.random, COMPUTERS * both.rounds, both.engine):
      with tempfile.TemporaryDirectory() as root:
         folder = Path(root).resolve()
         case.write_files(folder, {**made.files, "game/reference/project.json": json.dumps(GAME)})
         for tool in (folder / "bin").iterdir():
            tool.chmod(0o755)
         given = case.placed(made.values["environment"], folder)
         try:
            shlex.split(given.get("CAPSULE_GBA_EMULATOR", ""))
         except ValueError:
            continue   # a quote left open: Python stops there, Jade takes the rest as it is
         environment = {**{k: os.environ[k] for k in KEPT if k in os.environ}, **given,
                        "CAPSULE_ENGINE": str(both.engine)}
         path = folder / "game" / "reference" / "project.json"
         debug = made.values["debug"]
         with mock.patch.dict(os.environ, environment, clear=True), parity.Jade(command) as both.jade:
            both.check("build.plans", lambda p=path, d=debug: plans(p, d, None), path=str(path), debug=debug,
                       starter=None, note=json.dumps(given))
   both.jade = usual


def compare(both: parity.Both) -> None:
   """!Runs the comparison.
   @param both  both sides
   """
   for text in COMMANDS:
      both.check("build.command", lambda t=text: shlex.join(shlex.split(t)), text=text)

   for debug, starter, made in itertools.product([True, False], [None, ["wine", "/x/no gba.exe"]],
                                                 [None, "", "deep", ".elf"]):
      with tempfile.TemporaryDirectory() as folder:
         path = Path(folder).resolve() / "reference" / "project.json"
         path.parent.mkdir()
         path.write_text(json.dumps(GAME))
         if made is not None:
            for preset, ending in (("desktop-debug", ""), ("gba-release", ".gba"), ("dc-debug", ".cdi")):
               out = path.parent.parent / "build" / preset / made
               out.mkdir(parents=True)
               (out / f"capsule_my game{'.elf' if made == '.elf' else ending}").write_text("")
         both.check("build.plans", lambda p=path, d=debug, s=starter: plans(p, d, s), path=str(path), debug=debug,
                    starter=starter)
   compare_computers(both)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
