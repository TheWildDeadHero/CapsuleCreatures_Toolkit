"""!Finding target packages: the built-in ones, imported ones, and those a game brings along."""
from __future__ import annotations

import json
from collections.abc import Sequence
from dataclasses import replace
from pathlib import Path

from . import limits, manifest
from .manifest import PackageError, TargetPackage

## The built-in packages' folder. A package is any folder below it with a target.json.
BUILT_IN = Path(__file__).resolve().parent.parent / "targets"
## A game's project manifest, in its folder.
PROJECT_MANIFEST = Path("reference") / "project.json"
## Its key with the packages it brings along: folders, relative to the game's folder (as "plugins" are).
PACKAGES_KEY = "target_packages"


def newer(package: TargetPackage, other: TargetPackage) -> bool:
   """!Whether a package is newer than another.
   @param package  the package
   @param other    the other one
   @return True when its version is later (calendar versions sort as texts)
   """
   return package.data["version"] > other.data["version"]


class Library:
   """!The packages an editor or a build knows, each checked and with its `extends` applied."""

   def __init__(self, built_in: Path = BUILT_IN, external: Sequence[Path] = (),
                imported: Sequence[Path] = ()) -> None:
      """!Reads the packages.
      @param built_in  the folder of built-in packages
      @param external  folders of packages a game brings along
      @param imported  folders of packages the person imported. One takes the place of a built-in package when it is
                       newer; a game's own package goes before an imported one
      @throws PackageError for a package that does not fit, or an id used twice
      """
      ## The limit registry.
      self.limits = limits.registry()
      ## The packages as they are written, by id.
      self._read: dict[str, TargetPackage] = {}
      ## The whole packages, by id.
      self.packages: dict[str, TargetPackage] = {}
      found = [manifest.read(f.parent) for f in sorted(built_in.rglob(manifest.MANIFEST_NAME))]
      found += [manifest.read(f, external=True) for f in external]
      for package in found:
         other = self._read.get(package.target_id)
         if other is not None:
            raise PackageError(f"two packages are called {package.target_id}: {other.folder} and {package.folder}")
         self._read[package.target_id] = package
      for folder in imported:
         self._take(manifest.read(folder, external=True, imported=True))
      for target_id in self._read:
         self.packages[target_id] = self._whole(target_id, [])
      for package in self.packages.values():
         self._check(package)

   def _take(self, package: TargetPackage) -> None:
      """!Takes an imported package in, unless the one that is there goes before it.
      @param package  the package
      @return None
      @throws PackageError when two imported packages have one id
      """
      other = self._read.get(package.target_id)
      if other is None:
         self._read[package.target_id] = package
      elif other.imported:
         raise PackageError(f"two packages are called {package.target_id}: {other.folder} and {package.folder}")
      elif not other.external and newer(package, other):
         self._read[package.target_id] = replace(package, external=False)

   def _whole(self, target_id: str, chain: list[str]) -> TargetPackage:
      """!A package with its `extends` applied, from the far end of the chain on.
      @param target_id  the package
      @param chain      the packages that led here
      @return the whole package
      @throws PackageError when the chain is broken or goes round
      """
      if target_id in chain:
         raise PackageError(f"packages extend each other in a circle: {' -> '.join(chain + [target_id])}")
      package = self._read.get(target_id)
      if package is None:
         raise PackageError(f"{chain[-1]} extends {target_id}, which is no package here")
      base = package.data.get("extends")
      return package if base is None else package.extended(self._whole(base, chain + [target_id]))

   def _check(self, package: TargetPackage) -> None:
      """!Checks a whole package: its parts, its limits and the packages it uses.
      @param package  the package
      @return None
      @throws PackageError when something does not fit
      """
      manifest.check_whole(package)
      limits.check_limits(package, self.limits)
      for used in package.data.get("hal", {}).get("uses", []):
         if used not in self._read or self._read[used].kind != manifest.KIND_SUPPORT:
            raise PackageError(f"{package.folder}: hal.uses: {used} is no {manifest.KIND_SUPPORT} package here")

   def games(self, host: str | None = None) -> list[TargetPackage]:
      """!The targets a game can choose.
      @param host  a system that has to be able to build them, or None for all
      @return packages: this computer's own kind (run kind native) first, then by `order` and name
      """
      found = [p for p in self.packages.values() if p.kind == manifest.KIND_GAME]
      return sorted((p for p in found if host is None or p.builds_on(host)),
                    key=lambda p: (p.run_kind != manifest.RUN_NATIVE, p.data.get("order", manifest.LAST_ORDER), p.name))

   def game(self, target_id: str) -> TargetPackage:
      """!One target a game can choose.
      @param target_id  its id
      @return the package
      @throws PackageError when there is none of that id
      """
      package = self.packages.get(target_id)
      if package is None or package.kind != manifest.KIND_GAME:
         raise PackageError(f"no target {target_id!r} (targets: {', '.join(p.target_id for p in self.games())})")
      return package

   def profile(self, target_ids: Sequence[str]) -> limits.Profile:
      """!The combined profile of some targets.
      @param target_ids  their ids
      @return the profile
      @throws PackageError for an unknown target, or none at all
      """
      return limits.profile([self.game(i) for i in target_ids], self.limits)


def game_packages(game: Path) -> list[Path]:
   """!The package folders a game brings along.
   @param game  the game's folder
   @return folders, absolute
   @throws PackageError when the project manifest cannot be read or lists something else
   """
   path = game / PROJECT_MANIFEST
   try:
      data = json.loads(path.read_text(encoding="utf-8"))
   except (OSError, ValueError) as e:
      raise PackageError(f"cannot read {path}: {e}") from None
   given = data.get(PACKAGES_KEY, []) if isinstance(data, dict) else None
   if not isinstance(given, list) or not all(isinstance(p, str) and p for p in given):
      raise PackageError(f"{path}: {PACKAGES_KEY} has to be a list of folders")
   return [(game / p).resolve() for p in given]
