#!/usr/bin/env python3
"""!Native panels without Qt (plugin API 4, plugins/native.py): the forms check_form() takes and refuses, how a
plugin registers one, and the sample examples/plugins/opponents_sample with its commands. The drawing is tested in
test_qt_native_panels.py.
"""
from __future__ import annotations

import contextlib
import io
import json
import shutil
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from capsule_studio.cli.main import main as cli  # noqa: E402
from capsule_studio.core import project as project_core  # noqa: E402
from capsule_studio.plugins import loader, registry  # noqa: E402
from capsule_studio.plugins import native as n  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## The sample plugin.
SAMPLE_PLUGIN = Path(__file__).resolve().parents[2] / "examples" / "plugins" / "opponents_sample"
## Its id.
SAMPLE_ID = "example.opponents_sample"
## The editor folder.
EDITOR = Path(__file__).resolve().parents[1]


def every_control() -> n.Node:
   """!A form with every kind of control.
   @return Node
   """
   return n.column("page", [
      n.heading("heading", "Title"), n.text("text", "Words", tone="warning"),
      n.row("row", [n.button("button", "Press", tip="Now"), n.menu("menu", "More", ["a", ("b", "The b")])]),
      n.group("group", "Fields", [
         n.check("check", "On", True), n.choice("choice", "One of", "b", ["a", ("b", "The b")]),
         n.number("number", "Count", 3, 0, 9, unit=" x"), n.slider("slider", "Volume", 2, 0, 5),
         n.line("line", "Name", "Ann", hint="nobody"), n.color("color", "Ink", "#102030"),
         n.progress("progress", "Done", 40)]),
      n.section("section", "More", [n.lines("lines", "Notes", "one\ntwo", code=True)], is_open=True),
      n.tabs("tabs", [("First", n.scroll("scroll", [n.text("inner", "x")])),
                      ("Second", n.panes("panes", [
                         n.table("table", ["Name", "Level", "Alive", "Kind"], [
                            n.table_row("a", ["A", "1", "true", "x"]),
                            n.table_row("a/b", ["B", "2", "false", "y"], depth=1, tone="problem", tip="weak")],
                            value="a", cells=[n.cell(), n.cell("edit"), n.cell("check"),
                                              n.cell("choice", [("x", "The x"), "y"])])]))]),
   ])


class FormTests(unittest.TestCase):
   """!check_form()."""

   def test_every_control(self) -> None:
      """!A form with every control passes, has every kind, and is plain JSON.
      @return None
      """
      form = every_control()
      n.check_form(form)
      self.assertEqual(json.loads(json.dumps(form)), form)
      kinds = set()
      pending = [form]
      while pending:
         node = pending.pop()
         kinds.add(node["kind"])
         pending += node.get("children", [])
      self.assertEqual(kinds, set(n.FIELDS))

   def test_refusals(self) -> None:
      """!What no host could draw is refused, naming the control.
      @return None
      """
      row = n.table_row
      cases = [
         ("text", "not a control: 'text'"),
         ({"kind": "map", "id": "m"}, "not a control"),
         (n.text("", "x"), "a text needs an id"),
         (n.column("c", [n.text("t", "x"), n.text("t", "y")]), "text 't': two controls have this id"),
         (n.text("t", 3), "text 't': label is 3, not a value of type str"),   # type: ignore[arg-type]
         (n.text("t", "x", tone="loud"), "a tone is one of"),
         (n.number("v", "", True), "number 'v': value is True"),
         (n.number("v", "", 7, 0, 5), "7 is not between 0 and 5"),
         (n.slider("v", "", -1, 0, 5), "-1 is not between"),
         (n.choice("c", "", "z", ["a"]), "its value 'z' is none of its options"),
         (n.menu("m", "", [3]), "an option is a text, or (value, text)"),   # type: ignore[list-item]
         (n.color("c", "", "red"), 'a color is "#rrggbb"'),
         (n.progress("p", "", 101), "progress is 0 to 100"),
         ({**n.button("b", "x"), "size": 3}, "button 'b': has no size"),
         ({"kind": "button", "id": "b"}, "button 'b': needs label"),
         ({"kind": "row", "id": "r"}, "row 'r': needs the controls it holds"),
         ({**n.tabs("t", [("a", n.text("x", ""))]), "titles": []}, "needs a title for each page"),
         (n.table("t", [], []), "needs columns"),
         (n.table("t", ["a"], [], cells=[n.cell(), n.cell()]), "1 columns, but cells for 2"),
         (n.table("t", ["a"], [], cells=[n.cell("date")]), "a cell is one of"),
         (n.table("t", ["a"], [row("k", ["1", "2"])]), "row 'k' needs 1 texts"),
         (n.table("t", ["a"], [row("k", ["1"]), row("k", ["2"])]), "a row's key is a text no other row has"),
         (n.table("t", ["a"], [row("k", ["1"], depth=1)]), "below no row of depth 0"),
      ]
      for form, message in cases:
         with self.subTest(message=message), self.assertRaises(n.FormError) as caught:
            n.check_form(form)
         self.assertIn(message, str(caught.exception))
      with self.assertRaisesRegex(n.FormError, "no control has colour"):
         n.button("b", "x", colour="red")

   def test_needs_no_qt(self) -> None:
      """!The module a plugin uses imports no Qt, so an editor of another system can run the plugin.
      @return None
      """
      code = ("import sys\nfrom capsule_studio.plugins import native, registry\n"
              "sys.exit(any(m.startswith('PySide6') for m in sys.modules))")
      self.assertEqual(subprocess.run([sys.executable, "-c", code], cwd=EDITOR, check=False).returncode, 0)


class RegistrationTests(unittest.TestCase):
   """!ExtensionContext.add_native_panel()."""

   def load(self, api: int, call: str) -> registry.Registry:
      """!Loads a plugin whose register() is one call.
      @param api   its plugin API
      @param call  the call
      @return Registry
      """
      folder = Path(tempfile.mkdtemp(prefix="capsule_native_panels_"))
      self.addCleanup(shutil.rmtree, folder, True)
      (folder / "probe").mkdir()
      (folder / "probe" / "__init__.py").write_text("", encoding="utf-8")
      (folder / "probe" / "extension.py").write_text(textwrap.dedent(f"""
         from capsule_studio.plugins import native, registry
         def register(ctx):
             {call}
         """), encoding="utf-8")
      (folder / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.probe", "version": "2027.01.01.0000", "api": api,
         "extension": {"module": "probe.extension"}}), encoding="utf-8")
      reg = registry.Registry()
      loader.load_folders(reg, [folder])
      return reg

   def test_registers(self) -> None:
      """!The panel is one of its host's panels and keeps the plugin's own class.
      @return None
      """
      reg = self.load(4, "ctx.add_native_panel('p', 'P', native.NativePanel, hosts=(registry.AUDIO_EDITOR,))")
      self.assertEqual(reg.errors, [])
      spec = reg.panels(registry.AUDIO_EDITOR)[0]
      self.assertEqual((spec.panel_id, spec.title, spec.native), ("p", "P", n.NativePanel))

   def test_refusals(self) -> None:
      """!An older plugin API, and a panel for files, are refused.
      @return None
      """
      for api, more, message in ((3, "", "native panels need plugin API 4"),
                                 (4, ", needs='file'", "opens no file of its own")):
         reg = self.load(api, f"ctx.add_native_panel('p', 'P', native.NativePanel{more})")
         self.assertEqual(reg.panels(registry.MAP_EDITOR), [])
         self.assertIn(message, reg.errors[0][1])


class SampleTests(unittest.TestCase):
   """!The sample plugin's commands on a copy of the map sandbox game."""

   def setUp(self) -> None:
      """!Copies the game and lists the sample in it.
      @return None
      """
      ## Temporary root.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_native_sample_")), ["sandbox_map"],
                                   ("data", "reference"))
      self.addCleanup(shutil.rmtree, self.root.parent, True)
      game = self.root / "sandbox_map"
      shutil.copytree(SAMPLE_PLUGIN, game / "plugins" / "opponents_sample")
      ## The project manifest.
      self.project = game / "reference" / "project.json"
      data = json.loads(self.project.read_text(encoding="utf-8"))
      data["plugins"] = ["plugins/opponents_sample"]
      self.project.write_text(json.dumps(data), encoding="utf-8")
      ## The game's battle data.
      self.battle = project_core.game_files(project_core.open_project(self.project))["battle"]

   def run_cli(self, *args: object) -> tuple[int, str]:
      """!Runs one of the sample's commands.
      @param args  its arguments after the plugin's id
      @return (exit status, output)
      """
      out = io.StringIO()
      with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
         status = cli(["--project", str(self.project), SAMPLE_ID, *map(str, args)])
      return status, out.getvalue()

   def rewards(self) -> dict[str, int]:
      """!The saved rewards.
      @return {party: reward}
      """
      return {p["name"]: p["reward"] for p in json.loads(self.battle.read_text(encoding="utf-8"))["parties"]}

   def test_commands(self) -> None:
      """!The commands list what the panel lists and change what its button changes.
      @return None
      """
      status, out = self.run_cli("list", self.project)
      self.assertEqual(status, 0, out)
      self.assertIn("Scholar Wen: 3 creatures, highest level 13, reward 30, cannot run away", out)
      self.assertEqual(self.rewards()["Duo Ash & Bly"], 25)
      status, out = self.run_cli("raise", self.project, 10)
      self.assertEqual(status, 0, out)
      self.assertIn("3 rewards raised by 10 %", out)
      self.assertEqual(self.rewards(), {"Novice Kit": 22, "Scholar Wen": 33, "Duo Ash & Bly": 28})
      status, out = self.run_cli("raise", self.project, 0)
      self.assertNotEqual(status, 0)


if __name__ == "__main__":
   unittest.main()
