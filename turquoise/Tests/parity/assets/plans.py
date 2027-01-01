"""!Compares screen plans: changes, checks, video memory, pictures at every moment of a fade, and the C++ export."""
from __future__ import annotations

import random
from collections.abc import Iterator
from pathlib import Path

from .common import WORDED, Case, Json, JsonDict, Samples, Session, damaged, same
from .screens import canvas

## Changes made to one plan, one after another, and plans with something wrong in them.
STEPS, BROKEN = 30, 60
NAMES = ("menu", "map_view", "Bad", "", "a1", "two words", "title")
FADES: tuple[Json, ...] = ("none", "to_black", "from_black", "to_white", "from_white", "other", None, [],
                           {"mask": "bg"}, {"mask": "obj", "delay": 2, "from": 16, "to": 0, "color": "#ff00ff"}, {"mask": 5, "delay": -3},
                           {"mask": "none"}, {"mask": -1}, {"delay": 200}, {"from": 17}, {"to": True}, {"speed": 1}, {"color": 31, "to": 5})
JUNK: tuple[Json, ...] = (None, True, False, -1, 0, 1, 3, 7, 33, 5000, 70000, "", "x", "7", "0x3", "on", "tiles:WIDE", "obj", 1.5, [])


class Plans:
   """!The Python editor's screen plans."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and writes a game with plans.
      @param samples  the samples
      """
      from capsule_studio.core import screen_plans
      from capsule_studio.core.document import Document
      self.samples, self.plans = samples, screen_plans
      rng = random.Random(4)
      samples.write("plans/raw.4bpp", bytes(rng.randrange(256) if n % 96 > 20 else 0 for n in range(32 * 90)))
      samples.write("plans/raw.8bpp", bytes(rng.randrange(256) for _ in range(64 * 40)))
      cells = [rng.randrange(80) | rng.randrange(4) << 10 | rng.randrange(3) << 12 for _ in range(32 * 32)]
      colors = [f"#{rng.randrange(1 << 24):06x}" for _ in range(48)]
      self.manifest = samples.write("plans/assets.json", {
         "schema": "capsule.assets/1", "id": "plans", "assets": [
            {"key": "tiles:SMALL", "kind": "tiles", "data": "raw.4bpp"},
            {"key": "tiles:WIDE", "kind": "tiles", "data": "raw.8bpp", "bpp": 8},
            {"key": "tiles:BAD", "kind": "tiles", "data": "none.4bpp"},
            {"key": "tilemap:MAIN", "kind": "tilemap", "cells": cells},
            {"key": "tilemap:TURN", "kind": "tilemap", "affine": True, "cells": [n % 40 for n in range(256)], "columns": 16},
            {"key": "tilemap:SHORT", "kind": "tilemap", "cells": cells[:70]},
            {"key": "palette:ALL", "kind": "palette", "colors": colors},
            {"key": "palette:ONE", "kind": "palette", "colors": colors[5:21]}]})
      self.doc = Document.open(self.manifest)
      full = {"schema": "capsule.screen-plan/1", "name": "full", "assets": "../assets.json", "mode": 0, "layers": [
         {"bg": 0, "screen_block": 31, "priority": 0}, {"bg": 2, "char_block": 1, "screen_block": 28, "screen_size": 1,
                                                        "tiles": "tiles:SMALL", "tilemap": "tilemap:MAIN", "priority": 1, "scroll_x": 13, "scroll_y": -5}],
         "palettes": [{"palette": "palette:ALL", "banks": 3}, {"palette": "palette:ONE", "target": "obj", "tag": 7}],
         "windows": [{"name": "title", "x": 2, "y": 3, "w": 10, "h": 2, "first_tile": 1, "palette": 1, "fill": 4}],
         "sheets": [{"tag": 1, "tiles": "tiles:SMALL"}, {"tag": 2, "reserve": 20}],
         "sprites": [{"name": "hero", "sheet": 1, "palette_tag": 7, "size": 2, "x": 60, "y": 40, "hflip": True},
                     {"name": "door", "sheet": 1, "palette_tag": 7, "shape": "wide", "size": 3, "x": 70, "y": 50, "affine": "double"}]}
      turned = {"schema": "capsule.screen-plan/1", "name": "turned", "assets": "assets.json", "mode": 1, "layers": [
         {"bg": 2, "bpp8": True, "tiles": "tiles:WIDE", "tilemap": "tilemap:TURN"},
         {"bg": 0, "char_block": 2, "screen_block": 20, "later": True, "tiles": "tiles:SMALL", "tilemap": "tilemap:SHORT", "tilemap_offset": 9}],
         "palettes": [{"palette": "palette:ALL", "banks": 3}], "fade_style": {"step": 3, "alternate": False, "rounding": "truncate"},
         "transitions": {"out": {"mask": "bg", "delay": 1}}, "exit": {"call": "replace", "next": "full"}}
      self.files = [samples.write("plans/screens/full.screen.json", full), samples.write("plans/turned.screen.json", turned)]
      samples.write("plans/screens/other.screen.json", {**full, "assets": "../other.json"})
      samples.write("plans/screens/broken.screen.json", b"{")
      self.whole = [full, turned]

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  sessions for each plan
      @return them
      """
      paths = []
      for n in range(BROKEN * rounds):
         data = rng.choice(self.whole)
         for _ in range(rng.choice((1, 1, 2, 4))):
            data = self.damage(rng, data)
         paths.append(self.samples.write(f"plans/screens/broken{n}.screen.json", data))
      for path in paths:   # written first: both editors list the plans that are there
         yield self.broken(rng, path)
      for path in self.files:
         for _ in range(4 * rounds):
            yield self.session(rng, path)

   def damage(self, rng: random.Random, data: JsonDict) -> JsonDict:
      """!A plan with a wrong or another value.
      @param rng   the random source
      @param data  the plan
      @return a copy
      """
      kept = ("schema", "assets", "layers", "palettes", "windows", "sheets", "sprites")
      made = damaged(rng, data, kept)
      made.update({key: data[key] for key in ("schema", "assets", "fade_style") if key in data})
      if not isinstance((made.get("exit") or {}).get("call", "") if isinstance(made.get("exit"), dict) else 0, str):
         made["exit"] = {"call": rng.choice(("close_now", "replace", "jump"))}
      if not isinstance((made.get("exit") or {}).get("next", ""), str):
         made["exit"]["next"] = "bad name"
      sections = [s for s in self.plans.SECTIONS if isinstance(made.get(s), list)]
      for section in rng.sample(sections, min(2, len(sections))):
         for item in filter(lambda i: isinstance(i, dict), made[section]):
            field = rng.choice(self.plans.FIELDS[section])
            item[field.key] = self.value(rng, field)
      return made

   def value(self, rng: random.Random, field: Json) -> Json:
      """!A value for a field, mostly one that fits.
      @param rng    the random source
      @param field  the field
      @return it
      """
      if rng.random() < 0.08:
         return rng.choice(JUNK)
      if field.kind == "int":
         return rng.choice((field.lo, field.hi, rng.randint(field.lo, field.hi), min(field.hi, field.lo + rng.randrange(40))))
      if field.kind == "bool":
         return rng.random() < 0.5
      if field.kind == "choice":
         return rng.choice(self.plans.choices_of(field))
      if field.kind == "asset":
         keys = [a["key"] for a in self.doc.assets() if a["kind"] == field.choices[0]]
         return rng.choice((*keys, *keys, "", f"{field.choices[0]}:NONE"))
      return rng.choice(NAMES)

   def start(self, path: Path) -> tuple[Json, Session]:
      """!Opens a plan.
      @param path  its file
      @return its document and a session of it
      """
      plan = self.plans.open_plan(path)
      session = Session(self.samples, path, plan, manifest=self.samples.asked(self.manifest))
      session.request["call"] = "asset plan edits"
      return plan, session

   def broken(self, rng: random.Random, path: Path) -> Case:
      """!Looks at a plan with something wrong in it.
      @param rng   the random source
      @param path  the plan
      @return the case
      """
      plan, session = self.start(path)
      wrong = self.wrong_values(plan.data)
      if wrong:   # what Python makes of them further on is chance: only what it says of the values counts
         session.ask("plan checks", lambda: {"includes": wrong}, later=False, alone=True)
      else:
         self.look(rng, session, plan, everything=True)
      return session.case

   def wrong_values(self, data: JsonDict) -> list[str]:
      """!What the editor says of values that don't fit their fields.
      @param data  the plan
      @return the problems
      """
      p, found = self.plans, []
      if any(not isinstance(data.get(s, []), list) or not all(isinstance(i, dict) for i in data.get(s, [])) for s in p.SECTIONS) or \
            repr(data.get("mode", 0)) not in ("0", "1", "2"):
         return [""]
      for section in p.SECTIONS:
         for i, item in enumerate(data.get(section, [])):
            for key, value in item.items():
               try:
                  if p.coerce(section, key, value) is not value:
                     found.append("")
               except p.PlanError as error:
                  found.append(f"error: {section} {i}: {error}")
      return found

   def session(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a plan.
      @param rng   the random source
      @param path  the plan
      @return the case
      """
      plan, session = self.start(path)
      for _ in range(STEPS):
         rng.choice((self.item_step, self.item_step, self.item_step, self.plan_step))(rng, session, plan)
         self.look(rng, session, plan)
      session.ask("save", plan.save)
      name = rng.choice(NAMES)
      session.ask("new plan", lambda: self.made(name), name=name)
      return session.case

   def made(self, name: str) -> str:
      """!A new plan's text.
      @param name  its name
      @return it
      """
      plan = self.plans.create(self.doc, name)
      return plan.path.read_text(encoding="utf-8").rstrip("\n")

   def look(self, rng: random.Random, session: Session, plan: Json, everything: bool = False) -> None:
      """!Asks for a plan's checks, memory, pictures and export.
      @param rng         the random source
      @param session     the session
      @param plan        the plan
      @param everything  whether all of them are asked
      """
      p, data, later = self.plans, plan.data, rng.random() < 0.4
      which = rng.choice((None, "open", "in", "out"))
      guides, frame = rng.random() < 0.4, rng.randrange(20)

      def picture() -> Json:
         fade = p.fade_at(data, which, frame) if which else None
         return canvas(p.render(data, self.doc, later, fade, guides))

      ways = [
         lambda: session.ask("plan checks", lambda: [str(x) for x in p.check(data, self.doc, later)], later=later),
         lambda: session.ask("plan checks", lambda: [str(x) for x in p.check(data, None, later)], later=later, alone=True),
         lambda: session.ask("plan memory", lambda: [p.vram_lines(data, self.doc, later), *p.windows_storage(data)], later=later),
         lambda: session.ask("plan levels", lambda: p.fade_frames(p.fade_of(p.transition(data, which)), p.fade_style(data)), which=which)
         if which else None,
         lambda: session.ask("plan export", lambda: p.export_cpp(data, "x.screen.json"), source="x.screen.json"),
         lambda: session.ask("plan exit", lambda: p.exit_frames(data)),
         lambda: session.ask("plan files", lambda: [str(x) for x in p.plan_files(self.doc)])]
      if everything or rng.random() < 0.25:
         session.ask("plan picture", picture, later=later, guides=guides, frame=frame, **({"which": which} if which else {}))
      for way in ways if everything else rng.sample(ways, 3):
         way()

   def item_step(self, rng: random.Random, session: Session, plan: Json) -> None:
      """!Changes an item of a list.
      @param rng      the random source
      @param session  the session
      @param plan     the plan
      """
      p, section = self.plans, rng.choice(self.plans.SECTIONS)
      count = len(plan.data.get(section, []))
      index = rng.randrange(count) if count and rng.random() < 0.95 else rng.choice((-1, count, 40))
      chosen = rng.sample(p.FIELDS[section], rng.choice((0, 1, 1, 3)))
      fields = {f.key: self.value(rng, f) for f in chosen}
      if rng.random() < 0.03:
         fields["unknown"] = 1
      by, at = rng.choice((-1, 1)), {"section": section, "index": index}
      rng.choice((
         lambda: session.edit("plan add", lambda: p.add_item(plan, section, **fields), section=section, fields=fields),
         lambda: session.edit("plan set", lambda: p.set_item(plan, section, index, **fields), fields=fields, **at),
         lambda: session.edit("plan set", lambda: p.set_item(plan, section, index, **fields), fields=fields, **at),
         lambda: session.edit("plan remove", lambda: p.remove_item(plan, section, index), **at),
         lambda: session.edit("plan move", lambda: p.move_item(plan, section, index, by), by=by, **at)))()

   def plan_step(self, rng: random.Random, session: Session, plan: Json) -> None:
      """!Changes the plan itself.
      @param rng      the random source
      @param session  the session
      @param plan     the plan
      """
      p, name, mode, which = self.plans, rng.choice(NAMES), rng.choice((0, 1, 2, 3, -1)), rng.choice(p_which())
      steps = [rng.choice((*p.engine_lists()["steps"], *p.default_steps(), "none")) for _ in range(rng.choice((0, 2, 4, 9)))]
      steps = [s for s in steps if s != "none" or rng.random() < 0.3]
      value, call, following = rng.choice(FADES), rng.choice((*p.EXIT_CALLS, "jump")), rng.choice(("", "full", "turned", "No"))
      rng.choice((
         lambda: session.edit("plan name", lambda: p.set_name(plan, name), name=name),
         lambda: session.edit("plan mode", lambda: p.set_mode(plan, mode), index=mode),
         lambda: session.edit("plan steps", lambda: p.set_steps(plan, steps), steps=steps),
         lambda: session.edit("plan transition", lambda: p.set_transition(plan, which, value), which=which, value=value),
         lambda: session.edit("plan transition", lambda: p.set_transition(plan, which, value), which=which, value=value),
         lambda: session.edit("plan exit way", lambda: p.set_exit(plan, call, following), name=call, next=following)))()


def p_which() -> tuple[str, ...]:
   """!The transitions' names.
   @return them
   """
   return ("open", "in", "out")


def agrees(ours: Json, theirs: Json) -> bool:
   """!Whether two answers mean the same. Where Python stumbles over a broken plan, Turquoise may show it.
   @param ours    Turquoise's answer
   @param theirs  the Python editor's
   @return whether they agree
   """
   if isinstance(theirs, dict) and "includes" in theirs:
      return isinstance(ours, list) and all(text in ours for text in theirs["includes"] if text)
   if isinstance(theirs, dict) and "kind" in theirs and theirs["kind"] not in (*WORDED, "PlanError", "ScreenGraphicsError"):
      return True
   if isinstance(theirs, dict) and "kind" in theirs:
      return same(ours, {**theirs, "kind": "ValueError"})
   if isinstance(theirs, list) and isinstance(ours, list):
      return len(ours) == len(theirs) and all(agrees(a, b) for a, b in zip(ours, theirs))
   return same(ours, theirs)
