"""!The sample's panel: every opponent in one table, what the chosen one brings, and a raise for all rewards."""
from __future__ import annotations

from typing import TYPE_CHECKING

from capsule_studio.plugins import native as n

from . import opponents

if TYPE_CHECKING:
   from capsule_studio.core.document import Document

## The table's columns of the reward and of the escape check box.
REWARD_COLUMN, ESCAPE_COLUMN = 3, 4
## The raise offered first, percent.
FIRST_RAISE = 10
## The highest raise, percent.
HIGHEST_RAISE = 200


class OpponentsPanel(n.NativePanel):
   """!The Opponents panel."""

   def __init__(self, host: n.NativeHost) -> None:
      """!Starts with no opponent chosen.
      @param host  the editor
      """
      super().__init__(host)
      ## The chosen party's name, or "".
      self.chosen = ""
      ## The raise in the field, percent.
      self.percent = FIRST_RAISE

   def game_changed(self) -> None:
      """!Another game: its parties are others.
      @return None
      """
      self.chosen = ""

   def battle(self) -> Document | None:
      """!The game's battle manifest.
      @return its Document, or None when the game has none
      """
      path = self.host.game_file("battle")
      return self.host.document(path, opponents.BATTLE_SCHEMA) if path is not None else None

   def form(self) -> n.Node:
      """!See NativePanel.form().
      @return the panel's controls
      """
      doc = self.battle()
      if doc is None:
         return n.text("none", "This game has no battle data.", tone="faint")
      found = opponents.opponents(doc.data)
      chosen = next((o for o in found if o.name == self.chosen), None)
      return n.column("page", [
         n.heading("title", "Opponents at a glance"),
         n.row("raise_row", [
            n.number("percent", "Raise every reward by", self.percent, 1, HIGHEST_RAISE, unit=" %"),
            n.button("raise", "Raise", enabled=bool(found), tip="One step in Edit > Undo"),
         ]),
         n.panes("panes", [
            n.table("parties", ["Opponent", "Creatures", "Highest level", "Reward", "Can run away"],
                    [n.table_row(o.name, [o.name, str(len(o.members)), str(o.highest_level()), str(o.reward),
                                          "true" if o.escape else "false"]) for o in found],
                    value=chosen.name if chosen is not None else "",
                    cells=[n.cell(), n.cell(), n.cell(), n.cell("edit"), n.cell("check")],
                    tip="Double-click a reward to change it"),
            n.group("details", chosen.name if chosen is not None else "Creatures", [
               n.table("members", ["Species", "Level"],
                       [n.table_row(str(i), [species, str(level)]) for i, (species, level) in
                        enumerate(chosen.members)])
               if chosen is not None else n.text("hint", "Choose an opponent to see its creatures.", tone="faint"),
            ]),
         ]),
      ])

   def handle(self, event: n.Event) -> None:
      """!See NativePanel.handle().
      @param event  what the user did
      @return None
      """
      if event.id == "percent":
         self.percent = event.value
         return
      if event.id == "parties" and event.do == "value":
         self.chosen = event.value
         return
      doc = self.battle()
      if doc is None:
         return
      if event.id == "raise":
         self.host.edit(f"Raise rewards by {self.percent} %", doc,
                        lambda: opponents.raise_rewards(doc.data, self.percent))
      elif event.do == "edit" and event.column == REWARD_COLUMN:
         self.host.edit(f"Reward of {event.row}", doc,
                        lambda: opponents.set_reward(doc.data, event.row, event.value))
      elif event.do == "edit" and event.column == ESCAPE_COLUMN:
         self.host.edit(f"Escape from {event.row}", doc,
                        lambda: opponents.set_escape(doc.data, event.row, event.value == "true"))
