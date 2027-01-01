#!/usr/bin/env python3
"""!Tests of qt_test_case.py: a test's windows are deleted when it ends, whatever its outcome, and windows from
before it are left alone; and every test class that uses Qt derives from QtTestCase. The window tests are skipped
when PySide6 is missing; they use Qt's offscreen platform.
"""
from __future__ import annotations

import ast
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from qt_test_case import QtTestCase, delete_windows, open_windows  # noqa: E402

## The tests folder.
TESTS = Path(__file__).resolve().parent
## The base a test class that uses Qt must not have.
PLAIN_BASE = "unittest.TestCase"
## The name such a class uses.
QT_NAME = "QtWidgets"


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class WindowsAreDeletedTests(QtTestCase):
   """!What QtTestCase.run() leaves behind."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def run_inner(self, fail: bool) -> tuple[unittest.TestResult, list[str]]:
      """!Runs a test that opens a window with a combo box and a dialog, closes the window and forgets both.
      @param fail  True to make the test fail after that
      @return (its result, what was deleted: "window", "combo", "dialog", in the order it happened)
      """
      deleted: list[str] = []
      cleaned: list[bool] = []

      class Inner(QtTestCase):
         """!The test run (defined here so that unittest does not collect it)."""

         def open_and_forget(self) -> None:
            """!Opens the windows.
            @return None
            """
            window = QtWidgets.QMainWindow()
            combo = QtWidgets.QComboBox()
            combo.addItem("one")
            combo.view()   # makes its popup, a top-level widget with a parent
            window.setCentralWidget(combo)
            # The window's own signal holds it, as the editors' lambdas do.
            window.windowTitleChanged.connect(lambda _title: window.update())
            dialog = QtWidgets.QDialog(window)
            for name, widget in (("window", window), ("combo", combo), ("dialog", dialog)):
               widget.destroyed.connect(lambda _object=None, what=name: deleted.append(what))
            # The cleanups come before the deletion: they may still use the window.
            self.addCleanup(lambda: cleaned.append(window.isVisible() or not deleted))
            window.show()
            window.close()
            if fail:
               self.fail("as asked")

      result = unittest.TestResult()
      Inner("open_and_forget").run(result)
      self.assertEqual(cleaned, [True])
      return result, deleted

   def test_after_a_pass_and_a_failure(self) -> None:
      """!Window, contents and dialog are gone after the test, passed or failed; an older window stays.
      @return None
      """
      older = QtWidgets.QWidget()
      before = open_windows()
      self.assertIn(older, before)
      for fail in (False, True):
         result, deleted = self.run_inner(fail)
         self.assertEqual((result.testsRun, len(result.failures), result.errors), (1, int(fail), []))
         self.assertEqual(sorted(deleted), ["combo", "dialog", "window"])
         self.assertEqual(open_windows(), before)
      delete_windows(before - {older})   # as a class does with the window its setUpClass() opened
      self.assertNotIn(older, open_windows())

   def test_completer_list(self) -> None:
      """!A completer's list is left to its completer (deleting it first crashes), and goes with the window.
      @return None
      """
      before = open_windows()
      window = QtWidgets.QMainWindow()
      edit = QtWidgets.QLineEdit()
      completer = QtWidgets.QCompleter(["one", "other"], edit)
      edit.setCompleter(completer)
      window.setCentralWidget(edit)
      window.show()
      popup = completer.popup()
      completer.setCompletionPrefix("o")
      completer.complete()
      self.assertIsNone(popup.parentWidget())
      self.assertEqual(open_windows() - before, {window})
      deleted: list[bool] = []
      popup.destroyed.connect(lambda _object=None: deleted.append(True))
      delete_windows(before)
      self.assertEqual(deleted, [True])

   def test_deletes_only(self) -> None:
      """!Deleting handles no other event: a call the window scheduled does not run on its way out.
      @return None
      """
      ran: list[bool] = []
      before = open_windows()
      window = QtWidgets.QWidget()
      QtCore.QTimer.singleShot(0, window, lambda: ran.append(True))
      delete_windows(before)
      self.assertEqual(ran, [])
      self.app.processEvents()
      self.assertEqual(ran, [])   # went with the window


class EveryQtTestTests(unittest.TestCase):
   """!The tests folder keeps to QtTestCase."""

   def test_base_class(self) -> None:
      """!No class that uses QtWidgets, itself or through a class of its file, comes from unittest.TestCase.
      @return None
      """
      wrong: list[str] = []
      for file in sorted(TESTS.glob("test_*.py")):
         tree = ast.parse(file.read_text(encoding="utf-8"))
         classes = {c.name: c for c in tree.body if isinstance(c, ast.ClassDef)}
         for name, node in classes.items():
            if not any(isinstance(n, ast.Name) and n.id == QT_NAME for n in ast.walk(node)):
               continue
            bases = [ast.unparse(b) for b in node.bases]
            while bases:
               base = bases.pop()
               if base == PLAIN_BASE:
                  wrong.append(f"{file.name}: {name}")
               elif base in classes:
                  bases += [ast.unparse(b) for b in classes[base].bases]
      self.assertEqual(wrong, [], "derive these from qt_test_case.QtTestCase, which deletes a test's windows")


if __name__ == "__main__":
   unittest.main()
