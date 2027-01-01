"""!Draws a native panel's form (plugins/native.py) with this editor's controls.

FormView.show_form() compares the form with the one it shows. A control with the kind and id of one already there is
updated in place, so lists keep their place, fields their cursor and sections stay open; others are made or deleted.
There is one class per kind of control (CONTROLS); each reports what the user did as a native.Event.

Every form has passed native.check_form() before it comes here.
"""
from __future__ import annotations

from collections.abc import Callable
from typing import Any

from PySide6 import QtCore, QtGui, QtWidgets

from ..plugins.native import PROGRESS_DONE, Event, Node
from .widgets import CollapsibleSection, set_enabled

## callable(Event): told what the user did.
Report = Callable[[Event], None]
## The colors of a text's tones; a tone that is not here has the usual color.
TONE_COLORS = {"problem": "#c03030", "warning": "#b06000"}
## A heading's size, as a multiple of the usual text's.
HEADING_SCALE = 1.2
## Size of a color button's swatch, pixels.
SWATCH_SIZE = QtCore.QSize(32, 16)
## A table's lowest height, pixels: a few lines stay readable beside other controls.
TABLE_LEAST_HEIGHT = 120
## Column of a page's grid with the fields' labels, and the one with the fields.
LABEL_COLUMN, FIELD_COLUMN = 0, 1
## Columns of a page's grid.
GRID_COLUMNS = 2
## A table cell's check box as its text.
CHECK_TEXTS = {True: "true", False: "false"}
## Item data role of a row's key (on its first column).
KEY_ROLE = QtCore.Qt.ItemDataRole.UserRole
## Item data role of a cell's text as the form gives it (a choice shows its option's label).
TEXT_ROLE = QtCore.Qt.ItemDataRole.UserRole + 1


def _paint_tone(tone: str) -> QtGui.QBrush | None:
   """!The color of a tone.
   @param tone  one of native.TONES
   @return its brush, or None for the usual color
   """
   if tone == "faint":
      palette = QtWidgets.QApplication.palette()
      return palette.brush(QtGui.QPalette.ColorGroup.Disabled, QtGui.QPalette.ColorRole.Text)
   return QtGui.QBrush(QtGui.QColor(TONE_COLORS[tone])) if tone in TONE_COLORS else None


class Control:
   """!One control of a form."""

   ## Whether it takes the room others leave, unless the form says so itself ("grows").
   grows_by_default = False
   ## Whether it is as wide as the room it gets (else as wide as it needs).
   fills_width = True

   def __init__(self, node: Node, report: Report) -> None:
      """!Keeps the description; subclasses make the widget, and the first update() fills it.
      @param node    the control
      @param report  told what the user did
      """
      ## The description shown.
      self.node = node
      ## Told what the user did.
      self._report = report
      ## The field's label, which its container places beside it, or None.
      self.label = None
      if node.get("label") and isinstance(self, Field):
         self.label = QtWidgets.QLabel()
         self.label.setTextFormat(QtCore.Qt.TextFormat.PlainText)
      ## The widget.
      self.widget = self.make(node)
      self.widget.setObjectName(node["id"])

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!Makes the widget, without its values.
      @param node  the control
      @return QWidget
      """
      raise NotImplementedError

   def fill(self, node: Node, first: bool) -> None:
      """!Shows the control's values. Default: it has none.
      @param node   the control as it is now (self.node: as it was)
      @param first  the widget was just made
      @return None
      """

   def update(self, node: Node, enabled: bool, first: bool = False) -> None:
      """!Shows a new description.
      @param node     the control (same kind and id)
      @param enabled  whether what holds it is enabled
      @param first    the widget was just made
      @return None
      """
      self.fill(node, first)
      if self.label is not None:
         self.label.setText(node["label"])
         self.label.setToolTip(node.get("tip", ""))
      self.widget.setToolTip(node.get("tip", ""))
      self.enable(enabled and node.get("enabled", True))
      self.node = node

   def enable(self, on: bool) -> None:
      """!Switches the control on or off.
      @param on  True for on
      @return None
      """
      set_enabled(self.widget, on)
      if self.label is not None:
         self.label.setEnabled(on)

   def grows(self) -> bool:
      """!Whether the control takes the room others leave.
      @return bool
      """
      default = self.grows_by_default   # a local name: Doxygen 1.12 misreads "self.x)"
      return self.node.get("grows", default)

   def commit(self) -> None:
      """!Reports what is being typed, if anything.
      @return None
      """

   def say(self, do: str, value: Any = None, row: str = "", column: int = 0) -> None:
      """!Reports what the user did.
      @param do      Event.do
      @param value   Event.value
      @param row     Event.row
      @param column  Event.column
      @return None
      """
      self._report(Event(self.node["id"], do, value, row, column))

   def drop(self) -> None:
      """!Deletes the widgets: the form no longer has the control.
      @return None
      """
      for w in (self.label, self.widget):
         if w is not None:
            w.hide()   # now: the deletion waits for the event loop
            w.deleteLater()


class Field(Control):
   """!A control with a label beside it."""


# -- controls that hold others ---------------------------------------------------------------------------------------

class Container(Control):
   """!A control that holds others."""

   def __init__(self, node: Node, report: Report) -> None:
      """!Makes the widget, still empty.
      @param node    the control
      @param report  told what the user did
      """
      ## The controls it holds, in order.
      self.children = []
      super().__init__(node, report)

   def update(self, node: Node, enabled: bool, first: bool = False) -> None:
      """!Updates the controls it holds, making and deleting what changed.
      @param node     the control
      @param enabled  whether what holds it is enabled
      @param first    the widget was just made
      @return None
      """
      kept = {(c.node["kind"], c.node["id"]): c for c in self.children}
      now = []
      within = enabled and node.get("enabled", True)
      for child in node["children"]:
         control = kept.pop((child["kind"], child["id"]), None)
         # A label that comes or goes needs another widget beside the field.
         if control is not None and (control.label is not None) != (isinstance(control, Field)
                                                                    and bool(child.get("label"))):
            control.drop()
            control = None
         made = control is None
         if control is None:
            control = CONTROLS[child["kind"]](child, self._report)
         control.update(child, within, made)
         now.append(control)
      for gone in kept.values():
         gone.drop()
      moved = [id(c) for c in now] != [id(c) for c in self.children]
      room = [c.grows() for c in now] != [c.grows() for c in self.children]
      self.children = now
      if first or moved or room:
         self.arrange()
      super().update(node, enabled, first)

   def arrange(self) -> None:
      """!Puts the children where they belong, in order.
      @return None
      """
      raise NotImplementedError

   def enable(self, on: bool) -> None:
      """!Nothing: the controls it holds are switched one by one (a disabled scroll area could not be scrolled).
      @param on  unused
      @return None
      """

   def grows(self) -> bool:
      """!Whether it takes the room others leave: when something in it does.
      @return bool
      """
      return self.node.get("grows", self.grows_by_default or any(c.grows() for c in self.children))

   def commit(self) -> None:
      """!Reports what is being typed in it.
      @return None
      """
      for c in list(self.children):
         c.commit()


def _clear(layout: QtWidgets.QLayout) -> None:
   """!Takes everything out of a layout; the widgets stay.
   @param layout  the layout
   @return None
   """
   while layout.count():
      layout.takeAt(0)


def _stack(grid: QtWidgets.QGridLayout, children: list[Control]) -> None:
   """!Puts controls below each other, the fields' labels in a column of their own.
   @param grid      the layout
   @param children  the controls
   @return None
   """
   for r in range(grid.rowCount()):
      grid.setRowStretch(r, 0)
   _clear(grid)
   grid.setColumnStretch(FIELD_COLUMN, 1)
   for r, c in enumerate(children):
      # An alignment keeps a widget at the width it needs; none lets it fill its place.
      where = QtCore.Qt.AlignmentFlag(0) if c.fills_width else QtCore.Qt.AlignmentFlag.AlignLeft
      if c.label is None:
         grid.addWidget(c.widget, r, LABEL_COLUMN, 1, GRID_COLUMNS, where)
      else:
         beside = QtCore.Qt.AlignmentFlag.AlignTop if c.grows() else QtCore.Qt.AlignmentFlag.AlignVCenter
         grid.addWidget(c.label, r, LABEL_COLUMN, beside)   # a tall field's label is at its first line
         grid.addWidget(c.widget, r, FIELD_COLUMN, where)
      grid.setRowStretch(r, 1 if c.grows() else 0)
   if not any(c.grows() for c in children):
      grid.setRowStretch(len(children), 1)   # the room left goes below them


class Column(Container):
   """!Controls below each other."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QWidget
      """
      w = QtWidgets.QWidget()
      ## Where the controls are.
      self.grid = QtWidgets.QGridLayout(w)
      self.grid.setContentsMargins(0, 0, 0, 0)
      return w

   def arrange(self) -> None:
      """!See Container.arrange().
      @return None
      """
      children = self.children   # a local name: Doxygen 1.12 misreads "self.x)"
      _stack(self.grid, children)


class Scroll(Container):
   """!Controls below each other, scrolled."""

   ## See Control.grows_by_default.
   grows_by_default = True

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QWidget
      """
      area = QtWidgets.QScrollArea()
      area.setWidgetResizable(True)
      area.setFrameShape(QtWidgets.QFrame.Shape.NoFrame)
      page = QtWidgets.QWidget()
      ## Where the controls are.
      self.grid = QtWidgets.QGridLayout(page)
      area.setWidget(page)
      return area

   def arrange(self) -> None:
      """!See Container.arrange().
      @return None
      """
      children = self.children   # a local name: Doxygen 1.12 misreads "self.x)"
      _stack(self.grid, children)


class Group(Column):
   """!Controls in a box with a title."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QGroupBox
      """
      w = QtWidgets.QGroupBox()
      ## Where the controls are.
      self.grid = QtWidgets.QGridLayout(w)
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setTitle(node["label"])


class Section(Column):
   """!Controls under a title that folds them away."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return CollapsibleSection
      """
      w = CollapsibleSection(node["label"], node["open"])
      ## Where the controls are.
      self.grid = QtWidgets.QGridLayout()
      w.content.addLayout(self.grid)
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill(); whether it is open stays as the user left it.
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.toggle.setText(node["label"])


class Row(Container):
   """!Controls beside each other."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QWidget
      """
      w = QtWidgets.QWidget()
      ## Where the controls are.
      self.line = QtWidgets.QHBoxLayout(w)
      self.line.setContentsMargins(0, 0, 0, 0)
      return w

   def arrange(self) -> None:
      """!See Container.arrange(); what the controls leave is on the right.
      @return None
      """
      children = self.children   # a local name: Doxygen 1.12 misreads "self.x)"
      _clear(self.line)
      for c in children:
         if c.label is not None:
            self.line.addWidget(c.label)
         self.line.addWidget(c.widget, 1 if c.grows() else 0)
      if not any(c.grows() for c in children):
         self.line.addStretch(1)


class Panes(Container):
   """!Panes the user can resize."""

   ## See Control.grows_by_default.
   grows_by_default = True

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QSplitter
      """
      w = QtWidgets.QSplitter(QtCore.Qt.Orientation.Horizontal)
      w.setChildrenCollapsible(False)
      return w

   def arrange(self) -> None:
      """!See Container.arrange(). (Inserting a widget the splitter has moves it.)
      @return None
      """
      children = self.children   # a local name: Doxygen 1.12 misreads "self.x)"
      for i, c in enumerate(children):
         self.widget.insertWidget(i, c.widget)


class Tabs(Container):
   """!Pages behind tabs."""

   ## See Control.grows_by_default.
   grows_by_default = True

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QTabWidget
      """
      return QtWidgets.QTabWidget()

   def arrange(self) -> None:
      """!See Container.arrange(); the page in front stays there.
      @return None
      """
      front = self.widget.currentWidget()
      while self.widget.count():
         self.widget.removeTab(0)
      for c in self.children:
         self.widget.addTab(c.widget, "")
      if front is not None and self.widget.indexOf(front) >= 0:
         self.widget.setCurrentWidget(front)

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      for i, title in enumerate(node["titles"]):
         self.widget.setTabText(i, title)


# -- texts and buttons -----------------------------------------------------------------------------------------------

class Text(Control):
   """!Text that wraps."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QLabel
      """
      w = QtWidgets.QLabel()
      w.setTextFormat(QtCore.Qt.TextFormat.PlainText)
      w.setTextInteractionFlags(QtCore.Qt.TextInteractionFlag.TextSelectableByMouse)
      w.setWordWrap(True)
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setText(node["label"])
      brush = _paint_tone(node.get("tone", "plain"))
      self.widget.setStyleSheet(f"color: {brush.color().name()};" if brush is not None else "")


class Heading(Text):
   """!A title."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QLabel
      """
      w = super().make(node)
      font = w.font()
      font.setBold(True)
      font.setPointSizeF(font.pointSizeF() * HEADING_SCALE)
      w.setFont(font)
      return w


class Button(Control):
   """!A button."""

   ## See Control.fills_width.
   fills_width = False

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QPushButton
      """
      w = QtWidgets.QPushButton()
      w.clicked.connect(lambda: self.say("press"))
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setText(node["label"])


class Menu(Control):
   """!A button that opens entries."""

   ## See Control.fills_width.
   fills_width = False

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QPushButton
      """
      w = QtWidgets.QPushButton()
      menu = QtWidgets.QMenu(w)
      menu.triggered.connect(lambda action: self.say("value", action.data()))
      w.setMenu(menu)
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setText(node["label"])
      if first or node["choices"] != self.node["choices"]:
         menu = self.widget.menu()
         menu.clear()
         for value, label in node["choices"]:
            menu.addAction(label).setData(value)


class Check(Control):
   """!A check box."""

   ## See Control.fills_width.
   fills_width = False

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QCheckBox
      """
      w = QtWidgets.QCheckBox()
      w.clicked.connect(lambda on: self.say("value", on))   # clicked, not toggled: only what the user did
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setText(node["label"])
      self.widget.setChecked(node["value"])


# -- fields ----------------------------------------------------------------------------------------------------------

class Choice(Field):
   """!One of some options."""

   ## See Control.fills_width.
   fills_width = False

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QComboBox
      """
      w = QtWidgets.QComboBox()
      w.activated.connect(lambda i: self._chosen(i))   # activated: only what the user did
      return w

   def _chosen(self, index: int) -> None:
      """!The user picked an option; picking the same one again is nothing new.
      @param index  the option
      @return None
      """
      value = self.widget.itemData(index)
      if value != self.node["value"]:
         self.say("value", value)

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      if first or node["choices"] != self.node["choices"]:
         self.widget.clear()
         for value, label in node["choices"]:
            self.widget.addItem(label, value)
      self.widget.setCurrentIndex([value for value, _label in node["choices"]].index(node["value"]))


class Number(Field):
   """!A whole number."""

   ## See Control.fills_width.
   fills_width = False

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QSpinBox
      """
      w = QtWidgets.QSpinBox()
      w.setKeyboardTracking(False)   # a typed number counts once it is complete
      w.valueChanged.connect(lambda value: self.say("value", value))
      return w

   def _typing(self) -> bool:
      """!Whether the field holds a number being typed.
      @return bool
      """
      w = self.widget
      return w.text() != w.prefix() + w.textFromValue(w.value()) + w.suffix()

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill(); a number being typed stays unless the value changed.
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      parts = ("value", "lowest", "highest", "unit")
      if not first and self._typing() and all(node[p] == self.node[p] for p in parts):
         return
      widget = self.widget   # a local name: Doxygen 1.12 misreads "self.x)"
      with QtCore.QSignalBlocker(widget):
         self.widget.setSuffix(node["unit"])
         self.widget.setRange(node["lowest"], node["highest"])
         self.widget.setValue(node["value"])

   def commit(self) -> None:
      """!See Control.commit().
      @return None
      """
      self.widget.interpretText()


class Slider(Field):
   """!A whole number set by dragging."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return a QSlider with its number beside it
      """
      w = QtWidgets.QWidget()
      ## The slider.
      self.slider = QtWidgets.QSlider(QtCore.Qt.Orientation.Horizontal)
      ## Its number.
      self.number = QtWidgets.QLabel()
      self.slider.valueChanged.connect(lambda value: self._moved(value))
      self.slider.sliderReleased.connect(lambda: self._moved(self.slider.value()))
      lay = QtWidgets.QHBoxLayout(w)
      lay.setContentsMargins(0, 0, 0, 0)
      lay.addWidget(self.slider, 1)
      lay.addWidget(self.number)
      return w

   def _moved(self, value: int) -> None:
      """!Shows the number; reports it unless the user is still dragging.
      @param value  the number
      @return None
      """
      self.number.setText(str(value))
      if not self.slider.isSliderDown() and value != self.node["value"]:
         self.say("value", value)

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill(); a slider being dragged stays with the mouse.
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      if self.slider.isSliderDown():
         return
      with QtCore.QSignalBlocker(self.slider):
         self.slider.setRange(node["lowest"], node["highest"])
         self.slider.setValue(node["value"])
      self.number.setText(str(node["value"]))


class TypedField(Field):
   """!A field with text, reported when the user is done with it."""

   def __init__(self, node: Node, report: Report) -> None:
      """!Makes the field.
      @param node    the control
      @param report  told what the user did
      """
      ## The text last shown or reported; the field holding another one means that the user is typing.
      self.settled = ""
      super().__init__(node, report)

   def text(self) -> str:
      """!The field's text.
      @return str
      """
      raise NotImplementedError

   def set_text(self, text: str) -> None:
      """!Replaces the field's text.
      @param text  the text
      @return None
      """
      raise NotImplementedError

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill(); text being typed stays unless the value changed.
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      typing = self.text() != self.settled
      if typing and not first and node["value"] == self.node["value"]:
         return
      if self.text() != node["value"]:   # setting the same text would move the cursor
         self.set_text(node["value"])
      self.settled = self.text()

   def commit(self) -> None:
      """!See Control.commit().
      @return None
      """
      if self.text() != self.settled:
         self.settled = self.text()
         self.say("value", self.settled)


class Line(TypedField):
   """!One line of text."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QLineEdit
      """
      w = QtWidgets.QLineEdit()
      w.editingFinished.connect(lambda: self.commit())
      return w

   def text(self) -> str:
      """!See TypedField.text().
      @return str
      """
      return self.widget.text()

   def set_text(self, text: str) -> None:
      """!See TypedField.set_text().
      @param text  the text
      @return None
      """
      self.widget.setText(text)

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setPlaceholderText(node["hint"])
      super().fill(node, first)


class TextArea(QtWidgets.QPlainTextEdit):
   """!Several lines of text that say when the user leaves them."""

   ## The keyboard went elsewhere.
   left = QtCore.Signal()

   def focusOutEvent(self, event: QtGui.QFocusEvent) -> None:  # noqa: N802
      """!Tells that the field was left.
      @param event  QFocusEvent
      @return None
      """
      super().focusOutEvent(event)
      self.left.emit()


class Lines(TypedField):
   """!Several lines of text."""

   ## See Control.grows_by_default.
   grows_by_default = True

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return TextArea
      """
      w = TextArea()
      w.left.connect(lambda: self.commit())
      if node["code"]:
         w.setFont(QtGui.QFontDatabase.systemFont(QtGui.QFontDatabase.SystemFont.FixedFont))
         w.setLineWrapMode(QtWidgets.QPlainTextEdit.LineWrapMode.NoWrap)
      return w

   def text(self) -> str:
      """!See TypedField.text().
      @return str
      """
      return self.widget.toPlainText()

   def set_text(self, text: str) -> None:
      """!See TypedField.set_text().
      @param text  the text
      @return None
      """
      self.widget.setPlainText(text)


class Color(Field):
   """!A color."""

   ## See Control.fills_width.
   fills_width = False

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QPushButton
      """
      w = QtWidgets.QPushButton()
      w.setIconSize(SWATCH_SIZE)
      w.clicked.connect(lambda: self._pick())
      return w

   def _pick(self) -> None:
      """!Asks for a color.
      @return None
      """
      chosen = QtWidgets.QColorDialog.getColor(QtGui.QColor(self.node["value"]), self.widget, self.node["label"])
      if chosen.isValid() and chosen.name() != self.node["value"].lower():
         self.say("value", chosen.name())

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      swatch = QtGui.QPixmap(SWATCH_SIZE)
      swatch.fill(QtGui.QColor(node["value"]))
      self.widget.setIcon(QtGui.QIcon(swatch))
      self.widget.setText(node["value"])


class Progress(Field):
   """!How much is done."""

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QProgressBar
      """
      w = QtWidgets.QProgressBar()
      w.setRange(0, PROGRESS_DONE)
      return w

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill().
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      self.widget.setValue(node["value"])


# -- tables ----------------------------------------------------------------------------------------------------------

class CellDelegate(QtWidgets.QStyledItemDelegate):
   """!Edits a table's cells: text with a field, a choice with its options, others not at all."""

   def __init__(self, table: Table) -> None:
      """!Serves a table.
      @param table  the Table
      """
      super().__init__(table.widget)
      ## The table.
      self.table = table
      ## The cell's editor while one is open, else None.
      self.editor = None
      self.closeEditor.connect(lambda editor, _hint: self._closed(editor))

   def createEditor(self, parent: QtWidgets.QWidget, option: QtWidgets.QStyleOptionViewItem,  # noqa: N802
                    index: QtCore.QModelIndex) -> QtWidgets.QWidget | None:
      """!Opens a cell's editor.
      @param parent  the table's viewport
      @param option  its style
      @param index   the cell
      @return the editor, or None for a cell that cannot be changed so
      """
      kind = self.table.cell_kind(index.column())
      if kind == "edit":
         self.editor = QtWidgets.QLineEdit(parent)
      elif kind == "choice":
         self.editor = QtWidgets.QComboBox(parent)
         for value, label in self.table.node["cells"][index.column()]["choices"]:
            self.editor.addItem(label, value)
         self.editor.activated.connect(lambda _i: self.close_editor())   # one pick and it is done
      else:
         return None
      return self.editor

   def setEditorData(self, editor: QtWidgets.QWidget, index: QtCore.QModelIndex) -> None:  # noqa: N802
      """!Shows the cell's text in its editor.
      @param editor  the editor
      @param index   the cell
      @return None
      """
      text = index.data(TEXT_ROLE)
      if isinstance(editor, QtWidgets.QComboBox):
         editor.setCurrentIndex(editor.findData(text))
      else:
         editor.setText(text)

   def setModelData(self, editor: QtWidgets.QWidget, model: QtCore.QAbstractItemModel,  # noqa: N802
                    index: QtCore.QModelIndex) -> None:
      """!Reports the new text; the cell shows it once the form has it.
      @param editor  the editor
      @param model   unused
      @param index   the cell
      @return None
      """
      text = editor.currentData() if isinstance(editor, QtWidgets.QComboBox) else editor.text()
      if text is not None and text != index.data(TEXT_ROLE):
         self.table.edited(index.siblingAtColumn(0).data(KEY_ROLE), index.column(), text)

   def _closed(self, editor: QtWidgets.QWidget) -> None:
      """!Forgets an editor that closed.
      @param editor  the editor
      @return None
      """
      if editor is self.editor:
         self.editor = None

   def close_editor(self) -> None:
      """!Takes over the open editor's text and closes it.
      @return None
      """
      editor = self.editor
      if editor is not None:
         self.editor = None   # closing makes it lose the keyboard, which would take its text over once more
         self.commitData.emit(editor)
         self.closeEditor.emit(editor)


class Table(Control):
   """!Lines with columns: a table, a list or a tree."""

   ## See Control.grows_by_default.
   grows_by_default = True

   def make(self, node: Node) -> QtWidgets.QWidget:
      """!See Control.make().
      @param node  the control
      @return QTreeWidget
      """
      w = QtWidgets.QTreeWidget()
      w.setMinimumHeight(TABLE_LEAST_HEIGHT)
      w.setAlternatingRowColors(True)
      w.setUniformRowHeights(True)
      w.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.DoubleClicked
                        | QtWidgets.QAbstractItemView.EditTrigger.EditKeyPressed
                        | QtWidgets.QAbstractItemView.EditTrigger.SelectedClicked)
      w.currentItemChanged.connect(lambda item, _before: self._chosen(item))
      w.itemDoubleClicked.connect(lambda item, column: self._activated(item, column))
      w.itemChanged.connect(lambda item, column: self._checked(item, column))
      return w

   def __init__(self, node: Node, report: Report) -> None:
      """!Makes the table.
      @param node    the control
      @param report  told what the user did
      """
      ## The rows' items, by key.
      self.items = {}
      super().__init__(node, report)
      ## Edits the cells.
      self.delegate = CellDelegate(self)
      self.widget.setItemDelegate(self.delegate)

   def cell_kind(self, column: int) -> str:
      """!How a column's cells are changed.
      @param column  the column
      @return one of native.CELL_KINDS
      """
      return self.node["cells"][column]["kind"]

   def _chosen(self, item: QtWidgets.QTreeWidgetItem | None) -> None:
      """!The user chose a row.
      @param item  its item, or None
      @return None
      """
      if item is not None:
         self.say("value", item.data(0, KEY_ROLE))

   def _activated(self, item: QtWidgets.QTreeWidgetItem, column: int) -> None:
      """!The user double-clicked a row; on a cell that can be changed, this changes it instead.
      @param item    its item
      @param column  the column
      @return None
      """
      if self.cell_kind(column) == "text":
         self.say("activate", item.data(0, KEY_ROLE))

   def _checked(self, item: QtWidgets.QTreeWidgetItem, column: int) -> None:
      """!The user clicked a cell's check box.
      @param item    the row's item
      @param column  the column
      @return None
      """
      if self.cell_kind(column) == "check":
         text = CHECK_TEXTS[item.checkState(column) == QtCore.Qt.CheckState.Checked]
         if text != item.data(column, TEXT_ROLE):
            self.edited(item.data(0, KEY_ROLE), column, text)

   def edited(self, key: str, column: int, text: str) -> None:
      """!Reports a changed cell.
      @param key     the row's key
      @param column  the column
      @param text    the new text
      @return None
      """
      self.say("edit", text, key, column)

   def _show_row(self, item: QtWidgets.QTreeWidgetItem, row: Node, cells: list[Node]) -> None:
      """!Fills a row's item.
      @param item   the item
      @param row    native.table_row()
      @param cells  native.cell() of each column
      @return None
      """
      brush = _paint_tone(row["tone"])
      item.setData(0, KEY_ROLE, row["key"])
      for column, (text, cell) in enumerate(zip(row["cells"], cells, strict=True)):
         shown = text
         if cell["kind"] == "check":
            shown = ""
            on = text == CHECK_TEXTS[True]
            item.setCheckState(column, QtCore.Qt.CheckState.Checked if on else QtCore.Qt.CheckState.Unchecked)
         elif cell["kind"] == "choice":
            shown = dict(cell["choices"]).get(text, text)
         item.setText(column, shown)
         item.setData(column, TEXT_ROLE, text)
         item.setToolTip(column, row["tip"])
         item.setData(column, QtCore.Qt.ItemDataRole.ForegroundRole, brush)

   def _build(self, node: Node) -> None:
      """!Makes the rows anew; what was open stays open.
      @param node  the control
      @return None
      """
      closed = {key for key, item in self.items.items() if item.childCount() and not item.isExpanded()}
      self.items.clear()
      self.widget.clear()
      self.widget.setColumnCount(len(node["columns"]))
      self.widget.setRootIsDecorated(any(r["depth"] for r in node["rows"]))
      flags = QtCore.Qt.ItemFlag.ItemIsSelectable | QtCore.Qt.ItemFlag.ItemIsEnabled | \
         QtCore.Qt.ItemFlag.ItemIsEditable | QtCore.Qt.ItemFlag.ItemIsUserCheckable
      above: list[QtWidgets.QTreeWidgetItem] = []   # the last item of each depth down to the row's
      for row in node["rows"]:
         item = QtWidgets.QTreeWidgetItem()
         item.setFlags(flags)
         del above[row["depth"]:]
         if above:
            above[-1].addChild(item)
         else:
            self.widget.addTopLevelItem(item)
         above.append(item)
         self.items[row["key"]] = item
         self._show_row(item, row, node["cells"])
      for key, item in self.items.items():
         item.setExpanded(key not in closed)
      for column in range(len(node["columns"]) - 1):   # the last one takes the rest
         self.widget.resizeColumnToContents(column)

   def fill(self, node: Node, first: bool) -> None:
      """!See Control.fill(): only the rows that changed are filled, unless rows came, went or moved.
      @param node   the control
      @param first  the widget was just made
      @return None
      """
      def shape(n: Node) -> tuple[Any, ...]:
         """!What needs the rows made anew.
         @param n  a table
         @return something to compare
         """
         return n["columns"], n["cells"], [(r["key"], r["depth"]) for r in n["rows"]]

      widget = self.widget   # a local name: Doxygen 1.12 misreads "self.x)"
      with QtCore.QSignalBlocker(widget):
         if first or node["columns"] != self.node["columns"]:
            self.widget.setHeaderLabels(node["columns"])
            self.widget.setHeaderHidden(not any(node["columns"]))
         if first or shape(node) != shape(self.node):
            place = self.widget.verticalScrollBar().value()
            chosen = self.widget.currentItem()
            key = node["value"] or (chosen.data(0, KEY_ROLE) if chosen is not None else "")
            self._build(node)
            self.widget.setCurrentItem(self.items.get(key))
            self.widget.verticalScrollBar().setValue(place)
         else:
            for row in node["rows"]:
               self._show_row(self.items[row["key"]], row, node["cells"])
            if node["value"]:
               self.widget.setCurrentItem(self.items.get(node["value"]))
      self.widget.viewport().update()   # the blocked signals would have asked for it

   def commit(self) -> None:
      """!See Control.commit().
      @return None
      """
      self.delegate.close_editor()


## The class drawing each kind of control (native.FIELDS).
CONTROLS: dict[str, type[Control]] = {
   "column": Column, "row": Row, "panes": Panes, "scroll": Scroll, "group": Group, "section": Section, "tabs": Tabs,
   "heading": Heading, "text": Text, "button": Button, "menu": Menu, "check": Check, "choice": Choice,
   "number": Number, "slider": Slider, "line": Line, "lines": Lines, "color": Color, "progress": Progress,
   "table": Table,
}


class FormView(QtWidgets.QWidget):
   """!A form on screen."""

   def __init__(self, report: Report) -> None:
      """!Starts empty.
      @param report  callable(Event), told what the user did
      """
      super().__init__()
      ## Told what the user did.
      self._report = report
      ## The form's outermost control, in a column of its own (the form's may change its kind), or None before the
      ## first form.
      self._outer = None
      layout = QtWidgets.QVBoxLayout(self)
      layout.setContentsMargins(0, 0, 0, 0)

   def show_form(self, form: Node) -> None:
      """!Shows a form, changing only what differs from the one shown.
      @param form  the outermost control (checked with native.check_form())
      @return None
      """
      outer: Node = {"kind": "column", "id": "form", "children": [form]}
      first = self._outer is None
      if self._outer is None:
         self._outer = Column(outer, self._report)
         self.layout().addWidget(self._outer.widget)
      self._outer.update(outer, True, first)

   def control(self, ident: str) -> Control | None:
      """!A control of the form (tests).
      @param ident  its id
      @return Control, or None
      """
      pending: list[Control] = list(self._outer.children) if self._outer is not None else []
      while pending:
         c = pending.pop()
         if c.node["id"] == ident:
            return c
         if isinstance(c, Container):
            pending += c.children
      return None

   def commit(self) -> None:
      """!Reports what is being typed.
      @return None
      """
      if self._outer is not None:
         self._outer.commit()
