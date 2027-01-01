#!/usr/bin/env python3
"""!The panel guards (ui/panel.py): a panel cannot hide one of EditorPanel's methods with an attribute, and a failing
hook of an extension's panel is reported instead of stopping its host (offscreen)."""
from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from qt_test_case import QtTestCase  # noqa: E402

## An extension of the studio's own, with two panels that need nothing:
## one hides stop() with a check box, one fails in its hooks.
EXTENSION = '''
from capsule_studio.plugins import registry


def hiding(host):
   from PySide6 import QtWidgets
   from capsule_studio.ui.panel import EditorPanel

   class Hiding(EditorPanel):
      def __init__(self, host):
         super().__init__(host)
         self.stop = QtWidgets.QCheckBox("Stop")   # the bug: hides EditorPanel.stop()

   return Hiding(host)


def failing(host):
   from capsule_studio.ui.panel import EditorPanel

   class Failing(EditorPanel):
      def extra_documents(self):
         raise RuntimeError("no files today")

      def refresh(self):
         raise ValueError("cannot show")

      def stop(self):
         raise KeyError("timer")

   return Failing(host)


def register(ctx):
   ctx.add_panel("hiding", "Hiding", hiding, hosts=(registry.AUDIO_EDITOR,), needs="nothing")
   ctx.add_panel("failing", "Failing", failing, hosts=(registry.AUDIO_EDITOR,), needs="nothing")
'''


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed")
class PanelGuardTests(QtTestCase):
   """!The attribute guard and the hook guard."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication.
      @return None
      """
      ## The application.
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!The plugin in a temporary folder, loaded.
      @return None
      """
      from capsule_studio.plugins import loader, registry
      ## Temporary folder.
      self.root = Path(tempfile.mkdtemp(prefix="panel_guards_"))
      folder = self.root / "guards"
      (folder / "guards").mkdir(parents=True)
      (folder / "guards" / "__init__.py").write_text("", encoding="utf-8")
      (folder / "guards" / "extension.py").write_text(EXTENSION, encoding="utf-8")
      (folder / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.guards", "version": "2026.12.29.0960", "api": 3,
         "extension": {"module": "guards.extension"}}), encoding="utf-8")
      ## The registry with the plugin.
      self.reg = registry.Registry()
      self.assertEqual(loader.load_folders(self.reg, [folder], builtin=True), ["acme.guards"], self.reg.errors)

   def tearDown(self) -> None:
      """!Removes the folder.
      @return None
      """
      shutil.rmtree(self.root, ignore_errors=True)

   def test_a_hidden_method_is_refused(self) -> None:
      """!Setting self.stop (or another EditorPanel method or property) raises HiddenMethodError naming both; other
      attributes, the host's title among them, are fine; the plugin-panel window refuses the panel with that message.
      @return None
      """
      from capsule_studio.core.document import DocumentError
      from capsule_studio.ui.panel import EditorPanel, HiddenMethodError, protected_names
      from capsule_studio.ui.panel_window import PanelWindow

      self.assertTrue({"stop", "commit", "refresh", "extra_documents", "doc", "explain"} <= protected_names())
      self.assertNotIn("title", protected_names())
      panel = EditorPanel(None)
      panel.title = "Fine"
      panel.stop_box = QtWidgets.QCheckBox()
      for name in ("stop", "commit", "doc"):
         with self.assertRaises(HiddenMethodError) as caught:
            setattr(panel, name, QtWidgets.QCheckBox())
         self.assertIn(f"self.{name}", str(caught.exception))
         self.assertIn(f"EditorPanel.{name}()", str(caught.exception))
      with self.assertRaises(DocumentError) as caught:
         PanelWindow(self.reg.panel("hiding"), self.reg)
      self.assertIn("Hiding sets self.stop", str(caught.exception))

   def test_failing_hooks_are_reported(self) -> None:
      """!A plugin panel whose hooks raise: the window still opens, saves and closes; each failure is in the
      registry's errors once and in the status bar; the hooks give EditorPanel's defaults.
      @return None
      """
      from capsule_studio.ui.panel_window import PanelWindow

      w = PanelWindow(self.reg.panel("failing"), self.reg)   # document_replaced() -> refresh() raised
      panel = w.panels[0]
      self.assertEqual(panel.extra_documents(), [])
      panel.extra_documents()
      self.assertIsNone(panel.stop())
      self.assertTrue(w.save())   # documents() asks extra_documents(): reported, the save goes on
      messages = [m for plugin, m in self.reg.errors if plugin == "acme.guards"]
      self.assertEqual(len([m for m in messages if "extra_documents() failed: RuntimeError" in m]), 1)
      self.assertTrue(any("refresh() failed: ValueError: cannot show" in m for m in messages), messages)
      self.assertTrue(any("stop() failed: KeyError" in m for m in messages), messages)
      self.assertIn("Plugin acme.guards", w.statusBar().currentMessage())
      w.close()


if __name__ == "__main__":
   unittest.main()
