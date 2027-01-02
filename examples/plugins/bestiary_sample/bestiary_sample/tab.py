"""!The sample's Summary tab: how many entries each area's habitat lists (summary.summary())."""
from __future__ import annotations

from capsule_studio.plugins import native

from . import summary


class SummaryTab(native.NativePanel):
   """!A tab of the Bestiary page."""

   def form(self) -> native.Node:
      """!See NativePanel.form().
      @return the summary
      """
      bestiary = self.host.bestiary()
      lines = summary.summary(bestiary) if bestiary is not None else []
      return native.column("page", [native.text("summary", "\n".join(lines))])
