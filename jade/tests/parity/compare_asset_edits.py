"""!Compares the edits of the Assets page: assets, sprites, direction grids, tables, credits, fonts and previews."""
from __future__ import annotations

import json
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

import asset_samples
import edit_run
import parity

## A parsed JSON value.
Json = Any
## Steps in a run, and runs per round.
STEPS, RUNS = 25, 12
## The sprites with a list of frames, and the grids.
SPRITES = ("sprite:PHOTO", "sprite:MIXED", "sprite:NEW", "sprite:SHEET")
GRIDS = ("sprite:HERO", "sprite:SQUARE", "sprite:GRID", "sprite:DRAWN", "sprite:PICTURES")
## Texts with characters of every sort.
TEXTS = ("", "Hi there!", "HEADING\nName One\nName Two\n\n\nNEXT  \n A \n\n", "x\r\n\r\ny\u2603\u2603 e\u0301",
         "a very long line that goes past what fits on the screen of the handheld\n1\n2\n3\n4\n5", "\n\n", "{player} %")
## Pictures of the made game.
PICTURES = ("img/photo_0.png", "img/photo_1.png", "img/photo_2.png", "img/hero_sheet.png")


def operations() -> dict[str, edit_run.Operation]:
   """!@return the Python editor's operations on an asset manifest"""
   import bitmap
   from capsule_studio.core import asset_tables, sprite_grid, sprites, text_tables, texts

   def look(doc: Any, key: str, anim: int) -> Json:
      sprite = doc.get(key)
      compiled = doc.compile_asset(sprite).compiled
      frames = range(compiled["frames"]) if compiled else ()
      total = sprites.total_duration(sprite, anim)
      return [sprites._steps3(sprite, anim), sprites.timeline(sprite, anim), total, *sprites.tile_budget(sprite),
              sprites.frames_to_ms(total), [edit_run.digest(sprite_grid.frame_image(compiled, f)) for f in frames]]

   def grid_look(doc: Any, key: str) -> Json:
      grid = doc.get(key)
      cells, error = sprite_grid.cell_frames(doc, key)
      report = doc.compile_asset(grid)
      walks = []
      for i in range(len(sprite_grid.animations(grid)) if report.compiled else 0):
         for direction in sprite_grid.directions():
            index = sprite_grid.compiled_index(grid, i, direction)
            walks.append(None if index is None else sprite_grid.timeline(report.compiled, index))
      return [sprite_grid.is_grid(grid), sprite_grid.columns(grid), sprite_grid.rows(grid), error,
              sprite_grid.saved(report), walks,
              [edit_run.digest(sprite_grid.frame_image(cells, f, bool(f % 2))) for f in range(cells["frames"])]
              if cells else []]

   def tables(doc: Any) -> Json:
      open_ = {t.path: text_tables.open_table(t.path) for t in asset_tables.table_set(doc)}
      return [[[t.label, t.language, t.owner.name, t.listed] for t in asset_tables.table_set(doc)],
              asset_tables.languages(doc), asset_tables.language_problem(doc), asset_tables.build_language(doc),
              [label for label, _path in asset_tables.fonts(doc)], asset_tables.missing_translations(open_),
              asset_tables.fallback_keys(open_, "de", "en")]

   def reports(doc: Any) -> Json:
      problems, found = doc.validate()
      return [problems, {str(k): r.error for k, r in found.items()}]

   def nothing(call: Callable[..., object]) -> edit_run.Operation:
      def run(*arguments: Json) -> None:
         call(*arguments)
      return run

   def picture(doc: Any, name: str) -> Any:
      return bitmap.read_png(doc.base_dir / name)

   s, g, t = sprites, sprite_grid, asset_tables
   return {
      "add": nothing(lambda d, a, i: d.add_asset(a, i)), "remove": lambda d, k: d.remove_asset(k),
      "rename": lambda d, a, b: d.rename_asset(a, b), "reports": reports,
      "new_sprite": nothing(s.new_sprite),
      "add_images": lambda d, k, p, a, at, n, names: s.add_images(d, k, [picture(d, x) for x in p], a, at, n,
                                                                 names=names),
      "replace_image": lambda d, k, f, p, stem: s.replace_image(d, k, f, picture(d, p), stem),
      "durations": s.set_durations, "flips": s.set_flips, "duplicate": s.duplicate_steps,
      "remove_steps": s.remove_steps, "move_steps": s.move_steps, "loop": s.set_loop,
      "add_animation": s.add_animation, "remove_animation": s.remove_animation, "stream": s.set_stream,
      "step_table": s.set_step_table, "sheet": lambda d, k, p, a, n: s.add_sheet_frames(d, k, d.base_dir / p, a, n),
      "resize": s.resize, "look": look, "grid_new": nothing(g.new_grid), "grid_mirror": g.set_right_mirrors_left,
      "grid_rename": g.rename_row, "grid_add": g.add_row, "grid_remove": g.remove_row, "grid_move": g.move_row,
      "grid_add_animation": lambda d, k, a: g.add_animation(d, k, a["rows"], a.get("period"), a.get("durations"),
                                                          a.get("loop"), a.get("direction")),
      "grid_set_animation": lambda d, k, i, f: g.set_animation(d, k, i, **f),
      "grid_remove_animation": g.remove_animation, "grid_look": grid_look, "entry_add": t.add_entry,
      "entry_remove": t.remove_entry, "entry_move": t.move_entry, "language": t.set_language, "tables": tables,
      "set_text": nothing(texts.set_text), "credits": lambda d, p, x: texts.set_credits_pages(d, p, x),
      "credits_read": lambda d, x: texts.credits_pages(d, x)}


def font_operations() -> dict[str, edit_run.Operation]:
   """!@return the Python editor's operations on a font"""
   from capsule_studio.core import codepage, fonts, text_render
   page = codepage.default_page()
   return {
      "width": fonts.set_width, "pixel": fonts.set_pixel, "rows": fonts.set_rows, "add": fonts.add_glyph,
      "remove": fonts.remove_glyph, "metric": fonts.set_metric, "cell": fonts.set_cell,
      "look": lambda d: [[[r.key, r.code, r.width, r.rows] for r in fonts.glyph_rows(d, page)],
                         fonts.missing_characters(d, page), fonts.drawn_rows(d), fonts.problem(d, page)],
      "draw": lambda d, codes, margin: edit_run.digest(text_render.render_text(
         fonts.compile_font(d, page), codes, text_render.preview_pens(), margin, {1: [0x41, 0x42]}))}


def asset_step(both: parity.Both) -> list[Json]:
   """!A random edit of the made game.
   @param both  both sides (its random numbers)
   @return the operation and its arguments
   """
   r = both.random
   sprite, grid = r.choice(SPRITES), r.choice(GRIDS)
   rows = r.sample(range(3), r.randint(1, 2))
   row, anim = r.choice(("stand", "step", "a", "b", "step_a")), r.choice((0, 0, 0, 1))
   key = r.choice(("sprite:PHOTO", "text:PLAIN", "font:SMALL", "sprite:NONE", "door:GATE", "text:New  one"))
   listed = r.choice(("more/inner.json", "text/en/main.json", "text/de/main.json", "text/names.json",
                      "more/deep/deepest.json", "assets.json", "none.json", "scripts.json"))
   made = {"rows": r.choices(("stand", "step", "a"), k=r.randint(1, 3)), "period": r.randint(0, 9)}
   fields = r.choice(({"rows": [row]}, {"period": 4}, {"loop": None}, {"loop": False}, {"direction": "up"},
                      {"direction": None}, {"direction": "off"}, {"color": 1}, {"durations": [3]},
                      {"rows": ["stand", "step"], "durations": [2, 5], "loop": True}))
   pages = [[r.choice(("A", "HEADING", "")), r.choice(("One\nTwo", ""))] for _ in range(r.randint(0, 4))]
   return r.choice((
      ["add", {"key": key, "kind": "text", "text": "T"}, r.choice((None, 0, 3))], ["remove", key],
      ["rename", key, r.choice(("text:plain ", "text:Other", "sprite:HERO", "nothing", "sprite:photo"))],
      ["new_sprite", "sprite:NEW", *r.choice(((32, 32), (16, 32), (9, 9))), None],
      ["add_images", sprite, r.choices(PICTURES, k=r.choice((1, 1, 2))), anim, r.choice((None, 0, 1, 99)),
       r.randint(1, 20), None],
      ["add_images", sprite, [PICTURES[0]], anim, None, 8, ["My Photo!"]],
      ["replace_image", sprite, 0, r.choice(PICTURES), r.choice((None, "x"))],
      ["durations", sprite, rows, r.choice((0, 3, 8, 256)), anim], ["flips", sprite, rows, r.randint(0, 4), anim],
      ["duplicate", sprite, rows, anim], ["remove_steps", sprite, rows, anim],
      ["move_steps", sprite, rows, r.randint(-3, 3), anim], ["loop", sprite, r.random() < 0.5, anim],
      ["add_animation", sprite, r.choice((None, 0, 1, 7))], ["remove_animation", sprite, anim],
      ["stream", sprite, r.random() < 0.5], ["step_table", sprite, r.choice((None, [0, 1, 0, 1], [1], [0, 0, 0, 256]))],
      ["sheet", sprite, r.choice(("img/walk.png", "img/hero_sheet.png", "img/photo_0.png")), anim, 5],
      ["resize", sprite, *r.choice(((32, 32), (16, 16), (64, 64), (5, 5)))], ["look", sprite, anim], ["look", sprite,
                                                                                                      0],
      ["grid_new", "sprite:GRID", *r.choice(((16, 32), (9, 9))), r.choice((["stand"], ["stand", "a", "b"], ["a", "a"])),
       r.random() < 0.5],
      ["grid_mirror", grid, r.random() < 0.5], ["grid_mirror", grid, r.random() < 0.5],
      ["grid_rename", grid, row, r.choice(("walk", "step"))],
      ["grid_add", grid, r.choice(("b", "step")), r.choice((None, "stand", "a"))], ["grid_remove", grid, row],
      ["grid_move", grid, row, r.choice((-1, 1))], ["grid_add_animation", grid, made],
      ["grid_set_animation", grid, 0, fields], ["grid_remove_animation", grid, 0], ["grid_look", grid], ["grid_look",
                                                                                                         grid],
      ["entry_add", r.choice(("includes", "text_tables", "other")), listed],
      ["entry_remove", r.choice(("includes", "text_tables")), listed],
      ["entry_move", "text_tables", listed, r.choice((-1, 1, 5))],
      ["language", r.choice(("language", "fallback_language", "x")), r.choice((None, "en", "de", "fr"))], ["tables"],
      ["reports"], ["set_text", key, r.choice(TEXTS)], ["credits", pages, r.choice(("CREDITS", "STAFF"))],
      ["credits_read", r.choice(("CREDITS", "credits"))]))


def font_step(both: parity.Both) -> list[Json]:
   """!A random edit of a font.
   @param both  both sides (its random numbers)
   @return the operation and its arguments
   """
   r = both.random
   key = r.choice(("A", "b", "!", "?", "\u00e9", "#dot", ""))
   codes = [r.choice((*range(0x20, 0x7F), 0xFE, 0xFB, 0xFA)) for _ in range(r.randint(0, 20))]
   controls = r.choice(([], [0xFD, 1], [0xFC, r.randint(0, 24), r.randint(0, 9), r.randint(0, 9), r.randint(0, 9)]))
   return r.choice((["width", key, r.choice((0, 5, 8, 300))],
                    ["pixel", key, r.randint(0, 9), r.randint(0, 9), r.randint(0, 4)],
                    ["rows", key, r.choice((["01230123"] * 8, ["0"]))], ["add", key, r.choice((None, 3, 999))],
                    ["remove", key], ["metric", r.choice(("line_height", "letter_spacing", "glyph_height", "x")),
                                      r.choice((0, 4, 12, 400))],
                    ["cell", *r.choice(((8, 8), (12, 10), (4, 6), (5, 5), (40, 8)))], ["look"],
                    ["draw", codes + controls + codes + [0xFF], r.randint(0, 3)],
                    ["draw", codes + controls + codes + [0xFF], 0]))


def add_sprites(path: Path) -> None:
   """!Gives the made game more sprites and credits.
   @param path  its asset manifest
   @return None
   """
   manifest = json.loads(path.read_text(encoding="utf-8"))
   shapes = [{"shape": "rect", "x": 1, "y": 2, "w": 5, "h": 9, "color": 1},
             {"shape": "circle", "cx": 5, "cy": 9, "r": 3,
                                                                            "color": 2},
             {"shape": "hgradient", "x": 3, "w": 8, "colors": [1, 2]}]
   colors = ["#ff0000", "#00ff00"]
   manifest["assets"] += [
      {"key": "sprite:SHEET", "kind": "sprite", "width": 32, "height": 32, "palette": colors, "frames": []},
      {"key": "sprite:DRAWN", "kind": "sprite", "layout": "direction_grid", "width": 16, "height": 32,
       "palette": colors,
       "rows": ["stand", "a"], "grid": [[{"shapes": shapes}, {"shapes": []}, {"shapes": shapes}]] * 2,
       "animations": [{"rows": ["a", "stand"], "durations": [3, 4]}]},
      {"key": "sprite:PICTURES", "kind": "sprite", "layout": "direction_grid", "width": 32, "height": 32,
       "palette": "auto", "rows": ["stand"], "grid": [[{"image": p} for p in PICTURES[:3]]]},
      {"key": "text:CREDITS HEAD 02", "kind": "text", "text": "SECOND"},
      {"key": "text:credits names 1", "kind": "text", "text": "x\ny"}]
   asset_samples.write(path, manifest)


def compare(both: parity.Both) -> None:
   """!Runs random edits, and draws previews.
   @param both  both sides
   @return None
   """
   import bitmap
   from capsule_studio.core import codepage, imaging, preview, text_tables, texts
   with tempfile.TemporaryDirectory() as folder:
      path = asset_samples.make_game(Path(folder).resolve() / "game")
      add_sprites(path)
      ours, fonts = operations(), font_operations()
      for _ in range(both.rounds * RUNS):
         steps = [asset_step(both) for _ in range(STEPS)] + [["reports"], ["tables"]]
         edit_run.check(both, "assets.edits", path.parent, path.name, "capsule.assets/1", steps, ours)
         steps = [font_step(both) for _ in range(STEPS)]
         edit_run.check(both, "fonts.edits", path.parent, "fonts/small.font.json", "capsule.font/2", steps, fonts)
      for _ in range(both.rounds * RUNS):
         picture, r = path.parent / both.random.choice(PICTURES + ("img/walk.png",)), both.random
         size = [r.choice((8, 16, 32, 64)), r.choice((8, 16, 32, 64))]
         mode, transparency = r.choice(imaging.FIT_MODES), r.choice(imaging.TRANSPARENCY_MODES)
         color = r.choice((None, "#000000", "#255b97"))
         rgb = tuple(bytes.fromhex(color[1:])) if color else None
         both.check("images.fit", lambda: edit_run.digest(imaging.prepare(bitmap.read_png(picture), *size, mode,
                                                                         transparency, rgb)),
                    path=str(picture), size=size, mode=mode, transparency=transparency, color=color)
      for file in ("assets.json", "text/en/main.json", "fonts/small.font.json", "more/inner.json"):
         def context() -> Json:
            found = text_tables.TextContext.for_manifest(path.parent / file)
            return {"page": found.page.id, "scripts": str(found.scripts) if found.scripts else None,
                    "placeholders": {str(k): v for k, v in sorted(found.placeholder_codes().items())}}
         both.check("texts.context", context, path=str(path.parent / file))
      small = path.parent / "page.json"
      asset_samples.write(small,
                          {"schema": "capsule.codepage/1", "id": "xx", "ranges": [{"first": 32, "chars": " !?ABCabc"},
                                                                                {"first": 48, "chars": "0123456789"}],
                                  "map": {"0x80": "\u00e9"}, "aliases": {"\u2603": "AB"}})
      for text in TEXTS:
         for page in (None, str(small)):
            chosen = codepage.encoder().CodePage.load(page) if page else codepage.default_page()
            glyphs = codepage.glyphs(None, chosen)
            fits = [both.random.choice((8, 30)), both.random.choice((1, 4))]

            def draw() -> Json:
               shown = [preview.credits_page(text, "Name\nx", page=chosen, glyphs=glyphs),
                        preview.text_box(text, page=chosen, glyphs=glyphs),
                        preview.text_layer(text, 1, 1, page=chosen, glyphs=glyphs),
                        preview.text_layer(text, 15, 8, "center", page=chosen, glyphs=glyphs),
                        preview.text_layer(text, 28, 2, "right", page=chosen, glyphs=glyphs)]
               pages = texts.parse_credits_text(text)
               return [*(edit_run.digest(edit_run.opaque(240, 160, s.rgb)) for s in shown),
                       texts.check_text(text, *fits, page=chosen), pages, texts.format_credits_text(pages)]
            both.check("texts.preview", draw, text=text, more="Name\nx", page=page, fits=fits)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
