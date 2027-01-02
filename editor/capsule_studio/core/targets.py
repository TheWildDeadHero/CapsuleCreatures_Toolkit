"""!The build targets the editors know: the toolkit's target packages (peridot/, D-1). No Qt.

Nothing in the editors names a target: what there is to build, what it needs and what starts it comes from each
package's target.json, read by peridot's own library. So do the limits a game's data is checked against.

A game's "targets" list names the engine's platforms, and several packages can share one (linux, macos and windows are
all "desktop"): such a platform has the strictest limits of its packages.

More packages can be imported into a folder of the person's own (target_packages.imports), where every editor finds
them. A newer version of a built-in package takes its place; any other is one more target, which a game names by its id.

A game can bring packages of its own (its reference/project.json "target_packages"). Its "targets" name those by their
ids. Reading one runs nothing; the editors ask before they first build with one.
"""
from __future__ import annotations

import functools
import sys
from collections.abc import Iterable
from pathlib import Path
from typing import TYPE_CHECKING, Any

from . import engine, manifest_io
from .document import DocumentError

## ProjectPeridot's folder: the package library, the limit registry and the built-in packages.
PERIDOT = engine.STUDIO_ROOT / "peridot"
# target_packages is a package of its own beside the editor, so its folder goes on the path (as engine.root() does).
if str(PERIDOT) not in sys.path:
   sys.path.insert(0, str(PERIDOT))

from target_packages import hosts, imports, library, limits, manifest  # noqa: E402

## Games whose own packages stay read.
GAMES_KEPT = 8

if TYPE_CHECKING:
   from target_packages.manifest import TargetPackage


@functools.lru_cache(maxsize=1)
def imported() -> imports.Imported:
   """!The packages the person imported, looked for once (and again after import_package() and remove_package()).
   @return their folders, and what is wrong with those that can't be used
   """
   return imports.usable(imports.present(imports.user_folder()))


@functools.lru_cache(maxsize=1)
def installed() -> library.Library:
   """!The packages every game can use: the built-in and the imported ones.
   @return the library
   """
   return library.Library(imported=imported().folders)


def refresh() -> None:
   """!Forgets every package read, so that the next question reads them again.
   @return None
   """
   for known in (imported, installed, _read):
      known.cache_clear()


def import_package(source: Path, replace: bool = False) -> TargetPackage:
   """!Imports a target package; nothing of it runs.
   @param source   its folder, its target.json or a zip file
   @param replace  True to take the place of a package with the same id
   @return the package
   @throws imports.AlreadyThere for an id that is taken, library.PackageError for a package that does not fit
   """
   package = imports.add(source, imports.user_folder(), replace)
   refresh()
   return package


def remove_package(target_id: str) -> Path:
   """!Removes an imported target package.
   @param target_id  its id
   @return the folder that is gone
   @throws library.PackageError when no imported package has the id
   """
   folder = imports.remove(target_id, imports.user_folder())
   refresh()
   return folder


@functools.lru_cache(maxsize=GAMES_KEPT)
def _read(folders: tuple[Path, ...], _changed: tuple[int, ...]) -> library.Library:
   """!The installed packages and a game's own, read again when a manifest changes.
   @param folders   the game's packages
   @param _changed  when each one's manifest was last written
   @return the library
   @throws library.PackageError for a package that does not fit
   """
   return library.Library(external=folders, imported=imported().folders)


def of_game(game: Path | None) -> library.Library:
   """!The packages a game can use: the installed ones and those it brings along.
   @param game  the game's folder, or None for the installed ones only
   @return the library
   @throws library.PackageError when the game's list, or a package in it, does not fit
   """
   if game is None:
      return installed()
   try:
      data = manifest_io.load(game / library.PROJECT_MANIFEST)
   except (OSError, ValueError):
      return installed()   # whoever needs the manifest itself reports what is wrong with it
   if not isinstance(data, dict) or library.PACKAGES_KEY not in data:
      return installed()
   folders = tuple(library.game_packages(game))
   files = [f / manifest.MANIFEST_NAME for f in folders]
   return _read(folders, tuple(f.stat().st_mtime_ns if f.is_file() else 0 for f in files))


def here(game: Path | None = None) -> list[TargetPackage]:
   """!The targets this computer can build, its own first.
   @param game  the game's folder, for the packages it brings along, or None
   @return packages
   @throws library.PackageError when one of the game's packages does not fit
   """
   return of_game(game).games(hosts.host_system())


def host() -> hosts.Host:
   """!This computer, with the folder holding the umbrella as the workspace.
   @return the computer
   """
   try:
      # engine/ is in the umbrella, and the umbrella in the workspace.
      workspace = engine.root().parent.parent
   except engine.EngineNotFound:
      workspace = None
   return hosts.Host(workspace=workspace)


# -- limits -----------------------------------------------------------------------------------------------------------

class OwnTarget(str):
   """!The name of a package that is none of the editor's own, in a game's list of targets. It knows its package,
   so that its limits are found without the game."""

   ## The package.
   package: TargetPackage

   def __new__(cls, package: TargetPackage) -> OwnTarget:
      """!Names a package.
      @param package  the package
      @return its id
      """
      name = super().__new__(cls, package.target_id)
      name.package = package
      return name


def own_targets(game: Path | None) -> list[OwnTarget]:
   """!The targets a game names by their ids: those it brings along, and the imported ones.
   @param game  the game's folder, or None
   @return their names
   @throws library.PackageError when one of them does not fit
   """
   return [OwnTarget(p) for p in of_game(game).games() if p.external]


def engine_platform(name: str | None) -> str | None:
   """!The platform the engine's own tools check for.
   @param name  a target of a game, or None
   @return the name; for a game's own package its platform, or None (the engine's default, the strictest) when the
           engine has no such platform
   """
   if not isinstance(name, OwnTarget):
      return name
   platform = name.package.data["platform"]
   return platform if platform in engine.tool("build_settings").PLATFORMS else None


def _packages_of(platform: str) -> list[TargetPackage]:
   """!The packages that build for one of the engine's platforms.
   @param platform  its name
   @return packages (empty: none, as for the engine's own test build)
   """
   return [p for p in installed().games() if p.data["platform"] == platform and not p.external]


def platforms() -> list[str]:
   """!The platform names a game's "targets" may list: the engine's, then those only a package knows.
   @return names
   """
   known = list(engine.tool("build_settings").PLATFORMS)
   return list(dict.fromkeys(known + [p.data["platform"] for p in installed().games() if not p.external]))


def platform_limits(platform: str | None = None) -> dict[str, Any]:
   """!What a game may use on one platform: the strictest values of its packages (peridot/limits.json says what each
   limits). A platform without a package, and a limit the packages' registry doesn't have, keep the engine's value.
   @param platform  one of platforms(), an OwnTarget, or None for the engine's default (the GBA)
   @return values by key
   @throws DocumentError for an unknown platform
   """
   if isinstance(platform, OwnTarget):
      return limits.profile([platform.package], installed().limits).values
   settings = engine.tool("build_settings")
   name = settings.DEFAULT_PLATFORM if platform is None else platform
   if name not in platforms():
      raise DocumentError(f"unknown platform {name!r} (platforms: {', '.join(platforms())})")
   of_engine = settings.platform_limits(name) if name in settings.PLATFORMS else {}
   packages = _packages_of(name)
   return {**of_engine, **(limits.profile(packages, installed().limits).values if packages else {})}


def strictest(key: str, names: Iterable[str]) -> int:
   """!A limit that holds on every one of some platforms.
   @param key    its key in platform_limits()
   @param names  platforms, at least one
   @return the smallest value
   @throws DocumentError for an unknown platform
   """
   return min(int(platform_limits(n)[key]) for n in names)


def loosest(key: str) -> int:
   """!The largest value a limit has on any platform.
   @param key  its key in platform_limits()
   @return the value
   """
   return max(int(platform_limits(n)[key]) for n in platforms())
