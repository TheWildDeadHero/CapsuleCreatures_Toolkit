"""!The Studio's build controls, their Build menu and the Build log (core.game_build).

Two lists say what is built, and one button starts it:

  - The **build type**: Build makes the debug preset; Release build makes the release preset; Build and test makes the
    debug preset and starts the result: the executable, the ROM in mGBA (No$GBA when mGBA is not found), the disc
    image in Flycast.
  - The **target**: one of those the packages describe (core.targets), this computer first. A release build can also
    be made for all of them at once.
  - **Start** (Ctrl+B) builds that. **Stop** (Shift+F5) stops the build, or the game it started.

The Build menu has the same choices, Build and test at once (F5), and Choose emulator..., which names a program instead
of looking for one.

A build first saves every page with unsaved changes (a page that fails to save stops the build). The steps are the
same as ./build PRESET --game FOLDER and `capsule-studio build`; their output goes to the Build log at the bottom
of the window, which opens with the build. A target the game brings along ("target_packages") is listed too; the
first build with one asks. The choices are remembered per game; the emulators for every game.
"""
from __future__ import annotations

import hashlib
import sys
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from PySide6 import QtCore, QtGui, QtWidgets

from ..core import game_build
from .widgets import ask, headless, report_failure

## Settings file of the Studio (as widgets.remember_file()).
SETTINGS = ("CapsuleCreatures", "capsule-studio")
## Settings key prefix of a game's choices (followed by the game folder's hash and the choice's name).
CHOICE_KEY = "build/game/"
## Settings key prefix of the emulator chosen for a target (followed by its id).
EMULATOR_KEY = "build/emulator/"
## Settings key prefix of a game's own target package that may be used (followed by the hash of its folder).
PACKAGE_KEY = "build/package/"
## Title of the question about such a package.
OWN_PACKAGE = "Target of this game"
## The target choice that builds every target (release builds only).
ALL_TARGETS = "all"
## Title of that choice.
ALL_TITLE = "All targets"
## Title of the toolbar and of the Build menu.
BUILD = "Build"
## Title of the button that starts the chosen build.
START = "Start"


@dataclass(frozen=True)
class BuildType:
   """!One entry of the build type list."""

   ## Its name in the settings.
   type_id: str
   ## Shown in the list and in messages.
   title: str
   ## What it does, as a hint.
   tip: str
   ## Whether it makes the debug preset, and not the release preset.
   debug: bool
   ## Whether it starts the result.
   run: bool
   ## Whether it can be made for all targets at once.
   all_targets: bool


## Build: the debug preset, not started.
BUILD_ONLY = BuildType("build", "Build", "Build the debug preset", True, False, False)
## Release build: the release preset, for one target or all.
RELEASE_BUILD = BuildType("release", "Release build", "Build the release preset", False, False, True)
## Build and test: the debug preset, then the game.
BUILD_AND_TEST = BuildType("test", "Build and test", "Build the debug preset and start it", True, True, False)
## The build types in the order the list shows them; the first is the default.
BUILD_TYPES = (BUILD_ONLY, RELEASE_BUILD, BUILD_AND_TEST)
## The names of a game's remembered choices.
TYPE_CHOICE, TARGET_CHOICE = "build_type", "build"

## Title of the Build log.
LOG_TITLE = "Build log"
## Lines the Build log keeps (older ones are dropped).
LOG_LINES = 20000
## Height the Build log opens with, pixels (drag its edge to change it).
LOG_HEIGHT = 220
## Space around the Build log's row of buttons, pixels.
LOG_MARGIN = 4
## Start's shortcut.
BUILD_KEY = "Ctrl+B"
## Build and test's shortcut.
TEST_KEY = "F5"
## Stop's shortcut.
STOP_KEY = "Shift+F5"
## The methods a page saves everything with, tried in order (World/Scripts/Battle, Assets, Project/Audio).
SAVE_METHODS = ("save_all", "save_file", "save")
## Names of Windows programs in the Choose emulator... dialog.
WINDOWS_PROGRAMS = ("*.exe", "*.EXE")
## Windows programs, which run in Wine off Windows (No$GBA).
WINDOWS_PROGRAM = ".exe"


def _emulator_filter() -> str:
   """!The program files the Choose emulator... dialog shows: those the target packages name.
   @return the dialog's filter
   """
   emulators = [e for t in game_build.targets() for e in t.package.emulators]
   named = [f"{program}*" for e in emulators for program in e.get("programs", [])]
   return f"Programs ({' '.join([*WINDOWS_PROGRAMS, *named])});;All files (*)"


def _settings() -> QtCore.QSettings:
   """!The Studio's settings.
   @return QSettings
   """
   return QtCore.QSettings(*SETTINGS)


def emulator_command(path: str) -> list[str]:
   """!The command of an emulator program the user chose: a Windows program runs in Wine off Windows.
   @param path  the program
   @return the command
   """
   if sys.platform != "win32" and path.lower().endswith(WINDOWS_PROGRAM):
      return ["wine", path]
   return [path]


class BuildLog(QtWidgets.QDockWidget):
   """!The Build log: every step's command and output, with Stop and Clear."""

   def __init__(self, stop: Callable[[], None], parent: QtWidgets.QWidget | None = None) -> None:
      """!Creates the log.
      @param stop    called by its Stop button
      @param parent  the Studio window
      """
      super().__init__(LOG_TITLE, parent)
      self.setObjectName("build_log")
      ## The log's text.
      self.text = QtWidgets.QPlainTextEdit()
      self.text.setReadOnly(True)
      self.text.setMaximumBlockCount(LOG_LINES)
      self.text.setLineWrapMode(QtWidgets.QPlainTextEdit.LineWrapMode.NoWrap)
      self.text.setFont(QtGui.QFontDatabase.systemFont(QtGui.QFontDatabase.SystemFont.FixedFont))
      ## What runs now.
      self.state = QtWidgets.QLabel("Nothing has been built yet")
      ## Stops the build or the game.
      self.stop_button = QtWidgets.QPushButton("Stop")
      self.stop_button.setEnabled(False)
      self.stop_button.clicked.connect(lambda _c=False: stop())
      clear = QtWidgets.QPushButton("Clear")
      clear.clicked.connect(lambda _c=False: self.text.clear())
      row = QtWidgets.QHBoxLayout()
      row.addWidget(self.state, 1)
      row.addWidget(self.stop_button)
      row.addWidget(clear)
      box = QtWidgets.QWidget()
      layout = QtWidgets.QVBoxLayout(box)
      layout.setContentsMargins(0, 0, 0, 0)
      row.setContentsMargins(LOG_MARGIN, LOG_MARGIN, LOG_MARGIN, 0)
      layout.addLayout(row)
      layout.addWidget(self.text)
      self.setWidget(box)

   def add(self, line: str) -> None:
      """!Adds a line (the view follows the end only while it is scrolled to the end).
      @param line  the line
      @return None
      """
      self.text.appendPlainText(line)

   def lines(self) -> list[str]:
      """!The log's lines (tests).
      @return lines
      """
      return self.text.toPlainText().splitlines()


class BuildBar(QtCore.QObject):
   """!The Build toolbar, the Build menu and the Build log of a Studio window, and the build that runs."""

   ## Emitted when a build (and its run, if any) has finished: True when every step succeeded.
   finished = QtCore.Signal(bool)

   def __init__(self, window: QtWidgets.QMainWindow, project_path: Callable[[], Path | None],
                save_pages: Callable[[], bool]) -> None:
      """!Adds the toolbar, the menu and the log to the window.
      @param window        the Studio window
      @param project_path  gives the open game's reference/project.json, or None
      @param save_pages    saves every page with unsaved changes; False when one could not be saved
      """
      super().__init__(window)
      ## The Studio window.
      self._window = window
      ## Gives the open game's reference/project.json, or None.
      self._project_path = project_path
      ## Saves every page with unsaved changes.
      self._save_pages = save_pages
      targets = game_build.targets()
      ## Every target this computer builds.
      self.targets = targets
      ## The build type chosen.
      self.build_type = BUILD_TYPES[0]
      ## The target picked last (a target id or ALL_TARGETS); target_choice() is what the build type makes of it.
      self._picked_target = targets[0].target_id   # this computer's own target
      ## Plans still to run.
      self._plans = []
      ## The steps still to run of the plan running.
      self._steps = []
      ## The plan running, or None.
      self._plan = None
      ## Targets that failed in this build (for the summary).
      self._failed = []
      ## The program running now, or None.
      self.process = None
      ## True while the game (the run step) is what runs.
      self.running_game = False
      ## Unfinished output line of the program running.
      self._partial = ""
      ## The Build log.
      self.log = BuildLog(lambda: self.stop(), window)
      window.addDockWidget(QtCore.Qt.DockWidgetArea.BottomDockWidgetArea, self.log)
      self.log.hide()
      ## Whether the log has been given its first height.
      self._log_sized = False
      self._build_actions()

   # -- toolbar and menus -------------------------------------------------------------------------------------------

   def _build_actions(self) -> None:
      """!The two lists, Start and Stop, and the Build menu holding the same choices.
      @return None
      """
      w = self._window
      ## Starts the chosen build.
      self.build_action = QtGui.QAction(START, w)
      self.build_action.setShortcut(QtGui.QKeySequence(BUILD_KEY))
      self.build_action.triggered.connect(lambda _c=False: self.build())
      ## Chooses Build and test, and starts it.
      self.test_action = QtGui.QAction(BUILD_AND_TEST.title, w)
      self.test_action.setShortcut(QtGui.QKeySequence(TEST_KEY))
      self.test_action.triggered.connect(lambda _c=False: self.build_and_test())
      ## Stop.
      self.stop_action = QtGui.QAction("Stop", w)
      self.stop_action.setShortcut(QtGui.QKeySequence(STOP_KEY))
      self.stop_action.setToolTip(f"Stop the build, or the game it started ({STOP_KEY})")
      self.stop_action.setEnabled(False)
      self.stop_action.triggered.connect(lambda _c=False: self.stop())
      ## Show build log.
      self.log_action = self.log.toggleViewAction()
      self.log_action.setText("Show build &log")

      ## The build type list.
      self.type_list = self._list("Build type", lambda choice: self.choose_type(choice))
      for t in BUILD_TYPES:
         self.type_list.addItem(t.title, t.type_id)
         self.type_list.setItemData(self.type_list.count() - 1, t.tip, QtCore.Qt.ItemDataRole.ToolTipRole)
      ## The target list.
      self.target_list = self._list("Target", lambda choice: self.choose_target(choice))

      ## The Build toolbar.
      self.toolbar = QtWidgets.QToolBar(BUILD, w)
      self.toolbar.setObjectName("build_toolbar")
      self.toolbar.setMovable(False)
      self.toolbar.addWidget(self.type_list)
      self.toolbar.addWidget(self.target_list)
      self.toolbar.addAction(self.build_action)
      self.toolbar.addAction(self.stop_action)
      w.addToolBar(QtCore.Qt.ToolBarArea.TopToolBarArea, self.toolbar)

      ## The Build menu's build types.
      self.type_menu = QtWidgets.QMenu("Build t&ype", w)
      group = QtGui.QActionGroup(self.type_menu)
      ## Build type's name -> its action in the Build menu.
      self.type_choices = {t.type_id: self._choice(self.type_menu, group, t.title, t.type_id, self.choose_type)
                           for t in BUILD_TYPES}
      ## The Build menu's targets.
      self.target_menu = QtWidgets.QMenu("&Target", w)
      ## Target id (or ALL_TARGETS) -> its action in the Build menu.
      self.target_choices: dict[str, QtGui.QAction] = {}
      ## The Build menu's emulators.
      self.emulator_menu = QtWidgets.QMenu("&Emulators", w)
      ## Target id -> Choose emulator... action.
      self.emulator_actions: dict[str, QtGui.QAction] = {}
      ## The window's Build menu (the menu bar's; the Studio places it).
      self.menu = QtWidgets.QMenu("&Build", w)
      self.menu.addAction(self.build_action)
      self.menu.addAction(self.test_action)
      self.menu.addAction(self.stop_action)
      self.menu.addSeparator()
      self.menu.addMenu(self.type_menu)
      self.menu.addMenu(self.target_menu)
      self.menu.addMenu(self.emulator_menu)
      self.menu.addSeparator()
      self.menu.addAction(self.log_action)
      self._fill_targets()
      self.game_changed()

   def _list(self, name: str, chosen: Callable[[str], None]) -> QtWidgets.QComboBox:
      """!A drop-down list of the toolbar.
      @param name    what it chooses, for screen readers
      @param chosen  called with the data of the entry the user picks
      @return the list
      """
      box = QtWidgets.QComboBox()
      box.setAccessibleName(name)
      box.setSizeAdjustPolicy(QtWidgets.QComboBox.SizeAdjustPolicy.AdjustToContents)
      box.activated.connect(lambda _index: chosen(box.currentData()))   # not when the program changes it
      return box

   def _fill_targets(self) -> None:
      """!Lists the targets and their emulators in the Build menu (again when a game with targets of its own opens or
      closes).
      @return None
      """
      for menu in (self.target_menu, self.emulator_menu):
         for action in menu.actions():
            menu.removeAction(action)
            action.deleteLater()
      group = QtGui.QActionGroup(self.target_menu)
      titles = [(t.target_id, t.title) for t in self.targets] + [(ALL_TARGETS, ALL_TITLE)]
      self.target_choices.clear()
      for i, title in titles:
         self.target_choices[i] = self._choice(self.target_menu, group, title, i, self.choose_target)
      self.emulator_actions.clear()
      for t in self.targets:
         if t.native:
            continue
         a = QtGui.QAction(f"Choose {t.title} emulator...", self.emulator_menu)
         a.triggered.connect(lambda _c=False, target_id=t.target_id: self.choose_emulator(target_id))
         self.emulator_menu.addAction(a)
         self.emulator_actions[t.target_id] = a

   def _targets_of_game(self) -> list[game_build.BuildTarget]:
      """!The targets for the open game. A package of the game that does not fit is reported in the Build log, and the
      built-in targets stay.
      @return targets
      """
      path = self._project_path()
      try:
         return game_build.targets(game_build.game_folder(path) if path is not None else None)
      except ValueError as e:
         self.log.add(f"error: {e}")
         return game_build.targets()

   def _choice(self, menu: QtWidgets.QMenu, group: QtGui.QActionGroup, title: str, choice: str,
               chosen: Callable[[str], None]) -> QtGui.QAction:
      """!One exclusive choice of a menu.
      @param menu    the menu
      @param group   its exclusive group
      @param title   shown
      @param choice  what it chooses
      @param chosen  called with that
      @return the action
      """
      a = QtGui.QAction(title, menu)
      a.setCheckable(True)
      a.setData(choice)
      group.addAction(a)
      a.triggered.connect(lambda _c=False: chosen(choice))
      menu.addAction(a)
      return a

   # -- choices -----------------------------------------------------------------------------------------------------

   def _game_key(self, name: str) -> str | None:
      """!The settings key of one of the open game's choices.
      @param name  the choice's name
      @return the key, or None with no game open
      """
      path = self._project_path()
      if path is None:
         return None
      digest = hashlib.sha1(str(Path(path).resolve()).encode("utf-8")).hexdigest()
      return f"{CHOICE_KEY}{digest}/{name}"

   def _remember(self, name: str, value: str) -> None:
      """!Remembers one of the open game's choices.
      @param name   the choice's name
      @param value  its value
      @return None
      """
      key = self._game_key(name)
      if key is not None:
         _settings().setValue(key, value)

   def _recall(self, name: str, default: str) -> str:
      """!One of the open game's remembered choices.
      @param name     the choice's name
      @param default  when none is remembered
      @return the value
      """
      key = self._game_key(name)
      value = _settings().value(key, default) if key is not None else default
      return value if isinstance(value, str) else default

   def target_choice(self) -> str:
      """!The target that is built: the one picked last, or this computer when the game has no such target or the
      build type cannot build all of them.
      @return a target id, or ALL_TARGETS
      """
      picked = self._picked_target
      if picked == ALL_TARGETS and self.build_type.all_targets:
         return picked
      ids = [t.target_id for t in self.targets]
      return picked if picked in ids else ids[0]

   def choose_type(self, choice: str) -> None:
      """!Picks the build type.
      @param choice  a BuildType's type_id (another is ignored)
      @return None
      """
      found = next((t for t in BUILD_TYPES if t.type_id == choice), None)
      if found is not None:
         self.build_type = found
         self._remember(TYPE_CHOICE, choice)
      self._sync_choices()

   def choose_target(self, choice: str) -> None:
      """!Picks what is built.
      @param choice  a target id, or ALL_TARGETS for a release build (another is ignored)
      @return None
      """
      if choice in {t.target_id for t in self.targets} or (choice == ALL_TARGETS and self.build_type.all_targets):
         self._picked_target = choice
         self._remember(TARGET_CHOICE, choice)
      self._sync_choices()

   def _sync_choices(self) -> None:
      """!Shows the choices in the lists and the menu, and names them in the tooltips.
      @return None
      """
      kind, choice = self.build_type, self.target_choice()
      offered = [(t.target_id, t.title) for t in self.targets]
      if kind.all_targets:
         offered.append((ALL_TARGETS, ALL_TITLE))
      self.type_list.setCurrentIndex(self.type_list.findData(kind.type_id))
      self.target_list.clear()
      for target_id, title in offered:
         self.target_list.addItem(title, target_id)
      self.target_list.setCurrentIndex(self.target_list.findData(choice))
      self.type_choices[kind.type_id].setChecked(True)
      self.target_choices[choice].setChecked(True)
      self.target_choices[ALL_TARGETS].setVisible(kind.all_targets)
      self.type_list.setToolTip(kind.tip)
      self.target_list.setToolTip("What the game is built for")
      self.build_action.setToolTip(f"{kind.tip} for {dict(offered)[choice]} ({BUILD_KEY})")

   def game_changed(self) -> None:
      """!Takes up the open game's remembered choices (the Studio calls it when a game opens).
      @return None
      """
      found = self._targets_of_game()
      if [t.package for t in found] != [t.package for t in self.targets]:
         self.targets = found
         self._fill_targets()
      kind = self._recall(TYPE_CHOICE, BUILD_TYPES[0].type_id)
      self.build_type = next((t for t in BUILD_TYPES if t.type_id == kind), BUILD_TYPES[0])
      self._picked_target = self._recall(TARGET_CHOICE, found[0].target_id)
      self._sync_choices()
      self._sync_enabled()

   def _sync_enabled(self) -> None:
      """!Build buttons need a game and nothing building; Stop needs something running.
      @return None
      """
      has_game = self._project_path() is not None
      building = self.process is not None and not self.running_game
      self.build_action.setEnabled(has_game and not building)
      self.test_action.setEnabled(has_game and not building)
      self.stop_action.setEnabled(self.process is not None)
      self.log.stop_button.setEnabled(self.process is not None)

   # -- emulators ---------------------------------------------------------------------------------------------------

   def emulator(self, target_id: str) -> list[str] | None:
      """!The emulator chosen for a target.
      @param target_id  the target
      @return its command, or None to look for one
      """
      value = _settings().value(EMULATOR_KEY + target_id, "")
      return emulator_command(value) if isinstance(value, str) and value else None

   def set_emulator(self, target_id: str, path: str | None) -> None:
      """!Names the emulator for a target.
      @param target_id  the target
      @param path  the program, or None to look for one again
      @return None
      """
      if path:
         _settings().setValue(EMULATOR_KEY + target_id, path)
      else:
         _settings().remove(EMULATOR_KEY + target_id)

   def choose_emulator(self, target_id: str) -> None:
      """!Asks for the emulator of a target (Cancel keeps it; Look for one clears it).
      @param target_id  the target
      @return None
      """
      chosen = self.emulator(target_id)
      box = QtWidgets.QMessageBox(self._window)
      box.setWindowTitle("Choose emulator")
      box.setText("Emulator in use: " + (chosen[-1] if chosen else "the first one found on this computer"))
      pick = box.addButton("Choose program...", QtWidgets.QMessageBox.ButtonRole.AcceptRole)
      find = box.addButton("Look for one", QtWidgets.QMessageBox.ButtonRole.ResetRole)
      box.addButton(QtWidgets.QMessageBox.StandardButton.Cancel)
      box.exec()
      if box.clickedButton() is find:
         self.set_emulator(target_id, None)
      elif box.clickedButton() is pick:
         path, _ = QtWidgets.QFileDialog.getOpenFileName(self._window, "Choose emulator",
                                                         str(Path(chosen[-1]).parent) if chosen else "",
                                                         _emulator_filter())
         if path:
            self.set_emulator(target_id, path)

   # -- building ----------------------------------------------------------------------------------------------------

   def build(self) -> bool:
      """!Starts the chosen build type for the chosen target: saves every page, plans the builds and starts the first.
      @return True when the build started
      """
      kind, choice = self.build_type, self.target_choice()
      ids = None if choice == ALL_TARGETS else [choice]
      path = self._project_path()
      title = kind.title
      if path is None:
         report_failure(self._window, title, "Open a game first.")
         return False
      if self.process is not None:
         if not self.running_game:
            return False   # a build is running (the buttons are off)
         self.stop()   # the game it started: the new build replaces its files
      if not self._save_pages():
         report_failure(self._window, title, "A page could not be saved, so nothing was built.")
         return False
      try:
         if not self._own_packages_allowed(path, ids):
            return False
         builds = game_build.plans(path, ids, kind.debug, kind.run)
      except (ValueError, KeyError) as e:
         report_failure(self._window, title, str(e))
         return False
      if kind.run:   # an emulator chosen in the Build menu comes before the ones found
         for b in builds:
            command = None if b.target.native else self.emulator(b.target.target_id)
            if command is not None:
               game_build.set_starter(b, game_build.starter(b.target, command))
      self.show_log()
      self.log.add(f"==== {title}: {builds[0].name} for " + ", ".join(b.target.title for b in builds))
      if all(b.problems for b in builds):
         missing = [f"{b.target.title}: {p}" for b in builds for p in b.problems]
         for b in builds:
            for p in b.problems:
               self.log.add(f"error: {b.target.title}: missing {p}")
         report_failure(self._window, title, "This computer is missing what the build needs:\n\n"
                        + "\n".join(missing))
         self.log.state.setText("Not built: something is missing")
         return False
      self._plans = builds
      self._failed = []
      self._next_plan()
      return True

   def build_and_test(self) -> bool:
      """!Chooses Build and test, and starts it.
      @return True when the build started
      """
      self.choose_type(BUILD_AND_TEST.type_id)
      return self.build()

   def _own_packages_allowed(self, path: Path, ids: list[str] | None) -> bool:
      """!Asks before the first build with a package the game brings along; the answer Yes is remembered for the
      package's folder.
      @param path  the game's project manifest
      @param ids   the targets to build, or None for all
      @return True when every package may be used
      @throws ValueError when one of the game's own packages does not fit
      """
      settings = _settings()
      for t in game_build.own_targets(path, ids):
         folder = str(t.package.folder)
         key = PACKAGE_KEY + hashlib.sha1(folder.encode("utf-8")).hexdigest()
         if settings.value(key, "") == folder:
            continue
         yes, no = QtWidgets.QMessageBox.StandardButton.Yes, QtWidgets.QMessageBox.StandardButton.No
         if ask(self._window, OWN_PACKAGE, f"{t.title} is a target this game brings along:\n\n{folder}\n\nBuilding and "
                "starting the game with it runs the programs it names. Use it only when you trust where the game comes "
                "from. Use it?", yes | no, no, no) != yes:
            return False
         settings.setValue(key, folder)
      return True

   def _next_plan(self) -> None:
      """!Starts the next target's build, or finishes.
      @return None
      """
      while self._plans:
         self._plan = self._plans.pop(0)
         if self._plan.problems:
            for p in self._plan.problems:
               self.log.add(f"error: {self._plan.target.title}: missing {p}")
            self._failed.append(self._plan.target.title)
            continue
         self._steps = list(self._plan.steps)
         self._next_step()
         return
      self._plan = None
      self._finish()

   def _next_step(self) -> None:
      """!Starts the plan's next step; after the last, the game (Build and test) or the next plan.
      @return None
      """
      plan = self._plan
      assert plan is not None
      if not self._steps:
         output = plan.output()
         self.log.add(f"built {plan.name} for {plan.target.title}: {output if output is not None else plan.out}")
         if plan.run is not None or plan.run_problem:
            self._start_game(plan, output)
            return
         self._next_plan()
         return
      self._launch(self._steps.pop(0), False)

   def _start_game(self, plan: game_build.BuildPlan, output: Path | None) -> None:
      """!Starts the built game (Build and test).
      @param plan    the plan just built
      @param output  what it made, or None
      @return None
      """
      problem = plan.run_problem
      if not problem and output is None:
         problem = f"the build made no {game_build.TARGET_PREFIX}{plan.name}{plan.target.suffixes[0]} to start"
      if problem:
         self.log.add(f"error: {problem}")
         self._failed.append(plan.target.title)
         hint = "" if plan.target.native else \
            f"\n\nThe Build menu has Choose {plan.target.title} emulator... under Emulators."
         report_failure(self._window, BUILD_AND_TEST.title, f"Built, but not started: {problem}.{hint}")
         self._next_plan()
         return
      assert plan.starter is not None
      self._launch(game_build.run_step(plan.target, plan.out, plan.name, plan.starter), True)

   def _launch(self, step: game_build.Step, game: bool) -> None:
      """!Runs one step's program.
      @param step  the step
      @param game  True for the game (Build and test's last step)
      @return None
      """
      self.log.add(f"== {step.title}")
      self.log.add(f"$ {step.shown()}")
      self.log.state.setText(step.title + "...")
      p = QtCore.QProcess(self)
      p.setProcessChannelMode(QtCore.QProcess.ProcessChannelMode.MergedChannels)
      p.setWorkingDirectory(str(step.cwd))
      env = QtCore.QProcessEnvironment.systemEnvironment()
      for k, v in step.env.items():
         env.insert(k, v)
      p.setProcessEnvironment(env)
      p.readyReadStandardOutput.connect(lambda proc=p: self._read(proc))
      p.finished.connect(lambda code, status, proc=p, s=step: self._step_done(proc, s, code, status))
      p.errorOccurred.connect(lambda error, proc=p, s=step: self._step_error(proc, s, error))
      self.process = p
      self.running_game = game
      self._partial = ""
      self._sync_enabled()
      p.start(step.program(), step.argv[1:])

   def _read(self, proc: QtCore.QProcess) -> None:
      """!Adds the program's output to the log, line by line.
      @param proc  the program
      @return None
      """
      text = self._partial + bytes(proc.readAllStandardOutput().data()).decode("utf-8", "replace")
      lines = text.replace("\r\n", "\n").split("\n")
      self._partial = lines.pop()
      for line in lines:
         self.log.add(line)

   def _flush(self, proc: QtCore.QProcess) -> None:
      """!Adds what is left of the program's output.
      @param proc  the program
      @return None
      """
      self._read(proc)
      if self._partial:
         self.log.add(self._partial)
         self._partial = ""

   def _step_done(self, proc: QtCore.QProcess, step: game_build.Step, code: int,
                  status: QtCore.QProcess.ExitStatus) -> None:
      """!A step's program ended: the next step, or the build stops.
      @param proc    the program
      @param step    its step
      @param code    exit code
      @param status  normal exit or crash
      @return None
      """
      if proc is not self.process:
         return   # stopped already
      self._flush(proc)
      self.process = None
      game = self.running_game
      self.running_game = False
      proc.deleteLater()
      ok = status == QtCore.QProcess.ExitStatus.NormalExit and code == 0
      if game:
         self.log.add(f"the game ended (exit status {code})" if status == QtCore.QProcess.ExitStatus.NormalExit
                      else "the game crashed")
         self._next_plan()
         return
      if not ok:
         self._fail(step, f"exit status {code}" if status == QtCore.QProcess.ExitStatus.NormalExit else "crashed")
         return
      self._next_step()

   def _step_error(self, proc: QtCore.QProcess, step: game_build.Step, error: QtCore.QProcess.ProcessError) -> None:
      """!A step's program could not start.
      @param proc   the program
      @param step   its step
      @param error  what went wrong
      @return None
      """
      if proc is not self.process or error != QtCore.QProcess.ProcessError.FailedToStart:
         return   # other errors end in finished()
      self.process = None
      self.running_game = False
      proc.deleteLater()
      self._fail(step, f"cannot start {step.argv[0]}")

   def _fail(self, step: game_build.Step, why: str) -> None:
      """!A step failed: this target stops; the others go on.
      @param step  the step
      @param why   what happened
      @return None
      """
      plan = self._plan
      self.log.add(f"error: {step.title.lower()} failed ({why})")
      if plan is not None:
         self._failed.append(plan.target.title)
      self._steps = []
      self._next_plan()

   def _finish(self) -> None:
      """!Every plan has run: says how it went.
      @return None
      """
      ok = not self._failed
      text = "Done" if ok else "Failed: " + ", ".join(self._failed)
      self.log.add(f"==== {text}")
      self.log.state.setText(text)
      self._sync_enabled()
      show = getattr(self._window, "show_status", None)
      if callable(show):
         show(f"{BUILD}: {text.lower() if ok else text}")
      if not ok and not headless():
         self.show_log()
      self.finished.emit(ok)

   def stop(self) -> None:
      """!Stops what runs: the build (no further steps or targets), or the game.
      @return None
      """
      proc = self.process
      if proc is None:
         return
      game = self.running_game
      self.process = None
      self.running_game = False
      self._plans = []
      self._steps = []
      proc.kill()
      proc.waitForFinished()
      self._flush(proc)
      proc.deleteLater()
      self.log.add("stopped the game" if game else "stopped the build")
      if not game:
         plan = self._plan
         self._failed.append(plan.target.title if plan is not None else BUILD)
      self._plan = None
      self._finish()

   def show_log(self) -> None:
      """!Shows the Build log (LOG_HEIGHT high the first time).
      @return None
      """
      first = not self._log_sized
      self.log.show()
      if first:
         self._window.resizeDocks([self.log], [LOG_HEIGHT], QtCore.Qt.Orientation.Vertical)
         self._log_sized = True

   def busy(self) -> bool:
      """!Whether a build or the game it started runs.
      @return True while something runs
      """
      return self.process is not None
