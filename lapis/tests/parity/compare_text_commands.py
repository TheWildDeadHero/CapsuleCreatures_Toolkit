#!/usr/bin/env python3
"""!Compares `text`, `credits`, `text-table`, `font`, `text-box` and `manifest` of the native program with the Python
editor's, on a small game with styles, menus, tables, fonts and a code page; some of its files are damaged.

   compare_text_commands.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S] [--only WORD]
"""
from __future__ import annotations

import argparse
import json
import random
import shutil
import sys
from pathlib import Path
from typing import Any

from command_runs import CommandRuns
from parity_tools import damaged

## Commands per folder.
SERIES = 25
## Texts with control codes, placeholders, characters outside the page, and mistakes.
TEXTS = [
   "Hello", "Two\\nlines", "Wait{pause:15} here{scroll}next line", "Hello {player}!\\nWelcome to {place}.", "Café",
   "It’s é", "{pause:300}", "{nope}", "{",
   "a long text that goes on and on over the width of the box, for some lines more", "{prompt}more{prompt}",
   "Red {color:2}ink{color:1}", "{font:1}big{font:0}", "", "{{x}}", "page{page}two", "W" * 40,
   "{speed:3}slow{speed:0}fast", "日本", "a\\n\\n\\nb", "{wait}{clear}x", "{sound:5}ping", "tab\\tx", "{player} {player}"
]
## Numbers a setting gets.
NUMBERS = ["0", "1", "2", "3", "7", "8", "15", "16", "30", "100", "255", "256", "-1", "0x10", "x", "-", "1.5", "600"]


def layout(path: Path, data: Any) -> None:
   """!Writes a JSON file.
   @param path  the file
   @param data  its content
   @return nothing
   """
   path.parent.mkdir(parents=True, exist_ok=True)
   path.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=16)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--only")
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   sys.path.insert(0, str(args.toolkit / "editor" / "tests"))
   import text_fixture   # pylint: disable=import-outside-toplevel
   from capsule_studio.core import menu_styles, text_boxes   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)
   page = json.loads((args.engine / "assets/text/ascii.codepage.json").read_text(encoding="utf-8"))
   fields, menu_fields = list(text_boxes.config_fields()), list(menu_styles.menu_fields())

   def prepare(folder: Path) -> None:
      """!The game.
      @param folder  where
      @return nothing
      """
      game = text_fixture.make_game(folder)
      root = game.root
      menu = args.engine / "apps" / "sandbox_menu" / "data"
      for name in ("arrow.png", "frame.png", "menu.font.json"):
         shutil.copyfile(menu / name, root / name)
      data = json.loads(game.assets.read_text(encoding="utf-8"))
      data["assets"] += json.loads((menu / "assets.json").read_text(encoding="utf-8"))["assets"]
      data["assets"] += [{
         "key": "text:HELLO",
         "kind": "text",
         "text": "Hello"
      }, {
         "key": "text:CAFE",
         "kind": "text",
         "text": "Café"
      }, {
         "key": "text:LONG",
         "kind": "text",
         "text": "one {player}\ntwo{pause:3}\n" + "wide " * 9
      }, {
         "key": "text:CREDITS 1 HEAD",
         "kind": "text",
         "text": "Heading"
      }, {
         "key": "text:CREDITS 1 NAMES",
         "kind": "text",
         "text": "A\nB"
      }, {
         "key": "text_box:PLAIN",
         "kind": "text_box",
         "font": "font:BODY",
         "window": {
            "width": 20,
            "height": 4,
            "x": 2,
            "y": 14,
            "typing": "counter",
            "char_delay": 2,
            "speedup": "accept"
         }
      }, {
         "key": "text_box:TWO",
         "kind": "text_box",
         "font": "font:BODY",
         "fonts": {
            "1": "font:SANDBOX_MENU"
         },
         "window": {
            "width": 14,
            "height": 6,
            "x": 3,
            "y": 2,
            "frames_per_char": 3,
            "arrow_image": {
               "image": "arrow.png",
               "height": 8,
               "steps": [0, 1],
               "delay": 8
            }
         },
         "frame": {
            "first_tile": 300,
            "image": "frame.png"
         }
      }]
      data["editor"] = {"text_boxes": [{"name": "old one", "font": "font:BODY", "width": 12, "height": 4, "odd": 1},
                                       {"name": "Old Two", "window": {"x": 1}}]}
      if rng.random() < 0.4:
         data["language"] = rng.choice(["en", "de", "xx"])
      if rng.random() < 0.4:
         data["fallback_language"] = rng.choice(["en", "de"])
      if rng.random() < 0.3:
         data["text_tables"].append("text/de/main.json")
      if rng.random() < 0.4:
         at = rng.randrange(len(data["assets"]))
         data["assets"][at] = damaged(data["assets"][at], rng)
      layout(game.assets, data)
      for path in (game.en, game.font, game.scripts):
         if rng.random() < 0.12:
            layout(path, damaged(json.loads(path.read_text(encoding="utf-8")), rng))
      if rng.random() < 0.6:
         layout(root / "reference" / "project.json",
                {"schema": "capsule.project/1", "name": "t", "rom": {"title": "T", "code": "CTTT", "maker": "00"},
                 "sources": [], "assets": "../assets.json" if rng.random() < 0.2 else "assets.json",
                 **({"scripts": "scripts/scripts.json"} if rng.random() < 0.5 else {})})
      layout(root / "own.codepage.json", {**page, "language": "own"})
      layout(root / "more.json", {
         "schema": "capsule.assets/1",
         "assets": [{
            "key": "text:MORE",
            "kind": "text",
            "text": "more"
         }]
      })
      (root / "credits.txt").write_text(rng.choice(["Staff\nA\nB\n\nThanks\nYou é\n", "", "\n\nOne\n\n\nTwo\nx\n"]),
                                        encoding="utf-8")

   def option(*words: str, chance: float = 0.3) -> list[str]:
      """!Words that are sometimes there.
      @param words   the words
      @param chance  how often
      @return them or nothing
      """
      return list(words) if rng.random() < chance else []

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the game as it is.
      @param _rng    random numbers
      @param folder  where the game is
      @return its words
      """
      root = folder / "game"
      pick = rng.choice
      files = [str(root / "assets.json")] * 14 + [str(root / "none.json"), str(root / "more.json")]
      manifest = pick(files)
      data = json.loads((root / "assets.json").read_text(encoding="utf-8"))
      assets = [a for a in data.get("assets", []) if isinstance(a, dict) and isinstance(a.get("key"), str)]
      styles = [a["key"] for a in assets if a["key"].startswith("text_box:")] or ["text_box:X"]
      style = pick([*styles * 3, "text_box:NONE", "PLAIN", "font:BODY", "text_box:"])
      keys = [a["key"] for a in assets if a["key"].startswith("text:")] or ["text:X"]
      key = pick([*keys, *keys, "text:NEW", "X", "sprite:A"])
      languages = ["en", "en", "en", "de"]
      table = str(root / "text" / pick(languages) / "main.json")
      try:
         table_keys = list(json.loads(Path(table).read_text(encoding="utf-8"))["texts"]) or ["text:X"]
      except (KeyError, TypeError, OSError):
         table_keys = ["text:X"]
      table_key = pick([*table_keys * 2, "text:Main.None", "x"])
      font = str(root / pick(["fonts/body.font.json"] * 3 + ["menu.font.json", "assets.json"]))
      glyph = pick(["A", "z", " ", "é", "Q", "AB", "", "#name", "~"])
      text = pick(TEXTS)
      number = lambda: pick(NUMBERS)   # pylint: disable=unnecessary-lambda-assignment
      context = [
         *option("--code-page", str(root / pick(["own.codepage.json", "assets.json", "no.json"])), chance=0.06),
         *option("--scripts", str(root / pick(["scripts/scripts.json", "scripts/scripts.json", "no.json"])), chance=0.2)
      ]
      source = pick([["--text", text], ["--text", text], ["--table", table, table_key], []])
      keys_option = option("--keys", pick(["none", "advance", "hold", "bad"]))
      scale = option("--scale", pick(["1", "2", "3", "0", "-1", "x"]))
      field, menu_field = pick(fields), pick(menu_fields)
      setting, words = f"{field.group}.{field.name}", list(field.words)
      menu_name, menu_words = menu_field.name, list(menu_field.words)
      menu_run = [
         *option("--items",
                 pick(["Yes|No", "a|b|c|d|e|f|g", "text:Main.Greeting|text:Main.Auto|x", "|", "text:None|é"]),
                 chance=0.5),
         *option("--keys",
                 pick(["down", "down*40, a", "wait 10, a", "up up", "b", "right, down, a", "start", "zz", "", "l*3 r"]),
                 chance=0.6), *option("--kind", pick(["list", "grid", "column", "yes_no", "scroll"])),
         *option("--shown", pick(["0", "2", "3", "9"])), *option("--columns", pick(["0", "2", "3"])), *context
      ]
      colors = pick(["#102030,#ffffff", "#000000,#ffffff,#303030,#b0b0b0", "red", "", "-", "#zz", "#123456"])
      listed = str(root / pick(["more.json", "text/de/main.json", "text/en/main.json", "none.json"]))
      listed = pick([listed, Path(listed).relative_to(root).as_posix()])
      groups: dict[str, list[list[str]]] = {
         "text": [["text", "set", manifest, key, "--text", text],
                  ["text", "check", manifest, *option("--columns", pick(["10", "30", "0"]))],
                  ["text", "preview", manifest, key, "out.png", *option("--box"), *scale],
                  ["text", "set", manifest, key, "--file",
                   str(root / "credits.txt")], ["text", "codepage", "show", manifest],
                  [
                     "text", "codepage", "set", manifest,
                     pick(["0x80", "128", "0xFA", "300", "x", "0x41", "-1"]),
                     pick(["é", "ö", "A", "", "ab", "日"])
                  ], ["text", "codepage", "unset", manifest,
                      pick(["0x80", "0x41", "0xF9", "x"])],
                  [
                     "text", "codepage", "alias", manifest,
                     pick(["’", "é", "A", "“", ""]), *option(pick(["'", "e", "日", "", "é"]), chance=0.7)
                  ],
                  [
                     "text", "codepage", "import", manifest,
                     *option(str(root / pick(["own.codepage.json", "assets.json", "none.json"])), chance=0.5),
                     *option("--language", pick(["en", "de", "a b", ""])), *option("--replace")
                  ], ["credits", "import", manifest, str(root / "credits.txt")], ["credits", "export", manifest],
                  ["credits", "export", manifest, "-o", str(root / "out.txt")],
                  ["credits", "--prefix", pick(["STAFF", "CREDITS"]), "export", manifest],
                  ["credits", "preview", manifest,
                   pick(["1", "2", "0", "x"]), "out.png", *scale]],
         "text-table":
         [["text-table", "list", table, *option("--json")], ["text-table", "show", table, table_key, *context],
          ["text-table", "set", table, table_key, "--text",
           text], ["text-table", "set", table, table_key, "--file",
                   str(root / "credits.txt")],
          ["text-table", "wrap", table, table_key,
           pick(["original", "auto", "diagonal"])],
          ["text-table", "font", table, table_key,
           pick(["body", "other", "-"])],
          [
             "text-table",
             "add", table,
             pick(["text:Main.New", table_key, "New"]), text, *option("--wrap", pick(["auto", "original", "x"]))
          ], ["text-table", "remove", table,
              table_key],
          ["text-table", "rename", table, table_key,
           pick(["text:Main.R", table_key, "bad", "text:Main.Auto"])],
          [
             "text-table", "box", table, *option("--font", pick(["body", "none"])),
             *option("--width", pick(["10", "200", "0", "-4", "300"])), *option("--lines", pick(["1", "3", "0", "99"]))
          ], ["text-table", "fit", table, *option("--json"), *context],
          ["text-table", "language", table, pick(["en", "de", "-", "x y", ""])], ["text-table", "controls"]],
         "font": [["font", "info", font, *context], ["font", "glyph", font, glyph],
                  ["font", "width", font, glyph, pick(["0", "3", "8", "9", "-1"])],
                  [
                     "font", "pixel", font, glyph,
                     pick(["0", "7", "8", "-1"]),
                     pick(["0", "7", "8"]),
                     pick(["0", "1", "2", "3", "4"])
                  ],
                  [
                     "font", "metric", font,
                     pick(["line_height", "letter_spacing", "glyph_height", "x"]),
                     pick(["0", "1", "8", "9", "40", "-1"])
                  ], ["font", "add", font, glyph, *option("--width", pick(["0", "5", "9"]))],
                  ["font", "remove", font, glyph], ["font", "preview", font, text, "out.png", *scale, *context]],
         "text-box":
         [["text-box", "list", manifest], ["text-box", "show", manifest, style], ["text-box", "fields"],
          [
             "text-box",
             "add", manifest,
             pick(["text_box:A", "B", style, "",
                   "text_box:c d"]), *option("--font", pick(["font:BODY", "font:NO"])), *option("--like", style)
          ], ["text-box", "remove",
              manifest, style], *[[
                 "text-box", "set", manifest, style, setting,
                 pick([number(), number(), pick(words) if words else "x", "-"])
              ]
                                  for _ in range(4)], ["text-box", "set", manifest, style, "preview.colors", colors],
          ["text-box", "set", manifest, style,
           pick(["palette", "frame.palette"]), colors],
          [
             "text-box",
             "set", manifest, style,
             pick(["frame.image", "preview.frame_image"]),
             pick(["frame.png", "arrow.png", "none.png", "-"])
          ],
          [
             "text-box",
             "set", manifest, style, "preview.frame_entries",
             pick(["0x10,2,3", "1", "x", "-", "1,2,3,4,5,6,7,8,9"])
          ],
          [
             "text-box",
             "set", manifest, style, "window.arrow_image",
             pick([
                '{"image": "arrow.png", "height": 8, "steps": [0, 1], "delay": 4}', "{", "-", "null", "[1]",
                '{"image": "none.png"}'
             ])
          ],
          [
             "text-box",
             "set", manifest, style,
             pick(["font", "key", "nope", "window.nope", "a.b"]),
             pick(["font:BODY", "font:SANDBOX_MENU", "text_box:RENAMED", "x", "-"])
          ],
          [
             "text-box",
             "font", manifest, style,
             pick(["0", "1", "2", "256", "-1"]),
             pick(["font:BODY", "font:SANDBOX_MENU", "-", "x"])
          ], *[[
             "text-box", "preview", manifest, style, "out.png", *source, *keys_option,
             *option("--screen", pick(["1", "2", "-1", "50"])),
             *option("--frame", pick(["0", "9", "33", "5000", "-1"])), *scale, *context
          ] for _ in range(3)],
          *[["text-box", "timeline", manifest, style, *source, *keys_option, *context] for _ in range(3)],
          ["text-box", "menu", manifest, style, *option(pick(["show", "on", "off", "fields", "x"]), chance=0.7)], *[[
             "text-box", "menu", manifest, style, "set", menu_name,
             pick([
                number(),
                number(),
                pick(menu_words) if menu_words else "sprite:SANDBOX_ARROWS", "a,b", "b", "accept,cancel", "sprite:NO",
                "-"
             ])
          ] for _ in range(4)],
          ["text-box", "menu", manifest, style, "set", *option("zzz", chance=0.5),
           *option("1", chance=0.5)], *[["text-box", "menu-run", manifest, style, *menu_run] for _ in range(4)], *[[
              "text-box", "menu-preview", manifest, style, "out.png",
              *option("--frame", pick(["0", "5", "999", "-1", "-999"])), *scale, *menu_run
           ] for _ in range(2)], ["text-box", "migrate", manifest],
          ["text-box", "apply", manifest, style, table, *option("--font-name", pick(["body", "x"]))]],
         "manifest": [
            *[[
               "manifest",
               pick(["includes", "tables"]), manifest,
               *option(pick(["add", "remove", "up", "down"]), *option(listed, chance=0.95), chance=0.9)
            ] for _ in range(3)],
            [
               "manifest", "check", manifest, *option("--fit-report", str(root / "fit.json")),
               *option("--language", pick(["en", "de", "xx"])), *context
            ], ["manifest", "translations", manifest],
            ["manifest", "languages", manifest, *option("--language", pick(["en", "de", "xx"]))],
            ["manifest", "language", manifest,
             pick(["en", "de", "-", "xx", "", "a b"])],
            ["manifest", "fallback", manifest, pick(["en", "de", "-", "xx"])]
         ],
      }
      made = pick(groups[args.only or pick(["text", "text-table", "font", "text-box", "text-box", "manifest"])])
      return [word.removeprefix(f"{folder}/") for word in made]

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
