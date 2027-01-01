#!/usr/bin/env python3
"""!Writes src/core/unicode_tables.inc: what the compilers need of Unicode.

The engine's tools make an asset's key from unicodedata.normalize("NFC", name).upper() and check names with
isidentifier(), so the tables come from the same functions. Run it again when the engine moves to a Python with newer
Unicode data:

   python3 jasper/tools/make_unicode_tables.py
"""
from __future__ import annotations

import sys
import unicodedata
from pathlib import Path

## The file written, beside the core's sources.
TARGET = Path(__file__).resolve().parent.parent / "src" / "core" / "unicode_tables.inc"
## First code point that is not ASCII.
FIRST = 0x80
## First and last code points that are halves of pairs.
SURROGATES = range(0xD800, 0xE000)
## Hangul syllables are composed by arithmetic.
HANGUL = range(0xAC00, 0xD7A4)
## Longest line written.
WIDTH = 116
## Characters around an entry: the blank before it and the comma after it.
SEPARATORS = 2
## Base of the numbers in the decompositions.
HEX = 16
## Characters of the longest capital form.
MAX_CAPITALS = 3


def rows(entries: list[str]) -> list[str]:
   """!Fills lines with table entries.
   @param entries  the entries as C++
   @return lines
   """
   lines = [""]
   for entry in entries:
      if len(lines[-1]) + len(entry) + SEPARATORS > WIDTH:
         lines.append("")
      lines[-1] += ("   " if not lines[-1] else " ") + entry + ","
   return lines


def table(kind: str, name: str, entries: list[str]) -> list[str]:
   """!One table as C++.
   @param kind     type of its entries
   @param name     its name
   @param entries  the entries as C++
   @return lines
   """
   return [f"constexpr {kind} {name}[] = {{", *rows(entries), "};", ""]


def identifier_ranges(points: list[int]) -> list[str]:
   """!Runs of characters that identifiers may hold.
   @param points  the code points to look at, ascending
   @return entries of first, last and whether an identifier may start with one
   """
   runs: list[list[int]] = []
   for c in points:
      if not ("a" + chr(c)).isidentifier():
         continue
      starts = chr(c).isidentifier()
      if runs and runs[-1][1] == c - 1 and runs[-1][-1] == starts:
         runs[-1][1] = c
      else:
         runs.append([c, c, starts])
   return [f"{{0x{first:X}, 0x{last:X}, {'true' if starts else 'false'}}}" for first, last, starts in runs]


def main() -> int:
   """!Writes the tables.
   @return exit status
   """
   points = [c for c in range(FIRST, sys.maxunicode + 1) if c not in SURROGATES and c not in HANGUL]
   capitals, pairs, classes = [], [], []
   for c in points:
      upper = chr(c).upper()
      if upper != chr(c):
         codes = [ord(u) for u in upper] + [0] * (MAX_CAPITALS - len(upper))
         capitals.append(f"{{0x{c:X}, {{{', '.join(f'0x{u:X}' for u in codes)}}}}}")
      if unicodedata.combining(chr(c)):
         classes.append(f"{{0x{c:X}, {unicodedata.combining(chr(c))}}}")
      parts = unicodedata.decomposition(chr(c)).split()
      if parts and not parts[0].startswith("<"):
         first, second = int(parts[0], HEX), int(parts[1], HEX) if len(parts) > 1 else 0
         composes = unicodedata.normalize("NFC", chr(c)) == chr(c)
         pairs.append(f"{{0x{c:X}, 0x{first:X}, 0x{second:X}, {'true' if composes else 'false'}}}")
   names = identifier_ranges([c for c in range(FIRST, sys.maxunicode + 1) if c not in SURROGATES])
   lines = ["/// @file",
            f"/// Unicode {unicodedata.unidata_version}: capitals, composed characters, combining classes, names.",
            "/// Written by tools/make_unicode_tables.py; do not edit by hand.", "",
            *table("Capital", "kCapitals", capitals), *table("Composition", "kCompositions", pairs),
            *table("CombiningClass", "kCombiningClasses", classes),
            *table("NameRange", "kNameRanges", names)]
   TARGET.write_text("\n".join(lines).rstrip("\n") + "\n", encoding="utf-8", newline="\n")
   print(f"{TARGET.name}: {len(capitals)} capitals, {len(pairs)} compositions, {len(classes)} combining classes, "
         f"{len(names)} ranges of names")
   return 0


if __name__ == "__main__":
   sys.exit(main())
