#!/usr/bin/env python3
"""!Drives the Battle page's panels of both editors with the same steps on the same game and compares every saved file
after each step: what is typed, chosen, ticked, moved, refused and undone.

   CAPSULE_ENGINE=ENGINE python3 drive_battle_panels.py --toolkit TOOLKIT --driver DRIVE_PAGE --work FOLDER [PANEL...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Callable

from panel_driver import Pair, script_window

## More undo steps than any panel's case makes.
UNDO_STEPS = 60


def nursery(p: Pair) -> None:
   """!Structure > Nursery.
   @param p  the two windows
   @return None
   """
   farm_fee = "100 * levels_gained + 50"
   p.do("egg name", lambda w: w.type(w.panel.egg_name, "Seed"), lambda n: n.use("egg.name", value="Seed"))
   p.do("egg sprite", lambda w: w.type(w.panel.egg_sprite, "sprite:emberkit"),
        lambda n: n.use("egg.sprite", value="sprite:emberkit"))
   p.do("no egg sprite", lambda w: w.type(w.panel.egg_sprite, ""), lambda n: n.use("egg.sprite", value=""))
   p.do("hatch script", lambda w: w.pick(w.panel.egg_combos["hatch_script"], "(none)"),
        lambda n: n.use("egg.hatch_script", value="(none)"))
   p.do("egg counter", lambda w: w.pick(w.panel.egg_combos["counter"], "form"),
        lambda n: n.use("egg.counter", value="form"))
   p.do("gain", lambda w: w.panel.gain.click(), lambda n: n.use("nursery.gain", value="true"))
   p.do("own gain", lambda w: w.type(w.panel.values["gain"], "steps / 2"),
        lambda n: n.use("nursery.gain.value", value="steps / 2"))
   p.do("fee", lambda w: w.panel.fee.click(), lambda n: n.use("nursery.fee", value="true"))
   p.do("own fee", lambda w: w.type(w.panel.values["fee"], farm_fee),
        lambda n: n.use("nursery.fee.value", value=farm_fee))
   p.do("bad fee", lambda w: w.type(w.panel.values["fee"], "100 *"),
        lambda n: n.use("nursery.fee.value", value="100 *"))
   p.do("slots", lambda w: w.step(w.panel.slots, 3), lambda n: n.use("nursery.slots", value="3"))
   p.do("odds", lambda w: w.step(w.panel.scale, 1000), lambda n: n.use("nursery.odds_scale", value="1000"))
   p.do("add", lambda w: w.panel.add_button.click(), lambda n: n.use("add", press=1))
   p.do("name", lambda w: w.type(w.panel.name, "farm"), lambda n: n.use("nursery.name", value="farm"))
   p.do("second's fee", lambda w: w.panel.fee.click(), lambda n: n.use("nursery.fee", value="true"))
   p.do("up", lambda w: w.panel.up_button.click(), lambda n: n.use("up", press=1))
   p.do("check", lambda w: w.pick(w.panel.check, "bond"), lambda n: n.use("nursery.check", value="bond"))
   p.do("remove", lambda w: w.panel.remove_button.click(), lambda n: n.use("remove", press=1))
   for row in range(0, p.python.panel.refusals.rowCount(), 3):
      p.do(f"refusal {row}", lambda w, r=row: w.tick(w.panel.refusals.item(r, 2), True),
           lambda n, r=row: n.use("refusals", edit=[n.element("refusals")["rows"][r]["key"], 2, "true"]))
   p.do("transfer", lambda w: w.pick(w.panel.transfer, "hatch"), lambda n: n.use("transfer", value="hatch"))
   p.do("eggs off, refused", lambda w: w.panel.has_eggs.click(), lambda n: n.use("has_eggs", value="false"))
   p.do("no nursery", lambda w: w.panel.has_nursery.click(), lambda n: n.use("has_nursery", value="false"))
   p.do("nursery again", lambda w: w.panel.has_nursery.click(), lambda n: n.use("has_nursery", value="true"))


def turn(p: Pair) -> None:
   """!Structure > Turn.
   @param p  the two windows
   @return None
   """
   p.do("bracket", lambda w: w.step(w.panel.brackets["run"], 7), lambda n: n.use("bracket.run", value="7"))
   p.do("move priority off", lambda w: w.panel.move_priority.click(), lambda n: n.use("move_priority", value="false"))
   p.do("move bracket", lambda w: w.step(w.panel.brackets["move"], 3), lambda n: n.use("bracket.move", value="3"))
   p.do("move priority on", lambda w: w.panel.move_priority.click(), lambda n: n.use("move_priority", value="true"))
   p.do("tie", lambda w: w.pick(w.panel.choices["tie"][0], "position"),
        lambda n: n.use("setting.tie", value="position"))
   p.do("switch in", lambda w: w.pick(w.panel.choices["switching.switch_in"][0], "send_out"),
        lambda n: n.use("setting.switching.switch_in", value="send_out"))
   last = p.python.panel.order.count() - 1

   def up(w: object) -> None:
      w.panel.order.setCurrentRow(last)
      w.panel.move_source(-1)

   def native_up(n: object) -> None:
      n.use("order", value=n.element("order")["rows"][last]["key"])
      n.use("order.up", press=1)
   p.do("source up", up, native_up)

   def drag(w: object) -> None:
      order = [w.panel.order.item(i).text() for i in range(last + 1)]
      order.insert(1, order.pop(3))
      w.panel._run("Effect order", lambda: __import__("capsule_studio.core.structure.turn", fromlist=["x"])
                   .set_effect_order(w.panel.battle_doc(), order))

   def native_drag(n: object) -> None:
      keys = [r["key"] for r in n.element("order")["rows"]]
      n.use("order", beside=[keys[3], keys[1], "above"])
   p.do("source dragged", drag, native_drag)
   p.do("eggs", lambda w: w.panel.allow_eggs.click(), lambda n: n.use("allow_eggs", value="true"))

   def phase(w: object, at: int) -> None:
      w.panel.phases.setCurrentRow(at)
      w.settle()

   p.do("effect order of a phase", lambda w: (phase(w, 1), w.panel.use_order.click()),
        lambda n: (n.use("phases", value="1"), n.use("use_order", value="true")))
   p.do("phase sources", lambda w: w.panel.use_order.click(), lambda n: n.use("use_order", value="false"))
   p.do("source off", lambda w: w.tick(w.panel.sources.item(2), False),
        lambda n: n.use("sources", tick=[n.element("sources")["rows"][2]["key"], False]))
   p.do("effect order again", lambda w: w.panel.use_order.click(), lambda n: n.use("use_order", value="true"))
   p.do("phase down", lambda w: w.panel.move_phase(1), lambda n: n.use("phase.down", press=1))
   p.do("phase dragged", lambda w: w.panel._phase_dragged(3, 0), lambda n: n.use("phases", beside=["3", "0", "above"]))
   p.do("needed phase", lambda w: (phase(w, 1), w.panel.remove_phase()),
        lambda n: (n.use("phases", value="1"), n.use("phase.remove", press=1)))
   p.do("add phase", lambda w: (phase(w, 1), w.pick(w.panel.phase_kind, "sides"), w.panel.add_phase("sides")),
        lambda n: (n.use("phases", value="1"), n.use("phase.kind", value="sides"), n.use("phase.add", press=1)))
   p.do("phase each", lambda w: (phase(w, 2), w.pick(w.panel.each, w.panel.each.itemText(1))),
        lambda n: (n.use("phases", value="2"), n.use("each", value=n.element("each")["choices"][1])))
   p.do("remove phase", lambda w: (phase(w, 2), w.panel.remove_phase()),
        lambda n: (n.use("phases", value="2"), n.use("phase.remove", press=1)))
   for key in ("end_of_turn", "brackets", "effect_order"):
      p.do(f"reset {key}", lambda w, k=key: w.panel.reset(k), lambda n, k=key: n.use(f"reset.{k}", press=1))


def recruit(p: Pair) -> None:
   """!Structure > Recruit.
   @param p  the two windows
   @return None
   """
   p.do("checks", lambda w: w.step(w.panel.checks, 5), lambda n: n.use("checks", value="5"))
   p.do("no rate", lambda w: w.pick(w.panel.rate, "(none)"), lambda n: n.use("rate", value="(none)"))
   p.do("rate", lambda w: w.pick(w.panel.rate, "recruit_rate"), lambda n: n.use("rate", value="recruit_rate"))
   p.do("owned", lambda w: w.pick(w.panel.owned, "allow"), lambda n: n.use("owned", value="allow"))
   p.do("item role", lambda w: w.pick(w.panel.item_role, "held_item"), lambda n: n.use("item_role", value="held_item"))
   p.do("bad item role", lambda w: w.pick(w.panel.item_role, "moves"), lambda n: n.use("item_role", value="moves"))
   for key in ("status", "resources"):
      p.do(f"keep {key}", lambda w, k=key: w.panel.keep[k].click(),
           lambda n, k=key: n.use(f"keep.{k}", value="false" if n.element(f"keep.{k}")["value"] == "true" else "true"))
   for key in ("refused", "no_room"):
      p.do(f"consumes {key}",
           lambda w, k=key: w.panel.consumes[k].click(),
           lambda n, k=key: n.use(f"consumes.{k}", value="true"))
   p.do("bonus", lambda w: w.cell(w.panel.bonus, 2, 1, "30"),
        lambda n: n.use("bonuses", edit=[n.element("bonuses")["rows"][2]["key"], 1, "30"]))
   p.do("bad bonus", lambda w: w.cell(w.panel.bonus, 2, 1, "x"),
        lambda n: n.use("bonuses", edit=[n.element("bonuses")["rows"][2]["key"], 1, "x"]))
   p.do("no bonus", lambda w: w.cell(w.panel.bonus, 2, 1, ""),
        lambda n: n.use("bonuses", edit=[n.element("bonuses")["rows"][2]["key"], 1, ""]))
   p.do("message", lambda w: w.pick(w.panel.messages["check"], "(none)"),
        lambda n: n.use("message.check", value="(none)"))
   p.do("break free", lambda w: w.type(w.panel.break_free, "orb_free, orb_wobble"),
        lambda n: n.use("break_free", value="orb_free, orb_wobble"))
   p.do("bad break free", lambda w: w.type(w.panel.break_free, "nothing_such"),
        lambda n: n.use("break_free", value="nothing_such"))
   p.do("eggs", lambda w: w.panel.allow_eggs.click(), lambda n: n.use("allow_eggs", value="true"))
   p.do("disable, refused", lambda w: w.panel.disable_button.click(), lambda n: n.use("disable", press=1))


def storage(p: Pair) -> None:
   """!Structure > Storage.
   @param p  the two windows
   @return None
   """
   p.do("name", lambda w: w.cell(w.panel.table, 2, 1, "Cave"), lambda n: n.use("table", edit=["2", 1, "Cave"]))
   p.do("empty name", lambda w: w.cell(w.panel.table, 2, 1, ""), lambda n: n.use("table", edit=["2", 1, ""]))
   p.do("fewer", lambda w: w.step(w.panel.count, 3), lambda n: n.use("box_count", value="3"))
   p.do("more", lambda w: w.step(w.panel.count, 5), lambda n: n.use("box_count", value="5"))
   p.do("size", lambda w: w.step(w.panel.size, 20), lambda n: n.use("box_size", value="20"))
   p.do("too much", lambda w: w.step(w.panel.size, 4096), lambda n: n.use("box_size", value="4096"))
   p.do("pattern", lambda w: w.type(w.panel.pattern, "Crate {n}"), lambda n: n.use("names", value="Crate {n}"))
   p.do("same pattern", lambda w: w.type(w.panel.pattern, "Crate"), lambda n: n.use("names", value="Crate"))
   p.do("disable", lambda w: w.panel.disable_button.click(), lambda n: n.use("disable", press=1))
   p.do("enable", lambda w: w.panel.enable_button.click(), lambda n: n.use("enable", press=1))


def step_effects(p: Pair) -> None:
   """!Structure > Step effects.
   @param p  the two windows
   @return None
   """
   def select(w: object, at: int) -> None:
      w.panel.list.setCurrentRow(at)
      w.settle()

   p.do("label", lambda w: (select(w, 0), w.type(w.panel.label, "Poison")), lambda n: n.use("label", value="Poison"))
   p.do("every", lambda w: w.step(w.panel.every, 9), lambda n: n.use("every", value="9"))
   p.do("damage", lambda w: w.pick(w.panel.damage, "faint"), lambda n: n.use("damage", value="faint"))
   p.do("message", lambda w: w.pick(w.panel.messages["hurt"], "orb_free"),
        lambda n: n.use("message.hurt", value="orb_free"))
   p.do("no message", lambda w: w.pick(w.panel.messages["survived"], "(none)"),
        lambda n: n.use("message.survived", value="(none)"))
   p.do("script", lambda w: w.pick(w.panel.script, "welcome"), lambda n: n.use("script", value="welcome"))
   p.do("add", lambda w: w.panel.add_effect("sand"), lambda n: (n.use("add", press=1), n.answer(name="sand")))
   p.do("add twice", lambda w: w.panel.add_effect("sand"), lambda n: (n.use("add", press=1), n.answer(name="sand")))
   p.do("down", lambda w: w.panel.move_effect(1), lambda n: n.use("down", press=1))
   p.do("rename", lambda w: w.panel.rename_effect("dust"), lambda n: (n.use("rename", press=1), n.answer(name="dust")))
   p.do("remove", lambda w: w.panel.remove_effect(), lambda n: n.use("remove", press=1))
   p.do("rename with logic", lambda w: (select(w, 0), w.panel.rename_effect("venom")),
        lambda n: (n.use("effects", value="blight"), n.use("rename", press=1), n.answer(name="venom")))
   p.do("remove, refused", lambda w: (select(w, 2), w.panel.remove_effect()),
        lambda n: (n.use("effects", value=n.element("effects")["rows"][2]["key"]), n.use("remove", press=1)))


def growth(p: Pair) -> None:
   """!Structure > Growth & training (ui/editors/structure/transformation.py).
   @param p  the two windows
   @return None
   """
   for key in ("level_up", "trade", "script"):
      p.do(
         f"cancel {key}",
         lambda w, k=key: w.panel.cancel[k].click(),
         lambda n, k=key: n.use(f"cancel.{k}", value="false"
                                if n.element(f"cancel.{k}")["value"] == "true" else "true"))
   p.do("blocked", lambda w: w.type(w.panel.blocked, "-"), lambda n: n.use("blocked", value="-"))
   p.do("blocked field", lambda w: w.type(w.panel.blocked, "kin"), lambda n: n.use("blocked", value="kin"))
   p.do("blocked off", lambda w: w.type(w.panel.blocked, ""), lambda n: n.use("blocked", value=""))
   p.do("learn", lambda w: w.panel.learn.click(), lambda n: n.use("learn", value="false"))
   p.do("form role", lambda w: w.pick(w.panel.form_role, "(none)"), lambda n: n.use("form_role", value="(none)"))
   values = "day, morning, evening, night"
   p.do("values", lambda w: w.cell(w.panel.contexts, 0, 2, values),
        lambda n: (n.use("contexts", edit=["time_of_day", 2, values]), n.last.get("ask") and n.answer()))
   p.do("add context", lambda w: w.panel.add_context("altitude", ""),
        lambda n: (n.use("context.add", press=1), n.answer(name="altitude", values="")))
   p.do("range", lambda w: w.cell(w.panel.contexts, 1, 2, "0,9"),
        lambda n: n.use("contexts", edit=["altitude", 2, "0,9"]))
   p.do("negative range", lambda w: w.cell(w.panel.contexts, 1, 2, "-4,9"),
        lambda n: n.use("contexts", edit=["altitude", 2, "-4,9"]))
   p.do("default", lambda w: w.cell(w.panel.contexts, 1, 3, "4"),
        lambda n: n.use("contexts", edit=["altitude", 3, "4"]))
   p.do("bad default", lambda w: w.cell(w.panel.contexts, 1, 3, "99"),
        lambda n: n.use("contexts", edit=["altitude", 3, "99"]))
   p.do("names", lambda w: w.cell(w.panel.contexts, 1, 2, "low, high"),
        lambda n: (n.use("contexts", edit=["altitude", 2, "low, high"]), n.last.get("ask") and n.answer()))
   p.do("named default", lambda w: w.cell(w.panel.contexts, 1, 3, "high"),
        lambda n: n.use("contexts", edit=["altitude", 3, "high"]))

   def remove(w: object) -> None:
      w.panel.contexts.selectRow(1)
      w.panel.remove_context()
   p.do("remove context", remove, lambda n: (n.use("contexts", value="altitude"), n.use("context.remove", press=1)))
   p.do("stat cap", lambda w: w.step(w.panel.stat_cap, 20), lambda n: n.use("stat_cap", value="20"))
   p.do("total cap", lambda w: w.step(w.panel.total_cap, 50), lambda n: n.use("total_cap", value="50"))
   p.do("point", lambda w: w.pick(w.panel.point, "odds"), lambda n: n.use("point", value="odds"))
   p.do("gain", lambda w: w.pick(w.panel.gain, "damage_base"), lambda n: n.use("gain", value="damage_base"))
   p.do("yield", lambda w: w.panel.set_yield_field("hp", None), lambda n: n.use("yields", edit=["hp", 1, "(none)"]))
   p.do("yield field", lambda w: w.panel.set_yield_field("hp", "kin"), lambda n: n.use("yields", edit=["hp", 1, "kin"]))
   p.do("training off", lambda w: w.panel.training_on.click(), lambda n: n.use("training", value="false"))
   p.do("training on", lambda w: w.panel.training_on.click(), lambda n: n.use("training", value="true"))


def progression(p: Pair) -> None:
   """!Structure > Progression.
   @param p  the two windows
   @return None
   """
   expression = "seed_lo % 7 + element"

   def select(w: object, at: int) -> None:
      w.panel.table.selectRow(at)
      w.settle()

   p.do("on full", lambda w: w.pick(w.panel.policy["learn.on_full"], "request"),
        lambda n: n.use("learn.on_full", value="request"))
   p.do("share", lambda w: w.pick(w.panel.policy["exp_policy.share"], "party"),
        lambda n: n.use("exp_policy.share", value="party"))
   p.do("party size", lambda w: w.step(w.panel.party_size, 5), lambda n: n.use("party_size", value="5"))
   p.do("move slots", lambda w: w.step(w.panel.move_slots, 5), lambda n: n.use("move_slots", value="5"))
   p.do("add", lambda w: (select(w, 3), w.pick(w.panel.new_role, "owner_id"), w.panel.add_entry("owner_id")),
        lambda n: (n.use("entries", value="3"), n.use("new_role", value="owner_id"), n.use("add", press=1)))
   p.do("order", lambda w: w.pick(w.panel.order, "low_first"), lambda n: n.use("entry.order", value="low_first"))
   p.do("range", lambda w: w.type(w.panel.hi, "99"), lambda n: n.use("entry.high", value="99"))
   p.do("constant", lambda w: w.pick(w.panel.way, "constant"), lambda n: n.use("entry.way", value="constant"))
   p.do("constant value", lambda w: w.type(w.panel.constant, "77"), lambda n: n.use("entry.constant", value="77"))
   p.do("bad constant", lambda w: w.type(w.panel.constant, "-1"), lambda n: n.use("entry.constant", value="-1"))
   p.do("derived", lambda w: w.pick(w.panel.way, "derived"), lambda n: n.use("entry.way", value="derived"))
   p.do("expression", lambda w: w.type(w.panel.expr, expression), lambda n: n.use("entry.expression", value=expression))
   p.do("its range", lambda w: w.type(w.panel.expr_range, "0 9"), lambda n: n.use("entry.range", value="0 9"))
   p.do("bad range", lambda w: w.type(w.panel.expr_range, "0 x"), lambda n: n.use("entry.range", value="0 x"))
   p.do("no range", lambda w: w.type(w.panel.expr_range, ""), lambda n: n.use("entry.range", value=""))
   p.do("bad expression", lambda w: w.type(w.panel.expr, "nothing + 1"),
        lambda n: n.use("entry.expression", value="nothing + 1"))
   p.do("up", lambda w: w.panel.move_entry(-1), lambda n: n.use("up", press=1))
   p.do("down", lambda w: w.panel.move_entry(1), lambda n: n.use("down", press=1))
   p.do("role", lambda w: w.pick(w.panel.role, "pp"), lambda n: n.use("entry.role", value="pp"))
   p.do("remove", lambda w: w.panel.remove_entry(), lambda n: n.use("remove", press=1))
   p.do("engine's", lambda w: w.panel.reset_generation(), lambda n: n.use("reset", press=1))


def stats(p: Pair) -> None:
   """!Structure > Stats.
   @param p  the two windows
   @return None
   """
   from capsule_studio.ui.editors.structure.stats import STAT_COLUMNS
   columns = [c[0] for c in STAT_COLUMNS]
   names = [p.python.panel.table.item(r, 0).text() for r in range(p.python.panel.table.rowCount())]

   def select(w: object, name: str) -> None:
      w.panel.table.selectRow([w.panel.table.item(r, 0).text() for r in range(w.panel.table.rowCount())].index(name))
      w.settle()

   def typed(column: str, row: str, text: str) -> Callable[[Pair], bool]:
      at = columns.index(column)
      rows = [p.python.panel.table.item(r, 0).text() for r in range(p.python.panel.table.rowCount())]
      return p.do(f"{column} of {row}: {text}", lambda w: w.cell(w.panel.table, rows.index(row), at, text),
                  lambda n: n.use("table", edit=[row, at, text]))

   typed("label", names[1], "Might")
   typed("short", names[1], "MI")
   typed("name", names[1], "might")
   typed("name", names[2], "might")
   typed("name", names[2], "Bad Name")
   flags = [
      c for c in columns if p.python.panel.table.item(2, columns.index(c)) is not None
      and p.python.panel.table.item(2, columns.index(c)).data(p.python.core.Qt.ItemDataRole.CheckStateRole) is not None
   ]
   for column in flags:
      at = columns.index(column)
      for row in (0, 2):
         key = p.python.panel.table.item(row, 0).text()
         on = p.python.panel.table.item(row, at).checkState() != p.python.core.Qt.CheckState.Checked
         p.do(f"{column} of {key}", lambda w: w.tick(w.panel.table.item(row, at), on),
              lambda n: n.use("table", edit=[key, at, str(on).lower()]))
   combo = p.python.panel.formula_combos[2]
   other = next(combo.itemText(i) for i in range(combo.count()) if i != combo.currentIndex())
   key = p.python.panel.table.item(2, 0).text()
   p.do(f"formula {other}", lambda w: w.pick(w.panel.formula_combos[2], other),
        lambda n: n.use("table", edit=[key, columns.index("formula"), other]))
   p.do("add", lambda w: (select(w, "might"), w.panel.add_stat("luck")),
        lambda n: (n.use("table", value="might"), n.use("add", press=1), n.answer(name="luck")))
   typed("transfer", "luck", "0x77")
   typed("transfer", "luck", "nonsense")
   p.do("up", lambda w: (select(w, "luck"), w.panel.move_stat(-1)), lambda n:
        (n.use("table", value="luck"), n.use("up", press=1)))
   p.do("rename", lambda w: w.panel.rename_stat("fortune"), lambda n:
        (n.use("rename", press=1), n.answer(name="fortune")))
   p.do("remove", lambda w: w.panel.remove_stat(), lambda n:
        (n.use("remove", press=1), n.last.get("ask") and n.answer()))
   p.do("remove used", lambda w: (select(w, names[0]), w.panel.remove_stat()),
        lambda n: (n.use("table", value=names[0]), n.use("remove", press=1)))


def passive_slots(p: Pair) -> None:
   """!Structure > Passive slots.
   @param p  the two windows
   @return None
   """
   def select(w: object, at: int) -> None:
      w.panel.table.selectRow(at)
      w.settle()

   def maybe(n: object) -> None:
      if n.last.get("ask"):
         n.answer()

   p.do("name", lambda w: w.cell(w.panel.table, 1, 1, "other"), lambda n: n.use("table", edit=["second", 1, "other"]))
   p.do("same name", lambda w: w.cell(w.panel.table, 1, 1, "first"),
        lambda n: n.use("table", edit=["other", 1, "first"]))
   p.do("rolled", lambda w: w.tick(w.panel.table.item(2, 2), True),
        lambda n: n.use("table", edit=["hidden", 2, "true"]))
   p.do("all unrolled", lambda w: [w.tick(w.panel.table.item(r, 2), False) for r in range(3)],
        lambda n: [n.use("table", edit=[k, 2, "false"]) for k in ("first", "other", "hidden")])
   p.do("up", lambda w: (select(w, 2), w.panel.move_slot(-1)),
        lambda n: (n.use("table", value="hidden"), n.use("up", press=1), maybe(n)))
   p.do("add", lambda w: w.panel.add_slot("third"), lambda n: (n.use("add", press=1), n.answer(name="third")))
   p.do("rename", lambda w: w.panel.rename_slot("extra"), lambda n: (n.use("rename", press=1), n.answer(name="extra")))
   p.do("remove", lambda w: w.panel.remove_slot(), lambda n: (n.use("remove", press=1), maybe(n)))
   p.do("remove used", lambda w: (select(w, 0), w.panel.remove_slot()),
        lambda n: (n.use("table", value="first"), n.use("remove", press=1), maybe(n)))


def pockets(p: Pair) -> None:
   """!Structure > Pockets.
   @param p  the two windows
   @return None
   """
   names = p.python.panel.names()

   def select(w: object, at: int) -> None:
      w.panel.table.selectRow(at)
      w.settle()

   for column, text in ((2, "Round things"), (3, "12"), (4, "9"), (3, "0"), (3, "x"), (4, ""), (1, "spheres")):
      p.do(f"cell {column} {text!r}", lambda w: w.cell(w.panel.table, 1, column, text),
           lambda n: n.use("table", edit=[names[1], column, text]))
   p.do("sort", lambda w: (select(w, 1), w.pick(w.panel.sort, "name")),
        lambda n: n.use("table", edit=["spheres", 5, "name"]))
   p.do("add", lambda w: w.panel.add_pocket("keys"),
        lambda n: (n.use("table", value="spheres"), n.use("add", press=1), n.answer(name="keys")))
   p.do("up", lambda w: w.panel.move_pocket(-1), lambda n: n.use("up", press=1))
   p.do("remove", lambda w: w.panel.remove_pocket(), lambda n: n.use("remove", press=1))
   p.do("remove used", lambda w: (select(w, 0), w.panel.remove_pocket()),
        lambda n: (n.use("table", value=names[0]), n.use("remove", press=1)))


def species_fields(p: Pair) -> None:
   """!Structure > Species fields.
   @param p  the two windows
   @return None
   """
   def select(w: object, at: int) -> None:
      w.panel.table.selectRow(at)
      w.settle()

   def add(w: object) -> None:
      select(w, 0)
      w.panel.new_name.setText("weight")
      w.panel.new_width.setValue(9)
      w.panel.new_default.setValue(300)
      w.panel.add_field()

   p.do(
      "add", add, lambda n:
      (n.use("table", value="recruit_rate"), n.use("new.name", value="weight"), n.use("new.width", value="9"),
       n.use("new.default", value="300"), n.use("new.add", press=1)))
   for column, text in ((3, "90"), (3, ""), (2, "10"), (2, "nothing"), (2, "4"), (1, "mass"), (1, "recruit_rate")):
      name = p.python.panel.table.item(1, 1).text()
      p.do(f"cell {column} {text!r}", lambda w: w.cell(w.panel.table, 1, column, text),
           lambda n: n.use("table", edit=[name, column, text]))
   p.do("down", lambda w: (select(w, 1), w.panel.move_field(1)), lambda n:
        (n.use("table", value="mass"), n.use("down", press=1)))
   p.do("remove", lambda w: w.panel.remove_field(), lambda n:
        (n.use("remove", press=1), n.last.get("ask") and n.answer()))
   p.do("remove used", lambda w: (select(w, 0), w.panel.remove_field()),
        lambda n: (n.use("table", value="recruit_rate"), n.use("remove", press=1)))


def record(p: Pair) -> None:
   """!Structure > Record.
   @param p  the two windows
   @return None
   """
   from capsule_studio.ui.editors.structure.record import ROLE_COLUMN

   def names() -> list[str]:
      return [r["name"] for r in p.python.panel._rows]

   def typed(role: str, key: str, text: str) -> None:
      p.do(f"{key} of {role}: {text!r}", lambda w: w.cell(w.panel.table, names().index(role), ROLE_COLUMN[key], text),
           lambda n: (n.use("table", edit=[role, ROLE_COLUMN[key], text]), n.last.get("ask") and n.answer()))

   def select(name: str) -> Callable[[object], None]:
      def chosen(w: object) -> None:
         w.panel.table.selectRow(names().index(name))
         w.panel.selected = name
         w.settle()
      return chosen

   p.do("party size, refused", lambda w: w.step(w.panel.party_size, 1), lambda n: n.use("party_size", value="1"))
   p.do("move slots", lambda w: w.step(w.panel.move_slots, 7), lambda n: n.use("move_slots", value="7"))
   typed("stat_genes", "width", "3")
   typed("level", "width", "9")
   typed("level", "width", "x")
   typed("level", "width", "0x8")

   def add(w: object) -> None:
      select("current_mp")(w)
      w.panel.c_name.setText("gender")
      w.panel.c_width.setValue(2)
      w.panel.c_count.setValue(1)
      w.panel.c_default.setText("1")
      w.panel.add_custom_from_form()

   p.do("add custom", add, lambda n: (
      n.use("table", value="current_mp"), n.use("custom.name", value="gender"), n.use("custom.width", value="2"),
      n.use("custom.count", value="1"), n.use("custom.default", value="1"), n.use("custom.add", press=1)))

   def apply(w: object) -> None:
      w.panel.c_name.setText("sex")
      w.panel.c_count.setValue(2)
      w.panel.c_default.setText("0x3")
      w.panel.apply_form()

   p.do("apply", apply, lambda n: (n.use("custom.name", value="sex"), n.use("custom.count", value="2"),
                                   n.use("custom.default", value="0x3"), n.use("custom.apply", press=1)))
   typed("sex", "default", "2")
   typed("sex", "default", "")
   typed("sex", "count", "3")
   typed("sex", "name", "bond")
   typed("sex", "name", "gender")
   p.do("dragged", lambda w: w.panel._dropped(names().index("gender"), 2),
        lambda n: n.use("table", drop=["gender", n.element("table")["rows"][2]["key"]]))
   p.do("up", lambda w: (select("trait")(w), w.panel.move_role(-1)), lambda n:
        (n.use("table", value="trait"), n.use("up", press=1)))
   p.do("engine role", lambda w: (w.pick(w.panel.engine_choice, "stat_awaken"), w.panel.add_engine_role()),
        lambda n: (n.use("engine", value="stat_awaken"), n.use("engine.add", press=1)))
   p.do("remove", lambda w: w.panel.remove_role(), lambda n:
        (n.use("remove", press=1), n.last.get("ask") and n.answer()))
   p.do("remove, refused", lambda w: (select("level")(w), w.panel.remove_role()),
        lambda n: (n.use("table", value="level"), n.use("remove", press=1), n.last.get("ask") and n.answer()))
   stored = ROLE_COLUMN["stored"]
   for role in ("gender", "level"):
      p.do(f"{role} unstored", lambda w, r=role: w.tick(w.panel.table.item(names().index(r), stored), False),
           lambda n, r=role: (n.use("table", edit=[r, stored, "false"]), n.last.get("ask") and n.answer()))
   box = p.python.panel.transfer_box.table
   for row, column, text in ((0, 1, "3"), (0, 2, "5"), (1, 3, "7"), (0, 2, ""), (0, 3, ""), (1, 3, "x"), (1, 3, "9999"),
                             (1, 3, "")):
      stat = box.item(row, 0).text()
      p.do(f"transfer default {stat} {column} {text!r}",
           lambda w: w.cell(w.panel.transfer_box.table, row, column, text),
           lambda n: n.use("defaults", edit=[stat, column, text]))


## The cases by panel.
CASES: dict[str, Callable[[Pair], None]] = {
   "nursery": nursery, "turn": turn, "recruit": recruit, "storage": storage, "step_effects": step_effects,
   "growth_training": growth, "progression": progression, "stats": stats, "passive_slots": passive_slots,
   "pockets": pockets, "species_fields": species_fields, "record": record,
}


def run_cases(said: str | None, cases: dict[str, Callable[[Pair], None]]) -> int:
   """!Runs the cases the arguments name, or all.
   @param said   what the program does
   @param cases  the cases by panel ("scripts": on the script editors)
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=said)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--driver", type=Path, required=True)
   parser.add_argument("--work", type=Path, required=True)
   parser.add_argument("panels", nargs="*")
   args = parser.parse_args()
   os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
   sys.path[:0] = [str(args.toolkit / "editor"), str(args.toolkit / "editor" / "tests")]
   from PySide6 import QtCore, QtWidgets
   from sample_data import make_field_game
   QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                            str(args.work / "settings"))
   app = QtWidgets.QApplication([])

   def scripts_of(root: Path) -> Path:
      """!Makes a game.
      @param root  its folder
      @return its scripts' manifest
      """
      make_field_game(root)
      project = root / "reference" / "project.json"
      return root / json.loads(project.read_text(encoding="utf-8"))["scripts"]

   count = same = changed = 0
   for name in args.panels or cases:
      is_scripts = name == "scripts"
      pair = (Pair(args.work, name, args.driver, scripts_of, "scripts", script_window) if is_scripts else
              Pair(args.work, name, args.driver, make_field_game))
      if not is_scripts:
         pair.show(name)
      cases[name](pair)
      if not is_scripts:
         pair.undo_all(UNDO_STEPS)
      pair.close()
      print(f"{name}: {pair.same} of {pair.count} steps do the same ({pair.changed} changed a file)")
      count, same, changed = count + pair.count, same + pair.same, changed + pair.changed
   print(f"{same} of {count} steps do the same ({changed} changed a file)")
   del app
   return int(same != count)


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES))
