#!/usr/bin/env python3
"""!Drives the logic panels of the Battle page (effects, formulas, pipelines, AI profiles, the bench's scenario form)
and the Scripts page of both editors with the same steps on the same game, and compares every saved file after each
step.

   CAPSULE_ENGINE=ENGINE python3 drive_logic_panels.py --toolkit TOOLKIT --driver DRIVE_PAGE --work FOLDER [PANEL...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`. SEED=N gives other random statements,
DROPS=N so many random drops.
"""
from __future__ import annotations

import os
import random
import sys
from pathlib import Path
from typing import Any, Callable

from drive_battle_panels import run_cases
from panel_driver import Pair

## Random drops of statements when DROPS says nothing.
USUAL_DROPS = 30


def ref_text(ref: tuple[str, tuple[Any, ...]]) -> str:
   """!A row of the blocks as the native editor names it.
   @param ref  the Python editor's reference
   @return the key
   """
   return f"{ref[0]}:{'/'.join(str(part) for part in ref[1])}"


def effects(p: Pair) -> None:
   """!Logic > Effects.
   @param p  the two windows
   @return None
   """
   from capsule_studio.core import logic
   from capsule_studio.ui.editors.logic.blocks import drop_target
   from PySide6 import QtWidgets
   rng = random.Random(int(os.environ.get("SEED", "1")))
   panel = p.python.panel
   project = panel.project()

   def own(w: Any, ref: str) -> None:
      if not w.panel.select_owner(ref):
         raise KeyError(f"no owner {ref}")
      w.settle()

   def owner(ref: str) -> None:
      own(p.python, ref)
      p.native.use("owners", value=ref)

   def refs(kind: str = "stmt") -> list[Any]:
      return [ref for _depth, ref, _text in panel.blocks.rows() if ref[0] == kind]

   def block(ref: Any) -> None:
      panel.blocks.select(ref)
      p.python.settle()
      p.native.use("blocks", value=ref_text(ref))

   # Every statement of the palette, behind the first one and at the end of the handler.
   templates = logic.statement_templates(project)
   owner("move:Night Pulse")
   first = refs()[0]
   for at, (_group, label, text) in enumerate(templates):
      block(first if at % 2 else refs("handler")[0])
      p.do(f"insert {label}", lambda w: w.panel.blocks.insert_template(text),
           lambda n: n.use("palette", activate=str(at)))

   # Every field of every statement there is now.
   for ref in refs() + refs("handler"):
      block(ref)
      for field, kind, _widget in list(panel.blocks.fields):
         block(ref)
         widget = panel.blocks.field_widget(field)
         head = kind.partition(":")[0]
         if widget is None:
            continue
         if isinstance(widget, QtWidgets.QCheckBox):
            on = not widget.isChecked()
            p.do(f"{ref_text(ref)} {field} {on}", lambda w: w.panel.blocks.field_widget(field).click(),
                 lambda n: n.use(f"field:{field}", value=str(on).lower()))
         elif isinstance(widget, QtWidgets.QComboBox):
            others = [widget.itemText(i) for i in range(widget.count()) if i != widget.currentIndex()]
            if others:
               chosen = rng.choice(others)
               p.do(f"{ref_text(ref)} {field} ({head}) {chosen!r}",
                    lambda w: w.pick(w.panel.blocks.field_widget(field), chosen),
                    lambda n: n.use(f"field:{field}", value=chosen))
         else:
            new = rng.choice(["3", "1 + 2 * 4", "holder.hp / 2", "odds(1, 4)", ""])

            def type_in(w: Any) -> None:
               edit = w.panel.blocks.field_widget(field)
               edit.setText(new)
               edit.editingFinished.emit()
            p.do(f"{ref_text(ref)} {field} ({head}) {new!r}", type_in, lambda n: n.use(f"field:{field}", value=new))

   # Drops of any statement on, above and below any row.
   where = QtWidgets.QAbstractItemView.DropIndicatorPosition
   for _ in range(int(os.environ.get("DROPS", str(USUAL_DROPS)))):
      rows = [ref for _depth, ref, _text in panel.blocks.rows() if ref[0] != "comment"]
      moved, onto = rng.choice(refs()), rng.choice(rows)
      side = rng.choice(["above", "below", "on"])
      place = {"above": where.AboveItem, "below": where.BelowItem, "on": where.OnItem}[side]

      def drop(w: Any) -> None:
         target = drop_target(onto, w.panel.blocks.node_at(onto), place)
         if target is not None and moved != onto:
            w.panel.blocks.tree.moved.emit(moved[1], *target)

      def native_drop(n: Any) -> None:
         pair = [ref_text(moved), ref_text(onto)]
         n.use("blocks", **({"drop": pair} if side == "on" else {"beside": [*pair, side]}))
      p.do(f"drop {ref_text(moved)} {side} {ref_text(onto)}", drop, native_drop)

   for ref in rng.sample(refs(), 4):
      if ref in refs():
         block(ref)
         for name, call, button in (("up", lambda w: w.panel.blocks.move_selected(-1), "statement.up"),
                                    ("down", lambda w: w.panel.blocks.move_selected(1), "statement.down"),
                                    ("delete", lambda w: w.panel.blocks.delete_selected(), "statement.delete")):
            p.do(f"{name} {ref_text(ref)}", call,
                 lambda n: n.element(button)["enabled"] and n.use(button, press=1))

   # Handlers.
   owner("passive:Insight")

   def choose(w: Any, kind: str, name: str) -> None:
      w.panel.picker.set_choice(kind, name)
      w.panel._picker_changed()

   def hook(n: Any, label: str) -> None:
      element = n.element("hook")
      n.use("hook", value=element["keys"][element["choices"].index(label)])

   p.do("add handler", lambda w: (choose(w, "on", "switch_in"), w.panel.add_handler()),
        lambda n: (hook(n, "on switch_in"), n.use("handler.add", press=1)))
   p.do("per foe", lambda w: w.panel.per_foe.click(), lambda n: n.use("handler.per_foe", value="true"))
   p.do("set hook", lambda w: (choose(w, "on", "turn_start"), w.panel.set_hook()),
        lambda n: (hook(n, "on turn_start"), n.use("handler.set", press=1)))
   p.do("handler up", lambda w: w.panel.move_handler(-1),
        lambda n: n.element("handler.up")["enabled"] and n.use("handler.up", press=1))
   p.do("handler down", lambda w: w.panel.move_handler(1),
        lambda n: n.element("handler.down")["enabled"] and n.use("handler.down", press=1))
   p.do("remove handler", lambda w: w.panel.remove_handler(), lambda n: n.use("handler.remove", press=1))

   # Logic given, taken and added.
   owner("move:Smolder")
   p.do("give logic", lambda w: w.panel.rename_logic("Gale Kick"), lambda n:
        (n.use("logic.give", press=1), n.answer(name="Gale Kick")))
   p.do("remove logic", lambda w: w.panel.remove_logic(), lambda n: n.use("logic.remove", press=1))
   p.do("add logic", lambda w: w.panel.add_logic(), lambda n: n.use("logic.add", press=1))
   for ref in ("volatile:flinch", "item:Tonic", "weather:Storm", "status:Doze"):
      p.python.panel.has_logic.setChecked(False)
      p.python.settle()
      p.native.use("has_logic", value="false")
      if any(r["key"] == ref for r in p.native.element("owners")["rows"]) and not any(
            f"{r.kind}:{r.name}" == ref for r in logic.owners(project)):
         owner(ref)
         p.do(f"add logic to {ref}", lambda w: w.panel.add_logic(), lambda n: n.use("logic.add", press=1))

   # The text.
   owner("move:Night Pulse")
   for name, old, new in (("text", "damage;", "damage;\n      damage;"), ("bad text", "damage;", "damage"),
                          ("good text", "damage\n", "damage;\n")):
      def typed(w: Any) -> None:
         w.panel.set_view("text")
         w.panel.code.setPlainText(w.panel.code.toPlainText().replace(old, new, 1))
         w.panel.commit_text()
      p.do(name, typed, lambda n: n.use("source", value=n.element("source")["value"].replace(old, new, 1)))


def rules(p: Pair) -> None:
   """!Logic > Rules.
   @param p  the two windows
   @return None
   """
   names = [p.python.panel.table.item(r, 0).text() for r in range(p.python.panel.table.rowCount())]
   for row, name in enumerate(names):
      for column, text in ((1, "7 + 5"), (1, p.python.panel.table.item(row, 1).text() + " + 1"), (2, "1"), (3, "90"),
                           (3, "x"), (2, "100"), (1, "7 / nothing")):
         p.do(f"{name} {column} {text!r}", lambda w: w.cell(w.panel.table, row, column, text),
              lambda n: n.use("table", edit=[name, column, text]))
      for _ in range(2):
         p.do("undo", lambda w: w.window.undo(), lambda n: n.send(undo=1))


def pipelines(p: Pair) -> None:
   """!Logic > Pipelines.
   @param p  the two windows
   @return None
   """
   panel = p.python.panel

   def select(row: int) -> None:
      panel.step_list.setCurrentRow(row)
      p.python.settle()
      p.native.use("steps", value=str(row))

   def field(name: str, widget: str, native: str, text: str) -> None:
      p.do(f"{name} {text!r}", lambda w: w.type(getattr(w.panel, widget), text), lambda n: n.use(native, value=text))

   select(3)
   field("expression", "step_expr", "step.expression", "move_power * 2")
   field("expression", "step_expr", "step.expression", "move_power")
   field("lowest", "step_lo", "step.lowest", "1")
   field("highest", "step_hi", "step.highest", "90")
   field("constant highest", "step_hi", "step.highest", "STAGED_CAP")
   field("bad highest", "step_hi", "step.highest", "NOTHING")
   field("no lowest", "step_lo", "step.lowest", "")
   field("no highest", "step_hi", "step.highest", "")
   field("variable", "step_var", "step.variable", "might")
   field("variable", "step_var", "step.variable", "power")
   for kind in ("let", "point", "roll"):
      p.do(f"add {kind}", lambda w: w.panel.add_step(kind), lambda n: n.use(f"step.add.{kind}", press=1))
   field("span", "step_expr", "step.expression", "ROLL_SPAN + 1")
   select(5)
   p.do("point", lambda w: w.pick(w.panel.step_point, "damage"), lambda n: n.use("step.point", value="damage"))
   p.do("up", lambda w: w.panel.move_step(-1), lambda n: n.use("step.up", press=1))
   p.do("down", lambda w: w.panel.move_step(1), lambda n: n.use("step.down", press=1))
   for start, other, side in ((0, 4, "above"), (4, 0, "above"), (2, 7, "below"), (7, 1, "below"), (3, 3, "below")):
      row = other + (side == "below")
      p.do(f"drag {start} {side} {other}", lambda w: w.panel._step_dropped(start, row),
           lambda n: n.use("steps", beside=[str(start), str(other), side]))
   select(4)
   p.do("remove", lambda w: w.panel.remove_step(), lambda n: n.use("step.remove", press=1))
   for name in ("speed", "effect_odds", "recruit_odds", "combine_fee"):
      p.python.pick(panel.pipeline, next(panel.pipeline.itemText(i) for i in range(panel.pipeline.count())
                                         if panel.pipeline.itemText(i).split(" ")[0] == name))
      panel.pipeline.setCurrentIndex(panel.pipeline.currentIndex())
      p.python.settle()
      p.native.use("pipeline", value=name)
      p.do(f"{name}: add", lambda w: w.panel.add_step("let"), lambda n: n.use("step.add.let", press=1))
      p.do(f"{name}: reset", lambda w: w.panel.reset_pipeline(),
           lambda n: name != "speed" and (n.use("reset", press=1), n.last.get("ask") and n.answer()))

   names = [panel.points.item(r, 0).text() for r in range(panel.points.rowCount())]
   at = names.index("damage")
   for column, text in ((2, "item, status, passive"), (2, "item, nothing"), (2, ""), (3, "1"), (4, "9999"), (4, ""),
                        (4, "STAGED_CAP"), (4, "x y")):
      p.do(f"point cell {column} {text!r}", lambda w: w.cell(w.panel.points, at, column, text),
           lambda n: n.use("points", edit=["damage", column, text]))
   p.do("holder", lambda w: w.pick(w.panel.holder_combos[at], "target"),
        lambda n: n.use("points", edit=["damage", 1, "target"]))
   p.do("add point", lambda w: w.panel.add_point("extra"), lambda n:
        (n.use("point.add", press=1), n.answer(name="extra")))
   p.do("add point again", lambda w: w.panel.add_point("extra"), lambda n:
        (n.use("point.add", press=1), n.answer(name="extra")))
   p.do("bad point", lambda w: w.panel.add_point("Bad Name"), lambda n:
        (n.use("point.add", press=1), n.answer(name="Bad Name")))
   for name in ("extra", "weather"):
      p.do(f"remove point {name}", lambda w: w.panel.remove_point(name), lambda n:
           (n.use("points", value=name), n.use("point.remove", press=1)))


def ai(p: Pair) -> None:
   """!Logic > AI.
   @param p  the two windows
   @return None
   """
   panel = p.python.panel
   p.do("add", lambda w: w.panel.add_profile("careful"), lambda n:
        (n.use("profile.add", press=1), n.answer(name="careful")))
   p.do("add again", lambda w: w.panel.add_profile("careful"), lambda n:
        (n.use("profile.add", press=1), n.answer(name="careful")))
   for which in ("rules", "switching", "items"):
      box = panel.boxes[which]
      kinds = [box.choice.itemText(i) for i in range(box.choice.count())]
      for kind in kinds:
         p.do(f"{which}: add {kind}", lambda w: (w.pick(box.choice, kind), box.add_rule()),
              lambda n: (n.use(f"{which}.next", value=kind), n.use(f"{which}.add", press=1)))
         if which == "items" and box.item is not None and box.item.count() > 1:
            other = box.item.itemText(1)
            p.do(f"{which}: item {other}", lambda w: w.pick(box.item, other),
                 lambda n: n.use("items.item", value=other))
         wanted = {
            name: s.maximum() if s.value() != s.maximum() else s.minimum()
            for name, (s, _reset) in box.numbers.items()
         }
         for name, value in wanted.items():
            p.do(f"{which} {kind}: {name} {value}", lambda w: w.step(box.numbers[name][0], value),
                 lambda n: n.use(f"{which}.number:{name}", value=str(value)))
            p.do(
               f"{which} {kind}: {name} default", lambda w: box.set_number(name, None),
               lambda n: n.element(f"{which}.default:{name}")["enabled"] and n.use(f"{which}.default:{name}", press=1))
      p.do(f"{which}: up", lambda w: box.move_rule(-1),
           lambda n: n.element(f"{which}.up")["enabled"] and n.use(f"{which}.up", press=1))
      p.do(f"{which}: down", lambda w: box.move_rule(1),
           lambda n: n.element(f"{which}.down")["enabled"] and n.use(f"{which}.down", press=1))
      p.do(f"{which}: remove", lambda w: box.remove_rule(), lambda n: n.use(f"{which}.remove", press=1))
   p.do("copy", lambda w: w.panel.add_profile("bold", "careful"), lambda n:
        (n.use("profile.copy", press=1), n.answer(name="bold")))
   p.do("up", lambda w: w.panel.move_profile(-1), lambda n: n.use("profile.up", press=1))
   p.do("down", lambda w: w.panel.move_profile(1), lambda n: n.use("profile.down", press=1))
   p.do("default", lambda w: w.panel.set_default(), lambda n: n.use("profile.default", press=1))
   p.do("rename", lambda w: w.panel.rename_profile("wary"), lambda n:
        (n.use("profile.rename", press=1), n.answer(name="wary")))
   p.do("remove", lambda w: w.panel.remove_profile(), lambda n: n.use("profile.remove", press=1))
   for name in panel.names()[:3]:
      p.python.panel.select(name)
      p.python.settle()
      p.native.use("profiles", value=name)
      p.do(f"rename {name}", lambda w: w.panel.rename_profile(name + " II"),
           lambda n: (n.use("profile.rename", press=1), n.answer(name=name + " II")))
      p.do(f"remove {name}", lambda w: w.panel.remove_profile(), lambda n: n.use("profile.remove", press=1))


def bench(p: Pair) -> None:
   """!Logic > Bench: the scenario's form.
   @param p  the two windows
   @return None
   """
   panel = p.python.panel
   p.do("new", lambda w: w.panel.new_scenario("wild"), lambda n:
        (n.use("scenario.new", press=1), n.answer(name="wild")))
   p.do("new again", lambda w: w.panel.new_scenario("wild"), lambda n:
        (n.use("scenario.new", press=1), n.answer(name="wild")))
   for name, widget, native, text in (("name", "name_edit", "form.name", "A duel"), ("description", "description_edit",
                                                                                     "form.description", "Two"),
                                      ("no name", "name_edit", "form.name", "")):
      p.do(name, lambda w: w.type(getattr(w.panel, widget), text), lambda n: n.use(native, value=text))
   p.do("format", lambda w: w.pick(w.panel.format_combo, "Double"), lambda n: n.use("form.format", value="Double"))
   p.do("seed", lambda w: w.step(w.panel.seed_spin, 77), lambda n: n.use("form.seed", value="77"))
   p.do("no escape", lambda w: w.panel.no_escape.click(), lambda n: n.use("form.no_escape", value="true"))
   p.do("owner texts", lambda w: w.panel.owner_texts.click(), lambda n: n.use("form.owner_texts", value="true"))
   p.do("weather", lambda w: w.pick(w.panel.weather_combo, "Storm"), lambda n: n.use("form.weather", value="Storm"))
   p.do("weather turns", lambda w: w.step(w.panel.weather_turns, 4), lambda n: n.use("form.weather_turns", value="4"))
   p.do("no weather", lambda w: w.pick(w.panel.weather_combo, "(none)"),
        lambda n: n.use("form.weather", value="(none)"))
   p.do("usual weather turns", lambda w: w.step(w.panel.weather_turns, 0),
        lambda n: n.use("form.weather_turns", value="0"))

   def table(what: str, row: int, column: int, text: str) -> None:
      tables = {"parties": panel.party_table, "members": panel.member_table, "pokes": panel.poke_table}

      def cell(w: Any) -> None:
         tables[what].setCurrentCell(row, column)
         w.settle()
         tables[what].item(row, column).setText(text)
      p.do(f"{what} {row} {column} {text!r}", cell,
           lambda n: (n.use(f"form.{what}", value=str(row)), n.use(f"form.{what}", edit=[str(row), column, text])))

   table("parties", 1, 3, "")
   for column, text in ((1, "15"), (1, "lots"), (1, ""), (1, "15"), (2, "Tonic"), (3, "Fierce"),
                        (4, "Strike, Flare Claw"), (4, "Strike, Nothing"), (4, ""), (5, "9"), (6, "Scorch"),
                        (7, "mp 3"), (7, "mp"), (7, ""), (0, "Voltmink")):
      table("members", 0, column, text)
   p.do("add member", lambda w: w.panel.add_row("members"), lambda n: n.use("form.members.add", press=1))
   table("members", 1, 1, "3")
   p.do("remove member", lambda w: (w.panel.member_table.setCurrentCell(1, 0), w.panel.remove_row("members")),
        lambda n: (n.use("form.members", value="1"), n.use("form.members.remove", press=1)))
   table("parties", 1, 0, "0")
   table("parties", 1, 1, "human")
   table("parties", 1, 2, "no_exp")
   table("parties", 1, 2, "")
   p.do("add party", lambda w: w.panel.add_row("parties"), lambda n: n.use("form.parties.add", press=1))
   table("parties", 2, 3, "Novice Kit")
   p.do("remove party", lambda w: (w.panel.party_table.setCurrentCell(2, 0), w.panel.remove_row("parties")),
        lambda n: (n.use("form.parties", value="2"), n.use("form.parties.remove", press=1)))
   p.do("add poke", lambda w: w.panel.add_row("pokes"), lambda n: n.use("form.pokes.add", press=1))
   for column, text in ((0, "1"), (1, "1"), (2, "5"), (3, "Scorch"), (4, "2"), (5, "1"), (6, "dazed 2"), (6, "dazed"),
                        (7, "Tonic"), (8, "dazed"), (9, "defence -2"), (9, "defence"), (10, "mp 3"), (2, "x"), (2, "")):
      table("pokes", 0, column, text)
   p.do("remove poke", lambda w: (w.panel.poke_table.setCurrentCell(0, 0), w.panel.remove_row("pokes")),
        lambda n: (n.use("form.pokes", value="0"), n.use("form.pokes.remove", press=1)))
   for text in ("move 1\nswitch 1", "fly away", "first | run\nmove Strike @1", "move Flare Claw @2\nmove 0 | first",
                "# note", ""):
      def type_choices(w: Any) -> None:
         w.panel.choices_edit.setPlainText(text)
         w.panel.stop()
      p.do(f"choices {text!r}", type_choices, lambda n: n.use("form.choices", value=text))
   for text in ("learn_move 0\nswitch_target 1", "choice 2", "choice", "learn_move 0 | choice 1", ""):
      def type_answers(w: Any) -> None:
         w.panel.answers_edit.setPlainText(text)
         w.panel.stop()
      p.do(f"answers {text!r}", type_answers, lambda n: n.use("form.answers", value=text))
   p.do("stop", lambda w: w.pick(w.panel.stop_combo, "turns"), lambda n: n.use("form.stop", value="turns"))
   p.do("stop count", lambda w: w.step(w.panel.stop_count, 9), lambda n: n.use("form.stop_count", value="9"))
   p.do("stop at the end", lambda w: w.pick(w.panel.stop_combo, "end"), lambda n: n.use("form.stop", value="end"))
   for trace in ("vm", "rng"):
      p.do(f"trace {trace}", lambda w: w.panel.trace_checks[trace].click(),
           lambda n: n.use(f"form.trace.{trace}", value="true"))


def scripts(p: Pair) -> None:
   """!The Scripts page.
   @param p  the two windows
   @return None
   """
   from unittest import mock
   from PySide6 import QtWidgets
   from capsule_studio.core import script_words
   window = p.python.window
   p.native.panel = "sources"
   boxes = mock.patch.multiple(QtWidgets.QMessageBox, warning=mock.DEFAULT, question=mock.DEFAULT)
   boxes.start()
   source = next(iter(window.editors))
   code = f"source:{source}"

   def typed(text: str) -> Callable[[Any], None]:
      return lambda w: w.window.editors[source].setPlainText(text)

   start = window.editors[source].toPlainText()
   p.do("typed", typed(start + "\nflag extra;\n"), lambda n: n.use(code, value=start + "\nflag extra;\n"))
   p.do("bad text", typed(start + "\nflag 7;\n"), lambda n: n.use(code, value=start + "\nflag 7;\n"))
   p.do("text again", typed(start), lambda n: n.use(code, value=start))

   def setting(name: str, widget: str, native: str, *texts: str) -> None:
      for text in texts:
         p.do(f"{name} {text!r}", lambda w: w.type(getattr(w.window, widget), text),
              lambda n: n.use(native, value=text))

   setting("game", "game", "game", "gold", "")
   setting("games", "games", "games", "base, gold,,", "")
   setting("assets", "assets", "assets", "../assets.json", "/tmp/else/assets.json", "")
   setting("world", "world", "world", "", "../world.json")
   for name, widget in (("stack_depth", "depth"), ("object_base", "object_base")):
      for value in (1, 0, 1) if name == "object_base" else (1, 4, 2):
         p.do(f"{name} {value}", lambda w: w.step(getattr(w.window, widget), value),
              lambda n: n.use(name, value=str(value)))
   for on in ("false", "true"):
      p.do(f"warn {on}", lambda w: w.window.warn_unused.click(), lambda n: n.use("warn_unused", value=on))
   for switch, box in window.vm_boxes.items():
      for at in (1, 0, 1):
         word = box.itemText(at)
         p.do(f"{switch} {word}", lambda w: w.pick(w.window.vm_boxes[switch], word),
              lambda n: n.use(f"vm:{switch}", value=word))

   def declared(kind: str, name: str, **more: str) -> None:
      def python(w: Any) -> None:
         p_ = w.window.project
         ranged = more.get("ranged") == "true"
         try:
            p_.declare(source, kind, name, more.get("lifetime", "permanent"), more.get("type", "u8"),
                       int(more["lowest"]) if ranged else None, int(more["highest"]) if ranged else None)
         except Exception as problem:   # what the dialog shows
            print("  refused:", problem)
            return
         w.window._sync_editors(source)
      values = {"kind": kind, "name": name, "source": source, **more}
      p.do(f"declare {kind} {name} {more}", python, lambda n: (n.use("declare", press=1), n.answer(**values)))

   declared("flag", "seen_it")
   declared("flag", "seen_it")
   declared("var", "steps_left", lifetime="map", type="u16", ranged="true", lowest="1", highest="500")
   declared("var", "strides", lifetime="daily", type="u8")
   declared("var", "Bad Name", lifetime="permanent", type="u8")

   def rename(old: str, new: str) -> None:
      kind = "flag" if old == "seen_it" else "var"

      def python(w: Any) -> None:
         with mock.patch.object(QtWidgets.QInputDialog, "getText", side_effect=[(old, True), (new, True)]), \
               mock.patch.object(QtWidgets.QMessageBox, "warning"):
            w.window.outline.setCurrentItem(None)
            w.window.rename()
      p.do(f"rename {old} {new}", python, lambda n: (
         n.use("outline", value=f"item:{kind}:{old}"), n.use("rename", press=1), n.answer(new=new)))
   rename("seen_it", "saw_it")
   rename("strides", "steps_left")

   for word in script_words.STATEMENT_TEMPLATES:
      def insert(w: Any) -> None:
         cursor = w.window.editors[source].textCursor()
         cursor.setPosition(0)
         w.window.editors[source].setTextCursor(cursor)
         w.window.insert_statement(word)
      p.do(f"insert {word}", insert, lambda n: (n.send(cursor=[n.name(code), 0]), n.send(command=f"insert:{word}")))
   p.do("text again", typed(start), lambda n: n.use(code, value=start))

   holders = window.placeholders
   p.native.use("side", value="sources\x1dholders")
   window.side_tabs.setCurrentWidget(holders)
   p.python.settle()
   p.do("markup", lambda w: holders.markup.click(),
        lambda n: n.use("markup", value="true" if n.element("markup")["value"] == "false" else "false"))
   p.do("add placeholder", lambda w: holders.add_placeholder("player"), lambda n:
        (n.use("add_placeholder", press=1), n.answer(name="player")))
   p.do("add it again", lambda w: holders.add_placeholder("player"), lambda n:
        (n.use("add_placeholder", press=1), n.answer(name="player")))
   p.do("add another", lambda w: holders.add_placeholder("rival"), lambda n:
        (n.use("add_placeholder", press=1), n.answer(name="rival")))
   from capsule_studio.core import placeholders as model
   names = [holders.table.item(r, 0).text() for r in range(holders.table.rowCount())]
   p.do("rename it", lambda w: w.cell(holders.table,
                                      len(names) - 1, 0, "foe"),
        lambda n: n.use("placeholders", edit=[names[-1], 0, "foe"]))
   p.do("rename a used one", lambda w: w.cell(holders.table, 0, 0, "hero"),
        lambda n: n.use("placeholders", edit=[names[0], 0, "hero"]))
   for kind in model.kinds():
      p.do(f"kind {kind}", lambda w: holders._kind_picked("foe", kind),
           lambda n: n.use("placeholders", edit=["foe", 1, kind]))
      for column, text in ((2, "coins"), (2, "3"), (2, "level"), (3, "1"), (3, "upper"), (3, ""), (4, "6"), (4, "x")):
         item = holders.table.item(holders.table.rowCount() - 1, column)
         if item is not None and item.flags() & p.python.core.Qt.ItemFlag.ItemIsEditable:
            p.do(f"{kind}: cell {column} {text!r}", lambda w: w.cell(holders.table,
                                                                     holders.table.rowCount() - 1, column, text),
                 lambda n: n.use("placeholders", edit=["foe", column, text]))

   def select(w: Any, table: Any, row: int) -> None:
      table.setCurrentCell(row, 0)
      table.selectRow(row)
      w.settle()
   last = holders.table.rowCount() - 1
   p.do("up", lambda w: (select(w, holders.table, last), holders.move_placeholder(-1)),
        lambda n: (n.use("placeholders", value="foe"), n.use("placeholder_up", press=1)))
   p.do("down", lambda w: holders.move_placeholder(1, "foe"), lambda n: n.use("placeholder_down", press=1))
   p.do("remove", lambda w: holders.remove_placeholder("foe"), lambda n:
        (n.use("placeholders", value="foe"), n.use("remove_placeholder", press=1)))
   p.do("remove a used one", lambda w: holders.remove_placeholder("hero"),
        lambda n: (n.use("placeholders", value="hero"), n.use("remove_placeholder", press=1)))
   p.do("add term", lambda w: holders.add_term("item", "Item"), lambda n:
        (n.use("add_term", press=1), n.answer(concept="item", word="Item")))
   for column, text in ((2, "Items"), (1, "Thing"), (2, ""), (1, "")):
      p.do(f"term {column} {text!r}", lambda w: w.cell(holders.terms, 0, column, text),
           lambda n: n.use("terms", edit=["item", column, text]))
   p.do("remove term", lambda w: holders.remove_term("item"), lambda n:
        (n.use("terms", value="item"), n.use("remove_term", press=1)))


## The cases by panel.
CASES: dict[str, Callable[[Pair], None]] = {
   "effects": effects, "rules": rules, "pipelines": pipelines, "ai": ai, "bench": bench, "scripts": scripts,
}


if __name__ == "__main__":
   sys.path.insert(0, str(Path(__file__).resolve().parent))
   sys.exit(run_cases(__doc__, CASES))
