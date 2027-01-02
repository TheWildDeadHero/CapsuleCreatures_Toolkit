"""!Building and running a game from the Studio and `capsule-studio build` (no Qt).

The same build as the umbrella's `./build PRESET --game FOLDER`: CMake is configured from the engine's folder with
one of its presets (engine/CMakePresets.json) into FOLDER/build/PRESET, with the game in CAPSULE_GAMES and the
engine's own tests off, then built. "Build and Debug" builds the target's debug preset and starts the result: the
executable on this computer, a console's game in one of its emulators.

Which targets there are, what each needs and what starts its result comes from the target packages (core.targets,
peridot/); the editors only see BuildTarget.

Nothing here runs anything when imported: plan() describes the steps, run_plan() runs them for the command line,
and the Studio's build bar runs the same steps through QProcess.
"""
from __future__ import annotations

import os
import shlex
import shutil
import subprocess
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import TYPE_CHECKING

from . import bench, engine, manifest_io, targets as target_packages

if TYPE_CHECKING:
   from target_packages.hosts import Found
   from target_packages.manifest import TargetPackage

## A game folder's manifest, relative to the folder (what ./build --game checks).
PROJECT_MANIFEST = Path("reference") / "project.json"
## Where a game's builds go, inside its folder: one folder per preset (FOLDER/build/PRESET, as ./build --game).
BUILD_FOLDER = "build"
## Each game target's name: this prefix and the project's "name" (the engine's capsule_game()).
TARGET_PREFIX = "capsule_"
## What the missing-toolchain messages point to.
SETUP_HINT = "run the umbrella's ./setup (setup.cmd on Windows) to install it"


@dataclass(frozen=True)
class BuildTarget:
   """!One thing the Studio can build: a target package as the editors show it."""
   ## Id: the package's, or for this computer's own target the engine's platform name ("desktop"), the same on
   ## every system.
   target_id: str
   ## Name shown in menus.
   title: str
   ## The engine preset of a debug build.
   debug_preset: str
   ## The engine preset of a release build.
   release_preset: str
   ## The runnable file's suffixes after capsule_NAME, the preferred one first ("" or ".exe" for an executable; a
   ## Dreamcast build without mkdcdisc makes the .elf only, which the emulators also start).
   suffixes: tuple[str, ...]
   ## True when the result is a program for this computer, which starts itself.
   native: bool
   ## The package it comes from.
   package: TargetPackage

   def preset(self, debug: bool) -> str:
      """!The engine preset of a debug or release build.
      @param debug  True for the debug preset
      @return preset name
      """
      return self.debug_preset if debug else self.release_preset


@dataclass
class Step:
   """!One program the build runs."""
   ## What the log says it does.
   title: str
   ## The program and its arguments.
   argv: list[str]
   ## Folder it runs in.
   cwd: Path
   ## Environment variables set for it on top of the Studio's own.
   env: dict[str, str] = field(default_factory=dict)

   def program(self) -> str:
      """!The program to start: argv[0] found on the PATH the step runs with (on Windows that PATH may add MSYS2's
      tools, which a lookup on the Studio's own PATH would miss).
      @return its path, or argv[0] when it is not found there
      """
      name = self.argv[0]
      search = self.env.get("PATH") or os.environ.get("PATH")
      return shutil.which(name, path=search) or name

   def shown(self) -> str:
      """!The command as a line for the log.
      @return the command line
      """
      argv = self.argv
      return shlex.join(argv)


@dataclass
class BuildPlan:
   """!Everything one build of one target does."""
   ## The target.
   target: BuildTarget
   ## The engine preset.
   preset: str
   ## The game's folder (with reference/project.json).
   game: Path
   ## The project's name (its target is capsule_NAME).
   name: str
   ## The build folder (FOLDER/build/PRESET).
   out: Path
   ## Configure and build, in order.
   steps: list[Step]
   ## What is missing to build at all (empty: the steps can run).
   problems: list[str]
   ## Starts the result after the build, or None (a plain Build, or nothing to start it with).
   run: Step | None = None
   ## What starts the result, for the run step once the result is made (None: nothing found).
   starter: Found | None = None
   ## Why there is no run step although one was asked for (empty otherwise).
   run_problem: str = ""

   def output(self) -> Path | None:
      """!The runnable file the build made (the executable, ROM or disc image).
      @return its path, or None before it exists
      """
      return find_output(out=self.out, name=self.name, build_target=self.target)


def _from_package(package: TargetPackage) -> BuildTarget:
   """!A package as the editors show it.
   @param package  the package
   @return the target
   """
   data = package.data
   native = package.run_kind == target_packages.manifest.RUN_NATIVE
   target_id, title = package.target_id, package.name
   if native and not package.external:
      target_id, title = data["platform"], f"This PC ({package.name})"
   suffixes = tuple(o["suffix"] for o in data["outputs"] if o.get("run"))
   return BuildTarget(target_id, title, data["presets"]["debug"], data["presets"]["release"], suffixes, native, package)


def targets(game: Path | None = None) -> list[BuildTarget]:
   """!The targets this computer can build, this computer's own first, imported ones and those a game brings along last.
   @param game  the game's folder, or None for the targets every game can use
   @return targets
   @throws ValueError when one of the game's own packages does not fit
   """
   try:
      found = target_packages.here(game)
   except target_packages.library.PackageError as e:
      raise ValueError(str(e)) from None
   return [_from_package(p) for p in sorted(found, key=lambda p: p.external)]


def own_targets(path: str | Path, target_ids: Sequence[str] | None) -> list[BuildTarget]:
   """!The targets among some that did not come with the editor, but with the game or by an import: to be asked about
   before anything of theirs runs.
   @param path        the game's reference/project.json, or its folder
   @param target_ids  ids, or None for all
   @return targets
   @throws ValueError when one of the game's own packages does not fit
   """
   return [t for t in targets(_game_or_none(path))
           if t.package.needs_trust and (target_ids is None or t.target_id in target_ids)]


def host_target() -> BuildTarget:
   """!This computer's own target.
   @return the target
   """
   return targets()[0]


def target(target_id: str, game: Path | None = None) -> BuildTarget:
   """!One of targets() by id.
   @param target_id  its id (desktop, gba, ...)
   @param game       the game's folder, or None for the built-in targets only
   @return the target
   @throws KeyError when this computer cannot build it, ValueError when one of the game's own packages does not fit
   """
   known = targets(game)
   for t in known:
      if t.target_id == target_id:
         return t
   raise KeyError(f"this computer cannot build {target_id!r} (it builds " + ", ".join(t.target_id for t in known)
                  + ")")


# ---- the game --------------------------------------------------------------------------------------------------

def game_folder(path: str | Path) -> Path:
   """!The game folder of a reference/project.json, or a game folder itself.
   @param path  the manifest or the folder
   @return the folder, absolute
   @throws ValueError when it is not a game
   """
   p = Path(path).expanduser().resolve()
   folder = p.parent.parent if p.is_file() else p
   if not (folder / PROJECT_MANIFEST).is_file():
      raise ValueError(f"{path} is not a game folder (it has no {PROJECT_MANIFEST.as_posix()})")
   return folder


def _game_or_none(path: str | Path) -> Path | None:
   """!game_folder(), without its error.
   @param path  the manifest or the folder
   @return the folder, or None when it is not a game
   """
   try:
      return game_folder(path)
   except ValueError:
      return None


def project_name(folder: Path) -> str:
   """!The project's "name" (its build target is capsule_NAME).
   @param folder  the game folder
   @return the name
   @throws ValueError when the manifest cannot be read or has no name
   """
   try:
      data = manifest_io.load(folder / PROJECT_MANIFEST)
   except (OSError, ValueError) as e:
      raise ValueError(f"cannot read {folder / PROJECT_MANIFEST}: {e}") from None
   name = data.get("name") if isinstance(data, dict) else None
   if not isinstance(name, str) or not name:
      raise ValueError(f"{folder / PROJECT_MANIFEST} has no name")
   return name


def find_output(out: Path, name: str, build_target: BuildTarget) -> Path | None:
   """!The runnable file a build made: capsule_NAME plus the target's suffix, in the build folder (or below it).
   @param out  the build folder
   @param name  the project's name
   @param build_target  the target
   @return its path, or None when it does not exist (yet)
   """
   for suffix in build_target.suffixes:
      file_name = TARGET_PREFIX + name + suffix
      direct = out / file_name
      if direct.is_file():
         return direct
      if out.is_dir():
         found = next((f for f in sorted(out.rglob(file_name)) if f.is_file()), None)
         if found is not None:
            return found
   return None


# ---- toolchains ------------------------------------------------------------------------------------------------

def build_env(build_target: BuildTarget) -> dict[str, str]:
   """!Environment variables a target's build steps need on top of the Studio's own.
   @param build_target  the target
   @return variables (empty when none)
   """
   env: dict[str, str] = {}
   if bench.JOBS_ENV not in os.environ:
      env[bench.JOBS_ENV] = str(os.cpu_count() or 1)
   path = target_packages.host().build_path(build_target.package)
   if path != os.environ.get("PATH", ""):
      env["PATH"] = path
   return env


def build_problems(build_target: BuildTarget) -> list[str]:
   """!What this computer lacks to build a target.
   @param build_target  the target
   @return missing items, each a sentence (empty: it can build)
   """
   return target_packages.host().missing_tools(build_target.package)


# ---- running the result ----------------------------------------------------------------------------------------

def starter(build_target: BuildTarget, command: Sequence[str] | None = None) -> Found | None:
   """!What starts a target's result.
   @param build_target  the target
   @param command  the emulator's command (the result goes at the end), or None to look for one
   @return it, or None when nothing that can start now is found
   """
   hosts = target_packages.hosts
   if command is not None or build_target.native:
      return hosts.Found("", list(command or []), [hosts.FILE_WORD], [])
   found = target_packages.host().emulators(build_target.package)
   return found[0] if found and not found[0].missing_firmware else None


def emulator_wanted(build_target: BuildTarget) -> str:
   """!What to install or set when starter() finds nothing.
   @param build_target  the target
   @return a sentence
   """
   found = target_packages.host().emulators(build_target.package)
   if found:
      return f"{Path(found[0].command[-1]).name} needs a file of yours: set {'; '.join(found[0].missing_firmware)}"
   return target_packages.hosts.wanted(build_target.package)


def run_step(build_target: BuildTarget, out: Path, name: str, start: Found) -> Step:
   """!The step that starts a build's result.
   @param build_target  the target
   @param out  the build folder
   @param name  the project's name
   @param start  what starts it (starter())
   @return the step
   """
   # The file is named by the path the build will make; find_output() may find it below the build folder instead.
   result = find_output(out, name, build_target) or out / (TARGET_PREFIX + name + build_target.suffixes[0])
   title = f"Starting {result.name} in {Path(start.command[-1]).name}" if start.command else "Starting the game"
   return Step(title, start.argv(result), result.parent)


def set_starter(build: BuildPlan, start: Found | None) -> None:
   """!Gives a plan its run step.
   @param build  the plan
   @param start  what starts the result, or None when nothing was found
   @return None
   """
   build.starter = start
   build.run = run_step(build.target, build.out, build.name, start) if start is not None else None
   build.run_problem = "" if start is not None else emulator_wanted(build.target)


def plan(path: str | Path, target_id: str, debug: bool = False, run: bool = False,
         command: Sequence[str] | None = None) -> BuildPlan:
   """!The build of one target, as ./build PRESET --game FOLDER does it.
   @param path  the game's reference/project.json, or its folder
   @param target_id  one of targets() for this game
   @param debug  True for the debug preset ("Build and Debug" always is)
   @param run  True to start the result afterwards
   @param command  the emulator's command to start it with, or None to look for one
   @return the plan
   @throws ValueError when the path is not a game, KeyError when this computer cannot build the target
   """
   build_target = target(target_id, _game_or_none(path))
   folder = game_folder(path)
   name = project_name(folder)
   preset = build_target.preset(debug)
   out = folder / BUILD_FOLDER / preset
   problems = build_problems(build_target)
   env = build_env(build_target)
   steps: list[Step] = []
   try:
      engine_root = engine.root()
   except engine.EngineNotFound as e:
      return BuildPlan(build_target, preset, folder, name, out, steps, problems + [str(e)])
   configure = ["cmake", "--preset", preset, "-B", str(out), f"-DCAPSULE_GAMES={folder}",
                "-DCAPSULE_ENGINE_TESTS=OFF"]
   # A desktop build reuses the SDL2 source the engine's own build of the preset downloaded (as ./build does).
   sdl2 = engine_root / BUILD_FOLDER / preset / "_deps" / "sdl2-src"
   if (sdl2 / "CMakeLists.txt").is_file():
      configure.append(f"-DFETCHCONTENT_SOURCE_DIR_SDL2={sdl2}")
   definitions = target_packages.host().definitions(build_target.package)
   configure += [f"-D{key}={value}" for key, value in definitions.items()]
   steps.append(Step(f"Configuring {name} ({preset})", configure, engine_root, env))
   steps.append(Step(f"Building {name} ({preset})", ["cmake", "--build", str(out)], engine_root, env))
   result = BuildPlan(build_target, preset, folder, name, out, steps, [p + "; " + SETUP_HINT for p in problems])
   if run:
      set_starter(result, starter(build_target, command))
   return result


def plans(path: str | Path, target_ids: Sequence[str] | None, debug: bool = False, run: bool = False,
          command: Sequence[str] | None = None) -> list[BuildPlan]:
   """!Builds of several targets (None: every target this computer builds).
   @param path  the game's reference/project.json, or its folder
   @param target_ids  ids, or None for all of targets()
   @param debug  True for debug presets
   @param run  True to start each result afterwards
   @param command  the emulator's command, or None to look for one
   @return plans, in the order given
   """
   ids = list(target_ids) if target_ids is not None else [t.target_id for t in targets(_game_or_none(path))]
   return [plan(path, i, debug, run, command) for i in ids]


# ---- running a plan without Qt (the command line) --------------------------------------------------------------

def run_steps(steps: Sequence[Step], echo: Callable[[str], None]) -> int:
   """!Runs steps one after another, their output line by line, stopping at the first that fails.
   @param steps  the steps
   @param echo  takes each line of the log
   @return 0, or the exit status of the step that failed
   """
   for step in steps:
      echo(f"== {step.title}")
      echo(f"$ {step.shown()}")
      env = dict(os.environ)
      env.update(step.env)
      try:
         proc = subprocess.Popen([step.program()] + step.argv[1:], cwd=step.cwd, env=env, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, text=True, errors="replace")
      except OSError as e:
         echo(f"error: cannot start {step.argv[0]}: {e}")
         return 1
      with proc:
         assert proc.stdout is not None
         for line in proc.stdout:
            echo(line.rstrip("\n"))
      status = proc.returncode
      if status != 0:
         echo(f"error: {step.title.lower()} failed (exit status {status})")
         return status
   return 0


def run_plan(build: BuildPlan, echo: Callable[[str], None]) -> int:
   """!Runs a plan: its build steps, then its run step when it has one.
   @param build  the plan
   @param echo  takes each line of the log
   @return 0, or a failing step's exit status (1 when something is missing)
   """
   if build.problems:
      for p in build.problems:
         echo(f"error: {build.target.title}: missing {p}")
      return 1
   status = run_steps(build.steps, echo)
   if status != 0:
      return status
   output = build.output()
   echo(f"built {build.name} for {build.target.title}: {output if output is not None else build.out}")
   if build.run_problem:
      echo(f"error: {build.run_problem}")
      return 1
   if build.starter is not None:
      if output is None:
         echo(f"error: the build made no {TARGET_PREFIX}{build.name}{build.target.suffixes[0]} to start")
         return 1
      # Planned again: the result may be another file than the one expected (find_output()).
      return run_steps([run_step(build.target, build.out, build.name, build.starter)], echo)
   return 0
