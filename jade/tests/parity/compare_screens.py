"""!Compares what screens load (tiles, maps, palettes) and screen plans: edits, pictures, checks and headers."""
from __future__ import annotations

import copy
import sys
import tempfile
from pathlib import Path
from typing import Any

import asset_samples
import edit_run
import parity

## A parsed JSON value.
Json = Any
## Steps in a run of edits.
STEPS = 25
## The schemas of the edited files.
ASSETS, PLAN = "capsule.assets/1", "capsule.screen-plan/1"
## Tiles, maps and palettes of the made folder, and keys that are none.
TILES = ("tiles:BG", "tiles:FRAMES", "tiles:RAW", "tiles:RAW8", "tiles:DEEP", "tiles:BAD")
MAPS = ("tilemap:SMALL", "tilemap:RAW", "tilemap:TURN", "tilemap:WIDE")
PALETTES = ("palette:ONE", "palette:MANY")
OTHERS = ("tiles:NONE", "sprite:X", "tilemap:NEW")


def make_folder(both: parity.Both, folder: Path) -> Path:
   """!Makes a manifest with tiles, maps and palettes of every kind.
   @param both    both sides (its random numbers)
   @param folder  where
   @return the manifest
   """
   r = both.random
   folder.mkdir(parents=True)
   (folder / "raw.4bpp").write_bytes(r.randbytes(32 * 40))
   (folder / "raw.8bpp").write_bytes(r.randbytes(64 * 12))
   (folder / "odd.4bpp").write_bytes(bytes(33))
   (folder / "map.bin").write_bytes(b"".join((r.randint(0, 45) | r.randint(0, 63) << 10).to_bytes(2, "little")
                                             for _ in range(32 * 20)))
   (folder / "turn.bin").write_bytes(bytes(r.randint(0, 13) for _ in range(256)))
   asset_samples.write_indexed(folder / "small.png", 24, 16)
   asset_samples.write_indexed(folder / "wide.png", 272, 40)
   asset_samples.write_indexed(folder / "huge.png", 520, 8)
   asset_samples.write_indexed(folder / "odd.png", 20, 16)
   asset_samples.write_indexed(folder / "banks.png", 32, 32, 200)
   asset_samples.write_picture(folder / "colors.png", 16, 16, 3, 9)
   shapes = [{"shape": "rect", "x": 0, "y": 0, "w": 8, "h": 8, "color": 1},
             {"shape": "circle", "cx": 16, "cy": 8, "r": 6, "color": 3}]
   assets = [
      {"key": TILES[0], "kind": "tiles", "width": 32, "height": 16, "shapes": shapes},
      {"key": TILES[1], "kind": "tiles", "bpp": 4, "width": 64, "height": 32, "block": [2, 2], "fill": 2,
       "shapes": shapes},
      {"key": TILES[2], "kind": "tiles", "data": "raw.4bpp", "columns": 7},
      {"key": TILES[3], "kind": "tiles", "data": "raw.8bpp", "bpp": 8},
      {"key": TILES[4], "kind": "tiles", "width": 16, "height": 16, "bpp": 8, "shapes": [dict(shapes[0], color=200)]},
      {"key": TILES[5], "kind": "tiles", "data": "odd.4bpp"},
      {"key": MAPS[0], "kind": "tilemap", "cells": [r.randint(0, 0xFFFF) & 0xFC0F for _ in range(24)], "columns": 6},
      {"key": MAPS[1], "kind": "tilemap", "data": "map.bin"},
      {"key": MAPS[2], "kind": "tilemap", "data": "turn.bin", "affine": True, "columns": 16},
      {"key": MAPS[3], "kind": "tilemap", "cells": [r.randint(0, 0xFFFF) & 0xF407 for _ in range(32 * 64)]},
      {"key": PALETTES[0], "kind": "palette", "colors": [f"#{r.randrange(1 << 24):06x}" for _ in range(16)]},
      {"key": PALETTES[1], "kind": "palette", "colors": [r.randrange(1 << 15) for _ in range(16 * 16 - 3)]},
      {"key": "sprite:X", "kind": "sprite", "width": 8, "height": 8, "palette": ["#ffffff"],
       "frames": [{"shapes": []}]}]
   asset_samples.write(folder / "assets.json", {"schema": ASSETS, "id": "screens", "assets": assets})
   return folder / "assets.json"


def graphics_operations() -> dict[str, edit_run.Operation]:
   """!@return the Python editor's operations on a screen's graphics"""
   from capsule_studio.core import screen_graphics as sg
   return {
      "new": lambda d, kind, name: {"tiles": sg.new_tiles, "tilemap": sg.new_tilemap, "palette": sg.new_palette}[kind](
         d, name)["key"],
      "fields": lambda d, k, fields: sg.set_fields(d, k, **fields), "shapes": sg.set_shapes, "color": sg.set_color,
      "banks": sg.set_banks, "to_cells": sg.to_cells, "paint": sg.paint, "rows": sg.set_rows,
      "import": lambda d, name, path, screen, bpp: sg.import_png(d, name, d.base_dir / path, bpp, screen),
      "export": lambda d, k, path, palette, bank: sg.export_png(d, k, d.base_dir / path, palette, bank),
      "preview": lambda d, *a: edit_run.digest(sg.preview(d, *a)), "rename": lambda d, a, b: d.rename_asset(a,
                                                                                                            b) and None,
      "remove": lambda d, k: d.remove_asset(k) and None}


def graphics_step(both: parity.Both) -> list[Json]:
   """!@return a random edit of a screen's graphics"""
   r = both.random
   key, tiles, tilemap = r.choice(TILES + MAPS + PALETTES + OTHERS), r.choice(TILES), r.choice(MAPS)
   fields = r.choice(({"bpp": r.choice((4, 8, 5))}, {"columns": r.choice((None, 3, 300))},
                      {"width": r.choice((16, 40, 12))},
                      {"height": 24}, {"fill": r.choice((0, 5, 20))}, {"block": r.choice((None, [1, 2], [3, 1],
                                                                                          [2, 2]))},
                      {"affine": r.choice((None, True))}, {"columns": 8, "affine": None}, {"colour": 1}))
   color = r.choice(("#12ff80", "#XX0000", 77, 0x8000, -1, "red", None))
   return r.choice((
      ["new", r.choice(("tiles", "tilemap", "palette")), r.choice(("NEW", "tilemap:NEW", "ONE", "b d", ""))],
      ["fields", key, fields], ["fields", tiles, fields], ["fields", tilemap, fields],
      ["shapes", tiles, r.choice(([], [{"shape": "rect", "x": 1, "y": 1, "w": 5, "h": 5, "color": 9}], [{"shape": "x"}],
                                  3))],
      ["color", r.choice(PALETTES), r.choice((0, 3, 16, 17, 32, 256, -1)), color], ["color", key, 0, color],
      ["banks", r.choice(PALETTES), r.choice((0, 1, 2, 17, 32, 33))], ["to_cells", tilemap], ["to_cells", key],
      *[["paint", tilemap, r.randint(0, 7), r.randint(0, 4), r.randint(0, 0xFFFF), r.randint(1, 3), r.randint(1, 2),
         r.choice((0, 1, 700))]] * 2,
      ["rows", tilemap, r.choice((1, 3, 40))],
      ["import", r.choice(("PIC", "tiles:Pic two!", "ONE", "??")),
       r.choice(("small.png", "wide.png", "huge.png", "odd.png", "banks.png", "colors.png",
                 "none.png")), r.random() < 0.7,
       r.choice((4, 4, 8))],
      ["export", r.choice(TILES + ("tilemap:RAW",)), r.choice(("a.png", "b.png")), r.choice((None, *PALETTES)),
       r.randint(0, 15)],
      *[["preview", key, r.choice((None, *PALETTES, "palette:NONE")), r.randint(0, 15),
         r.choice((None, *TILES, "sprite:X")),
         r.choice((0, 0, 3))]] * 3,
      ["rename", key, r.choice(("tiles:OTHER", "x"))], ["remove", r.choice(OTHERS)]))


def plan_operations() -> dict[str, edit_run.Operation]:
   """!@return the Python editor's operations on a screen plan"""
   from capsule_studio.core import screen_plans as sp
   from capsule_studio.core.document import Document

   def manifest(doc: Any) -> Any:
      return Document.open(sp.manifest_path(doc), ASSETS)

   def style(doc: Any, given: Json) -> None:
      sp.set_fade_style(doc, None if given is None else dict(zip(sp.STYLE_FIELDS, given)))

   def draw(doc: Any, later: bool, which: str | None, call: int, guides: bool) -> str:
      return edit_run.digest(sp.render(doc.data, manifest(doc), later,
                                       sp.fade_at(doc.data, which, call) if which else None,
                                       guides))

   return {
      "add": lambda d, s, fields: sp.add_item(d, s, **fields), "set": lambda d, s, i, k, v: sp.set_item(d, s, i,
                                                                                                        **{k: v}),
      "remove": sp.remove_item, "move": sp.move_item, "mode": sp.set_mode, "name": sp.set_name, "steps": sp.set_steps,
      "transition": sp.set_transition, "style": style, "exit": sp.set_exit,
      "check": lambda d, later: [str(p) for p in sp.check(d.data, manifest(d), later)],
      "lines": lambda d, later: sp.vram_lines(d.data, manifest(d), later), "draw": draw,
      "exit_frames": lambda d: sp.exit_frames(d.data), "export": lambda d: sp.export_cpp(d.data, d.path.name),
      "storage": lambda d: sp.windows_storage(d.data)[0]}


def random_value(both: parity.Both, field: Any) -> Json:
   """!A value for a field of a plan, mostly a good one.
   @param both   both sides (its random numbers)
   @param field  the Python editor's field
   @return the value
   """
   from capsule_studio.core import screen_plans as sp
   r = both.random
   if r.random() < 0.04:
      return r.choice((None, -99999, "0x3", "off", "x", "A b", 1.5, True, "tiles:NONE", ""))
   if field.kind == sp.INT:
      small = [v for v in (0, 1, 2, 3, 5, 9) if field.lo <= v <= field.hi]
      return r.choice((*small, r.randint(field.lo, field.hi), field.default,
                       r.randint(max(field.lo, -40), min(field.hi, 260))))
   if field.kind == sp.BOOL:
      return r.random() < 0.5
   if field.kind == sp.CHOICE:
      return r.choice(sp.choices_of(field))
   if field.kind == sp.ASSET:
      return r.choice({"tiles": TILES, "tilemap": MAPS, "palette": PALETTES}[field.choices[0]] + ("",))
   return r.choice(("menu", "list_2", "hand", "title_box"))


def random_fade(both: parity.Both) -> Json:
   """!@return a transition: a preset's word, an object, or one that is refused"""
   r = both.random
   return r.choice(("to_black", "from_white", "none", "x", 3,
                    *[{"mask": r.choice(("bg", "obj", "all", 0x10F0F, "q", -1)), "delay": r.choice((0, 1, -2, 3, 200)),
                       "from": r.randint(0, 16), "to": r.randint(0,
                          17), "color": r.choice(("#f8f8f8", 992, "#204060", "w"))}] * 6,
                    {"to": 9}, {"speed": 1, "Way": 2}))


def plan_step(both: parity.Both) -> list[Json]:
   """!@return a random edit of a screen plan"""
   from capsule_studio.core import screen_plans as sp
   r = both.random
   section = r.choice(sp.SECTIONS)
   field = r.choice(sp.FIELDS[section])
   index = r.choice((0, 0, 1, 2, 3, 7))
   some = {f.key: random_value(both, f) for f in r.sample(sp.FIELDS[section], r.randint(0, 3))}
   steps = r.choice((["tasks", "main"], [], ["fade"] * 9, ["dance", "fade"], ["copy_tilemaps", "build_oam", "animate"]))
   return r.choice((
      *[["add", section, some]] * 5, *[["set", section, index, field.key, random_value(both, field)]] * 8,
      ["set", section, 0, "colour", 1], ["remove", section, index], ["move", section, index, r.choice((-1, 1))],
      ["mode", r.choice((0, 0, 1, 2, 3))], ["name", r.choice(("menu", "Menu", "a b", "list_2"))], ["steps", steps],
      *[["transition", r.choice((*sp.TRANSITIONS, "sideways")), random_fade(both)]] * 2,
      ["style", r.choice((None, [2, 4, True, "floor"], [1, 0, False, "truncate"], [17, 1, True, "floor"],
                          [3, 4, True, "up"]))],
      ["exit", r.choice((*sp.EXIT_CALLS, "run")), r.choice(("", "menu", "other", "A"))],
      *[["check", r.random() < 0.5]] * 4, *[["lines",
         r.random() < 0.5]] * 2, ["exit_frames"], ["export"], ["export"], ["storage"],
      ["draw", r.random() < 0.5, r.choice((None, None, *sp.TRANSITIONS)), r.randint(0, 20), r.random() < 0.5]))


def random_plan(both: parity.Both) -> Json:
   """!@return a plan with layers, palettes, windows and sprites"""
   from capsule_studio.core import screen_plans as sp
   r = both.random
   plan = sp.empty("menu", "assets.json")
   plan["mode"] = r.choice((0, 0, 1, 2))
   for section in sp.SECTIONS:
      for n in range(r.randint(1, 4)):
         item = sp.new_item(section)
         for field in sp.FIELDS[section]:
            if r.random() < 0.6:
               value = random_value(both, field)
               try:
                  item[field.key] = sp.coerce(section, field.key, value)
               except sp.PlanError:
                  pass
         if section in ("layers", "sheets"):
            item[sp.FIELDS[section][0].key] = n
         if section == "sprites":
            item.update({"sheet": r.randint(0, 2), "x": r.randint(-10, 250), "y": r.randint(-40, 170)})
         if section == "palettes":
            item["tag"] = r.randint(0, 2)
         plan[section].append(item)
   return plan


def compare_plans(both: parity.Both, folder: Path) -> None:
   """!Compares screen plans.
   @param both    both sides
   @param folder  the made folder
   @return None
   """
   from capsule_studio.core import screen_plans as sp
   ours = plan_operations()
   path = folder / "menu.screen.json"
   for _ in range(both.rounds * 12):
      asset_samples.write(path, random_plan(both))
      looks: list[Json] = [["check", True], ["lines", True], ["draw", True, None, 0, True],
                           ["draw", False, "out", 3, False],
                           ["export"]]
      edit_run.check(both, "screens.plan", folder, path.name, PLAN, looks + [plan_step(both) for _ in range(STEPS)] +
                     looks, ours)
   path.unlink()


def compare_small(both: parity.Both) -> None:
   """!Compares map entries, fades and the plans' fields.
   @param both  both sides
   @return None
   """
   from capsule_studio.core import screen_graphics as sg, screen_plans as sp
   r = both.random
   for text in ("t12 p3 h", "p3", "hv t1", "vh", "0x1234", "77", "t1024", "p16", "t1 x", "", "T5 V", "t300", "h t2",
                "hh"):
      for affine in (False, True):
         both.check("screens.entry", lambda: sg.parse_entry(text, affine), text=text, affine=affine)
   for _ in range(both.rounds * 20):
      entry, affine = r.randint(0, 0xFFFF), r.random() < 0.2
      both.check("screens.entry_text", lambda: sg.entry_text(entry, affine), entry=entry, affine=affine)
      style = [r.randint(0, 5), r.randint(0, 5), r.random() < 0.5, r.choice(("floor", "truncate"))]
      fade, a, b = random_fade(both), r.randrange(1 << 15), r.randrange(1 << 15)

      def frames() -> Json:
         made = sp.fade_frames(sp.fade_of(copy.deepcopy(fade)), dict(zip(sp.STYLE_FIELDS, style)))
         return [[x, y, sp.blend(a, b, x, style[3])] for x, y in made]
      both.check("screens.fade", frames, fade=fade, style=style, **{"from": a, "to": b})
   both.check("screens.fields", lambda: [
      [f.key, f.default, f.help, f.lo, f.hi, ",".join(sp.choices_of(f))] for s in sp.SECTIONS for f in sp.FIELDS[s]])


def compare_files(both: parity.Both, manifest: Path) -> None:
   """!Makes plans beside a manifest.
   @param both      both sides
   @param manifest  the manifest
   @return None
   """
   from capsule_studio.core import screen_plans as sp
   from capsule_studio.core.document import Document

   def make(name: str) -> Json:
      doc = Document.open(manifest, ASSETS)
      plan = sp.create(doc, name)
      made = {"text": plan.path.read_text(encoding="utf-8"), "manifest": str(sp.manifest_path(plan)),
              "files": [str(p) for p in sp.plan_files(doc)]}
      plan.path.unlink()
      return made
   for name in ("list", "a_2", "Menu", ""):
      both.check("screens.files", lambda: make(name), path=str(manifest), name=name)
   both.check("screens.files", lambda: make("list"), path=str(manifest), name="list")


def compare(both: parity.Both) -> None:
   """!Runs every comparison.
   @param both  both sides
   @return None
   """
   compare_small(both)
   with tempfile.TemporaryDirectory() as made:
      path = make_folder(both, Path(made).resolve() / "game")
      for _ in range(both.rounds * 10):
         edit_run.check(both, "screens.graphics", path.parent, path.name, ASSETS,
                        [graphics_step(both) for _ in range(STEPS)], graphics_operations())
      compare_plans(both, path.parent)
      compare_files(both, path)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
