#!/usr/bin/env python3
"""!Native panels without Qt (plugin API 4, plugins/native.py): the forms check_form() takes and refuses, how a
plugin registers one, the sample examples/plugins/opponents_sample with its commands, and what an editor in another
language gets from plugins/native_remote.py. The drawing is tested in test_qt_native_panels.py.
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
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from capsule_studio.cli.main import main as cli  # noqa: E402
from capsule_studio.core import project as project_core  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.plugins import loader, registry  # noqa: E402
from capsule_studio.plugins import native as n  # noqa: E402
from capsule_studio.plugins import native_remote  # noqa: E402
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
      code = ("import sys\nfrom capsule_studio.plugins import native, native_remote, registry\n"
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

   def test_settings_and_tabs(self) -> None:
      """!A map tool's settings and a tab of the Bestiary page are native panels, which plugin API 3 did not have.
      @return None
      """
      tool = ("tool = type('T', (registry.MapTool,), {'id': 't', 'label': 'T', "
              "'options': lambda self, host: native.NativePanel(host)})(); ctx.add_map_tool(tool)")
      tab = "ctx.add_bestiary_tab('t', 'T', native.NativePanel)"
      self.assertEqual(self.load(4, tab).bestiary_tabs()[0].factory, n.NativePanel)
      found = self.load(4, tool).map_tools()[0]
      self.assertTrue(found.has_options())
      self.assertFalse(registry.MapTool().has_options())
      for call, message in ((tab, "bestiary tabs need plugin API 4"), (tool, "the settings of map tools need plugin")):
         self.assertIn(message, self.load(3, call).errors[0][1])

   def test_refusals(self) -> None:
      """!An older plugin API, and a panel for files, are refused.
      @return None
      """
      for api, more, message in ((3, "", "native panels need plugin API 4"),
                                 (4, ", needs='file'", "opens no file of its own")):
         reg = self.load(api, f"ctx.add_native_panel('p', 'P', native.NativePanel{more})")
         self.assertEqual(reg.panels(registry.MAP_EDITOR), [])
         self.assertIn(message, reg.errors[0][1])


class SampleCase(unittest.TestCase):
   """!A copy of the map sandbox game with the sample plugin."""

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

   def rewards(self) -> dict[str, int]:
      """!The saved rewards.
      @return {party: reward}
      """
      return {p["name"]: p["reward"] for p in json.loads(self.battle.read_text(encoding="utf-8"))["parties"]}


class SampleTests(SampleCase):
   """!The sample plugin's commands."""

   def run_cli(self, *args: object) -> tuple[int, str]:
      """!Runs one of the sample's commands.
      @param args  its arguments after the plugin's id
      @return (exit status, output)
      """
      out = io.StringIO()
      with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
         status = cli(["--project", str(self.project), SAMPLE_ID, *map(str, args)])
      return status, out.getvalue()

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


class RemoteTests(SampleCase):
   """!native_remote.Panels: what an editor written in another language sends and gets."""

   def setUp(self) -> None:
      """!Loads the sample.
      @return None
      """
      super().setUp()
      reg = registry.Registry()
      loader.load_folders(reg, [self.project.parent.parent / "plugins" / "opponents_sample"])
      self.assertEqual(reg.errors, [])
      ## The panels of the editor that asks.
      self.panels = native_remote.Panels(self.project, reg)

   def ask(self, event: dict[str, Any] | None = None, sources: dict[str, Any] | None = None) -> dict[str, Any]:
      """!Asks about the sample's panel.
      @param event    what the user did
      @param sources  {path: data} of the files with unsaved changes
      @return the answer, as the editor reads it
      """
      request = {"view": 1, "panel": "opponents", "sources": sources or {}, "event": event}
      return json.loads(json.dumps(self.panels.answer(request)))

   def table(self, form: n.Node) -> n.Node:
      """!The table of opponents.
      @param form  the panel's form
      @return its Node
      """
      pending = [form]
      while pending:
         node = pending.pop()
         if node["kind"] == "table" and "Reward" in node["columns"]:
            return node
         pending += node.get("children", [])
      self.fail("the form has no table of rewards")

   def shown(self, answer: dict[str, Any]) -> dict[str, str]:
      """!The rewards in an answer's form.
      @param answer  the answer
      @return {party: reward}
      """
      table = self.table(answer["form"])
      reward = table["columns"].index("Reward")
      return {row["cells"][0]: row["cells"][reward] for row in table["rows"]}

   def test_steps(self) -> None:
      """!An action answers the changed file and the new form, and writes nothing itself.
      @return None
      """
      first = self.ask()
      self.assertEqual((first["steps"], first["problems"]), ([], []))
      self.assertIn([str(self.battle.resolve()), "capsule.battle/1"], first["opened"])
      answer = self.ask({"id": "raise", "do": "press"})
      (_label, files), = answer["steps"]
      (path, schema, data), = files
      self.assertEqual((path, schema), (str(self.battle.resolve()), "capsule.battle/1"))
      self.assertEqual([p["reward"] for p in data["parties"]], [22, 33, 28])
      self.assertEqual(self.shown(answer)["Scholar Wen"], "33")
      self.assertEqual(self.rewards()["Scholar Wen"], 30)

   def test_follows(self) -> None:
      """!The form shows the editor's unsaved data, then the file again, also when that changed on disk.
      @return None
      """
      data = json.loads(self.battle.read_text(encoding="utf-8"))
      data["parties"][1]["reward"] = 501
      self.assertEqual(self.shown(self.ask(sources={str(self.battle): data}))["Scholar Wen"], "501")
      self.assertEqual(self.shown(self.ask())["Scholar Wen"], "30")
      data["parties"][1]["reward"] = 50200
      self.battle.write_text(json.dumps(data), encoding="utf-8")
      self.assertEqual(self.shown(self.ask())["Scholar Wen"], "50200")

   def test_problems(self) -> None:
      """!A refused value is a problem and no step; a broken file shows why there is no form; a panel that the game
      does not have is refused.
      @return None
      """
      table = self.table(self.ask()["form"])
      row = table["rows"][1]["key"]
      answer = self.ask({"id": table["id"], "do": "edit", "value": "abc", "row": row,
                         "column": table["columns"].index("Reward")})
      self.assertEqual(answer["steps"], [])
      self.assertIn("not 'abc'", answer["problems"][0][1])
      self.battle.write_text("{", encoding="utf-8")
      with contextlib.redirect_stderr(io.StringIO()) as log:
         form = self.ask()["form"]
      self.assertIn("Opponents cannot be shown: form()", form["children"][0]["label"])
      self.assertIn("Opponents cannot be shown", log.getvalue())
      with self.assertRaisesRegex(DocumentError, "no native panel 'other'"):
         self.panels.answer({"view": 2, "panel": "other", "sources": {}, "event": None})


class PartTests(unittest.TestCase):
   """!native_remote.Panels: a tab of the Bestiary page and the settings of a map tool."""

   def setUp(self) -> None:
      """!Copies the map sandbox with a bestiary and a plugin.
      @return None
      """
      ## Temporary root.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_native_parts_")), ["sandbox_map"],
                                   ("data", "reference"))
      self.addCleanup(shutil.rmtree, self.root.parent, True)
      game = self.root / "sandbox_map"
      ## The project manifest.
      self.project = game / "reference" / "project.json"
      ## The bestiary.
      self.bestiary = game / "data" / "bestiary.json"
      data = json.loads(self.project.read_text(encoding="utf-8"))
      data["bestiary"] = "data/bestiary.json"
      self.project.write_text(json.dumps(data), encoding="utf-8")
      self.bestiary.write_text(json.dumps({"schema": "capsule.bestiary/1", "entries": []}), encoding="utf-8")
      folder = self.root / "parts"
      (folder / "parts").mkdir(parents=True)
      (folder / "parts" / "__init__.py").write_text("", encoding="utf-8")
      (folder / "parts" / "extension.py").write_text(textwrap.dedent("""
         from capsule_studio.plugins import native, registry

         class Entries(native.NativePanel):
             def form(self):
                 bestiary = self.host.bestiary()
                 return native.column("page", [
                     native.text("entries", ",".join(bestiary.entry_keys())),
                     native.text("maps", ",".join(bestiary.world.map_names())),
                     native.button("add", "Add")])

             def handle(self, event):
                 bestiary = self.host.bestiary()
                 entry = {"key": "fern", "species": "Sproutle"}
                 self.host.edit("Add", bestiary.doc, lambda: bestiary.doc.data["entries"].append(entry))

         class Settings(native.NativePanel):
             def __init__(self, host, tool):
                 super().__init__(host)
                 self.tool = tool

             def form(self):
                 return native.column("page", [native.number("size", "Size", self.tool.size, 1, 9)])

             def handle(self, event):
                 self.tool.size = event.value

         class Brush(registry.MapTool):
             id = "brush"
             label = "Brush"
             size = 1

             def options(self, host):
                 return Settings(host, self)

         class Plain(registry.MapTool):
             id = "plain"
             label = "Plain"

         def register(ctx):
             ctx.add_bestiary_tab("entries", "Entries", Entries)
             ctx.add_map_tool(Brush())
             ctx.add_map_tool(Plain())
         """), encoding="utf-8")
      (folder / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.parts", "version": "2027.01.01.0000", "api": 4,
         "extension": {"module": "parts.extension"}}), encoding="utf-8")
      ## The plugin.
      self.reg = registry.Registry()
      loader.load_folders(self.reg, [folder])
      self.assertEqual(self.reg.errors, [])
      ## The panels of the editor that asks.
      self.panels = native_remote.Panels(self.project, self.reg)

   def ask(self, part: str, panel: str, event: dict[str, Any] | None = None,
           sources: dict[str, Any] | None = None) -> dict[str, Any]:
      """!Asks about a panel.
      @param part     what it is
      @param panel    its id
      @param event    what the user did
      @param sources  {path: data} of the files with unsaved changes
      @return the answer
      """
      view = list(native_remote.PARTS).index(part)
      return self.panels.answer({"view": view, "part": part, "panel": panel, "sources": sources or {},
                                 "event": event})

   def test_bestiary_tab(self) -> None:
      """!The tab reads the bestiary and its world with the editor's unsaved changes, and changes it as one step.
      @return None
      """
      labels = [c.get("label") for c in self.ask("bestiary_tab", "entries")["form"]["children"]]
      self.assertEqual(labels[0], "")
      self.assertIn("showcase", labels[1].split(","))
      unsaved = {"schema": "capsule.bestiary/1", "entries": [{"key": "moss", "species": "Sproutle"}]}
      world = json.loads((self.bestiary.parent / "world.json").read_text(encoding="utf-8"))
      first = next(iter(world["maps"]))
      del world["maps"][first]
      answer = self.ask("bestiary_tab", "entries", {"id": "add", "do": "press"},
                        {str(self.bestiary): unsaved, str(self.bestiary.parent / "world.json"): world})
      (_label, ((path, schema, data),)), = answer["steps"]
      self.assertEqual((path, schema), (str(self.bestiary.resolve()), "capsule.bestiary/1"))
      self.assertEqual([e["key"] for e in data["entries"]], ["moss", "fern"])
      self.assertNotIn(first, answer["form"]["children"][1]["label"].split(","))
      self.assertEqual(json.loads(self.bestiary.read_text(encoding="utf-8"))["entries"], [])

   def test_tool_settings(self) -> None:
      """!A tool's settings change the tool that paints; a tool without settings has no panel.
      @return None
      """
      brush = self.reg.map_tools()[0]
      self.ask("tool", brush.id)
      answer = self.ask("tool", brush.id, {"id": "size", "do": "change", "value": 4})
      self.assertEqual((answer["steps"], brush.size), ([], 4))
      self.assertEqual(answer["form"]["children"][0]["value"], 4)
      with self.assertRaisesRegex(DocumentError, "no native tool 'acme.parts/plain'"):
         self.panels.answer({"view": 9, "part": "tool", "panel": "acme.parts/plain", "sources": {}, "event": None})


if __name__ == "__main__":
   unittest.main()
