#!/usr/bin/env python3
"""!Compares text table edits, how texts fit their box, the markup names and the bare box preview with
core/text_tables.py and text_render.py (see parity.py for how to run it)."""
from __future__ import annotations

import json
import random
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import edit_run
import parity

## Edit runs per round, and steps in each.
RUNS = 15
STEPS = 25
## Texts drawn per round.
DRAWN = 40
## Pieces of texts.
PIECES = ("A", "Hello there", " ", "\n", "{player}", "{coins}", "{@item}", "{prompt}", "{page}", "{scroll}",
          "{color:2}",
          "{colors:2,1,3}", "{fill}", "{pause:5}", "{wait_button}", "{min_spacing:6}", "{clear:9}", "{clear_to:40}",
          "{skip_to:12}", "{shift_down:3}", "{shift_right:4}", "{bad}", "{color}", "é", "\U0001f600",
          "wide words follow")
## Pieces the compilers take.
GOOD = tuple(p for p in PIECES if p not in ("{bad}", "{color}", "é", "\U0001f600"))
## Keys of texts, some of them wrong.
KEYS = ("text:A", "text:B", "text:C.D", "text:long name", "text:gone", "nocolon", ":", "text:Ünï")
## A drawn preview's margin (ui/editors/text_tables.py BARE_MARGIN).
MARGIN = 4


def make_game(folder: Path, engine: Path, r: random.Random) -> None:
   """!Writes an asset manifest with a font and two tables, and the scripts manifest that names it.
   @param folder  where it goes
   @param engine  the engine
   @param r       random numbers
   """
   (folder / "data/fr").mkdir(parents=True)
   shutil.copy(engine / "apps/sandbox_menu/data/menu.font.json", folder / "data/menu.font.json")

   def write(name: str, value: object) -> None:
      (folder / "data" / name).write_text(json.dumps(value, indent=1), encoding="utf-8")

   def entry() -> Any:
      text = "".join(r.choices(GOOD, k=r.randint(0, 9)))
      return text if r.random() < 0.4 else {"text": text, **({"wrap": r.choice(("auto", "original"))}
                                                            if r.random() < 0.9 else {}),
                                            **({"font": "menu"} if r.random() < 0.3 else {})}
   box = {"font": "menu", "width": r.choice((60, 90, 200)), **({"lines": r.randint(0, 3)} if r.random() < 0.7 else {})}
   write("texts.json", {"schema": "capsule.texts/1", "language": "en", "fonts": {"menu": "menu.font.json"},
                        **({"box": box} if r.random() < 0.9 else {}), "texts": {k: entry() for k in KEYS[:4]}})
   write("fr/texts.json", {"schema": "capsule.texts/1", "language": "fr", "texts": {"text:A": "B"}})
   write("assets.json", {"schema": "capsule.assets/1", "text_tables": ["texts.json"], "assets": []})
   write("scripts.json", {
      "schema": "capsule.scripts/1", "assets": "assets.json",
      "placeholders": {"player": {"name": 7}, "thing": {"term": "item"}, "coins": {"name": 5}},
      "terms": {"item": {"one": "Item", "many": "Items"}, "town": "Town"}})


def operations() -> dict[str, edit_run.Operation]:
   """!The edits of the Python editor.
   @return them by name
   """
   from capsule_studio.core import text_tables as t

   def shown(f: Any) -> list[Any]:
      return [f.key, f.error, f.codes, [[x.number, x.width, x.box, x.unmeasured, x.text] for x in f.lines], f.box_width,
              str(f.font) if f.font else None]

   def fit(doc: Any, key: str) -> list[Any]:
      ctx = t.TextContext.for_manifest(doc.path)
      f = t.check_table(ctx, doc)
      return [shown(t.check_text(ctx, doc, key)),
              [f.checked, f.over, f.with_placeholders, [shown(p) for p in f.problems]]]
   return {"set_text": t.set_text, "set_wrap": t.set_wrap, "set_font": t.set_text_font,
           "add": lambda doc, key, keys: t.add_text(doc, key, "", None, keys), "remove": t.remove_text,
           "rename": t.rename_text, "set_box": t.set_box, "set_language": t.set_language, "fit": fit,
           "rows": lambda doc: [[r.key, r.text, r.wrap, r.font, r.explicit] for r in t.rows(doc)]}


def step(r: random.Random) -> list[Any]:
   """!A random edit.
   @param r  random numbers
   @return the operation and its arguments
   """
   key = r.choice(KEYS[:5])
   return r.choice((
      ["set_text", key, "".join(r.choices(PIECES, k=r.randint(0, 6)))],
                    ["set_wrap", key, r.choice(("auto", "original", "x"))],
      ["set_font", key, r.choice((None, "menu", "other"))], ["add", r.choice(KEYS), r.choice(([], ["text:Ünï"]))],
      ["remove", key] if r.random() < 0.3 else ["rows"], ["rename", key, r.choice(KEYS), r.choice(([], ["text:gone"]))],
      ["set_box", r.choice((None, "menu", "other")), r.choice((None, 0, 80, 150, -1)), r.choice((None, 0, 1, 2, -3))],
      ["set_language", r.choice((None, "", "en", "pt-BR", "-x", "a b"))], ["fit", key], ["fit", key]))


def compare_screens(both: parity.Both, folder: Path) -> None:
   """!What the bare box shows at each wait of a text.
   @param both    both sides
   @param folder  the game
   """
   from capsule_studio.core import text_render, text_tables
   manifest, font_path = folder / "data/assets.json", folder / "data/menu.font.json"
   ctx = text_tables.TextContext.for_manifest(manifest)
   font = ctx.font(font_path)
   for _ in range(DRAWN * both.rounds):
      text = "".join(both.random.choices(GOOD, k=both.random.randint(0, 12)))
      lines, width = both.random.randint(2, 4), both.random.choice((0, 50, 120))

      def drawn() -> list[str]:
         out = []
         pens = text_render.preview_pens()
         for screen in text_render.screens(ctx.encode(text, "text"), lines, ctx.placeholder_codes()):
            canvas = text_render.Canvas(max(width, 1) + 2 * MARGIN, lines * font["line_height"] + 2 * MARGIN,
                                        pens.color(pens.background))
            text_render.draw_lines(canvas, font, screen, MARGIN, MARGIN, pens)
            out.append(edit_run.digest(canvas.image()))
         return out
      both.check("text_tables.screens", drawn, note=f"{text!r} {lines} {width}", path=str(manifest),
                 font=str(font_path),
                 text=text, lines=lines, width=width)


def compare(both: parity.Both) -> None:
   """!Compares everything.
   @param both  both sides
   """
   from capsule_studio.core import text_tables
   for n in range(RUNS * both.rounds):
      with tempfile.TemporaryDirectory() as name:
         folder = Path(name).resolve() / "game"
         make_game(folder, both.engine, both.random)
         steps = [["rows"], *(["fit", k] for k in KEYS[:4]), *(step(both.random) for _ in range(STEPS))]
         edit_run.check(both, "text_tables.edit", folder, "data/texts.json", text_tables.SCHEMA, steps, operations())
         if n == 0:
            manifest = folder / "data/assets.json"
            both.check("text_tables.names", lambda: [
               [[c.name, c.code, list(c.widths), c.description, c.markup()] for c in text_tables.controls()],
               text_tables.markup_names(text_tables.TextContext.for_manifest(manifest))], path=str(manifest))
            compare_screens(both, folder)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
