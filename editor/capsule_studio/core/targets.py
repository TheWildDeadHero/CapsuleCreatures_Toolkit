"""!The build targets the editors know: the toolkit's target packages (peridot/, D-1). No Qt.

Nothing in the editors names a target: what there is to build, what it needs and what starts it comes from each
package's target.json, read by peridot's own library.
"""
from __future__ import annotations

import functools
import sys
from typing import TYPE_CHECKING

from . import engine

## ProjectPeridot's folder: the package library, the limit registry and the built-in packages.
PERIDOT = engine.STUDIO_ROOT / "peridot"
# target_packages is a package of its own beside the editor, so its folder goes on the path (as engine.root() does).
if str(PERIDOT) not in sys.path:
   sys.path.insert(0, str(PERIDOT))

from target_packages import hosts, library, manifest  # noqa: E402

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
