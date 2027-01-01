"""!D-36 §3.2 F1: the project settings window's Field frame panel (core.field_profile; the engine's docs/DATA_FORMATS.md
"The field profile").

A game's field profile orders the overworld runner's frame: the engine's stages, the game's own hooks, `end`, and
choices whose first branch whose condition holds runs. The panel shows the profile the project names as a tree and
edits it with undo (the profile is its own Document, saved with the project window); a game without one sees the
engine's default and can take a copy of it ("Give the game its own profile"). Below the pages, the build's check of
the profile as edited (the engine's tools/field_compiler.py).

D-36 §3.2 F2: two more pages. Fade: the style of the warps' fades and of the script fade op (the runner's own linear
fade, a linear one of N frames, or a stepped palette fade: its step, hold and switches). Warp: the phases' choices
and the game's hooks (how the walker enters a door and leaves one, the hooks as the screen covers and while it is
covered, the covered frames and a hook on any of them, the game's own load, the hooks once it shows, a slow fade-in
and the game's own exit). A hook is named bare; the profile writes `hook:` or `hook_if:` before it. The colours of a
warp's fade by its maps' kinds are the world's (the World page's Field panel). D-36 §3.2 F3: a Steps page: the step
events in order (Add, Remove, Up, Down; an on_step or check item, or an event of the game's, with its hook), the
behaviour kinds a step is not one on, and the field scripts' start and end hooks and the spotters' sight stop.
D-36 §3.2 F4c: the Steps page names the release hook and the script's map edits' hooks (a metatile, a movement
type). D-36 §3.2 F4b: the Warp page names the hook told each warp a script or a warp slot starts. D-36 §3.2 F4a: the
Frame page edits the frame or one of the profile's parts (Edit: chooser; New part, Remove part; Run part adds a
"part:NAME" item), and names the intent hook (the walker's input); the Steps page names the scripts'
stop condition.
"""
from __future__ import annotations

from typing import TYPE_CHECKING, Any

from PySide6 import QtCore, QtWidgets

from ...core import engine, field_profile
from ...core.document import DocumentError
from ..panel import EditorPanel
from ..widgets import button, set_enabled
from .battle_common import set_check

if TYPE_CHECKING:
   from ...core.document import Document
   from ..panel import PanelHost

## Errors reading or creating the profile.
ERRORS = (field_profile.FieldProfileError, DocumentError, OSError, engine.EngineNotFound)
## Where a tree item keeps its node's path.
PATH_ROLE = QtCore.Qt.ItemDataRole.UserRole
## The check's colours.
OK_COLOR, ERROR_COLOR = "#307030", "#c03030"
## The pages, in order.
PAGE_FRAME, PAGE_FADE, PAGE_WARP, PAGE_STEPS = "Frame", "Fade", "Warp", "Steps"
## D-36 §3.2 F3: what each step events item does (the list's tooltips and the add chooser's labels).
STEP_TEXT = {"spotter": "a spotter's approach takes the frame",
             "on_frame": "an on-frame trigger takes it (its script starts at the event's turn)",
             "on_step": "a finished step: the game's hook may name a script (hook)",
             "check": "a game check when nothing took the frame: an encounter check (hook)",
             "event": "the field's event: a warp, a script (with a hook: the game's)",
             "expiry": "a timed field effect's expiry message",
             "trigger": "an on-frame trigger when nothing took the frame and the field is free",
             "frame_trigger": "an on-frame trigger whenever no script runs and no event waits"}
## The step events list's moves.
STEP_UP, STEP_DOWN = -1, 1
## What the fade's style chooser shows for no "fade" (the runner's own linear fade).
RUNNER_FADE = "the runner's own (linear)"
## What each fade switch's box says.
FLAG_TEXT = {"alternate": "Alternate: the background and sprite palettes take turns, two calls a step",
             "from_shown": "From the shown: a fade-out starts from the coefficient on screen (under a tint)",
             "first_at_once": "First at once: the first call steps without waiting the delay"}
## What each warp choice says (key -> value -> text).
CHOICE_TEXT = {"door_enter": {"toward": "toward the door's cell", "walk_up": "walks up into it"},
               "exit_door": {"door_data": "the door's exit direction", "walk_down": "walks down out of it"}}
## The warp's hook list rows: key -> label.
HOOK_LIST_TEXT = {"leave": "As it covers (hooks)", "covered_until": "Covered until (conditions)",
                  "arrive": "Once it shows (hooks)"}
## The warp's single hook rows: key -> (label, the empty text's meaning).
HOOK_TEXT = {"arrive_with": ("Loads with (hook)", "the runner loads the destination"),
             "exit_hook": ("Game's exit (condition)", "the runner's fade-in")}
## How the hook lists are typed and shown.
HOOK_SEPARATOR = ", "
## The covered frames table's columns.
FRAME_COLUMNS = ["Hook (empty: none)"]


class FieldFramePanel(EditorPanel):
   """!A game's field profile as an editable tree."""

   ## See EditorPanel.panel_id.
   panel_id = "field_frame"
   ## See EditorPanel.title.
   title = "Field frame"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the panel.
      @param host    PanelHost
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## The profile's Document, or None (the project names none, or it does not read).
      self.profile_doc = None   # type: Document | None
      ## The project Document the profile was opened for.
      self._profile_for = None   # type: Document | None
      ## The path selected before the tree was filled again.
      self._selected = ()   # type: tuple[int, ...]

      ## What is shown: the file, or why the default is.
      self.header = QtWidgets.QLabel()
      self.header.setWordWrap(True)
      ## Gives the game its own profile.
      self.own_button = button("Give the game its own profile", lambda: self.create(),
                               "Write the engine's default to reference/field.json and name it in the project")
      top = QtWidgets.QHBoxLayout()
      top.addWidget(self.header, 1)
      top.addWidget(self.own_button)

      ## D-36 §3.2 F4a: the list the tree edits: the frame (None) or a part (its name).
      self.list_choice = QtWidgets.QComboBox()
      self.list_choice.currentIndexChanged.connect(lambda _i: self._list_chosen())
      ## A new part's name.
      self.part_name = QtWidgets.QLineEdit()
      self.part_name.setPlaceholderText("new part's name")
      ## The parts a "part:NAME" item may run.
      self.part_choice = QtWidgets.QComboBox()
      ## The intent hook.
      self.intent_line = QtWidgets.QLineEdit()
      self.intent_line.setPlaceholderText("none: update()'s input")
      self.intent_line.editingFinished.connect(lambda: self.set_intent(self.intent_line.text()))
      ## Whether the engine has the parts and the intent hook (before F4a their widgets stay read only).
      self.has_parts = field_profile.has_parts()
      list_row = QtWidgets.QHBoxLayout()
      list_row.addWidget(QtWidgets.QLabel("Edit:"))
      list_row.addWidget(self.list_choice, 1)
      list_row.addWidget(self.part_name)
      list_row.addWidget(button("New part", lambda: self.add_part(), "A list of items the frame runs with a part "
                                                                     "item, and the game's host may run on its own"))
      list_row.addWidget(button("Remove part", lambda: self.remove_part(), "The part edited (the frame must not "
                                                                           "run it)"))
      intent_row = QtWidgets.QHBoxLayout()
      intent_row.addWidget(QtWidgets.QLabel("Walker's input (intent hook)"))
      intent_row.addWidget(self.intent_line, 1)

      ## The profile.
      self.tree = QtWidgets.QTreeWidget()
      self.tree.setHeaderLabels(["Frame"])
      self.tree.itemSelectionChanged.connect(lambda: self._remember_selection())

      ## The engine's stages.
      self.stage_choice = QtWidgets.QComboBox()
      ## A hook's name.
      self.hook_name = QtWidgets.QLineEdit()
      self.hook_name.setPlaceholderText("hook name")
      ## A condition: the engine's, negated or not, or hook_if:NAME.
      self.condition = QtWidgets.QComboBox()
      self.condition.setEditable(True)
      self.condition.setToolTip("An engine condition, \"!\" before one to negate it, or hook_if:NAME (a game "
                                "function answering true or false)")

      add_row = QtWidgets.QHBoxLayout()
      add_row.addWidget(self.stage_choice)
      add_row.addWidget(button("Add stage", lambda: self.add_item(self.stage_choice.currentText()),
                               "After the selected item, or at the end of the selected branch"))
      add_row.addWidget(self.hook_name)
      add_row.addWidget(button("Add hook", lambda: self.add_hook(), "A function of the game's (a link error if it "
                                                                     "does not define it)"))
      add_row.addWidget(button("Add end", lambda: self.add_item(field_profile.END), "The frame ends here"))
      add_row.addWidget(self.part_choice)
      add_row.addWidget(button("Run part", lambda: self.add_part_item(), "An item running the chosen part"))
      add_row.addStretch(1)
      choice_row = QtWidgets.QHBoxLayout()
      choice_row.addWidget(QtWidgets.QLabel("Condition"))
      choice_row.addWidget(self.condition, 1)
      choice_row.addWidget(button("Add choice", lambda: self.add_choice(), "A choice with one branch"))
      choice_row.addWidget(button("Add branch", lambda: self.add_branch(False), "A when branch, before an else"))
      choice_row.addWidget(button("Add else", lambda: self.add_branch(True), "The last branch"))
      choice_row.addWidget(button("Set condition", lambda: self.set_condition(), "The selected branch's"))
      move_row = QtWidgets.QHBoxLayout()
      move_row.addWidget(button("Up", lambda: self.move(field_profile.UP)))
      move_row.addWidget(button("Down", lambda: self.move(field_profile.DOWN)))
      move_row.addWidget(button("Remove", lambda: self.remove()))
      move_row.addStretch(1)

      ## The build's check of the profile as edited.
      self.check_label = QtWidgets.QLabel()
      self.check_label.setWordWrap(True)

      ## True while the panel fills its own widgets.
      self._filling = False
      ## The editing widgets (enabled with a profile of the game's; the tree stays enabled, so it scrolls).
      self.editors = [self.stage_choice, self.hook_name, self.condition]
      ## F4a's (enabled with a profile of the game's and an engine with F4a).
      self.part_editors = [self.part_name, self.part_choice, self.intent_line]
      frame_page = QtWidgets.QWidget()
      frame_lay = QtWidgets.QVBoxLayout(frame_page)
      frame_lay.addLayout(list_row)
      frame_lay.addWidget(self.tree, 1)
      frame_lay.addLayout(add_row)
      frame_lay.addLayout(choice_row)
      frame_lay.addLayout(move_row)
      frame_lay.addLayout(intent_row)
      ## The pages: the frame, the fade, the warp.
      self.pages = QtWidgets.QTabWidget()
      self.pages.addTab(frame_page, PAGE_FRAME)
      self.pages.addTab(self._build_fade(), PAGE_FADE)
      self.pages.addTab(self._build_warp(), PAGE_WARP)
      ## Whether the engine has the fade and the warp (D-36 §3.2 F2a; before it their pages stay read only).
      self.has_fade = self.fade_style.count() > 1
      self.pages.addTab(self._build_steps(), PAGE_STEPS)
      lay = QtWidgets.QVBoxLayout(self)
      lay.addLayout(top)
      lay.addWidget(self.pages, 1)
      lay.addWidget(self.check_label)
      self._fill_vocabulary()
      self.refresh()

   def _build_steps(self) -> QtWidgets.QWidget:
      """!The Steps page (D-36 §3.2 F3): the step events' order, the no-step kinds, the field scripts' hooks.
      @return it
      """
      try:
         plain, hooked, kinds = field_profile.step_vocabulary()
      except ERRORS:
         plain, hooked, kinds = (), {}, ()
      ## Whether the engine has the step events (before F3 the page stays read only).
      self.has_steps = bool(plain)
      page = QtWidgets.QWidget()
      ## The step events, in order.
      self.step_list = QtWidgets.QListWidget()
      ## What to add: a plain item, or a hooked item's key.
      self.step_choice = QtWidgets.QComboBox()
      for item in (*plain, *hooked):
         self.step_choice.addItem(f"{item}: {STEP_TEXT.get(item, item)}", item)
      ## The hook of a hooked item to add.
      self.step_hook = QtWidgets.QLineEdit()
      self.step_hook.setPlaceholderText("hook name (on_step, check; an event's own)")
      buttons = QtWidgets.QHBoxLayout()
      buttons.addWidget(self.step_choice, 1)
      buttons.addWidget(self.step_hook)
      buttons.addWidget(button("Add", lambda: self.add_step(), "Add it at the end (an event replaces the event)"))
      buttons.addWidget(button("Remove", lambda: self.remove_step()))
      buttons.addWidget(button("Up", lambda: self.move_step(STEP_UP), "Earlier: checked first"))
      buttons.addWidget(button("Down", lambda: self.move_step(STEP_DOWN)))
      ## The behaviour kinds a step is not one on: kind -> box.
      self.no_step_boxes: dict[str, QtWidgets.QCheckBox] = {}
      kinds_row = QtWidgets.QHBoxLayout()
      kinds_row.addWidget(QtWidgets.QLabel("No step on:"))
      for kind in kinds:
         box = QtWidgets.QCheckBox(kind)
         box.clicked.connect(lambda _on: self.set_no_step_on())
         self.no_step_boxes[kind] = box
         kinds_row.addWidget(box)
      kinds_row.addStretch(1)
      ## The field scripts' hooks: key -> line.
      self.script_hooks: dict[str, QtWidgets.QLineEdit] = {}
      form = QtWidgets.QFormLayout()
      script_rows = [(field_profile.SCRIPT_START, "Before a script starts (hook)"),
                     (field_profile.SCRIPT_END, "Once a script ended (hook)")]
      if field_profile.has_parts():   # D-36 §3.2 F4a
         script_rows.append((field_profile.SCRIPT_STOP, "Stops a running script (condition)"))
      if field_profile.has_cell_hooks():   # D-36 §3.2 F4c
         script_rows.append((field_profile.SCRIPT_RELEASE, "As a script releases the field (hook)"))
      for key, label in script_rows:
         line = QtWidgets.QLineEdit()
         line.setPlaceholderText("none")
         line.editingFinished.connect(lambda k=key, w=line: self.set_script_hook(k, w.text()))
         self.script_hooks[key] = line
         form.addRow(label, line)
      ## D-36 §3.2 F4c: the script's map edits' hooks (a game's ids translated): key -> line.
      self.cell_hooks: dict[str, QtWidgets.QLineEdit] = {}
      if field_profile.has_cell_hooks():
         for key, label in ((field_profile.CELL_METATILE, "A script's metatile (hook)"),
                            (field_profile.CELL_MOVEMENT, "A script's movement type (hook)")):
            line = QtWidgets.QLineEdit()
            line.setPlaceholderText("none: the engine's own ids")
            line.editingFinished.connect(lambda k=key, w=line: self.set_cell_hook(k, w.text()))
            self.cell_hooks[key] = line
            form.addRow(label, line)
      ## A spotter's script ending stops its group's sight.
      self.spotters_stop = QtWidgets.QCheckBox("A spotter's script ended: its group stops spotting until it spawns "
                                               "again")
      self.spotters_stop.clicked.connect(lambda on: self.set_spotters_stop(bool(on)))
      form.addRow("", self.spotters_stop)
      note = QtWidgets.QLabel("After the field moved the runner makes these checks in order; the first that takes "
                              "the frame wins, and the field's event is handled where \"event\" stands. While the "
                              "controls are locked only the event and frame_trigger run."
                              + ("" if plain else " The engine in use has no step events (D-36 §3.2 F3): this page "
                                 "stays read only."))
      note.setWordWrap(True)
      lay = QtWidgets.QVBoxLayout(page)
      lay.addWidget(self.step_list, 1)
      lay.addLayout(buttons)
      lay.addLayout(kinds_row)
      lay.addLayout(form)
      lay.addWidget(note)
      ## The Steps page's editing widgets (enabled with a profile of the game's and an engine with F3).
      self.step_editors = [self.step_list, self.step_choice, self.step_hook, *self.no_step_boxes.values(),
                           *self.script_hooks.values(), *self.cell_hooks.values(), self.spotters_stop]
      return page

   def _fill_steps(self, data: dict[str, Any] | None) -> None:
      """!The Steps page of a profile.
      @param data  the profile, or None
      @return None
      """
      if not self.has_steps:
         return
      row = self.step_list.currentRow()
      self._filling = True
      try:
         self.step_list.clear()
         order = field_profile.step_order(data) if data is not None else []
         for item, hook in order:
            entry = QtWidgets.QListWidgetItem(f"{item}: {hook}" if hook else item)
            entry.setToolTip(STEP_TEXT.get(item, item))
            self.step_list.addItem(entry)
         if 0 <= row < len(order):
            self.step_list.setCurrentRow(row)
         kinds = field_profile.no_step_on(data) if data is not None else []
         for kind, box in self.no_step_boxes.items():
            set_check(box, kind in kinds)
         sc = field_profile.scripts(data) if data is not None else {}
         for key, line in self.script_hooks.items():
            line.setText(sc.get(key) or "")
         cells = field_profile.cell_hooks(data) if data is not None else {}
         for key, line in self.cell_hooks.items():
            line.setText(cells.get(key) or "")
         set_check(self.spotters_stop, bool(sc.get(field_profile.SPOTTERS_STOP)))
      finally:
         self._filling = False

   def add_step(self, item: str | None = None, hook: str | None = None) -> bool:
      """!Adds a step events item (the chooser's, with the hook typed) and selects it.
      @param item  the item (default: the chooser's)
      @param hook  its hook (default: the line's, for a hooked item)
      @return True when added
      """
      item = item if item is not None else self.step_choice.currentData()
      if hook is None:
         hook = self.step_hook.text().strip() or None
      plain = field_profile.step_vocabulary()[0] if self.has_steps else ()
      if item in plain and item != field_profile.EVENT_ITEM:
         hook = None   # a plain item takes no hook
      added: list[int] = []
      ok = self._section_edit("Add step item",
                              lambda data: added.append(field_profile.add_step_item(data, item, hook)))
      if ok and added:
         self.step_list.setCurrentRow(added[0])
      return ok

   def remove_step(self) -> bool:
      """!Removes the selected step events item.
      @return True when removed
      """
      row = self.step_list.currentRow()
      if row < 0:
         self.host.show_status("Remove step item: select one first")
         return False
      return self._section_edit("Remove step item", lambda data: field_profile.remove_step_item(data, row))

   def move_step(self, step: int) -> bool:
      """!Moves the selected step events item up or down.
      @param step  STEP_UP or STEP_DOWN
      @return True when it went through
      """
      row = self.step_list.currentRow()
      if row < 0:
         self.host.show_status("Move step item: select one first")
         return False
      moved: list[int] = []
      ok = self._section_edit("Move step item",
                              lambda data: moved.append(field_profile.move_step_item(data, row, step)))
      if ok and moved:
         self.step_list.setCurrentRow(moved[0])
      return ok

   def set_no_step_on(self) -> bool:
      """!Sets the no-step kinds from their boxes.
      @return True when it went through
      """
      kinds = [k for k, box in self.no_step_boxes.items() if box.isChecked()]
      return self._section_edit("No step on", lambda data: field_profile.set_no_step_on(data, kinds))

   def set_script_hook(self, key: str, text: str) -> bool:
      """!Sets a field scripts' hook from the name typed.
      @param key   field_profile.SCRIPT_START, SCRIPT_END, SCRIPT_STOP or SCRIPT_RELEASE
      @param text  the name, or empty for none
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None and field_profile.scripts(self.profile_doc.data).get(key) == name:
         return False
      return self._section_edit(f"Script {key} hook", lambda data: field_profile.set_script_hook(data, key, name))

   def set_cell_hook(self, key: str, text: str) -> bool:
      """!Sets a map edit's hook from the name typed (D-36 §3.2 F4c).
      @param key   field_profile.CELL_METATILE or CELL_MOVEMENT
      @param text  the name, or empty for none
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None and field_profile.cell_hooks(self.profile_doc.data).get(key) == name:
         return False
      return self._section_edit(f"Map edit {key} hook", lambda data: field_profile.set_cell_hook(data, key, name))

   def set_spotters_stop(self, on: bool) -> bool:
      """!Sets whether a spotter's script ending stops its group's sight.
      @param on  it does
      @return True when it went through
      """
      return self._section_edit("Spotters stop", lambda data: field_profile.set_spotters_stop(data, on))

   def _build_fade(self) -> QtWidgets.QWidget:
      """!The Fade page (D-36 §3.2 F2).
      @return it
      """
      try:
         styles = field_profile.fade_styles()
         full, largest = field_profile.fade_limits()
      except ERRORS:
         styles, (full, largest) = (), (1, 1)
      page = QtWidgets.QWidget()
      ## The style: None (the runner's own), or one of the engine's.
      self.fade_style = QtWidgets.QComboBox()
      self.fade_style.addItem(RUNNER_FADE, None)
      for style in styles:
         self.fade_style.addItem(style, style)
      self.fade_style.activated.connect(lambda _i: self.set_fade_style(self.fade_style.currentData()))
      ## A linear fade's frames (0: the engine's).
      self.fade_frames = QtWidgets.QSpinBox()
      self.fade_frames.setRange(0, largest)
      self.fade_frames.setSpecialValueText("the engine's")
      ## A stepped fade's step.
      self.fade_delta = QtWidgets.QSpinBox()
      self.fade_delta.setRange(1, full)
      ## A stepped fade's hold on its last step, calls.
      self.fade_hold = QtWidgets.QSpinBox()
      self.fade_hold.setRange(0, largest)
      ## The numbers: key -> spin box.
      self.fade_numbers = {"frames": self.fade_frames, "delta": self.fade_delta, "hold": self.fade_hold}
      for key, spin in self.fade_numbers.items():
         spin.editingFinished.connect(lambda k=key, b=spin: self.set_fade_value(k, b.value()))
      ## The switches: key -> check box.
      self.fade_flags: dict[str, QtWidgets.QCheckBox] = {}
      form = QtWidgets.QFormLayout(page)
      form.addRow("Style", self.fade_style)
      form.addRow("Frames (linear)", self.fade_frames)
      form.addRow("Step (stepped, of 16 levels)", self.fade_delta)
      form.addRow("Hold the last step (calls)", self.fade_hold)
      for key in field_profile.FADE_FLAGS:
         box = QtWidgets.QCheckBox(FLAG_TEXT[key])
         box.clicked.connect(lambda on, k=key: self.set_fade_value(k, bool(on)))
         self.fade_flags[key] = box
         form.addRow("", box)
      note = QtWidgets.QLabel("The style the warps' fade and white transitions use, and the script fade op. A "
                              "`fade` stage in the frame steps it; without one the warp steps it. Which warps fade "
                              "white is the world's: its fade rules (the World page's Field tab)."
                              + ("" if styles else " The engine in use has no fade or warp in the field profile "
                                 "(D-36 §3.2 F2a): this page and the Warp page stay read only."))
      note.setWordWrap(True)
      form.addRow(note)
      ## The Fade and Warp pages' editing widgets (enabled with a profile of the game's and an engine with F2a).
      self.section_editors = [self.fade_style, *self.fade_numbers.values(), *self.fade_flags.values()]
      return page

   def _build_warp(self) -> QtWidgets.QWidget:
      """!The Warp page (D-36 §3.2 F2).
      @return it
      """
      try:
         choices = field_profile.warp_choices()
         full, largest = field_profile.fade_limits()
      except ERRORS:
         choices, (full, largest) = {}, (1, 1)
      page = QtWidgets.QWidget()
      form = QtWidgets.QFormLayout(page)
      ## The two-way choices: key -> combo box.
      self.warp_choices: dict[str, QtWidgets.QComboBox] = {}
      for key, label in (("door_enter", "Enters a door"), ("exit_door", "Leaves a door")):
         box = QtWidgets.QComboBox()
         for value in choices.get(key, ()):
            box.addItem(f"{value}: {CHOICE_TEXT.get(key, {}).get(value, value)}", value)
         box.activated.connect(lambda _i, k=key, b=box: self.set_warp_choice(k, b.currentData()))
         self.warp_choices[key] = box
         form.addRow(label, box)
      ## The hook lists: key -> line (names separated by commas).
      self.warp_lists: dict[str, QtWidgets.QLineEdit] = {}
      for key, label in HOOK_LIST_TEXT.items():
         line = QtWidgets.QLineEdit()
         line.setPlaceholderText("none (names, separated by commas)")
         line.editingFinished.connect(lambda k=key, w=line: self.set_warp_hooks(k, w.text()))
         self.warp_lists[key] = line
      ## The single hooks: key -> line.
      self.warp_hooks: dict[str, QtWidgets.QLineEdit] = {}
      for key, (_label, empty) in HOOK_TEXT.items():
         line = QtWidgets.QLineEdit()
         line.setPlaceholderText(f"none: {empty}")
         line.editingFinished.connect(lambda k=key, w=line: self.set_warp_hook(k, w.text()))
         self.warp_hooks[key] = line
      ## Frames covered before the destination loads.
      self.load_frames = QtWidgets.QSpinBox()
      self.load_frames.setRange(0, largest)
      self.load_frames.setSpecialValueText("0 (it loads the frame it is covered)")
      self.load_frames.editingFinished.connect(lambda: self.set_load_frames(self.load_frames.value()))
      ## A hook on each covered frame (row N - 1: frame N).
      self.frame_hooks = QtWidgets.QTableWidget(0, len(FRAME_COLUMNS))
      self.frame_hooks.setHorizontalHeaderLabels(FRAME_COLUMNS)
      self.frame_hooks.horizontalHeader().setStretchLastSection(True)
      self.frame_hooks.cellChanged.connect(lambda r, _c: self._frame_hook_edited(r))
      ## The slow fade-in's condition.
      self.fade_in_when = QtWidgets.QLineEdit()
      self.fade_in_when.setPlaceholderText("none: the fade-in's own speed")
      ## The slow fade-in's step a frame.
      self.fade_in_step = QtWidgets.QSpinBox()
      self.fade_in_step.setRange(1, full)
      self.fade_in_when.editingFinished.connect(lambda: self.set_fade_in(self.fade_in_when.text(),
                                                                         self.fade_in_step.value()))
      self.fade_in_step.editingFinished.connect(lambda: self.set_fade_in(self.fade_in_when.text(),
                                                                         self.fade_in_step.value()))
      slow = QtWidgets.QHBoxLayout()
      slow.addWidget(self.fade_in_when, 1)
      slow.addWidget(QtWidgets.QLabel("step"))
      slow.addWidget(self.fade_in_step)
      form.addRow(HOOK_LIST_TEXT["leave"], self.warp_lists["leave"])
      form.addRow(HOOK_LIST_TEXT["covered_until"], self.warp_lists["covered_until"])
      form.addRow("Covered frames", self.load_frames)
      form.addRow("On a covered frame", self.frame_hooks)
      form.addRow(HOOK_TEXT["arrive_with"][0], self.warp_hooks["arrive_with"])
      form.addRow(HOOK_LIST_TEXT["arrive"], self.warp_lists["arrive"])
      form.addRow("Slow fade-in while (condition)", slow)
      form.addRow(HOOK_TEXT["exit_hook"][0], self.warp_hooks["exit_hook"])
      ## D-36 §3.2 F2c: the field runs under the warp.
      self.field_runs = QtWidgets.QCheckBox("The field runs (idle) in every phase, not only at the doors")
      self.field_runs.clicked.connect(lambda on: self._section_edit(
         "Warp field_runs", lambda data: field_profile.set_field_runs(data, bool(on))))
      form.addRow("", self.field_runs)
      ## D-36 §3.2 F4b: the hook told each warp a script or a warp slot starts.
      self.warp_starting = QtWidgets.QLineEdit()
      self.warp_starting.setPlaceholderText("none: the runner's own warp")
      self.warp_starting.editingFinished.connect(lambda: self.set_warp_starting(self.warp_starting.text()))
      ## Whether the engine has it (before F4b the line stays read only).
      self.has_warp_starting = field_profile.has_warp_starting()
      form.addRow("A script's or a slot's warp starts (hook)", self.warp_starting)
      note = QtWidgets.QLabel("Hooks are functions of the game's (a link error if it does not define them); a "
                              "condition answers true or false. Empty fields keep the runner's own warp.")
      note.setWordWrap(True)
      form.addRow(note)
      self.section_editors += [*self.warp_choices.values(), *self.warp_lists.values(), *self.warp_hooks.values(),
                               self.load_frames, self.frame_hooks, self.fade_in_when, self.fade_in_step,
                               self.field_runs]
      return page

   def commit(self) -> None:
      """!Nothing waits to be applied: every edit goes into the profile's Document.
      @return None
      """

   # -- documents -------------------------------------------------------------------------------------------------

   def project_doc(self) -> Document | None:
      """!The host's project Document.
      @return Document, or None
      """
      host = self.host   # a local name: Doxygen 1.12 misreads getattr(self.x, ...)
      return getattr(host, "document", None)

   def current_document(self) -> Document | None:
      """!Undo / Redo target: the profile.
      @return Document, or None
      """
      return self.profile_doc

   def own_documents(self) -> list[Document]:
      """!Documents this panel edits besides the host's (saved with it).
      @return [the profile Document] or []
      """
      return [self.profile_doc] if self.profile_doc is not None else []

   def document_replaced(self) -> None:
      """!Another project: its profile is opened.
      @return None
      """
      self.profile_doc, self._profile_for, self._selected = None, None, ()
      self.refresh()

   def _open_profile(self) -> str | None:
      """!Opens the project's profile when it is not open yet.
      @return why there is no profile Document, or None
      """
      project_doc = self.project_doc()
      if project_doc is None:
         self.profile_doc, self._profile_for = None, None
         return "No project open."
      if self._profile_for is project_doc and self.profile_doc is not None:
         return None
      try:
         self.profile_doc = field_profile.open_profile(project_doc)
      except ERRORS as e:
         self.profile_doc = None
         return str(e)
      self._profile_for = project_doc
      if self.profile_doc is None:
         return "The game names no field profile: the engine's default runs."
      return None

   # -- showing ---------------------------------------------------------------------------------------------------

   def _fill_vocabulary(self) -> None:
      """!The engine's stages and conditions in the choosers.
      @return None
      """
      try:
         stages, conditions = field_profile.vocabulary()
      except ERRORS:
         stages, conditions = [], []
      self.stage_choice.clear()
      self.stage_choice.addItems(stages)
      self.condition.clear()
      self.condition.addItems(conditions + [field_profile.NOT_PREFIX + c for c in conditions])

   def shown(self) -> dict[str, Any] | None:
      """!The profile shown: the game's as edited, or the engine's default.
      @return it, or None when neither reads
      """
      if self.profile_doc is not None:
         return self.profile_doc.data
      try:
         return field_profile.engine_default()
      except ERRORS:
         return None

   def refresh(self) -> None:
      """!Re-reads the profile and fills the tree and the check.
      @return None
      """
      why = self._open_profile()
      own = self.profile_doc is not None
      project_doc = self.project_doc()
      self.own_button.setVisible(project_doc is not None and not own and project_doc.data.get(
         field_profile.PROJECT_KEY) is None)
      if own:
         self.header.setText(f"{self.profile_doc.path.name}" + (" *" if self.profile_doc.dirty else ""))
      else:
         self.header.setText(f"{why}\nShown: the engine's default (read only).")
      for w in self.editors:
         set_enabled(w, own)
      for w in self.section_editors:
         set_enabled(w, own and self.has_fade)   # the covered frames table goes read-only, its scroll bars kept
      for w in self.step_editors:
         set_enabled(w, own and self.has_steps)   # the list too: read only, its scroll bars kept
      for w in self.part_editors:
         set_enabled(w, own and self.has_parts)
      set_enabled(self.warp_starting, own and self.has_warp_starting)
      data = self.shown()
      self._fill_parts(data)
      self._fill_tree(data)
      self._fill_fade(data)
      self._fill_warp(data)
      self._fill_steps(data)
      self._fill_check(data)

   def _fill_tree(self, data: dict[str, Any] | None) -> None:
      """!The tree and the check of a profile.
      @param data  the profile, or None
      @return None
      """
      self.tree.blockSignals(True)
      self.tree.clear()
      part = self.editing_part()
      self.tree.setHeaderLabels(["Frame" if part is None else f"Part {part}"])
      parents: list[QtWidgets.QTreeWidgetItem] = []
      selected = None
      for row in field_profile.rows(data, part) if data is not None else []:
         del parents[row.depth:]
         item = QtWidgets.QTreeWidgetItem([row.label])
         item.setData(0, PATH_ROLE, list(row.path))
         if parents:
            parents[-1].addChild(item)
         else:
            self.tree.addTopLevelItem(item)
         parents.append(item)
         if row.path == self._selected:
            selected = item
      self.tree.expandAll()
      if selected is not None:
         self.tree.setCurrentItem(selected)
      self.tree.blockSignals(False)

   def _fill_parts(self, data: dict[str, Any] | None) -> None:
      """!The list chooser, the parts a part item may run and the intent hook (D-36 §3.2 F4a).
      @param data  the profile, or None
      @return None
      """
      names = field_profile.part_names(data) if data is not None else []
      editing = self.editing_part()
      self._filling = True
      try:
         self.list_choice.blockSignals(True)
         self.list_choice.clear()
         self.list_choice.addItem("the frame", None)
         for name in names:
            self.list_choice.addItem(f"part {name}", name)
         index = self.list_choice.findData(editing) if editing in names else 0
         self.list_choice.setCurrentIndex(max(index, 0))
         self.list_choice.blockSignals(False)
         self.part_choice.clear()
         self.part_choice.addItems(names)
         self.intent_line.setText((field_profile.intent(data) or "") if data is not None else "")
      finally:
         self._filling = False

   def editing_part(self) -> str | None:
      """!The list the tree edits.
      @return a part's name, or None for the frame
      """
      return self.list_choice.currentData() if self.list_choice.count() else None

   def _list_chosen(self) -> None:
      """!Another list was chosen: the tree shows it, nothing selected.
      @return None
      """
      self._selected = ()
      self._fill_tree(self.shown())

   def _fill_check(self, data: dict[str, Any] | None) -> None:
      """!The build's check of a profile.
      @param data  the profile, or None
      @return None
      """
      problem = field_profile.check(data) if data is not None else "no profile to check"
      color = OK_COLOR if problem is None else ERROR_COLOR
      self.check_label.setStyleSheet(f"color: {color};")
      self.check_label.setText("The build accepts it." if problem is None else f"The build refuses it: {problem}")

   def _fill_fade(self, data: dict[str, Any] | None) -> None:
      """!The Fade page of a profile.
      @param data  the profile, or None
      @return None
      """
      fade = field_profile.fade(data) if data is not None else None
      style = fade.get(field_profile.STYLE) if fade is not None else None
      self._filling = True
      try:
         index = self.fade_style.findData(style)
         self.fade_style.setCurrentIndex(max(index, 0))
         for key, spin in self.fade_numbers.items():
            value = fade.get(key, spin.minimum()) if fade is not None else spin.minimum()
            spin.setValue(value if isinstance(value, int) else spin.minimum())
            spin.setEnabled(spin.isEnabled() and style == field_profile.FADE_NUMBERS[key])
         for key, box in self.fade_flags.items():
            set_check(box, bool(fade.get(key)) if fade is not None else False)
            box.setEnabled(box.isEnabled() and style is not None and style != field_profile.FADE_NUMBERS["frames"])
      finally:
         self._filling = False

   def _fill_warp(self, data: dict[str, Any] | None) -> None:
      """!The Warp page of a profile.
      @param data  the profile, or None
      @return None
      """
      warp = field_profile.warp(data) if data is not None else {}
      self._filling = True
      try:
         for key, box in self.warp_choices.items():
            index = box.findData(warp.get(key))
            box.setCurrentIndex(max(index, 0))   # left out: the default, listed first
         for key, line in self.warp_lists.items():
            items = warp.get(key, [])
            line.setText(HOOK_SEPARATOR.join(field_profile.hook_name(t) for t in items)
                         if isinstance(items, list) else "")
         for key, line in self.warp_hooks.items():
            line.setText(field_profile.hook_name(warp.get(key)) if key in warp else "")
         frames = warp.get(field_profile.LOAD_FRAMES, 0)
         frames = frames if isinstance(frames, int) and frames >= 0 else 0
         self.load_frames.setValue(frames)
         hooks = warp.get(field_profile.ON_LOAD_FRAME, {})
         hooks = hooks if isinstance(hooks, dict) else {}
         self.frame_hooks.setRowCount(frames)
         self.frame_hooks.setVerticalHeaderLabels([str(n + 1) for n in range(frames)])
         for row in range(frames):
            text = field_profile.hook_name(hooks.get(str(row + 1), ""))
            self.frame_hooks.setItem(row, 0, QtWidgets.QTableWidgetItem(text))
         fade_in = warp.get(field_profile.FADE_IN)
         fade_in = fade_in if isinstance(fade_in, dict) else {}
         self.fade_in_when.setText(field_profile.hook_name(fade_in.get(field_profile.FADE_IN_WHEN, "")))
         step = fade_in.get(field_profile.FADE_IN_STEP, self.fade_in_step.minimum())
         self.fade_in_step.setValue(step if isinstance(step, int) else self.fade_in_step.minimum())
         set_check(self.field_runs, warp.get(field_profile.FIELD_RUNS) is True)
         self.warp_starting.setText((field_profile.warp_starting(data) or "") if data is not None else "")
      finally:
         self._filling = False

   def _remember_selection(self) -> None:
      """!Keeps the selected node's path across refills.
      @return None
      """
      self._selected = self.selected_path()

   def selected_path(self) -> tuple[int, ...]:
      """!The selected node's path.
      @return it, or () when nothing is selected (the frame)
      """
      item = self.tree.currentItem()
      return tuple(item.data(0, PATH_ROLE)) if item is not None else ()

   # -- edits -----------------------------------------------------------------------------------------------------

   def _edit(self, label: str, fn: Any) -> bool:
      """!Runs an edit of the profile with undo; the new selection is what fn() returns.
      @param label  undo label
      @param fn     fn(data) -> the path to select, or None
      @return True when it went through
      """
      doc = self.profile_doc
      if doc is None:
         self.host.show_status(f"{label}: give the game its own profile first")
         return False
      result: list[Any] = []

      def body() -> None:
         """!The edit inside the Document's edit()."""
         result.append(fn(doc.data))
      ok = self.host.run_edit(label, body, doc)
      if ok and result and result[0] is not None:
         self._selected = tuple(result[0])
         self.refresh()
      return ok

   def _section_edit(self, label: str, fn: Any) -> bool:
      """!Runs an edit of the Fade or Warp page with undo, then shows the profile again (a refused edit too).
      @param label  undo label
      @param fn     fn(data)
      @return True when it went through
      """
      if self._filling:
         return False
      doc = self.profile_doc
      if doc is None:
         self.host.show_status(f"{label}: give the game its own profile first")
         return False
      ok = self.host.run_edit(label, lambda: fn(doc.data), doc)
      self.refresh()
      return ok

   def set_fade_style(self, style: str | None) -> bool:
      """!Sets the fade's style.
      @param style  a style of the engine's, or None for the runner's own
      @return True when it went through
      """
      fade = field_profile.fade(self.profile_doc.data) if self.profile_doc is not None else None
      if (fade.get(field_profile.STYLE) if fade is not None else None) == style:
         return False
      return self._section_edit("Fade style", lambda data: field_profile.set_fade_style(data, style))

   def set_fade_value(self, key: str, value: int | bool) -> bool:
      """!Sets one of the fade's numbers or switches.
      @param key    a key of field_profile.FADE_NUMBERS or FADE_FLAGS
      @param value  the value
      @return True when it went through
      """
      fade = field_profile.fade(self.profile_doc.data) if self.profile_doc is not None else None
      if fade is not None and fade.get(key, type(value)()) == value:
         return False
      return self._section_edit(f"Fade {key}", lambda data: field_profile.set_fade_value(data, key, value))

   def set_warp_choice(self, key: str, value: str) -> bool:
      """!Sets one of the warp's two-way choices.
      @param key    door_enter or exit_door
      @param value  one of its values
      @return True when it went through
      """
      if self.profile_doc is not None and field_profile.warp(self.profile_doc.data).get(
            key, field_profile.warp_choices()[key][0]) == value:
         return False
      return self._section_edit(f"Warp {key}", lambda data: field_profile.set_warp_choice(data, key, value))

   def set_warp_hooks(self, key: str, text: str) -> bool:
      """!Sets one of the warp's hook lists from the names typed.
      @param key   a key of field_profile.WARP_HOOK_LISTS
      @param text  the names, separated by commas
      @return True when it went through
      """
      names = [n.strip() for n in text.split(",") if n.strip()]
      if self.profile_doc is not None and [field_profile.hook_name(t) for t in field_profile.warp(
            self.profile_doc.data).get(key, [])] == names:
         return False
      return self._section_edit(f"Warp {key}", lambda data: field_profile.set_warp_hooks(data, key, names))

   def set_warp_hook(self, key: str, text: str) -> bool:
      """!Sets the game's load or the game's exit.
      @param key   a key of field_profile.WARP_HOOKS
      @param text  the hook's name, or empty for the runner's own
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None:
         current = field_profile.warp(self.profile_doc.data).get(key)
         if (field_profile.hook_name(current) if current is not None else None) == name:
            return False
      return self._section_edit(f"Warp {key}", lambda data: field_profile.set_warp_hook(data, key, name))

   def set_warp_starting(self, text: str) -> bool:
      """!Sets the warp's starting hook from the name typed (D-36 §3.2 F4b).
      @param text  the name, or empty for none
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None and field_profile.warp_starting(self.profile_doc.data) == name:
         return False
      return self._section_edit("Warp starting hook", lambda data: field_profile.set_warp_starting(data, name))

   def set_load_frames(self, frames: int) -> bool:
      """!Sets the covered frames before the destination loads.
      @param frames  the count
      @return True when it went through
      """
      if self.profile_doc is not None and field_profile.warp(self.profile_doc.data).get(
            field_profile.LOAD_FRAMES, 0) == frames:
         return False
      return self._section_edit("Covered frames", lambda data: field_profile.set_load_frames(data, frames))

   def _frame_hook_edited(self, row: int) -> None:
      """!A covered frame's hook was typed.
      @param row  its row (frame - 1)
      @return None
      """
      if self._filling:
         return
      item = self.frame_hooks.item(row, 0)
      self.set_load_frame_hook(row + 1, item.text() if item is not None else "")

   def set_load_frame_hook(self, frame: int, text: str) -> bool:
      """!Sets the hook of one covered frame.
      @param frame  1 up
      @param text   the hook's name, or empty to clear it
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None:
         current = field_profile.warp(self.profile_doc.data).get(field_profile.ON_LOAD_FRAME, {}).get(str(frame))
         if (field_profile.hook_name(current) if current is not None else None) == name:
            return False
      return self._section_edit("Covered frame hook", lambda data: field_profile.set_load_frame_hook(
         data, frame, name))

   def set_fade_in(self, text: str, step: int) -> bool:
      """!Sets the slow fade-in.
      @param text  the condition's name, or empty for none
      @param step  its step a frame
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None:
         current = field_profile.warp(self.profile_doc.data).get(field_profile.FADE_IN)
         was = (field_profile.hook_name(current.get(field_profile.FADE_IN_WHEN)),
                current.get(field_profile.FADE_IN_STEP)) if isinstance(current, dict) else (None, None)
         if was == ((name, step) if name else (None, None)):
            return False
      return self._section_edit("Slow fade-in", lambda data: field_profile.set_fade_in(data, name, step))

   def add_item(self, item: Any) -> bool:
      """!Adds a stage or `end` after the selection.
      @param item  the stage's name or "end"
      @return True when added
      """
      if not item:
         return False
      at, part = self.selected_path(), self.editing_part()
      return self._edit(f"Add {item}", lambda data: field_profile.insert_item(data, at, item, part))

   def add_hook(self) -> bool:
      """!Adds the named hook after the selection.
      @return True when added
      """
      name = self.hook_name.text().strip()
      if not name:
         self.host.show_status("Add hook: name it first")
         return False
      return self.add_item(field_profile.HOOK_PREFIX + name)

   def add_choice(self) -> bool:
      """!Adds a choice with one branch on the condition.
      @return True when added
      """
      condition = self.condition.currentText().strip()
      at, part = self.selected_path(), self.editing_part()
      return self._edit("Add choice", lambda data: field_profile.insert_item(
         data, at, field_profile.new_choice(condition), part))

   def add_branch(self, otherwise: bool) -> bool:
      """!Adds a branch to the selected choice.
      @param otherwise  the `else` branch (else a `when` branch on the condition)
      @return True when added
      """
      condition = None if otherwise else self.condition.currentText().strip()
      at, part = self.selected_path(), self.editing_part()
      return self._edit("Add branch", lambda data: field_profile.add_branch(data, at, condition, part))

   def set_condition(self) -> bool:
      """!Sets the selected branch's condition.
      @return True when set
      """
      condition = self.condition.currentText().strip()
      at, part = self.selected_path(), self.editing_part()

      def change(data: dict[str, Any]) -> tuple[int, ...]:
         """!The change.
         @param data  the profile
         @return the branch's path
         """
         field_profile.set_condition(data, at, condition, part)
         return at
      return self._edit("Set condition", change)

   def move(self, step: int) -> bool:
      """!Moves the selection up or down.
      @param step  field_profile.UP or DOWN
      @return True when it went through
      """
      at, part = self.selected_path(), self.editing_part()
      return self._edit("Move", lambda data: field_profile.move(data, at, step, part))

   def remove(self) -> bool:
      """!Removes the selection.
      @return True when it went through
      """
      at, part = self.selected_path(), self.editing_part()

      def drop(data: dict[str, Any]) -> tuple[int, ...]:
         """!The removal.
         @param data  the profile
         @return the path to select next (the parent)
         """
         field_profile.remove(data, at, part)
         return at[:-1]
      return self._edit("Remove", drop)

   def add_part_item(self) -> bool:
      """!Adds an item running the chosen part after the selection (D-36 §3.2 F4a).
      @return True when added
      """
      name = self.part_choice.currentText()
      if not name:
         self.host.show_status("Run part: add a part first")
         return False
      return self.add_item(field_profile.PART_PREFIX + name)

   def add_part(self) -> bool:
      """!Adds an empty part named as typed and edits it.
      @return True when added
      """
      name = self.part_name.text().strip()
      ok = self._section_edit("New part", lambda data: field_profile.add_part(data, name))
      if ok:
         self.part_name.clear()
         self.list_choice.setCurrentIndex(max(self.list_choice.findData(name), 0))
      return ok

   def remove_part(self) -> bool:
      """!Removes the part edited (the tree then shows the frame).
      @return True when removed
      """
      part = self.editing_part()
      if part is None:
         self.host.show_status("Remove part: choose a part to edit first")
         return False
      return self._section_edit(f"Remove part {part}", lambda data: field_profile.remove_part(data, part))

   def set_intent(self, text: str) -> bool:
      """!Sets the intent hook from the name typed.
      @param text  the name, or empty for update()'s input
      @return True when it went through
      """
      name = text.strip() or None
      if self.profile_doc is not None and field_profile.intent(self.profile_doc.data) == name:
         return False
      return self._section_edit("Intent hook", lambda data: field_profile.set_intent(data, name))

   def create(self) -> bool:
      """!Gives the game its own profile (the engine's default) and opens it.
      @return True when created
      """
      project_doc = self.project_doc()
      if project_doc is None:
         return False
      if not self.host.run_edit("Own field profile", lambda: field_profile.create(project_doc), project_doc):
         return False
      self.profile_doc, self._profile_for = None, None
      self.refresh()
      return self.profile_doc is not None
