"""!Compares texts: tables and their fit, fonts, the single texts and credits of a manifest, and its lists."""
from __future__ import annotations

import json
import random
from collections.abc import Iterator
from pathlib import Path

from .common import Case, Json, Samples, Session, answer, digest

## Changes made to one document, one after another, and how deep a file is looked into.
STEPS, DATA_DEPTH = 30, 4
ALPHABET = ["A", "b", "c", " ", " ", "é", "É", "e\u0301", "ß", "漢", "7", ".", "\n", "{page}", "{prompt}", "{scroll}",
            "{color:3}", "{colors:1,2,3}", "{shift_right:9}", "{shift_down:4}", "{clear:5}", "{clear_to:40}",
            "{min_spacing:7}", "{fill}", "{skip_to:3}", "{wait_button}", "{player}", "{nothing}", "{@term}", "{", "}",
            "{se:300}", "{color}", "{color:x}", "word", "Another"]
KEYS = ("text:NEW", "text:new", "text:A", "bad", "", "text:B  C", "dialog:hello")
NUMBERS = (0, 1, 2, 3, 4, 8, 12, 16, 32, 33, 40, 255, 256, -1)
GLYPHS = ("A", "b", "#heart", "#none", "é", "漢", "", " ")
PREFIXES = ("CREDITS", "credits", "TEST", "A.B")
LANGUAGES = ("en", "fr", "de", "", None, "e n", "xx-1")


class Texts:
   """!The Python editor's text code."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and writes a small game with tables of three languages.
      @param samples  the samples
      """
      from capsule_studio.core import (asset_tables, codepage, engine, fonts, json_view, preview, text_render, text_tables,
                                       texts)
      from capsule_studio.core.document import Document
      self.samples, self.tables, self.fonts, self.lists = samples, text_tables, fonts, asset_tables
      self.render, self.texts, self.preview = text_render, texts, preview
      self.view = json_view
      self.codepage, self.document, self.engine = codepage, Document, engine
      font = json.loads((samples.theirs / "tests/data/ui/ui.font.json").read_text(encoding="utf-8"))
      samples.write("words/ui.font.json", font)
      for language in ("en", "fr", "de"):
         texts_ = {f"text:{n}": f"{language} word {n}\nand more" for n in "ABCD"[:4 if language == "en" else 2]}
         texts_["text:own " + language] = {"text": "one two three four {player} five", "wrap": "original"}
         samples.write(f"words/{language}/words.json", {
            "schema": "capsule.texts/1", "language": language, "fonts": {"ui": "../ui.font.json"},
            "box": {"font": "ui", "width": 60, "lines": 2}, "texts": texts_})
      samples.write("words/long.json", {"list": list(range(450)), "object": {f"k{n}": [n, 1.5, None] for n in range(201)}, "text": "é" * 90})
      samples.write("words/broken.json", b'{"schema": ')
      samples.write("words/more.json", {"schema": "capsule.texts/1", "texts": {"text:MORE": "hello"}})
      samples.write("words/part.json", {"schema": "capsule.assets/1", "id": "part", "assets": [], "text_tables": []})
      samples.write("words/scripts/scripts.json", {
         "schema": "capsule.scripts/1", "assets": "../assets.json", "sources": [],
         "terms": {"term": {"one": "Coin", "many": "Coins"}},
         "placeholders": {"player": {"name": 8}, "coins": {"term": "term", "form": "many"}}})
      self.words = samples.write("words/assets.json", {
         "schema": "capsule.assets/1", "id": "words", "language": "en", "text_tables": ["en/words.json", "de/words.json"],
         "assets": [{"key": "text:CREDITS HEAD 01", "kind": "text", "text": "MADE BY"},
                    {"key": "text:HELLO", "kind": "text", "text": "Hello\nyou"},
                    {"key": "font:UI", "kind": "font", "font": "ui.font.json"},
                    {"key": "text:credits names 1", "kind": "text", "text": "One\nTwo"}]})

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  sessions for each file
      @return them
      """
      for path in sorted(self.samples.theirs.rglob("*.json")):
         yield {"call": "asset text files", "path": self.samples.asked(path)}, self.files(path)
         yield {"call": "asset data", "path": self.samples.asked(path), "depth": DATA_DEPTH}, answer(lambda: self.data(path))
      found = [(p, json.loads(p.read_text(encoding="utf-8")).get("schema")) for p in
               sorted(self.samples.theirs.rglob("*.json")) if '"capsule.' in p.read_text(encoding="utf-8")]
      for path, schema in found:
         for _ in range(rounds):
            if schema == self.tables.SCHEMA:
               yield self.table(rng, path)
            elif schema == self.fonts.SCHEMA:
               yield self.font(rng, path)
            elif schema == "capsule.assets/1":
               yield self.manifest(rng, path)

   def data(self, path: Path) -> Json:
      """!A file as the read-only view shows it.
      @param path  the file
      @return its banner, its schema and its entries
      """
      view = self.view

      def inside(name: str, value: Json, depth: int) -> Json:
         entries = [inside(n, v, depth - 1) for n, v in view.children(value)] if depth > 0 else []
         return [name, view.describe(value), isinstance(value, view.Chunk) or view.is_container(value), entries]

      file = view.open_file(path)
      return [file.banner(), file.schema, inside(path.name, file.data, DATA_DEPTH)]

   def files(self, path: Path) -> Json:
      """!What belongs to a file's texts.
      @param path  the file
      @return owner, scripts, page file, problem, and the names of the markup
      """
      tables = self.tables
      problem, names = None, None
      try:
         ctx = tables.TextContext.for_manifest(path)
         names = [ctx.page.id, sorted(tables.markup_names(ctx)), sorted([k, v] for k, v in ctx.placeholder_codes().items()),
                  [[c.markup(), c.description] for c in tables.controls()]]
      except ValueError as error:
         problem = str(error)
      shown = [tables.owner_manifest(path), tables.find_scripts(path), tables.find_codepage(path)]
      return [*(str(p) if p else None for p in shown), problem, names]

   def text(self, rng: random.Random) -> str:
      """!A random text.
      @param rng  the random source
      @return it
      """
      return "".join(rng.choice(ALPHABET[:12] if rng.random() < 0.5 else ALPHABET) for _ in range(rng.randrange(25)))

   def fit(self, ctx: Json, doc: Json, key: str) -> Json:
      """!A text's fit as the probe shows it.
      @param ctx  the text settings
      @param doc  the table
      @param key  the text
      @return it
      """
      fit = self.tables.check_text(ctx, doc, key)
      return [fit.error, fit.codes, [[n.number, n.width, n.box, n.unmeasured, n.text] for n in fit.lines],
              fit.box_width, str(fit.font) if fit.font else None]

   def screens(self, ctx: Json, doc: Json, key: str, lines: int) -> Json:
      """!A text's screens, drawn.
      @param ctx    the text settings
      @param doc    the table
      @param key    the text
      @param lines  the window's lines
      @return a digest for each
      """
      fit, draw = self.tables.check_text(ctx, doc, key), self.render
      if fit.font is None:
         return None
      try:
         font = ctx.font(fit.font)
      except ValueError:
         return None
      out, pens = [], draw.preview_pens()
      for screen in draw.screens(fit.codes, lines, ctx.placeholder_codes()):
         canvas = draw.Canvas(max([draw.line_pixels(font, line) for line in screen] + [1]),
                              draw.screen_height(font, screen), pens.color(pens.background))
         draw.draw_lines(canvas, font, screen, 0, 0, pens)
         out.append([canvas.width, canvas.height, digest(canvas.rgba)])
      return out

   def table(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a table.
      @param rng   the random source
      @param path  the table
      @return the case
      """
      t, doc, ctx = self.tables, self.tables.open_table(path), self.tables.TextContext.for_manifest(path)
      session = Session(self.samples, path, doc)
      session.request["call"] = "asset table edits"
      for _ in range(STEPS):
         keys = list(doc.data.get("texts") or {})
         key, text = rng.choice(keys + [rng.choice(KEYS)]), self.text(rng)
         new, wrap = rng.choice(KEYS + (key,)), rng.choice(("original", "auto", "other"))
         font = rng.choice((*(doc.data.get("fonts") or {}), None, "none"))
         w, h = (rng.choice((None, 0, 20, 60, 100, 240, -1)) for _ in range(2))
         language = rng.choice(LANGUAGES)
         rng.choice((
            lambda: session.edit("set text", lambda: t.set_text(doc, key, text), key=key, text=text),
            lambda: session.edit("set text", lambda: t.set_text(doc, key, text), key=key, text=text),
            lambda: session.edit("set wrap", lambda: t.set_wrap(doc, key, wrap), key=key, text=wrap),
            lambda: session.edit("set text font", lambda: t.set_text_font(doc, key, font), key=key, text=font),
            lambda: session.edit("add text", lambda: t.add_text(doc, new, text, wrap), key=new, text=text, wrap=wrap),
            lambda: session.edit("remove text", lambda: t.remove_text(doc, key), key=key),
            lambda: session.edit("rename text", lambda: t.rename_text(doc, key, new), key=key, text=new),
            lambda: session.edit("set language", lambda: t.set_language(doc, language), text=language),
            lambda: session.edit("set box", lambda: t.set_box(doc, font, w, h), text=font, w=w, h=h),
            lambda: session.edit("set font file", lambda: t.set_font_file(doc, "extra", new or None), key="extra",
                                 text=new or None),
         ))()
         key = rng.choice(list(doc.data.get("texts") or {}) or [""])
         session.ask("fit", lambda: self.fit(ctx, doc, key), key=key)
         lines = rng.choice((2, 3, 5))
         session.ask("screens", lambda: self.screens(ctx, doc, key, lines), key=key, lines=lines)

      def whole() -> Json:
         fit = t.check_table(ctx, doc)
         return [fit.checked, fit.over, fit.with_placeholders, [p.key for p in fit.problems]]
      session.ask("table fit", whole)
      session.ask("save", doc.save)
      return session.case

   def font(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a font.
      @param rng   the random source
      @param path  the font
      @return the case
      """
      f, doc, page = self.fonts, self.fonts.open_font(path), self.tables.TextContext.for_manifest(path).page
      session = Session(self.samples, path, doc)
      session.request["call"] = "asset font edits"
      for _ in range(STEPS):
         key = rng.choice([*rng.sample(list(doc.data["glyphs"]), min(3, len(doc.data["glyphs"]))), rng.choice(GLYPHS)])
         w, h = f.cell(doc)
         value, x, y = rng.choice(NUMBERS), rng.randrange(-1, w + 1), rng.randrange(-1, h + 1)
         cw, ch, pixel = rng.choice((4, 8, 12, 16, 6, 0, 33)), rng.choice(NUMBERS), rng.randrange(-1, 5)
         rows = ["".join(rng.choice("0123") for _ in range(w)) for _ in range(h + (rng.random() < 0.1))]
         metric, width = rng.choice(f.METRICS), rng.choice((None, value))
         rng.choice((
            lambda: session.edit("set width", lambda: f.set_width(doc, key, value), key=key, value=value),
            lambda: session.edit("set pixel", lambda: f.set_pixel(doc, key, x, y, pixel), key=key, x=x, y=y, value=pixel),
            lambda: session.edit("set rows", lambda: f.set_rows(doc, key, rows), key=key, rows=rows),
            lambda: session.edit("add glyph", lambda: f.add_glyph(doc, key, width), key=key, value=width),
            lambda: session.edit("remove glyph", lambda: f.remove_glyph(doc, key), key=key),
            lambda: session.edit("set metric", lambda: f.set_metric(doc, metric, value), key=metric, value=value),
            lambda: session.edit("set cell", lambda: f.set_cell(doc, cw, ch), x=cw, y=ch),
         ))()
         text = "".join(rng.choice(list(doc.data["glyphs"]) or ["A"]) for _ in range(6)) + rng.choice(("", "漢"))
         margin = rng.randrange(4)

         def draw() -> Json:
            codes = [c for c in self.codepage.cells(page, text) if c is not None]
            w_, h_, px = self.render.render_text(f.compile_font(doc, page), codes, self.render.preview_pens(), margin)
            return [w_, h_, digest(px)]
         session.ask("draw", draw, text=text, w=margin)
      session.ask("glyphs", lambda: [[[r.key, r.code, r.width, r.rows] for r in f.glyph_rows(doc, page)],
                                     f.missing_characters(doc, page), f.drawn_rows(doc)])
      session.ask("save", doc.save)
      return session.case

   def manifest(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a manifest's texts, credits, lists and languages.
      @param rng   the random source
      @param path  the manifest
      @return the case
      """
      doc, x, lists = self.document.open(path), self.texts, self.lists
      session = Session(self.samples, path, doc)
      page = self.codepage.for_file(path)
      tables = [str(p) for p in (*(self.words.parent / name for name in ("more.json", "fr/words.json", "part.json",
                                                                          "nothing.json")), self.words)]
      for _ in range(STEPS // 2):
         key = rng.choice([a.get("key") for a in doc.assets()] + list(KEYS))
         text, names, prefix = self.text(rng), self.text(rng), rng.choice(PREFIXES)
         pages = [(self.text(rng), self.text(rng)) for _ in range(rng.choice((0, 1, 2, 3, 11)))]
         columns, rows = rng.choice((4, 10, 30)), rng.choice((None, 1, 4))
         which = rng.choice(("includes", "text_tables"))
         entry = rng.choice([rng.choice(tables), *lists.entries(doc, which)])
         step = rng.choice((-1, 1, 3))
         name, language = rng.choice(("language", "fallback_language")), rng.choice(LANGUAGES)
         ours = entry.replace(str(self.samples.theirs), str(self.samples.ours))
         rng.choice((
            lambda: session.edit("set single", lambda: x.set_text(doc, key, text) and None, key=key, text=text),
            lambda: session.edit("set credits", lambda: x.set_credits_pages(doc, pages, prefix), key=prefix, pages=pages),
            lambda: session.edit("add entry", lambda: lists.add_entry(doc, which, entry), key=which, text=ours),
            lambda: session.edit("add entry", lambda: lists.add_entry(doc, which, entry), key=which, text=ours),
            lambda: session.edit("remove entry", lambda: lists.remove_entry(doc, which, entry), key=which, text=ours),
            lambda: session.edit("move entry", lambda: lists.move_entry(doc, which, entry, step), key=which, text=ours,
                                 value=step),
            lambda: session.edit("set manifest language", lambda: lists.set_language(doc, name, language), key=name,
                                 text=language),
         ))()
         session.ask("text checks", lambda: x.check_text(text, columns, rows, page), text=text, w=columns, h=rows)
         session.ask("credits", lambda: self.credits(doc, prefix, text), key=prefix, text=text)
         if path == self.words or rng.random() < 0.2:
            session.ask("tables", lambda: self.listed(doc))
      session.ask("text pictures", lambda: self.pictures(text, names, page), text=text, names=names)
      session.ask("check all", lambda: self.check(doc, path))
      return session.case

   def credits(self, doc: Json, prefix: str, more: str) -> Json:
      """!The credits, as a text, and read again.
      @param doc     the manifest
      @param prefix  the keys' prefix
      @param more    a text after them
      @return all three
      """
      pages = self.texts.credits_pages(doc, prefix)
      text = self.texts.format_credits_text(pages)
      return [pages, text, self.texts.parse_credits_text(text + more)]

   def pictures(self, text: str, names: str, page: Json) -> Json:
      """!A text in the three layouts, and as credits.
      @param text   the text
      @param names  the names under it
      @param page   the code page
      @return digests and the fonts' problem
      """
      p, glyphs = self.preview, self.codepage.glyphs(None, page)
      made = [p.text_box(text, page=page, glyphs=glyphs), p.text_layer(text, 1, 1, page=page, glyphs=glyphs),
              p.text_layer(text, 15, 8, "center", page=page, glyphs=glyphs),
              p.credits_page(text, names, page=page, glyphs=glyphs)]
      shown = [[p.WIDTH, p.HEIGHT, digest(b"".join(bytes(s.rgb[i:i + 3]) + b"\xff" for i in range(0, len(s.rgb), 3)))]
               for s in made]
      return [*shown, (self.codepage.font_problems(None, page) or [None])[0]]

   def listed(self, doc: Json) -> Json:
      """!A manifest's tables, languages and fonts.
      @param doc  the manifest
      @return them
      """
      refs = self.lists.table_set(doc)
      docs = {}
      for ref in refs:
         made = answer(lambda ref=ref: docs.__setitem__(ref.path, self.document.open(ref.path, self.tables.SCHEMA)))
         assert made is None or "error" in made
      fallback = self.lists.language_setting(doc, "fallback_language")
      return [[[str(r.path), r.label, r.language, r.listed] for r in refs],
              [[lang, keys, self.lists.fallback_keys(docs, lang, fallback)]
               for lang, keys in self.lists.missing_translations(docs).items()],
              self.lists.languages(doc), self.lists.language_problem(doc), self.lists.build_language(doc),
              [[label, str(p)] for label, p in self.lists.fonts(doc)]]

   def check(self, doc: Json, path: Path) -> Json:
      """!The whole manifest compiled.
      @param doc   the manifest
      @param path  its file
      @return the fit report
      """
      ctx = self.tables.TextContext.for_manifest(path)
      fit = self.lists.fit_report(doc, ctx.page, ctx.field, self.lists.build_language(doc))
      return [fit["assets"], fit["checked"], fit["over"], fit["with_placeholders"],
              [[n["key"], n["line"], n["width"], n["box"], n["with_placeholders"]] for n in fit["lines"]]]
