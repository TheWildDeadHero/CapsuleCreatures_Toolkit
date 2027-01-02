"""!The build targets the editors know: the toolkit's target packages (peridot/, D-1). No Qt.

Nothing in the editors names a target: what there is to build, what it needs and what starts it comes from each
package's target.json, read by peridot's own library. So do the limits a game's data is checked against.

A game's "targets" list names the engine's platforms, and several packages can share one (linux, macos and windows are
all "desktop"): such a platform has the strictest limits of its packages.
"""
from __future__ import annotations

import functools
import sys
from collections.abc import Iterable
from typing import TYPE_CHECKING, Any

from . import engine
from .document import DocumentError

## ProjectPeridot's folder: the package library, the limit registry and the built-in packages.
PERIDOT = engine.STUDIO_ROOT / "peridot"
# target_packages is a package of its own beside the editor, so its folder goes on the path (as engine.root() does).
if str(PERIDOT) not in sys.path:
   sys.path.insert(0, str(PERIDOT))

from target_packages import hosts, library, limits, manifest  # noqa: E402

if TYPE_CHECKING:
   from target_packages.manifest import TargetPackage


@functools.lru_cache(maxsize=1)
def built_in() -> library.Library:
   """!The built-in packages, read once.
   @return the library
   """
   return library.Library()


def here() -> list[TargetPackage]:
   """!The targets this computer can build, its own first.
   @return packages
   """
   return built_in().games(hosts.host_system())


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

def _packages_of(platform: str) -> list[TargetPackage]:
   """!The packages that build for one of the engine's platforms.
   @param platform  its name
   @return packages (empty: none, as for the engine's own test build)
   """
   return [p for p in built_in().games() if p.data["platform"] == platform]


def platforms() -> list[str]:
   """!The platform names a game's "targets" may list: the engine's, then those only a package knows.
   @return names
   """
   known = list(engine.tool("build_settings").PLATFORMS)
   return list(dict.fromkeys(known + [p.data["platform"] for p in built_in().games()]))


def platform_limits(platform: str | None = None) -> dict[str, Any]:
   """!What a game may use on one platform: the strictest values of its packages (peridot/limits.json says what each
   limits). A platform without a package, and a limit the packages' registry doesn't have, keep the engine's value.
   @param platform  one of platforms(), or None for the engine's default (the GBA)
   @return values by key
   @throws DocumentError for an unknown platform
   """
   settings = engine.tool("build_settings")
   name = settings.DEFAULT_PLATFORM if platform is None else platform
   if name not in platforms():
      raise DocumentError(f"unknown platform {name!r} (platforms: {', '.join(platforms())})")
   of_engine = settings.platform_limits(name) if name in settings.PLATFORMS else {}
   packages = _packages_of(name)
   return {**of_engine, **(limits.profile(packages, built_in().limits).values if packages else {})}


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
