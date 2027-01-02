"""!What this computer has for a target: its toolchain's parts, and an emulator to start a result in.

Manifests name places with {names}: {package} (the package's folder), {home}, {workspace} (the folder the
repositories are in, when known) and the package's own toolchain.locations. A place with an unknown name is skipped.
"""
from __future__ import annotations

import os
import platform
import re
import shlex
import shutil
import subprocess
import sys
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .manifest import ANY_HOST, FILE_WORD, TargetPackage

## sys.platform's start, and the system it means.
PLATFORM_HOSTS = (("linux", "linux"), ("darwin", "macos"), ("win32", "windows"), ("haiku", "haiku"))
## platform.machine() values, and the processor they mean.
MACHINES = {"x86_64": "x86_64", "amd64": "x86_64", "arm64": "arm64", "aarch64": "arm64"}
## The system whose programs end in EXE_SUFFIX.
WINDOWS = "windows"
## A Windows program's suffix.
EXE_SUFFIX = ".exe"
## Starts Windows programs on other systems.
WINE = "wine"
## Where Flatpak keeps applications: for everyone, and for one person (below the home folder).
FLATPAK_FOLDERS = ("/var/lib/flatpak/app", "{home}/.local/share/flatpak/app")
## The program that starts them, named as a person would type it.
FLATPAK = "flatpak"
## A version in a program's answer.
VERSION = re.compile(r"(\d+)\.(\d+)")
## Seconds a program has to tell its version.
VERSION_TIMEOUT = 20
## A {name} in a manifest's place.
NAME = re.compile(r"\{([a-z][a-z0-9_]*)\}")


def _numbers(text: str) -> tuple[int, ...]:
   """!The first MAJOR.MINOR in a text.
   @param text  the text
   @return both numbers, or () when there is none (older than every version)
   """
   found = VERSION.search(text)
   return tuple(int(n) for n in found.groups()) if found is not None else ()


def _version(program: str) -> tuple[int, ...]:
   """!A program's version, as its --version says it.
   @param program  its path
   @return MAJOR and MINOR, or () when it does not say
   """
   try:
      return _numbers(subprocess.run([program, "--version"], capture_output=True, text=True, errors="replace",
                                     timeout=VERSION_TIMEOUT, check=False).stdout)
   except (OSError, subprocess.TimeoutExpired):
      return ()


def host_system() -> str:
   """!The system this runs on.
   @return a manifest.HOSTS value; another Unix counts as Linux
   """
   return next((h for start, h in PLATFORM_HOSTS if sys.platform.startswith(start)), "linux")


@dataclass(frozen=True)
class Found:
   """!An emulator this computer has."""
   ## Its id in the package ("" for a command the person set for the whole target).
   emulator_id: str
   ## The command, without the result's path.
   command: list[str]
   ## Arguments after the command; FILE_WORD stands for the result.
   arguments: list[str]
   ## Firmware the person still has to name: each one's variable, name and note.
   missing_firmware: list[str]

   def argv(self, result: Path) -> list[str]:
      """!The command that starts a result.
      @param result  the ROM, disc image or program
      @return the command line
      """
      return self.command + [a.replace(FILE_WORD, str(result)) for a in self.arguments]


class Host:
   """!This computer, as a package's manifest sees it."""

   def __init__(self, system: str | None = None, environment: Mapping[str, str] | None = None,
                workspace: Path | None = None) -> None:
      """!Takes the computer's facts; tests give their own.
      @param system       a manifest.HOSTS value, or None for this one
      @param environment  environment variables, or None for this process's
      @param workspace    the folder the repositories are in, or None when unknown
      """
      ## The system.
      self.system = system or host_system()
      ## The environment variables.
      self.environment = os.environ if environment is None else environment
      ## Key of this computer's `bundled` program.
      self.bundle_key = f"{self.system}-{MACHINES.get(platform.machine().lower(), platform.machine())}"
      ## The {names} every package knows.
      self._names = {"home": str(Path.home())}
      if workspace is not None:
         self._names["workspace"] = str(workspace)

   def _which(self, program: str, path: str | None = None) -> str | None:
      """!A program on PATH.
      @param program  its name
      @param path     the PATH to search, or None for the environment's
      @return its path, or None
      """
      return shutil.which(program, path=path if path is not None else self.environment.get("PATH", ""))

   def _expanded(self, place: str, names: Mapping[str, str]) -> Path | None:
      """!A manifest's place on this computer.
      @param place  the place, with {names}
      @param names  what they stand for
      @return the path, or None when a name is unknown
      """
      if any(n not in names for n in NAME.findall(place)):
         return None
      return Path(NAME.sub(lambda m: names[m.group(1)], place))

   def _file(self, place: str, names: Mapping[str, str]) -> Path | None:
      """!The file at a place, with EXE_SUFFIX tried too on Windows.
      @param place  the place, with {names}
      @param names  what they stand for
      @return the file, or None
      """
      path = self._expanded(place, names)
      if path is None:
         return None
      tried = [path] + ([path.with_name(path.name + EXE_SUFFIX)] if self.system == WINDOWS else [])
      return next((p for p in tried if p.is_file()), None)

   def _of_host(self, table: Mapping[str, list[str]]) -> list[str]:
      """!This system's list in a table by system, then the one for every system.
      @param table  lists by system or ANY_HOST
      @return the joined list
      """
      return table.get(self.system, []) + table.get(ANY_HOST, [])

   def names(self, package: TargetPackage) -> dict[str, str]:
      """!What a package's {names} stand for here.
      @param package  the package
      @return paths by name; a location that is not found keeps its first usual place, for messages
      """
      names = dict(self._names, package=str(package.folder))
      for name, row in package.toolchain.get("locations", {}).items():
         given = self.environment.get(row.get("env", ""))
         # Earlier locations may be part of later ones ({devkitpro}/devkitARM).
         usual = [p for p in (self._expanded(d, names) for d in self._of_host(row["default"])) if p is not None]
         # The person's own variable counts even when nothing is there: the compiler uses it too, and a message about
         # what is missing has to name it. On Windows the usual places follow, because devkitPro's installer sets
         # paths there that only its own shell knows (/opt/devkitpro).
         places = ([Path(given)] if given else []) + (usual if not given or self.system == WINDOWS else [])
         if places:
            names[name] = str(next((p for p in places if p.exists()), places[0]))
      return names

   def build_path(self, package: TargetPackage) -> str:
      """!PATH for a package's build: the folders it adds that exist here, then the environment's.
      @param package  the package
      @return the PATH
      """
      names = self.names(package)
      extra = package.toolchain.get("path", {}).get(self.system, {"folders": []})
      if "unless" in extra and self._which(extra["unless"]) is not None:
         return self.environment.get("PATH", "")
      places = [self._expanded(p, names) for p in extra["folders"]]
      return os.pathsep.join([str(p) for p in places if p is not None and p.is_dir()]
                             + [self.environment.get("PATH", "")])

   def definitions(self, package: TargetPackage) -> dict[str, str]:
      """!The CMake variables a package sets, for this computer.
      @param package  the package
      @return values by name, paths written with /
      """
      names, out, given = self.names(package), {}, package.toolchain.get("definitions", {})
      for name, value in {**given.get(ANY_HOST, {}), **given.get(self.system, {})}.items():
         if all(n in names for n in NAME.findall(value)):
            out[name] = NAME.sub(lambda m: Path(names[m.group(1)]).as_posix(), value)
      return out

   def _program_problem(self, part: Mapping[str, Any], path: str) -> str | None:
      """!What is wrong with a required program.
      @param part  the part's object in the manifest
      @param path  the PATH to search
      @return None when one of its programs will do, "" when none is here, or the version that is too old
      """
      # The person's own choice (CXX, say) may hold arguments after the program.
      given = self.environment.get(part.get("env", ""), "").split()[:1]
      found = [p for p in (self._which(n, path) for n in given + part.get("programs", [])) if p is not None]
      if not found:
         return ""
      versions = [_version(p) for p in found] if "min_version" in part else []
      if not versions or max(versions) >= _numbers(part["min_version"]):
         return None
      return "found " + (".".join(str(n) for n in max(versions)) or "unknown")

   def missing_tools(self, package: TargetPackage) -> list[str]:
      """!The toolchain parts this computer lacks.
      @param package  the package
      @return each part's name and hint (empty: it can build)
      """
      names, path, missing = self.names(package), self.build_path(package), []
      for part in package.toolchain.get("requires", []):
         if self.system not in part.get("hosts", [self.system]):
            continue
         problem = self._program_problem(part, path)
         if problem is None or any(self._file(f, names) for f in part.get("files", [])):
            continue
         version = f" {part['min_version']} or newer" if "min_version" in part else ""
         # A hint may name places, so that the person sees where this computer was searched.
         hint = NAME.sub(lambda m: names.get(m.group(1), m.group(0)), part.get("hint", ""))
         missing.append(part["name"] + version + (f" ({problem or hint})" if problem or hint else ""))
      return missing

   def _flatpak(self, app_id: str) -> list[str] | None:
      """!The command of an application installed with Flatpak.
      @param app_id  its Flatpak id
      @return the command, or None
      """
      folders = [self._expanded(f, self._names) for f in FLATPAK_FOLDERS]
      if self._which(FLATPAK) is None or not any(f is not None and (f / app_id).is_dir() for f in folders):
         return None
      return [FLATPAK, "run", app_id]

   def _command(self, emulator: Mapping[str, Any], names: Mapping[str, str]) -> list[str] | None:
      """!One emulator's command. The person's own variable wins, then the copy in the package (the one the package
      was tested with), then what is installed: PATH, Flatpak, the usual places.
      @param emulator  its object in the manifest
      @param names     what {names} stand for
      @return the command, or None when this computer does not have it
      """
      bundled = emulator.get("bundled", {}).get(self.bundle_key)
      on_path = [self._which(p) for p in emulator.get("programs", [])]
      given = self.environment.get(emulator.get("env", ""))
      program = None
      if given and Path(given).is_file():
         program = given
      elif bundled is not None and bundled["program"].is_file():
         return [str(bundled["program"])]
      else:
         program = next((p for p in on_path if p is not None), None)
      if program is None:
         flatpak = self._flatpak(emulator["flatpak"]) if "flatpak" in emulator else None
         if flatpak is not None:
            return flatpak
         places = [self._file(p, names) for p in self._of_host(emulator.get("places", {}))]
         program = next((str(p) for p in places if p is not None), None)
      if program is None:
         return None
      if emulator.get("windows_program", False) and self.system != WINDOWS:
         wine = self._which(WINE)
         return [wine, program] if wine is not None else None
      return [program]

   def emulators(self, package: TargetPackage) -> list[Found]:
      """!Every emulator of a package this computer has, the one to use first.
      @param package  the package
      @return emulators (empty: none, or the target needs none)
      """
      names, out = self.names(package), []
      whole = self.environment.get(package.data.get("run", {}).get("env", ""))
      if whole:
         # A command for the whole target, such as CAPSULE_GBA_EMULATOR: it may hold arguments.
         out.append(Found("", shlex.split(whole), [FILE_WORD], []))
      for emulator in package.emulators:
         command = self._command(emulator, names)
         if command is not None:
            missing = [f"{f['env']}: {f['name']}" + (f" ({f['note']})" if "note" in f else "")
                       for f in emulator.get("firmware", []) if f["required"] and not self._has_file(f["env"])]
            out.append(Found(emulator["id"], command, emulator.get("arguments", [FILE_WORD]), missing))
      # One that can start now goes before one that still needs firmware; the package's order stays otherwise.
      return sorted(out, key=lambda f: bool(f.missing_firmware))

   def _has_file(self, variable: str) -> bool:
      """!Whether a variable names a file that exists.
      @param variable  the variable
      @return True when it does
      """
      given = self.environment.get(variable)
      return bool(given) and Path(given).is_file()


def wanted(package: TargetPackage) -> str:
   """!What to install when no emulator is found.
   @param package  the package
   @return a sentence
   """
   run = package.data.get("run", {})
   names = " or ".join(e["name"] for e in package.emulators)
   text = run.get("note") or f"no emulator for {package.name} found: install {names}"
   return text + (f", or set {run['env']} to the emulator's command" if "env" in run else "")
