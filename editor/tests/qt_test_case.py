"""!The base class of the tests that open windows: what a test opened is deleted when the test ends.

Closing a window only hides it, and dropping it in Python does not free it either (its signals call lambdas that
hold it). Without this, one process that runs the whole suite keeps every window of every test: more than a million
widgets, whose memory is only given back, slowly, when the interpreter exits.

Every test class whose module uses Qt derives from QtTestCase (test_qt_test_case.py checks it). Works without
PySide6 too (the headless toolkit skips those tests): there is nothing to delete then.
"""
from __future__ import annotations

import unittest

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None


def owned_popup(widget: QtWidgets.QWidget) -> bool:
   """!Whether a widget is a completer's list of suggestions. It has no parent, but its QCompleter deletes it, and
   crashes when somebody else did so first.
   @param widget  a widget without a parent
   @return True for such a list
   """
   return isinstance(widget, QtWidgets.QAbstractItemView) and widget.windowType() == QtCore.Qt.WindowType.Popup


def open_windows() -> set[QtWidgets.QWidget]:
   """!The windows alive now, shown or not: widgets without a parent (a combo box's popup or a dialog of a window
   goes with its parent) that nothing else deletes (owned_popup()).

   The set holds the widgets' Python objects, not their addresses: Qt may give a new window a deleted one's address.
   @return the windows (none before a QApplication exists)
   """
   if QtWidgets is None or QtWidgets.QApplication.instance() is None:
      return set()
   return {w for w in QtWidgets.QApplication.topLevelWidgets() if w.parentWidget() is None and not owned_popup(w)}


def delete_windows(kept: set[QtWidgets.QWidget]) -> None:
   """!Deletes every window but the ones to keep, now.

   The deletions are delivered here because deleteLater() alone waits for an event loop, and a test has none after
   its last line. Nothing is asked and no other event is handled: a window is deleted, not closed.
   @param kept  windows to leave alone (open_windows() from before)
   @return None
   """
   for window in open_windows() - kept:
      window.deleteLater()
   if QtWidgets is not None and QtWidgets.QApplication.instance() is not None:
      # Also the parts the test's windows deleted themselves (deleteLater() on a row, a page or a process).
      QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)


class QtTestCase(unittest.TestCase):
   """!A test case that leaves no window behind.

   A window opened in setUpClass() is there before the class's tests, so they leave it alone; its tearDownClass()
   deletes it (delete_windows()).
   """

   def run(self, result: unittest.TestResult | None = None) -> unittest.TestResult | None:
      """!Runs the test, then deletes the windows it opened: after tearDown() and the cleanups, which may still
      use them, and also when the test failed.
      @param result  where the outcome goes, or None
      @return the result
      """
      before = open_windows()
      try:
         return super().run(result)
      finally:
         delete_windows(before)
