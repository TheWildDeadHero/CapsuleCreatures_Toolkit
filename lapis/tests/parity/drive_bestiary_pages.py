#!/usr/bin/env python3
"""!Drives the World page's Bestiary and Plugin data tabs in both editors with the same steps on the same game and
compares what they show and every saved file after each step.

   CAPSULE_ENGINE=ENGINE python3 drive_bestiary_pages.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import re
import sys
from typing import Any

from panel_steps import Case, Steps, run_cases
from world_games import BESTIARY, no_bestiary, plugin_game, world_window

## Between a parameter and a flag in the name of a flag's box.
FLAG_MARK = "\x1f"
## The marks of bold text in the Python editor's headings.
BOLD = re.compile("</?b>")


def tab(s: Steps, name: str, way: str) -> None:
   """!Shows the Bestiary tab with one of its tabs in front.
   @param s     the steps
   @param name  the native tab
   @param way   the Python tab
   @return None
   """
   s.show("bestiary")
   s.do(f"tab {name}", lambda w: w.panel.tabs.setCurrentWidget(w.find(way)), {"on": "tabs", "value": f"part.{name}"})


def said(s: Steps) -> None:
   """!Compares the heading and what the compiler says.
   @param s  the steps
   @return None
   """
   s.same_text("heading", lambda w: w.panel.heading.text(), "heading")
   s.same_text("problems", lambda w: w.panel.problems.text(), "problems")


def entries(s: Steps) -> None:
   """!The entries and their values.
   @param s  the steps
   @return None
   """
   tab(s, "entries", "entries_tab")
   table = s.pair.python.panel.entries_tab.table
   titles = [table.horizontalHeaderItem(c).text().split(" (")[0] for c in range(table.columnCount())]

   def value(row: int, name: str, given: Any, text: str) -> None:
      """!Gives an entry a value.
      @param row    the entry's place
      @param name   the parameter
      @param given  the value
      @param text   the same as it is typed
      @return None
      """
      s.do(f"{name} of {row}: {text}", lambda w: w.panel.entries_tab.set_value(row, name, given),
           lambda n: n.use("entries", edit=[s.key_of(n, "entries", row), titles.index(name), text]))

   s.same_rows("the entries", "entries_tab.table", "entries")
   said(s)
   value(0, "height", 16, "0x10")
   value(0, "height", 5000, "5000")
   value(1, "category", "Small Fire", "Small Fire")
   value(1, "category", "A text that is far too long", "A text that is far too long")
   value(2, "color", "green", "green")
   value(2, "color", "pink", "pink")
   value(2, "sizes", [1, 2, 3], "1, 2, 3")
   value(2, "sizes", [1, 2, 3, 4, 5], "1, 2, 3, 4, 5")
   value(3, "home", "cave", "cave")
   value(3, "rival", "Sproutle", "Sproutle")
   s.row("entries_tab.table", "entries", 2)
   s.do("marks", lambda w: w.panel.entries_tab.set_value(2, "marks", ["glows", "flies"]),
        {"on": f"flag:marks{FLAG_MARK}glows", "value": "true"})

   def cleared(window: Any) -> None:
      """!Clears the third entry's color.
      @param window  the Python window
      @return None
      """
      window.panel.entries_tab.table.setCurrentCell(2, titles.index("color"))
      window.panel.entries_tab.clear_value()
   s.do("clear", cleared, {"on": "clear:color", "press": True})
   s.press("Add entry", "add", ["mossle"], {"name": "mossle"})
   s.row("entries_tab.table", "entries", 3)
   s.same_rows("the entries", "entries_tab.table", "entries")
   s.press("Add entry", "add", ["mossle"], {"name": "mossle"})
   s.press("Add entry", "add", ["Bad Name"], {"name": "Bad Name"})
   s.row("entries_tab.table", "entries", "mossle")
   s.do("species", lambda w: w.panel.entries_tab.set_species(3, "Sproutle"),
        lambda n: n.use("entries", edit=[s.key_of(n, "entries", 3), 2, "Sproutle"]))
   s.do("key", lambda w: w.panel.entries_tab.rename_entry(3, "moss"),
        lambda n: n.use("entries", edit=[s.key_of(n, "entries", 3), 1, "moss"]))
   s.do("taken key", lambda w: w.panel.entries_tab.rename_entry(3, "sproutle"),
        lambda n: n.use("entries", edit=[s.key_of(n, "entries", 3), 1, "sproutle"]))
   for _ in range(3):
      s.row("entries_tab.table", "entries", "moss")   # the Python editor selects its neighbor after a move
      s.do("up", lambda w: w.panel.entries_tab.move_entry(-1), {"on": "up", "press": True})
   s.row("entries_tab.table", "entries", "moss")
   s.do("down", lambda w: w.panel.entries_tab.move_entry(1), {"on": "down", "press": True})
   s.row("entries_tab.table", "entries", 0)
   s.do("remove", lambda w: w.panel.entries_tab.remove_entry(), {"on": "remove", "press": True})
   s.same_rows("the entries", "entries_tab.table", "entries")
   said(s)


def dexes(s: Steps) -> None:
   """!The dexes and their orders.
   @param s  the steps
   @return None
   """
   tab(s, "dexes", "dexes_tab")
   s.row("dexes_tab.dex_list", "dexes", 1)
   s.row("dexes_tab.entry_list", "dex_entries", 0)
   s.do("down", lambda w: w.panel.dexes_tab.move_entry(1), {"on": "entry_down", "press": True})
   s.do("down", lambda w: w.panel.dexes_tab.move_entry(1), {"on": "entry_down", "press": True})
   s.do("up", lambda w: w.panel.dexes_tab.move_entry(-1), {"on": "entry_up", "press": True})
   s.pick("dexes_tab.missing", "outside", "starmote")
   s.press("Add to dex", "add_entry")
   s.row("dexes_tab.entry_list", "dex_entries", 1)
   s.press("Take out", "take_out")
   s.do("add", lambda w: w.panel.dexes_tab.add_dex(), {"on": "add", "press": True}, (["ridge"], {"name": "ridge"}))
   s.do("taken", lambda w: w.panel.dexes_tab.add_dex(), {"on": "add", "press": True}, (["ridge"], {"name": "ridge"}))
   s.row("dexes_tab.dex_list", "dexes", 2)
   s.tick("dexes_tab.all_box", "every", False)
   s.tick("dexes_tab.all_box", "every", True)
   s.do("rename", lambda w: w.panel.dexes_tab.rename_dex(), {
      "on": "rename",
      "press": True
   }, (["dale"], {
      "name": "dale"
   }))
   s.row("dexes_tab.dex_list", "dexes", 2)
   s.do("up", lambda w: w.panel.dexes_tab.move_dex(-1), {"on": "up", "press": True})
   s.do("up", lambda w: w.panel.dexes_tab.move_dex(-1), {"on": "up", "press": True})
   s.do("down", lambda w: w.panel.dexes_tab.move_dex(1), {"on": "down", "press": True})
   s.do("remove", lambda w: w.panel.dexes_tab.remove_dex(), {"on": "remove", "press": True})
   said(s)


def parameters(s: Steps) -> None:
   """!The parameters and the settings of their kinds.
   @param s  the steps
   @return None
   """
   tab(s, "parameters", "params_tab")

   def setting(name: str, text: str) -> None:
      """!Types a setting.
      @param name  its name
      @param text  the text
      @return None
      """
      s.write(f"params_tab.fields.{name}", f"setting:{name}", text)
   s.row("params_tab.param_list", "parameters", 1)
   setting("bits", "12")
   setting("default", "7")
   s.press("params_tab.apply", "apply")
   setting("bits", "many")
   s.press("params_tab.apply", "apply")
   setting("bits", "99")
   s.press("params_tab.apply", "apply")
   setting("bits", "10")
   s.pick("params_tab.kind", "kind", "choice")
   setting("choices", "short, tall")
   s.press("params_tab.apply", "apply")
   s.tick("params_tab.drop_values", "drop", True)
   s.press("params_tab.apply", "apply")
   kinds = [s.pair.python.panel.params_tab.kind.itemText(i) for i in range(s.pair.python.panel.params_tab.kind.count())]
   for kind in kinds:
      name = f"new_{kind}"
      s.do(f"add {kind}", lambda w: w.panel.params_tab.add_param(name, kind), {"on": "add", "press": True},
           ([], {"name": name, "kind": kind}))
   s.row("params_tab.param_list", "parameters", 0)
   s.do("rename", lambda w: w.panel.params_tab.rename_param(), {"on": "rename", "press": True},
        (["group"], {"name": "group"}))
   s.row("params_tab.param_list", "parameters", 0)
   s.do("taken", lambda w: w.panel.params_tab.rename_param(), {"on": "rename", "press": True},
        (["height"], {"name": "height"}))
   s.do("down", lambda w: w.panel.params_tab.move_param(1), {"on": "down", "press": True})
   s.do("up", lambda w: w.panel.params_tab.move_param(-1), {"on": "up", "press": True})
   s.do("up", lambda w: w.panel.params_tab.move_param(-1), {"on": "up", "press": True})
   for place in range(s.pair.python.panel.params_tab.param_list.count() - 1, -1, -1):
      s.row("params_tab.param_list", "parameters", place)
      s.do("remove", lambda w: w.panel.params_tab.remove_param(), {"on": "remove", "press": True})
   said(s)


def areas(s: Steps) -> None:
   """!The areas and their maps.
   @param s  the steps
   @return None
   """
   tab(s, "areas", "areas_tab")
   s.row("areas_tab.area_list", "areas", 1)
   maps = s.pair.python.panel.areas_tab.map_list.count()
   for place in range(maps):
      s.check_row("areas_tab.map_list", "maps", place, True)
   for place in range(maps):
      s.check_row("areas_tab.map_list", "maps", place, False)
      s.same_text("unplaced", lambda w: w.panel.areas_tab.unplaced.text(), "unplaced")
   said(s)
   s.do("add", lambda w: w.panel.areas_tab.add_area(), {"on": "add", "press": True}, (["lake"], {"name": "lake"}))
   s.do("taken", lambda w: w.panel.areas_tab.add_area(), {"on": "add", "press": True}, (["lake"], {"name": "lake"}))
   s.row("areas_tab.area_list", "areas", 0)
   s.do("rename", lambda w: w.panel.areas_tab.rename_area(), {"on": "rename", "press": True},
        (["field"], {"name": "field"}))
   s.row("areas_tab.area_list", "areas", 0)
   s.do("up", lambda w: w.panel.areas_tab.move_area(-1), {"on": "up", "press": True})
   s.do("down", lambda w: w.panel.areas_tab.move_area(1), {"on": "down", "press": True})
   s.row("areas_tab.area_list", "areas", 0)
   s.do("remove", lambda w: w.panel.areas_tab.remove_area(), {"on": "remove", "press": True})
   s.row("areas_tab.area_list", "areas", 0)
   s.do("remove", lambda w: w.panel.areas_tab.remove_area(), {"on": "remove", "press": True})
   said(s)


def habitat(s: Steps) -> None:
   """!The habitat's overrides and tiers.
   @param s  the steps
   @return None
   """
   tab(s, "habitat", "habitat_tab")
   page = s.pair.python.panel.habitat_tab

   def compared() -> None:
      """!Compares the result.
      @return None
      """
      s.same_text("result", lambda w: w.panel.habitat_tab.result.text(), "result")
      s.same_text("note", lambda w: w.panel.habitat_tab.note.text(), "note")
   for place in range(page.entry_list.count()):
      s.row("habitat_tab.entry_list", "habitat_entries", place)
      compared()
   for place in (0, 6):
      s.row("habitat_tab.entry_list", "habitat_entries", place)
      for area in range(page.table.rowCount()):
         combo = page.table.cellWidget(area, 2)
         for text in [combo.itemText(i) for i in reversed(range(combo.count()))]:
            s.cell("habitat_tab.table", "areas", area, 2, text)
         compared()
      s.cell("habitat_tab.table", "areas", 0, 2, "take out")
      s.tick("habitat_tab.hidden", "hidden", True)
      compared()
      s.tick("habitat_tab.hidden", "hidden", False)
   s.do("tiers", lambda w: w.panel.habitat_tab.views.setCurrentIndex(2), {"on": "views", "value": "view.tiers"})
   table = "habitat_tab.tiers.table"
   s.same_rows("the tiers", table, "tiers")
   s.cell(table, "tiers", 1, 1, "25%")
   s.cell(table, "tiers", 1, 1, "1/4")
   s.cell(table, "tiers", 1, 1, "much")
   s.cell(table, "tiers", 1, 1, "0.9")
   s.cell(table, "tiers", 2, 0, "scarce")
   s.press("Add tier...", "tier_add", ["mythic", "50%"], {"name": "mythic", "least": "50%"})
   s.cell(table, "tiers", 2, 1, "5%")
   s.press("Add tier...", "tier_add", ["mythic", "0"], {"name": "mythic", "least": "0"})
   s.row(table, "tiers", 3)
   s.do("up", lambda w: w.panel.habitat_tab.tiers.move_tier(-1), {"on": "tier_up", "press": True})
   s.do("down", lambda w: w.panel.habitat_tab.tiers.move_tier(1), {"on": "tier_down", "press": True})
   s.do("remove", lambda w: w.panel.habitat_tab.tiers.remove_tier(), {"on": "tier_remove", "press": True})
   s.press("Clear", "tier_clear")
   s.press("Add tier...", "tier_add", ["any", "0"], {"name": "any", "least": "0"})
   s.do("areas", lambda w: w.panel.habitat_tab.views.setCurrentIndex(0), {"on": "views", "value": "view.areas"})
   s.row("habitat_tab.entry_list", "habitat_entries", 0)
   compared()
   said(s)


def reveal(s: Steps) -> None:
   """!The rules of what an entry shows.
   @param s  the steps
   @return None
   """
   tab(s, "reveal", "reveal_tab")

   def preview(state: str, counters: str, entry: str) -> None:
      """!Compares the preview.
      @param state     the entry's state
      @param counters  the counters' values
      @param entry     the entry whose research counts
      @return None
      """
      s.pick("reveal_tab.state", "state", state)
      s.write("reveal_tab.counter_values", "counters", counters)
      s.pick("reveal_tab.preview_entry", "preview_entry", entry)

      def shown(window: Any) -> str:
         """!What the Python preview says.
         @param window  the window
         @return the text
         """
         window.panel.reveal_tab._fill_preview()
         return window.panel.reveal_tab.preview.text()
      s.same_text(f"{state} {counters} {entry}", shown, "preview")
   s.same_rows("the rules", "reveal_tab.rules", "rules")
   states = s.pair.python.panel.reveal_tab.state
   for state in [states.itemText(i) for i in range(states.count())]:
      for counters in ("", "met=2", "met=2, defeated=0x3", "met", "nothing=1", "met=x"):
         preview(state, counters, "tidepup")
   s.row("reveal_tab.rules", "rules", 0)
   for when in ("caught", "heard", "seen, met>=1", "met>=0", "met>=x", ""):
      s.write("reveal_tab.when", "when", when)
      s.press("reveal_tab.apply", "apply")
   for place, on in ((1, True), (0, False)):
      s.check_row("reveal_tab.subjects", "subjects", place, on)
      s.press("reveal_tab.apply", "apply")
   s.press("Add rule", "add")
   s.write("reveal_tab.when", "when", "caught")
   s.press("reveal_tab.apply", "apply")
   s.do("up", lambda w: w.panel.reveal_tab.move_rule(-1), {"on": "up", "press": True})
   s.do("down", lambda w: w.panel.reveal_tab.move_rule(1), {"on": "down", "press": True})
   s.do("down", lambda w: w.panel.reveal_tab.move_rule(1), {"on": "down", "press": True})
   s.same_rows("the rules", "reveal_tab.rules", "rules")
   preview("seen", "met=1", "sproutle")
   for _ in range(s.pair.python.panel.reveal_tab.rules.rowCount()):
      s.row("reveal_tab.rules", "rules", 0)
      s.do("remove", lambda w: w.panel.reveal_tab.remove_rule(), {"on": "remove", "press": True})
   said(s)


def research(s: Steps) -> None:
   """!The research tasks and levels.
   @param s  the steps
   @return None
   """
   tab(s, "research", "research_tab")
   s.same_rows("the tasks", "research_tab.tasks", "tasks")

   def preview(counters: str, entry: str) -> None:
      """!Compares the preview.
      @param counters  the counters' values
      @param entry     the entry
      @return None
      """
      s.write("research_tab.counter_values", "counters", counters)
      s.pick("research_tab.preview_entry", "preview_entry", entry)

      def shown(window: Any) -> str:
         """!What the Python preview says.
         @param window  the window
         @return the text
         """
         window.panel.research_tab._fill_preview()
         return window.panel.research_tab.preview.text()
      s.same_text(f"{counters} {entry}", shown, "preview")
   for counters in ("", "met=2, defeated=1", "met=900", "met", "nothing=1"):
      preview(counters, "tidepup")
   s.press("Add task", "add")
   counters_tab = {"name": "foes", "kind": "number"}
   s.do("parameters", lambda w: w.panel.tabs.setCurrentWidget(w.panel.params_tab), {
      "on": "tabs",
      "value": "part.parameters"
   })
   s.do("a counter", lambda w: w.panel.params_tab.add_param("foes", "number"), {
      "on": "add",
      "press": True
   }, ([], counters_tab))
   s.row("params_tab.param_list", "parameters", "foes: number")
   s.pick("params_tab.fields.storage", "setting:storage", "save")
   s.press("params_tab.apply", "apply")
   s.do("research", lambda w: w.panel.tabs.setCurrentWidget(w.panel.research_tab), {
      "on": "tabs",
      "value": "part.research"
   })
   s.press("Add task", "add")
   s.press("Add task", "add")

   def form(name: str, event: str, counter: str, steps: str, points: str, move: str, only: str) -> None:
      """!Fills in the chosen task and applies it.
      @param name     its name
      @param event    what raises it
      @param counter  its counter
      @param steps    its steps
      @param points   their points
      @param move     the move
      @param only     the entries
      @return None
      """
      s.write("research_tab.name_box", "task_name", name)
      s.pick("research_tab.event_box", "event", event)
      s.pick("research_tab.counter", "counter", counter)
      s.write("research_tab.steps", "steps", steps)
      s.write("research_tab.points", "points", points)
      s.do(f"move {move}", lambda w: w.choose(w.panel.research_tab.move_box, move), {"on": "move", "value": move})
      s.write("research_tab.entries", "task_entries", only)
      s.do("apply", lambda w: w.panel.research_tab.apply(), {"on": "apply", "press": True})
   any_move = s.pair.python.panel.research_tab.move_box.itemText(0)
   form("foes", "defeated", "met", "2, 4", "5, 10", any_move, "tidepup")
   form("foes", "defeated", "foes", "4, 2", "5, 10", any_move, "tidepup")
   form("foes", "defeated", "foes", "2, 4", "5", any_move, "tidepup")
   form("foes", "move_used", "foes", "2, 4", "5, 10", "Arc Bolt", "voltmink")
   form("foes", "seen", "foes", "2, 4", "5, 10", "Arc Bolt", "voltmink")
   form("foes", "move_used", "foes", "2, x", "5, 10", "No Move", "voltmink")
   form("sightings", "seen", "foes", "3", "5", any_move, "nobody")
   s.do("up", lambda w: w.panel.research_tab.move_task(-1), {"on": "up", "press": True})
   s.do("down", lambda w: w.panel.research_tab.move_task(1), {"on": "down", "press": True})
   for levels in ("30, 10", "15", "1, 2, 0x10", "many", ""):
      s.write("research_tab.levels", "levels", levels)
      s.press("Apply levels", "set_levels")
   s.same_rows("the tasks", "research_tab.tasks", "tasks")
   preview("met=2, foes=3", "voltmink")
   for _ in range(s.pair.python.panel.research_tab.tasks.rowCount()):
      s.row("research_tab.tasks", "tasks", 0)
      s.do("remove", lambda w: w.panel.research_tab.remove_task(), {"on": "remove", "press": True})
   said(s)


def held_items(s: Steps) -> None:
   """!The items a wild creature holds, which are only shown.
   @param s  the steps
   @return None
   """
   tab(s, "held_items", "held_tab")
   for place in range(s.pair.python.panel.held_tab.entry_list.count()):
      s.row("held_tab.entry_list", "held_entries", place)
      s.same_rows(f"held by {place}", "held_tab.table", "held")
      s.same_text(f"held by {place}", lambda w: w.panel.held_tab.note.text(), "note")


def new_bestiary(s: Steps) -> None:
   """!A game without a bestiary gets one, with each of its functions.
   @param s  the steps
   @return None
   """
   s.show("bestiary")
   s.same_text("heading", lambda w: w.panel.heading.text(), "heading")
   s.press("new_button", "create")
   said(s)
   tab(s, "entries", "entries_tab")
   s.same_rows("the entries", "entries_tab.table", "entries")
   s.press("held_button", "add_held_items")
   tab(s, "reveal", "reveal_tab")
   s.press("reveal_tab.add_fn_button", "add_function")
   tab(s, "research", "research_tab")
   s.press("research_tab.add_fn_button", "add_function")
   said(s)


def plugin_data(s: Steps) -> None:
   """!The sample plugin's blocks of parties, maps and cells, and its file format.
   @param s  the steps
   @return None
   """
   s.show("plugin-data")

   def field(name: str, text: str) -> None:
      """!Sets a field of the block.
      @param name  its name
      @param text  the value
      @return None
      """
      def typed(window: Any) -> None:
         """!Sets it in the Python editor.
         @param window  the window
         @return None
         """
         widget = window.panel._editors[name][0]
         (window.choose if hasattr(widget, "findText") else lambda w, t: window.step(w, int(t)))(widget, text)
      s.do(f"{name} {text}", typed, lambda n: n.use(f"field.{name}", value=s.choice_of(n, f"field.{name}", text)))
      said_here()

   def said_here() -> None:
      """!Compares the problems and the preview.
      @return None
      """
      s.same_text("heading", lambda w: BOLD.sub("", w.panel.heading.text()), "heading")
      s.same_text("problems", lambda w: w.panel.problems.text(), "problems")
      s.same_text("preview", lambda w: w.panel.preview.toPlainText(), "preview_text")
   s.row("records", "records", 0)
   s.press("Add block", "add")
   field("mood", "angry")
   field("bonus", "6")
   own = s.pair.python.panel.records.item(0).text().lstrip("● ")
   other = s.pair.python.panel.records.item(1).text().lstrip("● ")
   field("rival", own)
   field("rival", other)
   s.pick("point_box", "point", "map")
   s.row("records", "records", 1)
   s.press("Add block", "add")
   s.press("Remove block", "remove")
   s.press("Add block", "add")
   s.pick("point_box", "point", "cell")
   s.pick("cell_map", "map", "cave")
   s.number("cell_x", "x", -3)
   s.number("cell_y", "y", -4)
   s.press("Go", "go")
   s.press("Add block", "add")
   field("mood", "angry")
   s.number("cell_x", "x", 2)
   s.press("Go", "go")
   s.press("Add block", "add")
   s.press("Remove block", "remove")
   s.pick("point_box", "point", "party")
   sheets = {name: str(root / "moods.csv") for name, root in s.pair.roots.items()}
   s.press("Export...", "export", [sheets["python"]], {"path": sheets["native"]})
   for text in (f"party,mood,bonus,rival\n{own},,,\n{other},cheerful,2,\n", "party,mood\nNobody,angry\n",
                f"party,mood,bonus,rival\n{own},furious,,\n", "nonsense"):
      for name in sheets.values():
         with open(name, "w", encoding="utf-8") as sheet:
            sheet.write(text)
      s.press("Import...", "import", [sheets["python"]], {"path": sheets["native"]})
   said_here()


## The cases.
CASES: dict[str, Case] = {
   **{steps.__name__: (BESTIARY, "world", world_window, steps)
      for steps in (entries, dexes, parameters, areas, habitat, reveal, research, held_items)},
   "new_bestiary": (no_bestiary, "world", world_window, new_bestiary),
   "plugin_data": (plugin_game, "world", world_window, plugin_data),
}


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES))
