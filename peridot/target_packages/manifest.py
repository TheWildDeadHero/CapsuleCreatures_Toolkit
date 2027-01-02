"""!The capsule.target/1 format: what a target.json may say, and TargetPackage, a package after `extends`."""
from __future__ import annotations

import json
from collections.abc import Mapping
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Any

from .shapes import Anything, Count, Exactly, Flag, Group, ListOf, MapOf, PackagePath, Report, Text

## A package's manifest, in its folder.
MANIFEST_NAME = "target.json"
## The format's name and version.
SCHEMA = "capsule.target/1"
## The package contract's version: raised only when packages written for the old one stop working.
API = 1

## Kind: a target a game can choose.
KIND_GAME = "game"
## Kind: shared by the packages that extend it, never chosen itself.
KIND_BASE = "base"
## Kind: HAL parts other packages use, never chosen itself.
KIND_SUPPORT = "support"
## Kind: for automatic checks only, never shown in an editor.
KIND_CHECK = "check"

## How a result starts: the program starts itself on this computer.
RUN_NATIVE = "native"
## How a result starts: in one of the package's emulators.
RUN_EMULATOR = "emulator"
## How a result starts: only on the device itself (no emulator exists; `note` says how to get it there).
RUN_DEVICE = "device"

## The systems an editor runs on.
HOSTS = ("linux", "macos", "windows", "haiku")
## The processor types a bundled emulator may be for.
ARCHITECTURES = ("x86_64", "arm64")
## The word in an emulator's `arguments` that stands for the result's path.
FILE_WORD = "{file}"
## Key of `places` for every system.
ANY_HOST = "any"
## Keys a package never takes from the one it extends.
OWN_KEYS = ("schema", "id", "name", "version", "api", "kind", "extends", "default_for_new_games", "docs", "order")
## `order` of a package that gives none: after all that do.
LAST_ORDER = 1000

## An id: lower-case words joined by - .
ID = Text(r"[a-z0-9]+(-[a-z0-9]+)*", "lower-case letters, digits and single dashes")
## A system an editor runs on.
HOST = Text(choices=HOSTS, wanted="a system")
## An environment variable's name.
VARIABLE = Text(r"[A-Z][A-Z0-9_]*", "an environment variable's name")
## An https address.
ADDRESS = Text(r"https://\S+", "an https address")

## Files an emulator needs that nobody may pass on (a console's BIOS). There is deliberately no key for a path in the
## package: the person names their own copy.
FIRMWARE = Group({"name": Text(), "env": VARIABLE, "required": Flag(), "note": Text()}, ("name", "env", "required"))

## An emulator's program carried in the package, for one system and processor.
BUNDLED = Group({"program": PackagePath(exists=False), "url": ADDRESS,
                 "sha256": Text(r"[0-9a-f]{64}", "64 lower-case hexadecimal digits")}, ("program",))

## An emulator: how to find it, and how to start a game in it.
EMULATOR = Group({
   "id": ID,
   "name": Text(),
   "homepage": ADDRESS,
   "env": VARIABLE,
   "bundled": MapOf(Text(choices=tuple(f"{h}-{a}" for h in HOSTS for a in ARCHITECTURES), wanted="SYSTEM-PROCESSOR"),
                    BUNDLED),
   "programs": ListOf(Text()),
   "flatpak": Text(),
   "places": MapOf(Text(choices=(ANY_HOST,) + HOSTS, wanted="a system"), ListOf(Text())),
   "windows_program": Flag(),
   "arguments": ListOf(Text()),
   "firmware": ListOf(FIRMWARE),
   "license": Text(),
   "source": ADDRESS,
}, ("id", "name"))

## One part of a toolchain: a program on PATH or a file, either under any of several names.
REQUIREMENT = Group({"name": Text(), "env": VARIABLE, "programs": ListOf(Text()),
                     "min_version": Text(r"\d+\.\d+", "a version, MAJOR.MINOR"), "files": ListOf(Text()),
                     "hint": Text(), "hosts": ListOf(HOST)}, ("name",))

## Where a part of the toolchain is, a folder or a file: a variable, else each system's usual places.
LOCATION = Group({"env": VARIABLE, "default": MapOf(Text(choices=(ANY_HOST,) + HOSTS, wanted="a system"),
                                                    ListOf(Text()))}, ("default",))

## Folders for the build's PATH; `unless` names a program that makes them unnecessary when PATH has it already.
PATH_FOLDERS = Group({"folders": ListOf(Text()), "unless": Text()}, ("folders",))

## The whole target.json.
TARGET = Group({
   "schema": Exactly(SCHEMA),
   "id": ID,
   "name": Text(),
   "version": Text(r"\d{4}\.\d{2}\.\d{2}\.\d{4}", "a calendar version, YYYY.MM.DD.MMMM"),
   "api": Exactly(API),
   "kind": Text(choices=(KIND_GAME, KIND_BASE, KIND_SUPPORT, KIND_CHECK), wanted="a kind"),
   "extends": ID,
   "default_for_new_games": Flag(),
   "order": Count(),
   "docs": PackagePath(),
   "platform": ID,
   "hosts": ListOf(HOST),
   "presets": Group({"debug": Text(), "release": Text()}, ("debug", "release")),
   "toolchain": Group({
      "cmake": PackagePath(),
      "hooks": PackagePath(),
      "locations": MapOf(Text(r"[a-z][a-z0-9_]*", "a lower-case name"), LOCATION),
      "path": MapOf(HOST, PATH_FOLDERS),
      "definitions": MapOf(Text(choices=(ANY_HOST,) + HOSTS, wanted="a system"),
                           MapOf(Text(r"[A-Z][A-Z0-9_]*", "a CMake variable's name"), Text())),
      "requires": ListOf(REQUIREMENT),
      "setup": MapOf(HOST, PackagePath()),
   }),
   "hal": Group({"api": Exactly(1), "sources": ListOf(PackagePath()), "uses": ListOf(ID),
                 "provides": ListOf(Text())}, ("api",)),
   "input": PackagePath(),
   "outputs": ListOf(Group({"kind": Text(), "suffix": Text(r"(\.[a-z0-9]+)?", "a suffix such as .gba, or empty",
                                                           empty=True), "run": Flag()}, ("kind", "suffix"))),
   "run": Group({"kind": Text(choices=(RUN_NATIVE, RUN_EMULATOR, RUN_DEVICE), wanted="a kind"), "env": VARIABLE,
                 "emulators": ListOf(EMULATOR), "note": Text()}, ("kind",)),
   "limits": MapOf(Text(), Anything()),
   "licenses": ListOf(Group({"name": Text(), "license": Text(), "notice": Text(), "url": ADDRESS},
                            ("name", "license"))),
}, ("schema", "id", "name", "version", "api", "kind"))


class PackageError(Exception):
   """!A package, a game's list of packages or a limit that does not fit; the message names all that is wrong."""


def _merged(base: Mapping[str, Any], own: Mapping[str, Any]) -> dict[str, Any]:
   """!A package's keys over those of the package it extends: objects merge key by key, all else is replaced.
   @param base  the extended package's object
   @param own   the package's own object
   @return the merged object
   """
   out = dict(base)
   for name, value in own.items():
      below = base.get(name)
      out[name] = _merged(below, value) if isinstance(below, dict) and isinstance(value, dict) else value
   return out


@dataclass(frozen=True)
class TargetPackage:
   """!One package. Every path in `data` is absolute."""
   ## The folder target.json is in.
   folder: Path
   ## The checked manifest, with what it takes from the package it extends once extended() made it.
   data: dict[str, Any]
   ## True for a package that is none of the editor's own: one a game brings along, or an imported one.
   external: bool = False
   ## True for a package the person imported. One that took the place of a built-in package is not external.
   imported: bool = False

   @property
   def needs_trust(self) -> bool:
      """!Whether editors ask before they first build with the package.
      @return True for everything that did not come with the editor
      """
      return self.external or self.imported

   @property
   def target_id(self) -> str:
      """!The package's id.
      @return the id
      """
      return self.data["id"]

   @property
   def name(self) -> str:
      """!The name shown to people.
      @return the name
      """
      return self.data["name"]

   @property
   def kind(self) -> str:
      """!The package's kind.
      @return a KIND_ value
      """
      return self.data["kind"]

   @property
   def limits(self) -> dict[str, Any]:
      """!The limits the package sets.
      @return values by key (limits.json)
      """
      return self.data.get("limits", {})

   @property
   def toolchain(self) -> dict[str, Any]:
      """!The toolchain section.
      @return the section, empty when there is none
      """
      return self.data.get("toolchain", {})

   @property
   def run_kind(self) -> str | None:
      """!How a result starts.
      @return a RUN_ value, or None for a package that makes nothing to start
      """
      return self.data.get("run", {}).get("kind")

   @property
   def emulators(self) -> list[dict[str, Any]]:
      """!The emulators that start a result, the preferred one first.
      @return emulator objects (EMULATOR)
      """
      return self.data.get("run", {}).get("emulators", [])

   def builds_on(self, host: str) -> bool:
      """!Whether a system can build the target.
      @param host  a HOSTS value
      @return True when it can
      """
      return host in self.data.get("hosts", [])

   def extended(self, base: TargetPackage) -> TargetPackage:
      """!The package with everything it does not say itself taken from another.
      @param base  the package it extends, already extended
      @return the whole package
      """
      shared = {k: v for k, v in base.data.items() if k not in OWN_KEYS}
      own = self.data
      return replace(self, data=_merged(shared, own))


def read(folder: Path, external: bool = False, imported: bool = False) -> TargetPackage:
   """!Reads and checks one package's own manifest, without `extends`.
   @param folder    the package's folder
   @param external  True for a package that is none of the editor's own
   @param imported  True for an imported one
   @return the package
   @throws PackageError when it cannot be read or does not fit the format
   """
   path = folder / MANIFEST_NAME
   try:
      raw = json.loads(path.read_text(encoding="utf-8"))
   except (OSError, ValueError) as e:
      raise PackageError(f"cannot read {path}: {e}") from None
   report = Report(folder)
   data = TARGET.check(raw, "", report)
   if report.problems:
      raise PackageError(_listed(path, report.problems))
   return TargetPackage(folder, data, external, imported)


def _listed(path: Path, problems: list[str]) -> str:
   """!A message with every problem of a file.
   @param path      the file
   @param problems  the problems
   @return the message
   """
   return "\n   ".join([f"{path}:"] + problems)


def _emulator_problems(package: TargetPackage) -> list[str]:
   """!What is wrong with a whole package's `run` section.
   @param package  the package, extended
   @return problems
   """
   report = Report(package.folder)
   kind, emulators = package.run_kind, package.emulators
   if kind == RUN_EMULATOR and not emulators:
      report.add("run.emulators", "names no emulator (a target with none has the run kind device)")
   if kind != RUN_EMULATOR and emulators:
      report.add("run.emulators", f"only goes with the run kind {RUN_EMULATOR}")
   if kind == RUN_DEVICE and not package.data["run"].get("note"):
      report.add("run.note", "is missing: say how a game gets onto the device")
   ids = [e["id"] for e in emulators]
   for twice in sorted({i for i in ids if ids.count(i) > 1}):
      report.add("run.emulators", f"{twice} is there twice")
   for i, emulator in enumerate(emulators):
      where = f"run.emulators[{i}]"
      if not any(emulator.get(k) for k in ("env", "bundled", "programs", "flatpak", "places")):
         report.add(where, "says nowhere to look for it (env, bundled, programs, flatpak or places)")
      if not any(FILE_WORD in a for a in emulator.get("arguments", [FILE_WORD])):
         report.add(f"{where}.arguments", f"never says {FILE_WORD}, the game to start")
      if emulator.get("bundled"):
         # Passing an emulator on means keeping its licence: both keys go into the notices.
         for key in ("license", "source"):
            if key not in emulator:
               report.add(f"{where}.{key}", "is missing: a bundled emulator needs its licence and its source's address")
         for system, program in emulator["bundled"].items():
            if "url" in program and "sha256" not in program:
               report.add(f"{where}.bundled.{system}.sha256", "is missing: a download needs its checksum")
   return report.problems


def check_whole(package: TargetPackage) -> None:
   """!Checks what a package has to have once `extends` is applied.
   @param package  the package, extended
   @return None
   @throws PackageError when something is missing or contradicts itself
   """
   report = Report(package.folder)
   # Only these two kinds make something; a base may leave gaps for the packages that extend it.
   if package.kind in (KIND_GAME, KIND_CHECK):
      for key in ("platform", "hosts", "presets"):
         if not package.data.get(key):
            report.add(key, "is missing")
   if package.kind == KIND_GAME:
      for key in ("outputs", "run"):
         if not package.data.get(key):
            report.add(key, "is missing")
      outputs = package.data.get("outputs", [])
      if outputs and not any(o.get("run") for o in outputs):
         report.add("outputs", "marks no output with \"run\": true")
      report.problems += _emulator_problems(package)
   elif package.data.get("default_for_new_games"):
      report.add("default_for_new_games", f"only goes with the kind {KIND_GAME}")
   if report.problems:
      raise PackageError(_listed(package.folder / MANIFEST_NAME, report.problems))
