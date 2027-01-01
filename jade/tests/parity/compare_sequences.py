#!/usr/bin/env python3
"""!Compares Jade's sequence compiler with the engine's tools/sequence_compiler.py (see parity.py for how to run it):
the C++ table, the warnings, the counts of commands, and the refusals."""
from __future__ import annotations

import copy
import json
import sys
from pathlib import Path

import asset_samples
import parity
from parity import Json

## Damaged manifests per round, for each manifest.
DAMAGED = 60
## Damaged manifests of the made one per round: it has every command.
DAMAGED_MADE = 600
## Every command with usual values.
COMMANDS: list[Json] = [
   {"op": "wait", "frames": 3}, {"op": "wait_for", "what": "fade"}, {"op": "wait_for", "what": "sprite", "slot": 2},
   {"op": "wait_for", "what": "input", "keys": ["a", "START"]}, {"op": "wait_for", "what": "song_frame", "frame": 90},
   {"op": "wait_for", "what": "cond", "cond": "ready"}, {"op": "fade", "dir": "in"},
   {"op": "fade", "dir": "out", "color": "white", "frames": 16}, {"op": "video_mode", "mode": 1},
   {"op": "bg_load", "bg": 2, "asset": "image:SKY"}, {"op": "bg_show", "bg": 0}, {"op": "bg_hide", "bg": 3},
   {"op": "bg_pos", "bg": 1, "x": -8, "y": 12}, {"op": "bg_scroll", "bg": 1, "vx": 0.25, "vy": -1.5},
   {"op": "blend", "mode": "alpha", "src": 8, "tgt": 16, "src_layers": ["bg0", "obj"], "tgt_layers": ["backdrop"]},
   {"op": "blend_ramp", "src": 0, "tgt": 16, "frames": 30}, {"op": "spr_load", "slot": 1, "asset": "sprite:HERO"},
   {"op": "spr_show", "slot": 1}, {"op": "spr_hide", "slot": 5}, {"op": "spr_pos", "slot": 1, "x": 10, "y": -4},
   {"op": "spr_move", "slot": 1, "vx": 1.001953125, "vy": -0.5, "frames": 40}, {"op": "spr_anim", "slot": 1, "anim": 3},
   {"op": "spr_obj_window", "slot": 1, "on": False}, {"op": "spr_blend", "slot": 1},
   {"op": "spr_affine", "slot": 3, "scale": 0.75, "angle": 90, "frames": 20}, {"op": "emitter", "slot": 0, "on": False},
   {"op": "emitter", "slot": 0, "asset": "particles:RAIN"}, {"op": "pal_anim", "slot": 1, "asset": "palette_anim:SEA"},
   {"op": "pal_fade", "palettes": ["bg:0-3", "obj:5", "bg:all"], "color": "#8040ff", "amount": 8, "frames": 12},
   {"op": "scanline", "bg": 2, "asset": "scanline:WAVE"}, {"op": "scanline", "bg": 2, "on": False},
   {"op": "window", "win": 1, "flags": 63, "x0": 0, "y0": 8, "x1": 240, "y1": 152},
   {"op": "window_move", "win": 0, "x0": 0, "y0": 80, "x1": 240, "y1": 80, "frames": 10},
   {"op": "text_box", "x": 1, "y": 14, "w": 28, "h": 5}, {"op": "text_box", "open": False},
   {"op": "text_style", "style": 1}, {"op": "text", "asset": "text:HELLO", "typed": True},
   {"op": "text", "target": "bg3", "x": 15, "y": 4, "align": "center", "asset": "text:TITLE"},
   {"op": "text_clear"}, {"op": "text_clear", "target": "bg0", "row": 2, "rows": 4},
   {"op": "map_show", "asset": "map:TOWN"}, {"op": "map_hide"}, {"op": "map_camera", "x": 100, "y": -20},
   {"op": "map_scroll", "vx": 0.5}, {"op": "song", "asset": "song:TITLE", "fade_in": 30}, {"op": "song_stop"},
   {"op": "song_fade", "frames": 60}, {"op": "sfx", "asset": "sound:STARS"}]
## Tracks with one mistake each.
BAD_TRACKS: list[list[Json]] = [
   ["x"], [{"op": "dance"}], [{"op": "use"}], [{"op": "wait"}], [{"op": "wait", "frames": 70000}],
   [{"op": "wait", "frames": 1, "for": 2}], [{"op": "label", "name": "a"}, {"op": "label", "name": "a"}],
   [{"op": "jump", "to": "nowhere"}], [{"op": "label", "name": "a"}, {"op": "jump", "to": "a"}],
   [{"op": "label", "name": "a"}, {"op": "wait", "frames": 0}, {"op": "jump", "to": "a"}],
   [{"op": "next"}], [{"op": "repeat", "count": 2}], [{"op": "repeat", "count": 2}, {"op": "next"}],
   [{"op": "repeat", "count": 2}] * 3, [{"op": "spr_load", "slot": 0, "asset": "$item"}],
   [{"op": "spr_load", "slot": 0, "asset": "HERO"}], [{"op": "spr_load", "slot": 16, "asset": "sprite:HERO"}],
   [{"op": "spr_affine", "slot": 4}], [{"op": "spr_affine", "slot": 0, "scale": 300}],
   [{"op": "spr_affine", "slot": 0, "angle": 360}], [{"op": "bg_scroll", "bg": 1, "vx": 200}],
   [{"op": "bg_pos", "bg": 1, "x": 40000}], [{"op": "bg_pos", "bg": 4}], [{"op": "blend", "mode": "x"}],
   [{"op": "blend", "mode": "alpha", "src": 17}], [{"op": "blend", "mode": "alpha", "src_layers": ["bg4"]}],
   [{"op": "blend_ramp", "src": 3, "tgt": 20, "frames": 1}], [{"op": "wait_for", "what": "rain"}],
   [{"op": "wait_for", "what": "input"}], [{"op": "wait_for", "what": "input", "keys": ["X"]}],
   [{"op": "wait_for", "what": "cond", "cond": "x"}], [{"op": "fade"}], [{"op": "video_mode", "mode": 3}],
   [{"op": "emitter", "slot": 0}], [{"op": "pal_fade", "amount": 17, "palettes": ["bg:0"]}],
   [{"op": "pal_fade", "amount": 7}], [{"op": "pal_fade", "amount": 7, "palettes": ["bg:9-3"]}],
   [{"op": "pal_fade", "amount": 7, "palettes": ["fg:3"]}], [{"op": "pal_fade", "amount": 7, "color": "red"}],
   [{"op": "text", "target": "bg9", "asset": "text:A"}], [{"op": "text_clear", "target": "x"}],
   [{"op": "for_each", "list": "x"}], [{"op": "goto", "to": "title"}], [{"op": "goto", "to": "stage:x"}],
   [{"op": "goto", "to": "exit:x"}], [{"op": "goto", "to": "door:x"}], [{"op": "use", "macro": "x"}],
   [{"op": "use", "macro": "blink"}], [{"op": "use", "macro": "loop"}], [{"op": "use", "macro": "missing"}]]


def made() -> Json:
   """!A sequence with every command, macros, loops, combinations and warnings.
   @return its manifest
   """
   return {
      "schema": "capsule.sequence/1", "id": "made", "exits": ["done", "to menu"], "conditions": ["ready",
                                                                                                 "has \"save\""],
      "lists": ["monsters"], "start": "title", "editor": {"notes": "x"},
      "macros": {
         "blink": {"params": ["slot", "frames"],
                   "body": [{"op": "label", "name": "again"}, {"op": "spr_show", "slot": "$slot"},
                            {"op": "wait", "frames": "$frames"}, {"op": "if", "cond": "ready", "to": "out"},
                            {"op": "jump", "to": "again"}, {"op": "label", "name": "out"}]},
         "twice": {"body": [{"op": "use", "macro": "blink", "slot": 1, "frames": 2},
                            {"op": "use", "macro": "blink", "slot": 2, "frames": 4}]},
         "loop": {"body": [{"op": "use", "macro": "loop"}]}, "missing": {"body": [{"op": "wait", "frames": "$what"}]}},
      "stages": [
         {"name": "title", "flags": ["reset_visuals", "seed_on_press", "exit_on_song_end"], "skip": ["A"],
          "timeout": 600,
          "on": {"done": "stage:menu", "skip": "stage:menu", "timeout": "exit:done", "song_end": "exit:to menu"},
          "fast_forward": {"keys": ["B"], "speed": 4, "cond": "ready"},
          "combos": [{"held": ["L", "R"], "pressed": ["A"], "to": "exit:done", "cond": "has \"save\""},
                     {"pressed": ["START"], "to": "stage:menu"}],
          "tracks": [COMMANDS, [{"op": "use", "macro": "twice"}, {"op": "goto", "to": "exit:done"}],
                     [{"op": "repeat", "count": 3}, {"op": "for_each", "list": "monsters", "max": 5},
                      {"op": "spr_load", "slot": 0, "asset": "$item"}, {"op": "wait", "frames": 9}, {"op": "next"},
                      {"op": "next"}], []]},
         {"name": "menu", "on": {"song_end": "exit:done"}, "tracks": [[{"op": "wait", "frames": "12"}]]},
         {"name": "lost", "tracks": [[{"op": "end"}]]}]}


def compiled(manifest: Json, page: str | None) -> Json:
   """!What the engine's compiler makes, as Jade's probe gives it.
   @param manifest  the manifest
   @param page      the code page's file, or None
   @return the source, the warnings, the bytes and the counts
   """
   import sequence_compiler as sc
   import text_encoder
   code_page = text_encoder.CodePage.load(page) if page else text_encoder.DEFAULT
   result = sc.Compiler(copy.deepcopy(manifest), codepage=code_page).run()
   source = result.emit_inc("kSequence")
   if any(asset_samples.BOOLEAN_NUMBER.search(line) for line in source.split("\n") if "::Op>" in line):
      raise ValueError("a truth value as a number")
   return {"source": source, "warnings": result.warnings, "bytes": result.rom_bytes(),
           "usage": result.usage()["seq.op"]}


def refusals(manifest: Json) -> list[Json]:
   """!Manifests with one mistake each.
   @param manifest  the made one
   @return them
   """
   def stage(**settings: Json) -> Json:
      """!The manifest with other settings of its first stage."""
      changed = copy.deepcopy(manifest)
      changed["stages"][0].update(settings)
      return changed

   on = {"skip": "exit:done", "timeout": "exit:done", "song_end": "exit:done"}
   twice = [{"held": ["A"], "to": "exit:done"}, {"held": ["A", "B"], "pressed": ["L"], "to": "exit:done"}]
   return [
      dict(manifest, schema="x"), dict(manifest, more=1), dict(manifest, exits=["a", "a"]), dict(manifest, stages=[]),
      dict(manifest, start="x"), dict(manifest, macros={"m": {}}), dict(manifest, macros={"m": {"body": [], "x": 1}}),
      dict(manifest, stages=manifest["stages"] * 2), stage(more=1), stage(on={"never": "exit:done"}),
           stage(flags=["x"]),
      stage(tracks=[]), stage(tracks=[[]] * 9), stage(skip=["Q"]), stage(on=dict(on, skip="x")), stage(timeout=70000),
      stage(on={k: v for k, v in on.items() if k != "skip"}), stage(on={k: v for k, v in on.items() if k != "timeout"}),
      stage(on={k: v for k, v in on.items() if k != "song_end"}), stage(fast_forward={"x": 1}),
      stage(fast_forward={"keys": ["A"], "speed": 1}), stage(fast_forward={"keys": []}), stage(combos=twice),
      stage(combos=[{"to": "exit:done"}]), stage(combos=[{"held": ["A"], "x": 1}]), stage(combos=twice[:1] * 256),
      stage(combos=[{"held": ["A"], "cond": "x"}]), *[stage(tracks=[track]) for track in BAD_TRACKS]]


def compare(both: parity.Both) -> None:
   """!Compares every sequence of the engine, the made one, and damaged copies.
   @param both  both sides
   @return None
   """
   def check(manifest: Json, exact_errors: bool = True, page: str | None = None) -> None:
      """!Compares one manifest."""
      both.check("sequences.compile", lambda: compiled(manifest, page), exact_errors=exact_errors, manifest=manifest,
                 page=page)

   found: list[Path] = [p for folder in ("apps", "tests", "samples")
                        for p in sorted((both.engine / folder).rglob("*.json"))
                        if '"capsule.sequence/1"' in p.read_text(encoding="utf-8")]
   manifests = [json.loads(path.read_text(encoding="utf-8")) for path in found]
   for manifest in [*manifests, made(), *refusals(made())]:
      check(manifest)
   pages = [str(p) for p in sorted(both.engine.rglob("*.json"))
            if '"capsule.codepage/1"' in p.read_text(encoding="utf-8")]
   for page in pages[:3]:
      check(made(), page=page)
   for _ in range(both.rounds):
      for manifest in manifests:
         for _damage in range(DAMAGED):
            check(both.damage(copy.deepcopy(manifest)), exact_errors=False)
      for _damage in range(DAMAGED_MADE):
         check(both.damage(copy.deepcopy(both.damage(made()))), exact_errors=False)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
