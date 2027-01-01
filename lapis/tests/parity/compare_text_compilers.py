#!/usr/bin/env python3
"""!Compares the native text encoder and font compiler with the engine's, call by call.

   python3 compare_text_compilers.py --engine ENGINE --native PROGRAM [--rounds N]
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

## Seed of the random calls: a difference can be run again.
SEED = 7
## Pieces random texts are made of.
PIECES = [
   "a", "Z", " ", "\n", "é", "e\u0301", "’", "€", "{", "}", "{user}", "{move}", "{name}", "{str:1}", "{prompt}",
   "{page}", "{pause:15}", "{pause:0x1_0}", "{pause:}", "{pause:255}", "{pause:300}", "{pause:-1}", "{pause:010}",
   "{colors:1,2,3}", "{colors:1, 2 ,3}", "{colors:1}", "{bgm:0xff01}", "{bgm:513}", "{se:x}", "{scroll}", "{scroll:1}",
   "{#heart}", "{#nope}", "{#key_icon}", "{@hp}", "{@hp:many}", "{@item:many}", "{@item:few}", "{@none}", "{@", "{@x",
   "中", "\u0301", "'", '"', "\\", "\u2028", "\u00a0"
]
## A small page with aliases, characters of several code points and named glyphs.
PAGE = {"schema": "capsule.codepage/1", "id": "xx", "name": "Test",
        "ranges": [{"first": "0x20", "chars": "".join(chr(c) for c in range(0x20, 0x7F))}],
        "map": {"0x80": "é", "0X81": "ẍ̣", "0x82": "€"},
        "aliases": {"’": "'", "€€": "EUR"}, "names": {"heart": ["0x8A"], "key_icon": ["0x8B", 140]}}
## Changes that damage a page: a path of keys and the new value (None removes the key).
DAMAGE = [(["schema"], "x"), (["id"], ""), (["id"], None), (["name"], None), (["name"], 5), (["extra"], 1),
          (["ranges"], {}), (["ranges", 0], 3), (["ranges", 0, "first"], "20"), (["ranges", 0, "first"], "0xZZ"),
          (["ranges", 0, "first"], 250), (["ranges", 0, "first"], True), (["ranges", 0, "chars"], "a\n"),
          (["ranges", 0, "chars"], "aa"), (["ranges", 0, "more"], 1), (["map"], []), (["map", "0x20"], "z"),
          (["map", "0x90"], "a"), (["map", "zz"], "a"), (["map", "0x90"], ""), (["map", "0x90"], 5),
          (["map", "0x90"], "e\u0301"), (["map", "0xFA"], "ü"), (["aliases"], 1), (["aliases", "a"], "b"),
          (["aliases", "ü"], "ß"), (["aliases", "ü"], ""), (["names"], 1), (["names", "Bad"], ["0x20"]),
          (["names", "ok"], []), (["names", "ok"], ["0x_41"]), (["names", "ok"], [1.5]), (["ranges"], []),
          (["ranges", 0, "chars"], " !\"#$%&'()*+,-./0123456780")]
## A small proportional font.
FONT = {"schema": "capsule.font/2", "name": "f", "cell": [8, 2], "line_height": 3, "letter_spacing": 1,
        "glyphs": {"A": {"width": 6, "rows": ["00112233", "01230123"]}, "D": {"rows": ["00000000", "11111111"]},
                   "#heart": {"width": 8, "rows": ["33333333", "22222222"]}}}
## Changes that damage a font.
FONT_DAMAGE = [(["schema"], 1), (["extra"], 1), (["cell"], [8]), (["cell"], [6, 2]), (["cell"], [36, 2]),
               (["cell"], [8, 0]), (["cell"], [True, 8]), (["cell"], None), (["line_height"], 256),
               (["line_height"], None), (["line_height"], True), (["letter_spacing"], -1), (["glyph_height"], 3),
               (["glyph_height"], 1), (["glyph_height"], True),
               (["glyphs"], {}), (["glyphs"], []), (["glyphs", "中"], {}), (["glyphs", "#key_icon"], {}),
               (["glyphs", "#none"], {}), (["glyphs", "A"], 5), (["glyphs", "A", "rows"], ["00112233"]),
               (["glyphs", "A", "rows", 0], "0011223"), (["glyphs", "A", "rows", 0], "00112234"),
               (["glyphs", "A", "rows", 0], 7), (["glyphs", "A", "width"], 300), (["glyphs", "A", "width"], 0),
               (["glyphs", "’"], {
                  "rows": ["0" * 8] * 2
               })]


def changed(data: Any, path: list[Any], value: Any) -> Any:
   """!A copy with one value changed.
   @param data   the data
   @param path   keys to the value
   @param value  the new value (None removes it)
   @return the copy
   """
   out = copy.deepcopy(data)
   at = out
   for key in path[:-1]:
      at = at[key]
   if value is None:
      at.pop(path[-1])
   else:
      at[path[-1]] = value
   return out


class Engine:
   """!Runs the calls with the engine's modules."""

   def __init__(self, engine: Path) -> None:
      """!Loads them.
      @param engine  the checkout
      """
      sys.path.insert(0, str(engine / "tools"))
      import font_compiler
      import script_compiler
      import text_encoder
      ## The script compiler (its field placeholders).
      self.scripts = script_compiler
      ## The font compiler.
      self.fonts = font_compiler
      ## The text encoder.
      self.texts = text_encoder

   def run(self, call: dict[str, Any]) -> dict[str, Any]:
      """!Runs a call.
      @param call  the call
      @return "ok" with the result or "error" with the message
      """
      try:
         return {"ok": self._one(call)}
      except self.scripts.ScriptError as e:
         return {"error": e.message}
      except (self.texts.TextError, SystemExit, OSError) as e:
         return {"error": str(e)}

   def _one(self, call: dict[str, Any]) -> Any:
      """!Runs a call that may fail.
      @param call  the call
      @return the result
      """
      page = call.get("page")
      page = self.texts.DEFAULT if page is None else self.texts.CodePage.load(page) if isinstance(page, str) \
         else self.texts.CodePage(page, "page")
      kind = call["call"]
      if kind == "page":
         return {"id": page.id, "name": page.name, "characters": [page.chars[c] for c in page.glyph_codes()],
                 "codes": page.glyph_codes(), "named": page.named_codes(), "span": list(page.font_span())}
      if kind == "missing":
         return page.missing(call["text"])
      if kind == "encode":
         field = self.texts.field_placeholders(call["field"]) if "field" in call else None
         codes = page.encode(call.get("text"), "here", call.get("allowed", []), call.get("terms"),
                             known=self.texts.PLACEHOLDERS if field is None else field,
                             markup=call.get("markup", True), controls=call.get("controls", False))
         return [codes, page.decode(codes, field)]
      if kind == "encode_field":
         return page.encode_field(call.get("text"), "here", self.texts.field_placeholders(call["field"]),
                                  call.get("terms")) if hasattr(page, "encode_field") else \
            self.texts.encode_field(call.get("text"), "here", self.texts.field_placeholders(call["field"]),
                                    call.get("terms"), codepage=page)
      if kind == "placeholders":
         field = self.scripts.FieldPlaceholders(call["manifest"], page)
         return [[[name, field.codes[name], b[0], field.widths[name]] for name, b in field.bindings.items()],
                 field.encode(call.get("text"), "here")]
      if kind == "font":
         font = self.fonts.compile_proportional(Path(call["path"]), page)
         return {**{k: int(v) if isinstance(v, bool) else v for k, v in font.items()},
                 "cell": [int(v) for v in font["cell"]], "codes": sorted(font["codes"])}
      glyphs = self.fonts.parse_characters(Path(call["path"]))
      for more in call.get("more", []):
         glyphs = self.fonts.merge(glyphs, self.fonts.parse_characters(Path(more)), Path(more))
      first, laid = self.fonts.layout(glyphs, page)
      return [first, [None if rows is None else self.fonts.pack_2bpp(self.fonts.render(rows)) for _, rows in laid]]


def make_calls(engine: Path, folder: Path, rounds: int) -> list[dict[str, Any]]:
   """!The calls to compare.
   @param engine  the checkout
   @param folder  a folder for damaged files
   @param rounds  how many random texts
   @return the calls
   """
   rng = random.Random(SEED)
   calls = [{"call": "page"}, {"call": "page", "page": PAGE}, {"call": "page", "page": 5}]
   calls += [{"call": "page", "page": changed(PAGE, path, value)} for path, value in DAMAGE]
   pages = [str(p) for p in sorted(engine.rglob("*.codepage.json"))]
   calls += [{"call": "page", "page": p} for p in [*pages, str(folder / "no.json")]]
   terms = {"hp": "HP", "item": {"one": "it’em", "many": "e\u0301s"}, "empty": None}
   for _ in range(rounds):
      text = "".join(rng.choice(PIECES) for _ in range(rng.randrange(1, 5)))
      call = {"call": "encode", "text": text, "allowed": rng.sample(["user", "move", "name", "str:1"], 2),
              "controls": rng.random() < 0.6, "markup": rng.random() < 0.8}
      if rng.random() < 0.7:
         call["page"] = PAGE
      if rng.random() < 0.6:
         call["terms"] = terms
      if rng.random() < 0.5:
         call["field"] = ["name", "str:1"]
      calls += [call, {"call": "missing", "text": text, "page": PAGE}]
      calls.append({"call": "encode_field", "text": text, "field": ["name", "str:1"], "page": PAGE, "terms": terms})
   for names in (["Bad"], [5], ["prompt"], ["pause"], ["a", "a"], [f"n{i}" for i in range(200)], ["a:b:c"], ["a:"],
                 [f"n{i}" for i in range(127)]):
      calls.append({"call": "encode_field", "text": "a", "field": names})
   calls.append({"call": "encode", "text": 5})
   roles = ["species_key", "owner_secret", "nickname", "pp", "seed", "level", "experience", "nope", 5, "text_language"]
   bindings = [{"name": 7}, {"name": 0}, {"name": 25}, {"name": True}, {"var": "x"}, {"var": 1}, {"term": "hp"},
               {"term": "hp", "form": "many"}, {"term": "item", "form": "many"}, {"term": "item", "form": 3},
               {"term": "no"}, {"term": "long"}, {"term": "bad"}, {}, 5, {"name": 1, "var": "x"},
               {"name": 1, "slot": 1}, *({"record": r} for r in roles), {"record": "level", "slot": 5},
               {"record": "level", "slot": 6}, {"record": "level", "slot": True}]
   words = {"hp": "HP", "item": {"one": "item", "many": "items"}, "long": "x" * 25, "bad": "中"}
   for binding in bindings:
      for all_terms in (words, None, {}, 5, {"hp": 5}):
         manifest = {"placeholders": {"first": {"name": 3}, "it": binding}, "terms": all_terms}
         calls.append({"call": "placeholders", "manifest": manifest, "text": "{first} {it}{@hp}{pause:3}"})
   calls += [{"call": "placeholders", "manifest": m, "text": "{x}"} for m in ({}, {"placeholders": []})]
   for i, (path, value) in enumerate([(["name"], "g"), *FONT_DAMAGE]):
      file = folder / f"f{i}.font.json"
      file.write_text(json.dumps(changed(FONT, path, value)), encoding="utf-8")
      calls.append({"call": "font", "path": str(file), "page": PAGE})
   (folder / "bad.font.json").write_text("{", encoding="utf-8")
   calls += [{"call": "font", "path": str(folder / name), "page": PAGE} for name in ("bad.font.json", "none.json")]
   for file in sorted(engine.rglob("*.font.json")):
      calls += [{"call": "font", "path": str(file), "page": page} for page in [None, *pages]]
   fonts = sorted((engine / "assets" / "fonts").glob("*.txt"))
   calls += [{"call": "fixed_font", "path": str(file), "page": page} for file in fonts for page in [None, *pages]]
   row = " ....." * 7
   for i, text in enumerate([
         f"0x41{row}\n0x41{row}", f"41{row}", "0x41 .....", f"0x41 ....{row[6:]}", f"u+65+0x301{row}",
         f"0x20{row}\x0c0x21{row} .#x..", "# only", f"0x110000{row}"
   ]):
      (folder / f"t{i}.txt").write_text(text, encoding="utf-8")
      calls.append({"call": "fixed_font", "path": str(folder / f"t{i}.txt")})
   calls.append({"call": "fixed_font", "path": str(fonts[0]), "more": [str(folder / "t4.txt"), str(fonts[0])]})
   calls.append({"call": "fixed_font", "path": str(folder / "none.txt")})
   return calls


def main() -> int:
   """!Runs the comparison.
   @return exit status: 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=1500)
   options = parser.parse_args()
   engine = Engine(options.engine)
   with tempfile.TemporaryDirectory() as holder:
      folder = Path(holder)
      calls = make_calls(options.engine.resolve(), folder, options.rounds)
      file = folder / "calls.json"
      file.write_text(json.dumps(calls), encoding="utf-8")
      done = subprocess.run([options.native, "--engine", str(options.engine), "developer", "compile", str(file)],
                            capture_output=True, text=True)
      results = [json.loads(line) for line in done.stdout.split("\n") if line]
      print(done.stderr, end="")
      different = 0
      for i, call in enumerate(calls):
         wanted = engine.run(call)
         found = results[i] if i < len(results) else None
         if wanted != found:
            different += 1
            if different <= 8:
               print(
                  f"{json.dumps(call, ensure_ascii=False)[:300]}\n"
                  f"   engine {str(wanted)[:300]}\n   native {str(found)[:300]}"
               )
   print(f"{len(calls) - different} of {len(calls)} calls give the same")
   return int(different != 0)


if __name__ == "__main__":
   sys.exit(main())
