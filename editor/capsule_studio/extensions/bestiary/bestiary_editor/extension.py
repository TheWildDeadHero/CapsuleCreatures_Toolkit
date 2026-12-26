"""!Registers the bestiary editor with the plugin host."""
from __future__ import annotations

from typing import TYPE_CHECKING

from capsule_studio.plugins import registry

if TYPE_CHECKING:
   from capsule_studio.plugins.registry import ExtensionContext
   from capsule_studio.ui.world_shell import WorldWindow

   from .panel import BestiaryPanel

## Host id of the standalone bestiary editor (ui/bestiary_app.py).
BESTIARY_EDITOR = "bestiary-editor"


def _panel(host: WorldWindow) -> BestiaryPanel:
   """!Builds the Bestiary panel (Qt is imported here, by UI hosts only).
   @param host  PanelHost
   @return BestiaryPanel
   """
   from .panel import BestiaryPanel
   return BestiaryPanel(host)


def register(ctx: ExtensionContext) -> None:
   """!Adds the panel to the bestiary editor and the Studio's World page.
   @param ctx  ExtensionContext
   @return None
   """
   ctx.add_panel("bestiary", "Bestiary", _panel, hosts=(BESTIARY_EDITOR, registry.STUDIO))
