"""!The World page's "Regions" panel: the world's worlds tree (worlds, their regions, their subregions and the maps
in each; capsule.world/1 "worlds") and the rules each level gives its maps, in four groups (field rules,
encounters, battle rules, presentation). The tree on the left adds, renames and removes levels and moves a map to
another subregion; the table on the right lists the chosen level's rules, each with the value it has there and where
that value comes from (the level itself or a level above), or, for a chosen map, every value the map resolves to and
its source (the map itself, its subregion, region or world: the engine's tools/world_tree.py). A world without a tree
offers to build one from its map groups. A chosen level's label (the name a player sees) is set under the table. The
collapsed "Advanced configuration" section holds the world's switch letting shown names repeat and, for a chosen
map, the rules a map gives itself only as advanced configuration (its own flight menu scope, warp transition and fade
rules); those rows are kept out of the map's main table. Every change is one undo step on the world Document (a
map's own rules: on the map's; the host's run_edit()); the engine's checks show under the table. Generic: nothing
here knows what a rule means to a game."""
from __future__ import annotations

import json
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from PySide6 import QtCore, QtWidgets

from ...core import engine, world_regions
from ..panel import EditorPanel
from ..panes import split_box
from ..widgets import CollapsibleSection, button, set_enabled

if TYPE_CHECKING:
   from ...core.document import Document
   from ...core.world import Project
   from ..panel import PanelHost

## Errors meaning the engine (its world tree tool) is missing or too old.
ENGINE_ERRORS = (engine.EngineNotFound, ImportError, AttributeError, KeyError)
## Rule table columns.
COLUMNS = ("Group", "Rule", "Value", "From")
## Rule table column of the value and of its source.
VALUE_COLUMN, SOURCE_COLUMN = 2, 3
## The advanced table's columns (a chosen map's own advanced rules).
ADVANCED_COLUMNS = ("Rule", "Value", "From")
## The advanced table's column holding the rule.
ADVANCED_RULE_COLUMN = 0
## Tree item data role holding (kind, name) of a level or ("map", name).
NODE_ROLE = QtCore.Qt.ItemDataRole.UserRole
## Colour of an error under the table.
ERROR_COLOR = "#c03030"
## Layout stretch of the tree column and of the rules column.
TREE_STRETCH, RULES_STRETCH = 2, 3
## What a value nothing gives shows.
UNSET = "-"


class RegionsPanel(EditorPanel):
   """!Edits the world's worlds tree and its levels' rules."""

   ## See EditorPanel.panel_id.
   panel_id = "regions"
   ## See EditorPanel.title.
   title = "Regions"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the panel.
      @param host    PanelHost with a project
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## True while the panel fills its widgets.
      self._filling = False
      ## The map node and advanced rule last chosen (chosen again when the tree refreshes on that map).
      self._map_rule: tuple[tuple[str, str], str] | None
      # Declared, then set: Doxygen 1.9.8 reads a later assignment of an annotated-and-set member as a new member.
      self._map_rule = None

      # -- the tree
      note = QtWidgets.QLabel("Every map is in one subregion; a subregion's rules apply to its maps unless a map "
                              "sets its own, then the region's, then the world's.")
      note.setWordWrap(True)
      ## Worlds, regions, subregions and their maps.
      self.tree = QtWidgets.QTreeWidget()
      self.tree.setHeaderLabels(["Worlds, regions, subregions and maps"])
      self.tree.itemSelectionChanged.connect(lambda: self._picked())
      levels_row = QtWidgets.QHBoxLayout()
      levels_row.addWidget(button("Add world", lambda: self.add_level("world"), "Add a world to the tree"))
      levels_row.addWidget(button("Add region", lambda: self.add_level("region"),
                                  "Add a region to the chosen world (or the chosen level's world)"))
      levels_row.addWidget(button("Add subregion", lambda: self.add_level("subregion"),
                                  "Add a subregion to the chosen region (or the chosen level's region)"))
      edit_row = QtWidgets.QHBoxLayout()
      edit_row.addWidget(button("Rename...", lambda: self.rename_level(), "Rename the chosen level"))
      edit_row.addWidget(button("Remove", lambda: self.remove_level(), "Remove the chosen level (it must hold no map)"))
      edit_row.addWidget(button("From map groups", lambda: self.from_groups(),
                                "Build the tree from the world's map groups (one world; a region per top-level group)"))
      ## The subregion the chosen map moves to.
      self.target = QtWidgets.QComboBox()
      self.target.setToolTip("The subregion the chosen map moves to")
      move_row = QtWidgets.QHBoxLayout()
      move_row.addWidget(QtWidgets.QLabel("Move map to"))
      move_row.addWidget(self.target, 1)
      move_row.addWidget(button("Move", lambda: self.move_map(), "Put the chosen map into that subregion"))
      left = QtWidgets.QVBoxLayout()
      left.addWidget(note)
      left.addWidget(self.tree, 1)
      left.addLayout(levels_row)
      left.addLayout(edit_row)
      left.addLayout(move_row)

      # -- the rules
      ## What the table shows.
      self.heading = QtWidgets.QLabel()
      self.heading.setWordWrap(True)
      ## The rules: group, rule, value, where it comes from.
      self.table = QtWidgets.QTableWidget(0, len(COLUMNS))
      self.table.setHorizontalHeaderLabels(list(COLUMNS))
      self.table.setSelectionBehavior(QtWidgets.QAbstractItemView.SelectionBehavior.SelectRows)
      self.table.setSelectionMode(QtWidgets.QAbstractItemView.SelectionMode.SingleSelection)
      self.table.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.NoEditTriggers)
      self.table.horizontalHeader().setStretchLastSection(True)
      self.table.itemSelectionChanged.connect(lambda: self._rule_picked())
      ## The chosen rule's value at the chosen level (JSON, or a bare name).
      self.value = QtWidgets.QLineEdit()
      self.value.setToolTip('JSON: true, 2, "cave", ["dark"], {"replace": []}; a bare word is a name')
      value_row = QtWidgets.QHBoxLayout()
      value_row.addWidget(QtWidgets.QLabel("Value here"))
      value_row.addWidget(self.value, 1)
      value_row.addWidget(button("Set", lambda: self.set_rule(), "Give the chosen level this value of the rule"))
      value_row.addWidget(button("Clear", lambda: self.clear_rule(), "The chosen level gives no value of the rule"))
      ## What the engine's checks say.
      self.problems = QtWidgets.QLabel()
      self.problems.setWordWrap(True)
      ## The chosen level's label: the name a player sees.
      self.label_field = QtWidgets.QLineEdit()
      self.label_field.setToolTip("The name a player sees (empty: none); a repeat within a kind needs the advanced "
                                  "setting below")
      label_row = QtWidgets.QHBoxLayout()
      label_row.addWidget(QtWidgets.QLabel("Shown name"))
      label_row.addWidget(self.label_field, 1)
      label_row.addWidget(button("Set name", lambda: self.set_label(), "Give the chosen level this shown name"))

      # -- advanced configuration (collapsed): settings most games never need
      ## The collapsed section.
      self.advanced = CollapsibleSection()
      ## Whether shown names may repeat (the world's advanced duplicate_display_names).
      self.duplicates = QtWidgets.QCheckBox("Shown names may repeat (two locations, or two levels of a kind)")
      self.duplicates.setToolTip("Internal names always stay unique; this lets the names a player sees repeat")
      self.duplicates.toggled.connect(lambda on: self.set_duplicates(on))
      ## What the map table shows.
      self.map_heading = QtWidgets.QLabel()
      self.map_heading.setWordWrap(True)
      ## A chosen map's advanced rules: rule, value, where it comes from.
      self.map_table = QtWidgets.QTableWidget(0, len(ADVANCED_COLUMNS))
      self.map_table.setHorizontalHeaderLabels(list(ADVANCED_COLUMNS))
      self.map_table.setSelectionBehavior(QtWidgets.QAbstractItemView.SelectionBehavior.SelectRows)
      self.map_table.setSelectionMode(QtWidgets.QAbstractItemView.SelectionMode.SingleSelection)
      self.map_table.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.NoEditTriggers)
      self.map_table.horizontalHeader().setStretchLastSection(True)
      self.map_table.itemSelectionChanged.connect(lambda: self._map_rule_picked())
      ## The chosen map's own value of the chosen advanced rule.
      self.map_value = QtWidgets.QLineEdit()
      self.map_value.setToolTip('JSON: "region", "white", [{"to": "cave", "out": "white"}]; a bare word is a name')
      map_value_row = QtWidgets.QHBoxLayout()
      map_value_row.addWidget(QtWidgets.QLabel("Map's own value"))
      map_value_row.addWidget(self.map_value, 1)
      map_value_row.addWidget(button("Set", lambda: self.set_map_rule(), "Give the chosen map its own value"))
      map_value_row.addWidget(button("Clear", lambda: self.clear_map_rule(),
                                     "The chosen map takes the value of its levels"))
      self.advanced.content.addWidget(self.duplicates)
      self.advanced.content.addWidget(self.map_heading)
      self.advanced.content.addWidget(self.map_table)
      self.advanced.content.addLayout(map_value_row)

      right = QtWidgets.QVBoxLayout()
      right.addWidget(self.heading)
      right.addWidget(self.table, 1)
      right.addLayout(value_row)
      right.addLayout(label_row)
      right.addWidget(self.advanced)
      right.addWidget(self.problems)
      split_box(right)   # the rules | the advanced section (it holds a table): the user drags the boundary

      lay = QtWidgets.QHBoxLayout(self)
      lay.addLayout(left, TREE_STRETCH)
      lay.addLayout(right, RULES_STRETCH)
      split_box(lay)   # tree | rules: the user drags the boundary
      self.refresh()

   # -- host -------------------------------------------------------------------------------------------

   def world(self) -> Document | None:
      """!The world Document.
      @return Document, or None
      """
      p: Project | None = self.host_project()
      return p.world if p is not None else None

   def current_document(self) -> Document | None:
      """!Undo / Redo target: the world file.
      @return Document, or None
      """
      return self.world()

   def _run(self, label: str, fn: Callable[[Document], object]) -> bool:
      """!One change of the world through the host.
      @param label  undo label
      @param fn     callable(world Document)
      @return True when it went through
      """
      doc = self.world()
      if self._filling:
         return False
      if doc is None:
         return self.explain(label)
      ok = self.host.run_edit(label, lambda: fn(doc), doc)
      self.refresh()
      return ok

   def chosen(self) -> tuple[str, str] | None:
      """!The chosen tree node.
      @return (kind, name): a level's kind or "map", or None
      """
      items = self.tree.selectedItems()
      return tuple(items[0].data(0, NODE_ROLE)) if items else None

   def choose(self, kind: str, name: str) -> bool:
      """!Chooses a node of the tree.
      @param kind  a level's kind or "map"
      @param name  its name
      @return True when the tree has it
      """
      for item in self._items():
         if tuple(item.data(0, NODE_ROLE)) == (kind, name):
            self.tree.setCurrentItem(item)
            return True
      return False

   def _items(self) -> list[QtWidgets.QTreeWidgetItem]:
      """!Every item of the tree, depth first.
      @return items
      """
      out: list[QtWidgets.QTreeWidgetItem] = []

      def walk(item: QtWidgets.QTreeWidgetItem) -> None:
         """!Adds an item and the items under it."""
         out.append(item)
         for k in range(item.childCount()):
            walk(item.child(k))

      for k in range(self.tree.topLevelItemCount()):
         walk(self.tree.topLevelItem(k))
      return out

   # -- refresh ------------------------------------------------------------------------------------------

   def refresh(self) -> None:
      """!Re-reads the tree, the chosen node's rules and the engine's verdict.
      @return None
      """
      doc = self.world()
      set_enabled(self, doc is not None)
      if doc is None:
         return
      was = self.chosen()
      self._filling = True
      try:
         self._fill_tree()
         self._fill_targets()
      finally:
         self._filling = False
      if was is None or not self.choose(*was):
         self._picked()

   def _fill_tree(self) -> None:
      """!The tree (expanded) from core.world_regions.map_tree(); maps in no subregion at the end.
      @return None
      """
      p: Project = self.host_project()
      self.tree.clear()

      def add(nodes: list[tuple[Any, ...]], parent: QtWidgets.QTreeWidgetItem | None) -> None:
         """!Adds nodes under a parent item (the top level for None)."""
         for n in nodes:
            text = n[1] if n[0] == "map" else f"{n[0]} {n[1]}"
            item = QtWidgets.QTreeWidgetItem([text])
            item.setData(0, NODE_ROLE, (n[0], n[1]))
            if parent is None:
               self.tree.addTopLevelItem(item)
            else:
               parent.addChild(item)
            if n[0] != "map":
               add(n[world_regions.NODE_CHILDREN], item)

      if world_regions.has_tree(p.world.data):
         add(world_regions.map_tree(p.world.data, p.map_names()), None)
      self.tree.expandAll()

   def _fill_targets(self) -> None:
      """!The subregions a map may move to.
      @return None
      """
      text = self.target.currentText()
      self.target.clear()
      self.target.addItems([s.get("name") for s, _ in world_regions.levels(self.world().data, "subregion")])
      if text:
         self.target.setCurrentText(text)

   def _picked(self) -> None:
      """!Shows the chosen node's rules.
      @return None
      """
      p: Project | None = self.host_project()
      node = self.chosen()
      keep = self._map_rule[1] if self._map_rule is not None and self._map_rule[0] == node else None
      self.table.setRowCount(0)
      self.map_table.setRowCount(0)
      self.problems.setText("")
      if p is None:
         return
      self._fill_level_fields(p, node)
      if not world_regions.has_tree(p.world.data):
         self.heading.setText("This world has no worlds tree. Add a world, or build the tree from the map groups.")
         return
      try:
         if node is None:
            self.heading.setText("Choose a level to see and set its rules, or a map to see what it resolves to.")
            rows: list[tuple[str, str, Any, str]] = []
         elif node[0] == "map":
            w, r, s = world_regions.chain(p.world.data, node[1])
            self.heading.setText(f"Map {node[1]} ({w} / {r} / {s}): every value it resolves to and where it comes "
                                 "from (set a map's own values on its Field tab; its own flight menu, transition and "
                                 "fade rules under Advanced configuration).")
            rows = world_regions.map_rows(p, node[1])
            advanced = world_regions.advanced_map_rules()
            self._fill_map_table([r for r in rows if r[1] in advanced], keep)
            rows = [r for r in rows if r[1] not in advanced]
         else:
            self.heading.setText(f"{node[0].capitalize()} {node[1]}: its rules (\"here\") and those it inherits.")
            rows = world_regions.level_rows(p.world.data, node[0], node[1])
      except ENGINE_ERRORS as e:
         self.heading.setText(f"No engine with worlds trees: {e}")
         return
      except ValueError as e:
         self._show_error(str(e))
         rows = []
      self.table.setRowCount(len(rows))
      for row, (group, key, value, src) in enumerate(rows):
         shown = UNSET if value is None else world_regions.shown_value(key, value)
         for col, text in enumerate((group, key, shown, src)):
            item = QtWidgets.QTableWidgetItem(text)
            item.setData(NODE_ROLE, key)
            self.table.setItem(row, col, item)
      self.table.resizeColumnsToContents()
      self._rule_picked()
      if node is not None:
         error = p.validate()
         if error:
            self._show_error(error)

   def _fill_level_fields(self, p: Project, node: tuple[str, str] | None) -> None:
      """!The label field (a chosen level's), the advanced switch and the map table's heading.
      @param p     the Project
      @param node  the chosen node, or None
      @return None
      """
      level = node is not None and node[0] != "map"
      found = world_regions.find(p.world.data, node[0], node[1]) if level else None
      self.label_field.setEnabled(found is not None)
      self.label_field.setText((world_regions.label_of(found) or "") if found is not None else "")
      was = self._filling
      self._filling = True
      try:
         self.duplicates.setChecked(world_regions.duplicates_allowed(p.world.data))
      finally:
         self._filling = was
      is_map = node is not None and node[0] == "map"
      set_enabled(self.map_table, is_map)   # a view: its scroll bars stay live (never setEnabled on a view)
      self.map_value.setEnabled(False)
      self.map_value.clear()
      self.map_heading.setText(f"Map {node[1]}: the rules it may give itself as advanced configuration (its own "
                               "value wins over its levels')." if is_map else
                               "Choose a map to give it its own flight menu scope, warp transition or fade rules.")

   def _fill_map_table(self, rows: list[tuple[str, str, Any, str]], keep: str | None = None) -> None:
      """!The chosen map's advanced rules (the rule chosen before a refresh stays chosen).
      @param rows  (group, rule, value or None, source) of the advanced rules
      @param keep  the rule to choose again, or None
      @return None
      """
      self.map_table.setRowCount(len(rows))
      for row, (_group, key, value, src) in enumerate(rows):
         shown = UNSET if value is None else world_regions.shown_value(key, value)
         for col, text in enumerate((key, shown, src)):
            item = QtWidgets.QTableWidgetItem(text)
            item.setData(NODE_ROLE, key)
            self.map_table.setItem(row, col, item)
      self.map_table.resizeColumnsToContents()
      for row, r in enumerate(rows):
         if r[1] == keep:
            self.map_table.setCurrentCell(row, ADVANCED_RULE_COLUMN)

   def _show_error(self, text: str) -> None:
      """!Shows the engine's error under the table.
      @param text  the message
      @return None
      """
      self.problems.setText(f'<span style="color:{ERROR_COLOR}">{text}</span>')

   def chosen_rule(self) -> str | None:
      """!The chosen row's rule.
      @return its name, or None
      """
      row = self.table.currentRow()
      item = self.table.item(row, 0) if row >= 0 else None
      return item.data(NODE_ROLE) if item is not None else None

   def _rule_picked(self) -> None:
      """!Fills the value field with the chosen level's own value of the chosen rule.
      @return None
      """
      node, key = self.chosen(), self.chosen_rule()
      level = node is not None and node[0] != "map"
      self.value.setEnabled(level and key is not None)
      if not level or key is None:
         self.value.clear()
         return
      own = world_regions.rule_of(world_regions.find(self.world().data, node[0], node[1]) or {}, key)
      self.value.setText("" if own is None else json.dumps(own))

   def chosen_map_rule(self) -> str | None:
      """!The advanced table's chosen rule.
      @return its name, or None
      """
      row = self.map_table.currentRow()
      item = self.map_table.item(row, ADVANCED_RULE_COLUMN) if row >= 0 else None
      return item.data(NODE_ROLE) if item is not None else None

   def _map_rule_picked(self) -> None:
      """!Fills the map value field with the chosen map's own value of the chosen advanced rule.
      @return None
      """
      node, key = self.chosen(), self.chosen_map_rule()
      p: Project | None = self.host_project()
      ok = p is not None and node is not None and node[0] == "map" and key is not None
      if ok:
         self._map_rule = (node, key)
      self.map_value.setEnabled(ok)
      if not ok:
         self.map_value.clear()
         return
      own = world_regions.map_rule_of(p.map(node[1]).data, key)
      self.map_value.setText("" if own is None else json.dumps(own))

   # -- edits --------------------------------------------------------------------------------------------

   def set_label(self, text: str | None = None) -> bool:
      """!Gives the chosen level the field's label (empty: none).
      @param text  the label, or None for the field's
      @return True when set
      """
      node = self.chosen()
      if node is None or node[0] == "map":
         return self.explain("Set name", "a level chosen in the tree")
      text = self.label_field.text() if text is None else text
      done = self._checked("Set shown name", lambda: world_regions.set_label(self.world(), node[0], node[1], text),
                           self.world())
      self.choose(*node)
      return done

   def _checked(self, label: str, fn: Callable[[], object], doc: Document) -> bool:
      """!One change through the host that the engine must accept: refused (and undone) when the world would not
      compile, the engine's message shown under the table.
      @param label  undo label
      @param fn     callable making the change
      @param doc    the Document it changes
      @return True when it went through and the world compiles
      """
      p: Project | None = self.host_project()
      if p is None or self._filling:
         return False
      revision = doc.revision
      if not self.host.run_edit(label, fn, doc):
         self.refresh()
         return False
      error = p.validate()
      if error and doc.revision != revision:
         doc.undo()   # nothing changes: the shown names, or the map's own value, stay as they were
      self.refresh()
      if error:
         self._show_error(error)
         return False
      return True

   def set_duplicates(self, on: bool) -> bool:
      """!Lets shown names repeat, or not (the world's advanced configuration).
      @param on  True to allow repeats
      @return True when changed
      """
      if self._filling or world_regions.duplicates_allowed(self.world().data) == on:
         return False
      return self._checked("Advanced configuration", lambda: world_regions.set_duplicates_allowed(self.world(), on),
                           self.world())

   def set_map_rule(self, text: str | None = None) -> bool:
      """!Gives the chosen map its own value of the chosen advanced rule.
      @param text  the value's text, or None for the field's
      @return True when set
      """
      node, key = self.chosen(), self.chosen_map_rule()
      if node is None or node[0] != "map" or key is None:
         return self.explain("Set map rule", "a map and an advanced rule chosen")
      text = self.map_value.text() if text is None else text
      try:
         value = json.loads(text)
      except json.JSONDecodeError:
         value = text.strip()   # a bare word is a name
      return self._set_map(node[1], key, value)

   def clear_map_rule(self) -> bool:
      """!The chosen map takes the chosen advanced rule from its levels.
      @return True when cleared
      """
      node, key = self.chosen(), self.chosen_map_rule()
      if node is None or node[0] != "map" or key is None:
         return self.explain("Clear map rule", "a map and an advanced rule chosen")
      return self._set_map(node[1], key, None)

   def _set_map(self, map_name: str, key: str, value: Any) -> bool:
      """!Sets or clears a map's own advanced rule on the map's Document, keeping the map and the rule chosen.
      @param map_name  the map
      @param key       the rule
      @param value     its value, or None to clear
      @return True when done
      """
      p: Project | None = self.host_project()
      if p is None or self._filling:
         return False
      doc = p.map(map_name)
      done = self._checked("Set map rule" if value is not None else "Clear map rule",
                           lambda: world_regions.set_map_rule(doc, key, value), doc)
      self.choose("map", map_name)
      for row in range(self.map_table.rowCount()):
         if self.map_table.item(row, ADVANCED_RULE_COLUMN).data(NODE_ROLE) == key:
            self.map_table.setCurrentCell(row, ADVANCED_RULE_COLUMN)
      return done

   def _level_above(self, kind: str) -> str | None:
      """!The level a new level of a kind goes into: the chosen one of the kind above, or the one above the chosen.
      @param kind  the new level's kind ("region" or "subregion")
      @return the parent's name, or None
      """
      node, data = self.chosen(), self.world().data
      want = world_regions.PARENT[kind]
      if node is None:
         found = world_regions.levels(data, want)
         return found[0][0].get("name") if found else None
      if node[0] == "map":
         w, r, _s = world_regions.chain(data, node[1])
         return w if want == "world" else r
      at_kind, at_name = node
      while at_kind != want and at_kind in world_regions.PARENT:
         at_name = world_regions.parent_of(data, at_kind, at_name).get("name")
         at_kind = world_regions.PARENT[at_kind]
      if at_kind == want:
         return at_name
      below = world_regions.find(data, at_kind, at_name) or {}
      kids = below.get(world_regions.CHILDREN[at_kind], [])   # a world chosen for a new subregion: its first region
      return kids[0].get("name") if kids and isinstance(kids[0], dict) else None

   def add_level(self, kind: str, name: str | None = None) -> bool:
      """!Adds a level (asks its name on a screen).
      @param kind  "world", "region" or "subregion"
      @param name  its name, or None to ask
      @return True when added
      """
      parent = None if kind == "world" else self._level_above(kind)
      if kind != "world" and parent is None:
         return self.explain(f"Add {kind}", f"a {world_regions.PARENT[kind]} to put it in (add one first)")
      if name is None:
         name, ok = QtWidgets.QInputDialog.getText(self, f"Add {kind}", f"Name of the new {kind}:")
         if not ok:
            return False
      done = self._run(f"Add {kind}", lambda w: world_regions.add_level(w, kind, name.strip(), parent))
      if done:
         self.choose(kind, name.strip())
      return done

   def rename_level(self, new: str | None = None) -> bool:
      """!Renames the chosen level (asks the name on a screen).
      @param new  the new name, or None to ask
      @return True when renamed
      """
      node = self.chosen()
      if node is None or node[0] == "map":
         return self.explain("Rename", "a level chosen in the tree")
      if new is None:
         new, ok = QtWidgets.QInputDialog.getText(self, "Rename", f"New name of {node[0]} {node[1]}:", text=node[1])
         if not ok:
            return False
      done = self._run(f"Rename {node[0]}", lambda w: world_regions.rename_level(w, node[0], node[1], new.strip()))
      if done:
         self.choose(node[0], new.strip())
      return done

   def remove_level(self) -> bool:
      """!Removes the chosen level.
      @return True when removed
      """
      node = self.chosen()
      if node is None or node[0] == "map":
         return self.explain("Remove", "a level chosen in the tree")
      return self._run(f"Remove {node[0]}", lambda w: world_regions.remove_level(w, node[0], node[1]))

   def move_map(self, subregion: str | None = None) -> bool:
      """!Moves the chosen map into a subregion.
      @param subregion  its name, or None for the chooser's
      @return True when moved
      """
      node = self.chosen()
      if node is None or node[0] != "map":
         return self.explain("Move map", "a map chosen in the tree")
      target = subregion if subregion is not None else self.target.currentText()
      done = self._run("Move map", lambda w: world_regions.move_map(w, node[1], target))
      if done:
         self.choose("map", node[1])
      return done

   def from_groups(self) -> bool:
      """!Builds the tree from the world's map groups.
      @return True when built
      """
      return self._run("Worlds tree from map groups", lambda w: world_regions.from_map_groups(w))

   def set_rule(self, text: str | None = None) -> bool:
      """!Gives the chosen level the field's value of the chosen rule.
      @param text  the value's text, or None for the field's
      @return True when set
      """
      node, key = self.chosen(), self.chosen_rule()
      if node is None or node[0] == "map" or key is None:
         return self.explain("Set rule", "a level and a rule chosen")
      text = self.value.text() if text is None else text
      try:
         value = json.loads(text)
      except json.JSONDecodeError:
         value = text.strip()   # a bare word is a name
      return self._set(node, key, value)

   def clear_rule(self) -> bool:
      """!The chosen level gives no value of the chosen rule.
      @return True when cleared
      """
      node, key = self.chosen(), self.chosen_rule()
      if node is None or node[0] == "map" or key is None:
         return self.explain("Clear rule", "a level and a rule chosen")
      return self._set(node, key, None)

   def _set(self, node: tuple[str, str], key: str, value: Any) -> bool:
      """!Sets or clears a rule, keeping the level and the rule chosen.
      @param node   (kind, name) of the level
      @param key    the rule
      @param value  its value, or None to clear
      @return True when done
      """
      done = self._run("Set rule" if value is not None else "Clear rule",
                       lambda w: world_regions.set_rule(w, node[0], node[1], key, value))
      self.choose(*node)
      for row in range(self.table.rowCount()):
         if self.table.item(row, 0).data(NODE_ROLE) == key:
            self.table.setCurrentCell(row, 0)
      return done
