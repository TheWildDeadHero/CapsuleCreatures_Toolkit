"""!The sample's Summary tab: how many entries each area's habitat lists (summary.summary())."""
from __future__ import annotations

from typing import Any

from PySide6 import QtWidgets

from . import summary


class SummaryTab(QtWidgets.QWidget):
   """!A tab of the Bestiary page."""

   def __init__(self, page: Any) -> None:
      """!Builds the tab.
      @param page  the Bestiary page (bestiary(), run_change(), changed())
      """
      super().__init__()
      ## The page.
      self.page = page
      ## The summary.
      self.text = QtWidgets.QLabel()
      self.text.setWordWrap(True)
      layout = QtWidgets.QVBoxLayout(self)
      layout.addWidget(self.text)
      layout.addStretch(1)

   def refresh(self) -> None:
      """!Shows the summary (the page calls it after every change).
      @return None
      """
      b = self.page.bestiary()
      self.text.setText("\n".join(summary.summary(b)) if b is not None else "")
