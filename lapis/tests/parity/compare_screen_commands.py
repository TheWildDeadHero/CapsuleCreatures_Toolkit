#!/usr/bin/env python3
"""!Compares `screen-gfx` and `screen-plan` of the native program with the Python editor's, on a small game with tiles,
maps, palettes and plans; some of its files are damaged.

   compare_screen_commands.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S] [--only WORD]
"""
from __future__ import annotations

import argparse
import json
import random
import sys
from pathlib import Path

from command_runs import CommandRuns
from parity_tools import damaged

## Commands per folder.
SERIES = 25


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
   parser.add_argument("--only", choices=("screen-gfx", "screen-plan"))
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   from capsule_studio.core import indexed_png, screen_plans as sp   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)

   def prepare(folder: Path) -> None:
      """!The game.
      @param folder  where
      @return nothing
      """
      colors = bytes(rng.randrange(256) for _ in range(256 * 3))
      for name, w, h, high in (("small", 32, 16, 16), ("wide", 288, 24, 16), ("tall", 64, 72, 256), ("odd", 30, 8, 16),
                               ("huge", 640, 8, 4), ("banks", 32, 32, 64)):
         block = [rng.randrange(high) for _ in range(64)]
         same = rng.random() < 0.6
         rows = bytes(block[(y % 8) * 8 + (x % 8 if x // 8 % 2 else 7 - x % 8)] if same else rng.randrange(high)
                      for y in range(h) for x in range(w))
         if name == "banks":
            rows = bytes((y // 8 * 16 + rng.randrange(16)) for y in range(h) for x in range(w))
         (folder / f"{name}.png").write_bytes(indexed_png.encode(w, h, rows, colors[:high * 3], None))
      (folder / "tiles.4bpp").write_bytes(bytes(rng.randrange(256) for _ in range(32 * 24)))
      (folder / "map.bin").write_bytes(bytes(rng.randrange(256) for _ in range(2 * 32 * 6)))
      ramp = [f"#{i * 8:02x}{255 - i * 8:02x}40" for i in range(32)]
      shapes = [{
         "shape": "rect",
         "x": 2,
         "y": 1,
         "w": 9,
         "h": 6,
         "color": 3
      }, {
         "shape": "circle",
         "cx": 20,
         "cy": 8,
         "r": 5,
         "color": 7
      }]
      assets = [{
         "key": "tiles:FILE",
         "kind": "tiles",
         "data": "tiles.4bpp",
         "bpp": 4
      }, {
         "key": "tiles:DRAWN",
         "kind": "tiles",
         "bpp": 4,
         "width": 32,
         "height": 16,
         "fill": 2,
         "shapes": shapes
      }, {
         "key": "tiles:BLOCKS",
         "kind": "tiles",
         "bpp": 4,
         "width": 32,
         "height": 16,
         "block": [2, 2],
         "shapes": shapes
      }, {
         "key": "tiles:DEEP",
         "kind": "tiles",
         "bpp": 8,
         "width": 64,
         "height": 16,
         "fill": 200,
         "shapes": shapes
      }, {
         "key": "tilemap:CELLS",
         "kind": "tilemap",
         "cells": [rng.randrange(65536) if rng.random() < 0.3 else i % 24 for i in range(640)]
      }, {
         "key": "tilemap:NARROW",
         "kind": "tilemap",
         "columns": 8,
         "cells": [i | 0x1400 for i in range(32)]
      }, {
         "key": "tilemap:FILE",
         "kind": "tilemap",
         "data": "map.bin"
      }, {
         "key": "tilemap:TURN",
         "kind": "tilemap",
         "affine": True,
         "columns": 16,
         "cells": [i % 32 for i in range(256)]
      }, {
         "key": "palette:MAIN",
         "kind": "palette",
         "colors": ramp
      }, {
         "key": "palette:SMALL",
         "kind": "palette",
         "colors": [0, 31, "#ff8000", 32767]
      }, {
         "key": "text:X",
         "kind": "text",
         "text": "x"
      }]
      if rng.random() < 0.4:
         at = rng.randrange(len(assets))
         assets[at] = damaged(assets[at], rng)
      manifest = folder / "assets.json"
      manifest.write_text(json.dumps({
         "schema": "capsule.assets/1",
         "id": "t",
         "assets": assets
      }, indent=1),
                          encoding="utf-8")
      plan = {
         "schema":
         sp.SCHEMA,
         "name":
         "title",
         "assets":
         "../assets.json",
         "mode":
         rng.choice([0, 0, 0, 1, 2]),
         "layers": [{
            "bg": b,
            "char_block": rng.randrange(4),
            "screen_block": 28 + b,
            "priority": rng.randrange(4),
            "first_tile": rng.choice([0, 0, 4]),
            "tiles": rng.choice(["tiles:FILE", "tiles:DRAWN", "tiles:DEEP", ""]),
            "tilemap": rng.choice(["tilemap:CELLS", "tilemap:NARROW", "tilemap:TURN", ""]),
            "bpp8": rng.random() < 0.3,
            "scroll_x": rng.choice([0, 0, 13, -9]),
            "scroll_y": rng.choice([0, 0, 200, 5]),
            "screen_size": rng.choice([0, 0, 1, 2, 3])
         } for b in range(rng.randint(0, 4))],
         "palettes": [{
            "palette": "palette:MAIN",
            "banks": 2
         }, {
            "palette": "palette:MAIN",
            "target": "obj",
            "tag": 5,
            "from_bank": 1
         }],
         "windows": [{
            "name": "main",
            "bg": 0,
            "x": 2,
            "y": 14,
            "w": 20,
            "h": 4,
            "first_tile": 40,
            "fill": 6
         }],
         "sheets": [{
            "tag": 1,
            "tiles": "tiles:FILE"
         }, {
            "tag": 2,
            "reserve": 16
         }],
         "sprites": [{
            "name": f"s{i}",
            "sheet": rng.choice([1, 1, 2]),
            "palette_tag": 5,
            "shape": rng.choice(["square", "wide", "tall"]),
            "size": rng.randrange(3),
            "x": rng.randrange(-10, 250),
            "y": rng.randrange(-20, 170),
            "priority": rng.randrange(4),
            "subpriority": rng.randrange(3),
            "hflip": rng.random() < 0.3,
            "vflip": rng.random() < 0.3,
            "affine": rng.choice(["off", "off", "double"]),
            "frame": rng.choice([0, 0, 4])
         } for i in range(rng.randint(0, 8))],
         "transitions": {
            "open":
            "to_black",
            "in":
            rng.choice(
               ["from_white",
                {
                   "mask": "bg",
                   "delay": rng.choice([-2, 0, 3]),
                   "from": 16,
                   "to": 2,
                   "color": "#ff0000"
                }]),
            "out":
            "to_black"
         }
      }
      if rng.random() < 0.4:
         plan["fade_style"] = {"step": 3, "alternate": rng.random() < 0.5}
      if rng.random() < 0.4:
         section = rng.choice(["layers", "palettes", "windows", "sheets", "sprites"])
         if plan[section]:
            at = rng.randrange(len(plan[section]))
            plan[section][at] = damaged(plan[section][at], rng)
      (folder / "screens").mkdir()
      (folder / "screens" / "title.screen.json").write_text(json.dumps(plan, indent=1), encoding="utf-8")

   def option(*words: str, chance: float = 0.3) -> list[str]:
      """!Words that are sometimes there.
      @param words   the words
      @param chance  how often
      @return them or nothing
      """
      return list(words) if rng.random() < chance else []

   def graphics(folder: Path) -> list[str]:
      """!A screen-gfx command.
      @param folder  where the game is
      @return its words
      """
      pick = rng.choice
      data = json.loads((folder / "assets.json").read_text(encoding="utf-8"))
      keys = [a["key"] for a in data["assets"] if isinstance(a.get("key"), str)]
      # pylint: disable-next=unnecessary-lambda-assignment
      of = lambda kind: pick([k for k in keys if k.startswith(kind)] * 3 + ["nothing", pick(keys)])
      name = pick(["New One", "tiles:B", "X:y", "CELLS", "é", "a -_b"])
      small = pick(["0", "1", "2", "3", "15", "31", "-1", "40"])
      palette = option("--palette", pick(["palette:MAIN", "palette:SMALL", "palette:NONE", "tiles:FILE"]), chance=0.6)
      picture = pick(["small.png"] * 3 +
                     ["wide.png", "tall.png", "odd.png", "huge.png", "banks.png", "none.png", "map.bin"])
      return [
         "screen-gfx",
         pick(["assets.json"] * 30 + ["new.json"]), *pick([
            ["list"], ["show", of("tile")], ["show", of("palette")],
            [
               "new",
               pick(["tiles", "tilemap", "palette", "x"
                     ]), name, *option("--size", pick(["16x16", "8x4", "30x8", "0x0", "x", "64X32"])),
               *option("--bpp", pick(["4", "8", "5"])), *option("--banks", pick(["0", "2", "33"])), *option("--affine")
            ],
            [
               "set",
               of("tiles"),
               pick([
                  "bpp=8", "bpp=4", "block=[2,2]", "width=64", "height=-", "zz=1", "shapes=[]", "key=tiles:Q", "bpp",
                  "=1", "fill=4", "data=nofile"
               ])
            ],
            [
               "set",
               of("tilemap"),
               pick(["columns=16", "columns=-", "affine=true", "cells=[1,2]", "data=map.bin", "kind=tiles"]),
               *option("columns=4")
            ], ["color",
                of("palette"), small,
                pick(["#123456", "#zz", "31", "0x7fff", "40000", "x", "-1", "#ABCDEF"])
                ], ["banks", of("palette"), small],
            [
               "paint",
               of("tilemap"), small, small,
               pick(["t3 p1 h", "5", "0x1400", "t2000", "p3 vh t1", "q", "", "-1", "t300"]),
               *option("--size", pick(["3x2", "0x1", "40x1", "2"])), *option("--step", pick(["1", "-3", "100"]))
            ], ["rows", of("tilemap"), pick(["0", "2", "20", "40", "-1"])], ["to-cells", of("tilemap")],
            [
               "import", name, picture, *option("--bpp", "8", chance=0.5), *option("--no-map"), *option("--no-palette"),
               *option("--no-dedupe"), *option("--no-flips")
            ], ["export", of("tiles"), "out.png", *palette, *option("--bank", small)],
            ["render", of("tile"), "out.png", *palette, *option("--bank", small)], ["render",
                                                                                    of("palette"), "out.png"],
            [
               "render",
               of("tilemap"), "out.png", *palette, *option("--tiles", of("tiles"), chance=0.8),
               *option("--first-tile", small)
            ]
         ])
      ]

   def assignment(section: str) -> str:
      """!A field of a plan's section with a value.
      @param section  the section
      @return FIELD=VALUE
      """
      field = rng.choice(sp.FIELDS[section])
      values = [
         "0", "1", "2", "5", "31", "300", "-4", "on", "off", "x", "", "0x10", "snake_case",
         str(field.lo),
         str(field.hi),
         str(field.hi + 1)
      ]
      if field.kind == sp.CHOICE:
         values += list(sp.choices_of(field)) * 6
      if field.kind == sp.ASSET:
         values += [
            f"{field.choices[0]}:{n}" for n in ("FILE", "MAIN", "DRAWN", "CELLS", "NARROW", "TURN", "DEEP", "NONE")
         ] * 3
      return f"{rng.choice([field.key] * 20 + ['nope'])}={rng.choice(values)}"

   def plans(_folder: Path) -> list[str]:
      """!A screen-plan command.
      @param _folder  where the game is
      @return its words
      """
      pick = rng.choice
      section = pick(sp.SECTIONS)
      plan = pick(["screens/title.screen.json"] * 14 + ["screens/other.screen.json", "none.json", "assets.json"])
      fields = [assignment(section) for _ in range(rng.randint(1, 3))]
      index = pick(["0", "0", "1", "2", "9", "-1"])
      later = option("--later")
      return [
         "screen-plan", *pick(
            [["list", pick(["assets.json", "none.json"])], ["new", "assets.json",
                                                            pick(["other", "Bad Name", "title"])], ["fields", section],
             *[["show", plan], ["check", plan, *later], ["vram", plan, *later]] * 2, ["add", plan, section, *fields],
             ["add", plan, section], ["add", plan, section, *fields], *[["set", plan, section, index, *fields]] * 3,
             ["remove", plan, section, index], ["move", plan, section, index,
                                                pick(["up", "down"])], ["mode", plan,
                                                                        pick(["0", "1", "2", "3"])],
             ["steps", plan, *pick([["tasks", "build_oam"], [], ["nope"], ["tasks"] * 9])],
             [
                "transition", plan,
                pick(sp.TRANSITIONS),
                pick([
                   *sp.PRESETS, "zz", '{"from": 3, "to": 12}', '{"mask": 65535, "color": "#zz"}',
                   '{"mask": "obj", "delay": 2}', '{"x": 1}', '{"delay": 200}', "5", '{"to": 17}',
                   '{"color": 31, "delay": -3}'
                ])
             ],
             [
                "fade-style", plan,
                pick([
                   "-", '{"step": 1}', '{"step": 2, "alternate": true, "finish_calls": 3}', '{"rounding": "nope"}',
                   '{"q": 1}', "x", '{"step": 99}', '{"rounding": "' + pick(list(sp.engine_lists()["roundings"])) + '"}'
                ])
             ],
             [
                "exit", plan, *pick([[], ["close"], ["close_now"], ["replace", "other"], ["replace"],
                                     ["replace_now", "Bad Name"], ["replace", "title"]])
             ], ["frames", plan, pick(sp.TRANSITIONS)], *[[
                "render", plan, "out.png", *later, *option("--guides"), *option("--transition", pick(sp.TRANSITIONS)),
                *option("--call", pick(["0", "5", "99", "-1"]))
             ]] * 3, *[["export", plan, "out.h"]] * 2])
      ]

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the game as it is.
      @param _rng    random numbers
      @param folder  where the game is
      @return its words
      """
      return {
         "screen-gfx": graphics,
         "screen-plan": plans
      }[args.only or rng.choice(["screen-gfx", "screen-plan"])](folder)

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
