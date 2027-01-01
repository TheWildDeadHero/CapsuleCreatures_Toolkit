"""!D-36 package 3 step 3C: the project settings window's Build usage panel (core.exclusion; the engine's
docs/USAGE.md "Exclusion manifest").

A build folder (chosen at the top, shared with the GBA memory panel's choice) holds what the last build of the game
recorded: its usage report, the build's suggestion of what the game can exclude, the last check of the game's own
manifest and, for a GBA build, the program's symbol listing. The panel shows:

- the engine modules: what uses each, which the game's own code calls (the build did not offer to exclude them), the
  bytes each links on the GBA, and an Excluded box on the excludable ones (offered where the build suggests it);
- the script VM's ops: how often the game's scripts emit each, and an Excluded box on those they do not emit;
- (engine D-52) the excludable effect VM items: the ops, reads and hooks the battle module can compile out, how often
  the game's battle logic uses each, and an Excluded box on those it does not use; engine D-53: every one of the
  effect VM's some 200 items, so the table has a filter (a part of the name, the kind, the state: core.exclusion
  filter_effect_rows(), as `capsule-studio exclude --find/--kind/--state`), sorts by any column and marks the core
  ops (nearly every effect program needs them);
- the last build's check, above the tables.

Save writes the game's manifest (the file the project names, or reference/exclude.json, which the project then
names: saved with the project). The next build reads it.
"""
from __future__ import annotations

import html
from pathlib import Path
from typing import TYPE_CHECKING

from PySide6 import QtCore, QtWidgets

from ...core import engine, exclusion, gba_memory, project
from ...core.document import DocumentError
from ..panel import EditorPanel
from ..panes import splitter
from ..widgets import button
from .gba_memory import SETTINGS_KEY

if TYPE_CHECKING:
   from ..panel import PanelHost

## Errors reading a folder or writing the manifest.
ERRORS = (exclusion.ExclusionError, DocumentError, OSError, engine.EngineNotFound)
## The modules table's columns.
MODULE_COLUMNS = ("Module", "Used by", "Game code", "GBA bytes", "Excluded")
## The script ops table's columns.
OP_COLUMNS = ("Script op", "Emitted", "Excluded")
## The effect items table's columns (engine D-52; D-53: Core).
EFFECT_COLUMNS = ("Effect item", "Kind", "Uses", "Core", "Excluded")
## Column of each table's Excluded box.
MODULE_EXCLUDED, OP_EXCLUDED, EFFECT_EXCLUDED = len(MODULE_COLUMNS) - 1, len(OP_COLUMNS) - 1, len(EFFECT_COLUMNS) - 1
## The effect items table's columns of the kind, the uses and the core mark.
EFFECT_KIND, EFFECT_USES, EFFECT_CORE = 1, 2, 3
## The effect filter's "any" choice of the kind and the state (engine D-53).
ANY_KIND, ANY_STATE = "All kinds", "Any state"
## The effect filter's states as shown (core.exclusion.EFFECT_STATES).
STATE_TITLES = {"used": "Used", "unused": "Not used", "excluded": "Excluded", "suggested": "Can be excluded"}
## The effect item a name cell holds: (its manifest list, its name).
ITEM_ROLE = QtCore.Qt.ItemDataRole.UserRole
## Colours of the findings by level.
LEVEL_COLORS = {"error": "#c03030", "warning": "#b07000", "note": "#606060"}


class BuildUsagePanel(EditorPanel):
   """!A game's build usage and its exclusion manifest."""

   ## See EditorPanel.panel_id.
   panel_id = "build_usage"
   ## See EditorPanel.title.
   title = "Build usage"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the panel.
      @param host    PanelHost
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## True while widgets are being filled.
      self._loading = False
      ## What the build folder says about the game, or None.
      self.usage = None   # type: exclusion.BuildUsage | None
      ## The game's manifest as read, or None.
      self.manifest = None   # type: dict | None
      ## The module rows shown.
      self.module_rows = []   # type: list[exclusion.ModuleRow]
      ## The op rows shown.
      self.op_rows = []   # type: list[exclusion.OpRow]
      ## The effect item rows shown (engine D-52).
      self.effect_rows = []   # type: list[exclusion.EffectRow]

      ## The build folder.
      self.folder = QtWidgets.QComboBox()
      self.folder.setEditable(True)
      self.folder.setToolTip("The build folder that built the game (the GBA memory tab's choice too)")
      self.folder.activated.connect(lambda _i: self.use_folder(self.folder.currentText()))
      self.folder.lineEdit().editingFinished.connect(lambda: self.use_folder(self.folder.currentText()))
      top = QtWidgets.QHBoxLayout()
      top.addWidget(QtWidgets.QLabel("Build folder"))
      top.addWidget(self.folder, 1)
      top.addWidget(button("Browse...", lambda: self.browse()))
      top.addWidget(button("Read", lambda: self.read(), "Read the folder's usage files again (after a build)"))

      ## What was read, and the last build's check.
      self.notes = QtWidgets.QLabel()
      self.notes.setWordWrap(True)
      self.notes.setTextFormat(QtCore.Qt.TextFormat.RichText)

      ## The modules.
      self.modules = self._table(MODULE_COLUMNS)
      ## The script ops.
      self.ops = self._table(OP_COLUMNS)
      ## The effect VM items (engine D-52); D-53: sorted by any column (the rows keep their item in ITEM_ROLE).
      self.effects = self._table(EFFECT_COLUMNS)
      self.effects.setSortingEnabled(True)
      ## Engine D-53: the effect items filter: a part of the name.
      self.effect_find = QtWidgets.QLineEdit()
      self.effect_find.setPlaceholderText("Filter by name")
      self.effect_find.setClearButtonEnabled(True)
      self.effect_find.setToolTip("Show the effect items whose name contains this")
      self.effect_find.textChanged.connect(lambda _text: self.filter_effects())
      ## ... the kind.
      self.effect_kind = QtWidgets.QComboBox()
      self.effect_kind.addItems([ANY_KIND, *exclusion.EFFECT_LIST_TITLES.values()])
      self.effect_kind.setToolTip("Show one kind of effect item: ops, reads or hooks")
      self.effect_kind.currentIndexChanged.connect(lambda _i: self.filter_effects())
      ## ... the state.
      self.effect_state = QtWidgets.QComboBox()
      self.effect_state.addItem(ANY_STATE, "")
      for state in exclusion.EFFECT_STATES:
         self.effect_state.addItem(STATE_TITLES[state], state)
      self.effect_state.setToolTip("Show the items the logic uses, does not use, the manifest excludes, or the build "
                                   "offers to exclude")
      self.effect_state.currentIndexChanged.connect(lambda _i: self.filter_effects())
      ## How many effect items the filter shows.
      self.effect_count = QtWidgets.QLabel()
      choices = QtWidgets.QHBoxLayout()   # under the name filter: the pane stays narrow
      choices.addWidget(self.effect_kind)
      choices.addWidget(self.effect_state)
      choices.addStretch(1)
      choices.addWidget(self.effect_count)
      effect_filter = QtWidgets.QVBoxLayout()
      effect_filter.addWidget(self.effect_find)
      effect_filter.addLayout(choices)
      boxes = []
      for title, table, above in (("Engine modules", self.modules, None), ("Script ops", self.ops, None),
                                  ("Effect items", self.effects, effect_filter)):
         box = QtWidgets.QGroupBox(title)
         box_lay = QtWidgets.QVBoxLayout(box)
         if above is not None:
            box_lay.addLayout(above)
         box_lay.addWidget(table)
         boxes.append(box)
      tables = splitter(QtCore.Qt.Orientation.Horizontal, boxes)   # the studio's pane rules (panes.py)

      actions = QtWidgets.QHBoxLayout()
      actions.addWidget(button("Exclude all suggested", lambda: self.take_suggestion(),
                               "Tick every module, op and effect item the last build says the game can leave out"))
      actions.addWidget(button("Clear", lambda: self.clear_choices(), "Exclude nothing"))
      actions.addStretch(1)
      actions.addWidget(button("Save", lambda: self.save(),
                               "Write the game's exclusion manifest; the next build checks it and leaves out its "
                               "modules"))

      lay = QtWidgets.QVBoxLayout(self)
      lay.addLayout(top)
      lay.addWidget(self.notes)
      lay.addWidget(tables, 1)
      lay.addLayout(actions)
      self.refresh()

   def _table(self, columns: tuple[str, ...]) -> QtWidgets.QTableWidget:
      """!A read-only table but for its Excluded boxes.
      @param columns  the headings
      @return it
      """
      t = QtWidgets.QTableWidget(0, len(columns))
      t.setHorizontalHeaderLabels(list(columns))
      t.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.NoEditTriggers)
      t.verticalHeader().setVisible(False)
      head = t.horizontalHeader()
      head.setSectionResizeMode(QtWidgets.QHeaderView.ResizeMode.ResizeToContents)
      head.setSectionResizeMode(0, QtWidgets.QHeaderView.ResizeMode.Stretch)
      return t

   def commit(self) -> None:
      """!Nothing waits to be applied: the manifest is written by Save.
      @return None
      """

   # -- the folder ------------------------------------------------------------------------------------------------

   def _settings_key(self) -> str:
      """!The QSettings key of the project's remembered build folder (the GBA memory panel's).
      @return the key
      """
      doc = self.doc
      return SETTINGS_KEY + (str(doc.path) if doc is not None and doc.path is not None else "none")

   def build_folder(self) -> Path | None:
      """!The chosen build folder.
      @return it, or None
      """
      text = self.folder.currentText().strip()
      return Path(text) if text else None

   def browse(self, path: str | None = None) -> None:
      """!Chooses a build folder (asks when none is given).
      @param path  the folder, or None to ask
      @return None
      """
      if path is None:
         path = QtWidgets.QFileDialog.getExistingDirectory(self, "Build folder", self.folder.currentText())
         if not path:
            return
      self.use_folder(path)

   def use_folder(self, path: str) -> None:
      """!Uses a build folder (remembered for the project) and reads it.
      @param path  the folder
      @return None
      """
      if self._loading:
         return
      QtCore.QSettings().setValue(self._settings_key(), path)
      self._loading = True
      try:
         if self.folder.findText(path) < 0:
            self.folder.addItem(path)
         self.folder.setCurrentText(path)
      finally:
         self._loading = False
      self.read()

   def refresh(self) -> None:
      """!Lists the build folders near the game and reads the chosen one.
      @return None
      """
      doc = self.doc
      self._loading = True
      try:
         keep = self.folder.currentText()
         self.folder.clear()
         found: list[Path] = []
         if doc is not None and doc.path is not None:
            try:
               found = gba_memory.build_folders(project.game_folder(doc))
            except (DocumentError, OSError):
               found = []
         for p in found:
            self.folder.addItem(str(p))
         remembered = QtCore.QSettings().value(self._settings_key(), "")
         choice = keep or (str(remembered) if remembered else "") or (str(found[0]) if found else "")
         if choice and self.folder.findText(choice) < 0:
            self.folder.addItem(choice)
         self.folder.setCurrentText(choice)
      finally:
         self._loading = False
      self.read()

   # -- reading ---------------------------------------------------------------------------------------------------

   def read(self) -> bool:
      """!Reads the folder's usage files and the game's manifest.
      @return True when the folder has the game's report
      """
      self.usage = None
      self.manifest = None
      folder, doc = self.build_folder(), self.doc
      lines: list[str] = []
      try:
         if doc is None or doc.path is None:
            raise exclusion.ExclusionError("open a project to see its build usage")
         self.manifest = exclusion.read_manifest(doc)
         if folder is None:
            raise exclusion.ExclusionError("choose the build folder that built the game")
         self.usage = exclusion.read_build(folder, exclusion.game_name(doc))
      except ERRORS as e:
         lines.append(str(e))
      self._fill(lines)
      return self.usage is not None

   def _fill(self, lines: list[str]) -> None:
      """!The notes and both tables.
      @param lines  messages to show first
      @return None
      """
      usage = self.usage
      if usage is not None:
         path = None
         try:
            path = exclusion.manifest_path(self.doc)
         except exclusion.ExclusionError as e:
            lines.append(str(e))
         lines.append(f"Manifest: {path}" if path is not None else
                      f"The project names no manifest: Save creates {exclusion.DEFAULT_MANIFEST}.")
         if usage.suggestion is None:
            lines.append("The build wrote no suggestion: build the game with an engine that has the exclusion "
                         "manifest.")
         lines.append(f"GBA bytes from {usage.nm_path.name}." if usage.nm_path is not None else
                      "No GBA symbol listing in the folder: no bytes.")
      text = "<br>".join(html.escape(line) for line in lines)
      if usage is not None and usage.findings:
         text += "<br><b>The last build's check:</b>"
         for level, finding in usage.findings:
            text += f"<br><span style='color:{LEVEL_COLORS[level]}'>{level}: {html.escape(finding)}</span>"
      self.notes.setText(text)
      try:
         self.module_rows = exclusion.module_rows(usage, self.manifest) if usage is not None else []
         self.op_rows = exclusion.op_rows(usage, self.manifest) if usage is not None else []
         self.effect_rows = exclusion.effect_rows(usage, self.manifest) if usage is not None else []
      except exclusion.ExclusionError as e:
         self.module_rows = []
         self.op_rows = []
         self.effect_rows = []
         self.notes.setText(str(e))
      self._fill_modules()
      self._fill_ops()
      self._fill_effects()

   def _box(self, checked: bool, enabled: bool, tip: str) -> QtWidgets.QTableWidgetItem:
      """!An Excluded box.
      @param checked  ticked
      @param enabled  whether it can change
      @param tip      tooltip
      @return the item
      """
      item = QtWidgets.QTableWidgetItem()
      flags = QtCore.Qt.ItemFlag.ItemIsUserCheckable
      if enabled:
         flags |= QtCore.Qt.ItemFlag.ItemIsEnabled
      item.setFlags(flags)
      item.setCheckState(QtCore.Qt.CheckState.Checked if checked else QtCore.Qt.CheckState.Unchecked)
      item.setToolTip(tip)
      return item

   def _fill_modules(self) -> None:
      """!The modules table.
      @return None
      """
      t = self.modules
      t.setRowCount(len(self.module_rows))
      for r, row in enumerate(self.module_rows):
         cells = (row.name, ", ".join(row.used_by), "yes" if row.game_code else "",
                  "" if row.gba_bytes is None else str(row.gba_bytes))
         for c, text in enumerate(cells):
            t.setItem(r, c, QtWidgets.QTableWidgetItem(text))
         if row.excludable:
            can = row.suggested or row.excluded
            tip = ("the build says the game can leave it out" if row.suggested else
                   "the game's own code calls it" if row.game_code else
                   "used: " + ", ".join(row.used_by) if row.used_by else "the build does not offer it")
            t.setItem(r, MODULE_EXCLUDED, self._box(row.excluded, can, tip))
         else:
            t.setItem(r, MODULE_EXCLUDED, QtWidgets.QTableWidgetItem(""))

   def _fill_ops(self) -> None:
      """!The script ops table.
      @return None
      """
      t = self.ops
      t.setRowCount(len(self.op_rows))
      for r, row in enumerate(self.op_rows):
         t.setItem(r, 0, QtWidgets.QTableWidgetItem(row.name))
         t.setItem(r, 1, QtWidgets.QTableWidgetItem(str(row.emitted) if row.emitted else ""))
         tip = "the game's scripts emit it" if row.emitted else "no script emits it"
         t.setItem(r, OP_EXCLUDED, self._box(row.excluded, row.excluded or row.emitted == 0, tip))

   def _fill_effects(self) -> None:
      """!The effect items table (engine D-52), in the engine's order unless a column is sorted; then the filter.
      @return None
      """
      t = self.effects
      t.setSortingEnabled(False)   # Qt sorts each row as it is filled otherwise
      t.setRowCount(len(self.effect_rows))
      for r, row in enumerate(self.effect_rows):
         name = QtWidgets.QTableWidgetItem(row.name)
         name.setData(ITEM_ROLE, (row.key, row.name))
         t.setItem(r, 0, name)
         t.setItem(r, EFFECT_KIND, QtWidgets.QTableWidgetItem(exclusion.effect_kind(row)))
         uses = QtWidgets.QTableWidgetItem()
         uses.setData(QtCore.Qt.ItemDataRole.DisplayRole, row.uses)   # D-53: a number, so it sorts as one
         t.setItem(r, EFFECT_USES, uses)
         core = QtWidgets.QTableWidgetItem("core" if row.core else "")
         if row.core:
            core.setToolTip("nearly every effect program needs it: only a game without effect logic leaves it out")
         t.setItem(r, EFFECT_CORE, core)
         tip = "the game's battle logic uses it" if row.uses else "no effect program uses it"
         t.setItem(r, EFFECT_EXCLUDED, self._box(row.excluded, row.excluded or row.uses == 0, tip))
      t.setSortingEnabled(True)
      self.filter_effects()

   def filter_effects(self) -> int:
      """!Shows the effect items the filter keeps (engine D-53; core.exclusion.filter_effect_rows()).
      @return how many it shows
      """
      kind = self.effect_kind.currentText()
      kept = exclusion.filter_effect_rows(self.effect_rows, self.effect_find.text(),
                                          "" if kind == ANY_KIND else kind, self.effect_state.currentData() or "")
      shown = {(row.key, row.name) for row in kept}
      t = self.effects
      for r in range(t.rowCount()):
         item = t.item(r, 0)
         t.setRowHidden(r, item is None or tuple(item.data(ITEM_ROLE)) not in shown)
      self.effect_count.setText(f"{len(shown)} of {len(self.effect_rows)}")
      return len(shown)

   # -- choosing and saving ---------------------------------------------------------------------------------------

   @staticmethod
   def _ticked(table: QtWidgets.QTableWidget, column: int) -> list[int]:
      """!The rows of a table whose Excluded box is ticked.
      @param table   the table
      @param column  its Excluded column
      @return the row numbers
      """
      out = []
      for r in range(table.rowCount()):
         box = table.item(r, column)
         if box is not None and box.checkState() == QtCore.Qt.CheckState.Checked:
            out.append(r)
      return out

   def chosen(self) -> tuple[list[str], list[str]]:
      """!The ticked modules and ops.
      @return (modules, ops)
      """
      return ([self.modules.item(r, 0).text() for r in self._ticked(self.modules, MODULE_EXCLUDED)],
              [self.ops.item(r, 0).text() for r in self._ticked(self.ops, OP_EXCLUDED)])

   def chosen_effect(self) -> dict[str, list[str]]:
      """!The ticked effect items by manifest list (engine D-52).
      @return list key -> names
      """
      out: dict[str, list[str]] = {key: [] for key in {row.key for row in self.effect_rows}}
      ticked = {tuple(self.effects.item(r, 0).data(ITEM_ROLE)) for r in self._ticked(self.effects, EFFECT_EXCLUDED)}
      for row in self.effect_rows:   # D-53: in the engine's order, whatever the table's sorting
         if (row.key, row.name) in ticked:
            out[row.key].append(row.name)
      return out

   def _tick(self, modules: set[str], ops: set[str], effect: set[tuple[str, str]] | None = None) -> None:
      """!Ticks exactly the named modules, ops and effect items (where their box can change; hidden rows too).
      @param modules  modules to tick
      @param ops      ops to tick
      @param effect   effect items to tick ((manifest list, name): D-53, a read and a hook may share a name), or
                      None: none
      @return None
      """
      for table, column, names in ((self.modules, MODULE_EXCLUDED, modules), (self.ops, OP_EXCLUDED, ops),
                                   (self.effects, EFFECT_EXCLUDED, effect or set())):
         for r in range(table.rowCount()):
            box = table.item(r, column)
            if box is None or not box.flags() & QtCore.Qt.ItemFlag.ItemIsUserCheckable:
               continue
            name = table.item(r, 0)
            key = tuple(name.data(ITEM_ROLE)) if table is self.effects else name.text()
            on = key in names
            box.setCheckState(QtCore.Qt.CheckState.Checked if on else QtCore.Qt.CheckState.Unchecked)

   def take_suggestion(self) -> bool:
      """!Ticks what the build suggests.
      @return True when the build wrote a suggestion
      """
      if self.usage is None or self.usage.suggestion is None:
         self.host.show_status("Exclude all suggested: the build folder has no suggestion for this game")
         return False
      suggestion = self.usage.suggestion
      self._tick(set(exclusion.names(suggestion, exclusion.MODULES)),
                 set(exclusion.names(suggestion, exclusion.SCRIPT_OPS)),
                 {(key, n) for key in exclusion.effect_lists() for n in exclusion.names(suggestion, key)})
      return True

   def clear_choices(self) -> None:
      """!Unticks everything.
      @return None
      """
      self._tick(set(), set())

   def save(self) -> bool:
      """!Writes the game's manifest from the ticked boxes.
      @return True when written
      """
      if self.usage is None:
         self.host.show_status("Save: read a build folder that built the game first")
         return False
      modules, ops = self.chosen()
      effect = self.chosen_effect()
      try:
         manifest = exclusion.build_manifest(self.usage, modules, ops, self.manifest, effect)
         path, added = exclusion.save(self.doc, manifest)
      except ERRORS as e:
         self.host.show_status(f"Save: {e}")
         return False
      self.manifest = manifest
      self.host.show_status(f"Wrote {path.name}: {len(modules)} modules, {len(ops)} script ops, "
                            f"{sum(len(v) for v in effect.values())} effect items excluded"
                            + ("; the project now names it (save the project)" if added else "")
                            + " - the next build checks it")
      self._fill([])
      return True
