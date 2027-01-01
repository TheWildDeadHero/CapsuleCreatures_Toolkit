#!/usr/bin/env python3
"""!Compares Jade's code pages with the engine's tools/text_encoder.py (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import sys
from typing import Any

import parity

## A page with every feature: ranges, single codes, combining marks, aliases and named glyphs.
PAGE = {"schema": "capsule.codepage/1", "id": "xx",
        "ranges": [{"first": "0x20", "chars": " !\"#$%&'()*+,-./0123456789"},
                                                              {"first": 65, "chars": "ABCDEFGHIJKLMNOPQRSTUVWXYZ"}],
        "map": {"0x80": "é", "0x81": "ch", "0x82": "x\u0323\u0302", "0x83": "\U0001f600"},
        "aliases": {"’": "'", "É": "é"},
        "names": {"heart": ["0x8A"], "key_icon": ["0x8B", "0x8C"]}}
## Texts with something of every kind, right and wrong.
TEXTS = ("", "HELLO", "Hello {user}!", "A\nB", "{prompt}{page}{pause:15}", "{colors:1,2,3}", "{colors:1,2}",
         "{bgm:0x1ff}",
         "{bgm:0x0102}", "{pause:abc}", "{pause:300}", "{pause: 0b11 }", "{pause:1_0}", "{pause:010}", "{#heart}",
         "{#nothing}", "{@item} {@item:many}", "{@none}", "{@item:few}", "{@single:many}", "{@item", "{", "}", "{user",
         "{str:1}", "{nobody}", "e\u0301", "chCH", "x\u0323\u0302", "z\u0323", "\U0001f600", "\U0001f601", "’É", 5,
         None)
## The game's words.
TERMS = {"item": {"one": "ITEM", "many": "ITEMS"}, "single": "ONE"}
## Damaged pages per round.
DAMAGED = 40


def compare(both: parity.Both) -> None:
   """!Compares pages, encoding, decoding and placeholders.
   @param both  both sides
   @return None
   """
   import text_encoder as te

   def page_of(data: dict[str, Any]) -> dict[str, Any]:
      """!A page's codes, as the probe gives them."""
      page = te.CodePage(data)
      return {"codes": page.glyph_codes(), "named": page.named_codes(), "span": page.font_span()}

   both.check("text.page", lambda: page_of(PAGE), page=PAGE)
   for _ in range(both.rounds * DAMAGED):
      broken = both.damage(copy.deepcopy(PAGE))
      # A damaged page may hold a value only Python takes (a number as a name): both must refuse, in any words.
      both.check("text.page", lambda data=broken: page_of(data), exact_errors=False, page=broken)
   for data in (None, PAGE):
      page = te.CodePage(data) if data else te.DEFAULT
      for text in TEXTS:
         for rules in ({}, {"placeholders": ["user", "item"]}, {"controls": True}, {"markup": False}, {"terms": TERMS}):
            both.check("text.encode", lambda t=text, r=rules: page.encode(t, "here", **r), page=data, text=text,
                       **rules)
         field = {"str:1": 0x80, "nobody": 0x81}
         both.check("text.encode", lambda t=text: te.encode_field(t, "here", field, TERMS, codepage=page), page=data,
                    text=text, field=field, terms=TERMS)
         if isinstance(text, str):
            both.check("text.missing", lambda t=text: page.missing(t), page=data, text=text)
      for _ in range(both.rounds * DAMAGED):
         codes = [both.random.randrange(256) for _ in range(12)]
         both.check("text.decode", lambda c=codes: page.decode(c), page=data, codes=codes)
   for names in (["a", "b:1"], ["A"], ["prompt"], ["a", "a"], [1], [f"n{i}" for i in range(128)]):
      both.check("text.placeholders", lambda n=names: list(te.field_placeholders(n).values()), names=names)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
