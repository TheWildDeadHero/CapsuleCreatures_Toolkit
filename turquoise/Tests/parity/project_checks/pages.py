"""!Code pages: the texts of a game, the characters its page lacks, its fonts, and random changes of the page."""
from __future__ import annotations

import json
import random
from pathlib import Path
from typing import Any

from .case import Case, dumped, spoiled

## Characters given to codes and aliases.
CHARACTERS = ("é", "É", "ß", "“", "”", "A", "0", " ", "e\u0301", "ab", "", "あ", "{", "…", "\n", "~")
## Texts of the game.
TEXTS = ("Hello", "Café “noir”", "{player} got {@item:many}…", "Größe {x", "あい", "a\nb", "e\u0301te\u0301")


def cases(rng: random.Random, count: int, engine: Path) -> list[Case]:
   """!The cases.
   @param rng     the random source
   @param count   how many
   @param engine  the engine checkout
   @return them
   """
   from capsule_studio.core import codepage, project

   def run(root: Path, values: dict[str, Any]) -> Any:
      """!Does the changes and tells what is shown then.
      @param root    the case's folder
      @param values  the case's values
      @return the answer
      """
      doc = project.open_project(root / "reference/project.json")
      if "own" in values:
         with doc.edit("x"):
            codepage.import_page(doc, None, values["own"], values["replaces"])
         doc.save()
      if codepage.page_path(doc) is None:
         return None
      page_doc = codepage.open_page(doc)
      refused = []
      for what, *step in values["steps"]:
         try:
            with page_doc.edit("x"):
               if what == "set":
                  codepage.set_code(page_doc, *step)
               elif what == "unset":
                  codepage.unset_code(page_doc, *step)
               else:
                  codepage.set_alias(page_doc, *step)
         except Exception as error:   # every refusal, whatever its class
            refused.append(str(error))
      page_doc.save()
      page = codepage.check(page_doc.data)
      try:
         glyphs = codepage.glyphs(doc, page)
      except (Exception, SystemExit):   # unreadable fonts: font_problems() says so
         glyphs = {}
      cells = [sum(glyphs[c], []) if c in glyphs else None for c in page.glyph_codes()]
      problems = codepage.font_problems(doc, page)
      return [refused, [list(t) for t in codepage.texts(doc)], [[k, v] for k, v in codepage.missing(doc, page).items()],
              cells, problems[0] if problems else None]

   text = lambda: rng.choice(TEXTS)   # noqa: E731
   ascii_page = json.loads((engine / "assets/text/ascii.codepage.json").read_text(encoding="utf-8"))
   font = (engine / "assets/fonts/default_8x8.txt").read_text(encoding="utf-8")
   out = []
   for _ in range(count):
      page = {**ascii_page, "aliases": {"“": '"'}} if rng.random() < 0.5 else ascii_page
      if rng.random() < 0.15:
         page = spoiled(rng, page)
      language = rng.choice(("en", "en", "de"))
      manifest: dict[str, Any] = {
         "schema": "capsule.project/1", "name": "demo", "maps": "w.json", "assets": "a.json", "scripts": "s/s.json",
         "battle": "b/battle.json",
         "text": {"language": language, "code_pages": {"en": "t/en.json"}, "fonts": {"en": ["f.txt", "g.txt"]}}}
      if rng.random() < 0.3:
         del manifest["text"][rng.choice(("fonts", "language", "code_pages"))]
      if rng.random() < 0.1:
         manifest["text"] = rng.choice((None, 3))
      battle: dict[str, Any] = {
         "schema": "capsule.battle/1", "structure": "structure.json", "species": [{"name": text()}, {}],
         "moves": [{"name": text()}], "presenters": [{"name": text(), "intro": text(), "defeat": 3}],
         "messages": {"won": text(), "odd": 1}}
      structure = {
         "schema": "capsule.structure/1", "statuses": [{"name": text(), "texts": {"start": text()}}],
         "volatiles": [{"name": text(), "texts": {"end": text()}}], "stats": [{"name": "hp", "label": text()},
                                                                              {"name": "x"}],
         "stages": [{"stat": "hp"}, {"name": text()}, {"stat": "x", "label": text()}],
         "resources": [{"name": text()}, {"name": "pp", "label": text()}],
         "terms": {"creature": text(), "move": {"one": text()}, "type": {"one": "Glass box", "many": text()},
                   "party": 4, "plural": rng.choice(("english", "same"))}}
      if rng.random() < 0.2:
         del battle["structure"]
      files: dict[str, str | bytes] = {
         "t/en.json": dumped(page), "reference/project.json": dumped(manifest),
         "w.json": dumped({"schema": "capsule.world/1", "locations": {"home": {"name": text()}, "b": {}}}),
         "a.json": dumped({"schema": "capsule.assets/1", "assets": [{"key": "t", "kind": "text", "text": text()},
                                                                   {"key": "u", "kind": "palette"}]}),
         "s/s.json": dumped({"schema": "capsule.scripts/1", "sources": ["m.cscript", "gone.cscript"]}),
         "s/m.cscript": f'script a {{ msgbox {dumped(text())}; }}\n// "no"\n' + rng.choice(("", '"open')),
         "b/battle.json": dumped(battle), "b/structure.json": dumped(structure), "f.txt": font,
         "g.txt": rng.choice(("U+00E9 ..#.. ..... .###. #...# ##### #.... .###.\n", "# none\n", "0x41 .....\n", "odd\n",
                              "0x41 ..#.. ..... .###. #...# ##### #.... .###.\n", "0x65+U+0301 ..#.. ..... .###. #...# "
                              "##### #.... .###.\n0x7F x\n"))}
      values: dict[str, Any] = {"path": "@/reference/project.json", "steps": []}
      for _k in range(rng.randrange(4)):
         what = rng.choice(("set", "set", "unset", "alias", "drop"))
         code, character = rng.choice((0x41, 0x7F, 0x80, 0x30, 0x20, 0xF0, 300)), rng.choice(CHARACTERS)
         values["steps"].append(["set", code, character] if what == "set" else ["unset", code] if what == "unset" else
                                [what, character, rng.choice(("'", "A", "é", "")) if what == "alias" else None])
      if rng.random() < 0.15:
         values.update({"own": rng.choice(("en", "de", "fr")), "replaces": rng.random() < 0.5})
      out.append(Case("code page", values, lambda r, v=values: run(r, v), files))
   return out
