"""!The games and windows of the World page's side by side drives."""
from __future__ import annotations

import json
import os
import shutil
from pathlib import Path
from typing import Any, Callable


def copied(world: str, *folders: str) -> Callable[[Path], Path]:
   """!Makes games out of folders of the engine.
   @param world    the folder with the world
   @param folders  the folders, from the engine's root
   @return what copies them into a folder and gives the world's file
   """
   def make(root: Path) -> Path:
      """!Copies them.
      @param root  the game's folder
      @return the world's file
      """
      engine = Path(os.environ["CAPSULE_ENGINE"])
      for folder in folders:
         shutil.copytree(engine / folder, root / folder, ignore=shutil.ignore_patterns("__pycache__"))
      return root / world / "world.json"
   return make


## The engine's test maps.
TEST_MAPS = copied("tests/data/maps", "tests/data/maps", "samples/starter")
## The map sandbox.
SANDBOX = copied("apps/sandbox_map/data", "apps/sandbox_map/data", "samples/starter")
## The maps with interactions of cells.
INTERACTIONS = copied("tests/data/cell_interactions", "tests/data/cell_interactions", "tests/data/doors_overrides")

## The bestiary sandbox, with the battle data it names.
BESTIARY = copied("apps/sandbox_bestiary/data", "apps/sandbox_bestiary/data", "apps/sandbox_bestiary/reference",
                  "apps/sandbox_map/data", "samples/starter")
## The map sandbox as a whole game.
GAME = copied("apps/sandbox_map/data", "apps/sandbox_map/data", "apps/sandbox_map/reference", "samples/starter")
## The engine's sample plugin with data of its own.
DATA_PLUGIN = "samples/plugins/party_moods"


def plugin_game(root: Path) -> Path:
   """!Makes the map sandbox with the sample plugin.
   @param root  the game's folder
   @return the world's file
   """
   world = GAME(root)
   game = root / "apps" / "sandbox_map"
   folder = f"plugins/{Path(DATA_PLUGIN).name}"
   shutil.copytree(Path(os.environ["CAPSULE_ENGINE"]) / DATA_PLUGIN, game / folder,
                   ignore=shutil.ignore_patterns("__pycache__"))
   manifest = game / "reference" / "project.json"
   data = json.loads(manifest.read_text(encoding="utf-8"))
   data["plugins"] = [folder]
   manifest.write_text(json.dumps(data, indent=1), encoding="utf-8")
   return world


def no_bestiary(root: Path) -> Path:
   """!Makes the map sandbox without its bestiary.
   @param root  the game's folder
   @return the world's file
   """
   world = GAME(root)
   manifest = root / "apps" / "sandbox_map" / "reference" / "project.json"
   data = json.loads(manifest.read_text(encoding="utf-8"))
   (world.parent.parent / data.pop("bestiary")).unlink()
   manifest.write_text(json.dumps(data, indent=1), encoding="utf-8")
   return world


def world_window(path: Path) -> Any:
   """!The Python editor's World page as the Studio hosts it.
   @param path  the world's file
   @return the window
   """
   from capsule_studio.plugins.registry import STUDIO_HOSTS
   from capsule_studio.ui.world_shell import WORLD_PANELS, WorldWindow
   return WorldWindow(WORLD_PANELS, str(path), STUDIO_HOSTS, "World")
