#!/usr/bin/env python3
"""!Compares Jasper's asset compiler with the engine's tools/asset_compiler.py (see parity.py for how to run it): the
C++ table it writes, the report about texts and boxes, and the refusals."""
from __future__ import annotations

import copy
import json
import sys
import tempfile
from pathlib import Path

import asset_samples
import parity
from parity import Json

## Damaged manifests per round, for each manifest.
DAMAGED = 25
## Damaged manifests of the made game per round: it has every feature.
DAMAGED_GAME = 400


def compiled(manifest: Json, folder: Path, page: str | None, scripts: str | None, language: str | None) -> Json:
   """!What the engine's compiler makes, as Jasper's probe gives it.
   @param manifest  the manifest
   @param folder    its folder
   @param page      the code page's file, or None
   @param scripts   the scripts manifest, or None
   @param language  the build's language, or None
   @return the source and the reports
   """
   import asset_compiler as ac
   import script_compiler
   import text_encoder
   code_page = text_encoder.CodePage.load(page) if page else text_encoder.DEFAULT
   field = script_compiler.load_placeholders(scripts, code_page)
   files: list[Path] = []
   result = ac.compile_manifest(copy.deepcopy(manifest), folder, files, codepage=code_page, field=field,
                                language=language)
   made = ac.compile_manifest
   source = ac.emit("assets.json", *result, made.fonts, made.doors, made.text_boxes, made.screen)
   if asset_samples.BOOLEAN_NUMBER.search(source):
      raise ValueError("a truth value as a number")
   backgrounds, sprites = result[1], result[2]
   graphics = sum(len(g["tiles"]) * ac.WORD_BYTES + ac.PALETTE_BYTES for g in [*backgrounds, *sprites])
   graphics += ac.screen_assets.rom_bytes(made.screen["tiles"], made.screen["tilemap"], made.screen["palette"])
   return {"source": source, "fit": made.fit, "files": sorted({str(p) for p in files}), "bytes": graphics,
           "saved": [s.get("grid_saved") for s in sprites]}


def check(both: parity.Both, manifest: Json, folder: Path, page: str | None = None, scripts: str | None = None,
          language: str | None = None, *, exact_errors: bool = True) -> None:
   """!Compares one manifest.
   @param both          both sides
   @param manifest      the manifest
   @param folder        its folder
   @param page          the code page's file, or None
   @param scripts       the scripts manifest, or None
   @param language      the build's language, or None
   @param exact_errors  whether refusals must use the same words
   @return None
   """
   both.check("assets.compile", lambda: compiled(manifest, folder, page, scripts, language),
              exact_errors=exact_errors, manifest=manifest, folder=str(folder), page=page, scripts=scripts,
              language=language)


def refusals(manifest: Json) -> list[Json]:
   """!Manifests with one mistake each, which both sides must name in the same words.
   @param manifest  the made game's manifest
   @return them
   """
   def change(key: str, /, **settings: Json) -> Json:
      """!The manifest with settings of one asset changed (None removes one)."""
      changed = copy.deepcopy(manifest)
      asset = next(a for a in changed["assets"] if a["key"] == key)
      for name, value in settings.items():
         asset[name] = value
         if value is None:
            del asset[name]
      return changed

   box = {"bg": 1}
   return [
      change("image:SKY", palette="none"), change("image:SKY", palette=[]), change("image:SKY", palette=["red"]),
      change("image:SKY", affine=3), change("image:SKY", size=128), change("image:TURN", size=64),
      change("image:SKY", priority=4), change("image:SKY", fill=16), change("image:SKY", shapes=[{"shape": "star"}]),
      change("image:SKY", kind="movie"), change("image:SKY", what=1), change("image:SKY", key="nothing"),
      change("image:SKY", key="image:both"), change("sprite:PHOTO", width=12), change("sprite:PHOTO", frames=[]),
      change("sprite:PHOTO", frames=[{"image": "img/none.png"}]), change("sprite:PHOTO", frames=[{"image": "/x.png"}]),
      change("sprite:PHOTO", frames=[{"image": "a\\b.png"}]), change("sprite:PHOTO", frames=[{"image": 3}]),
      change("sprite:PHOTO", frames=[{"image": "img/walk.png"}]), change("sprite:PHOTO", frames=[{"shapes": []}]),
      change("sprite:PHOTO", frames=[{"image": "img/photo_0.png", "frame": 1}]),
      change("sprite:PHOTO", frames=[{"image": "img/photo_0.png", "shapes": []}]),
      change("sprite:MIXED", frames=[{"image": "img/photo_0.png", "indexed": True}]),
      change("sprite:MIXED", frames=[{"image": "img/walk.png", "indexed": True, "frame": 2}]),
      change("sprite:MIXED", frames=[{"image": "img/hero_sheet.png", "indexed": True}]),
      change("sprite:MIXED", frames=[{"image": "img/wide.png", "indexed": True}]),
      change("sprite:PHOTO", animations=[{"frames": [3]}]), change("sprite:PHOTO", animations=[{"frames": []}]),
      change("sprite:PHOTO", animations=[{"frames": [0], "period": 0}]),
      change("sprite:PHOTO", animations=[{"frames": [0], "period": 1, "durations": [1]}]),
      change("sprite:PHOTO", animations=[{"frames": [0], "durations": [1, 2]}]),
      change("sprite:PHOTO", animations=[{"frames": [0], "flips": [4]}]), change("sprite:PHOTO", stream=1),
      change("sprite:PHOTO", steps=[1, 2]), change("sprite:PHOTO", layout="x"), change("sprite:PHOTO", rows=["a"]),
      change("sprite:HERO", frames=[]), change("sprite:HERO", rows=["a", "a"]), change("sprite:HERO", columns=5),
      change("sprite:HERO", grid=[]), change("sprite:HERO", grid={"image": "img/hero_sheet.png"}),
      change("sprite:SQUARE", grid=[[{}, {}]]), change("sprite:SQUARE", columns=3),
      change("sprite:HERO", animations=[{"rows": ["run"]}]),
      change("sprite:HERO", animations=[{"rows": ["stand"], "direction": "away"}]),
      change("door:HOUSE", cells=[5, 1]), change("door:HOUSE", show="x"), change("door:HOUSE", layers=5),
      change("door:HOUSE", sheet=None), change("door:HOUSE", sheet={"image": "img/door.png"}),
      change("door:HOUSE", sheet={"size": [9, 8]}), change("door:HOUSE", frame_tiles=3),
      change("door:HOUSE", frame_tiles=0), change("door:HOUSE", load_at=1021), change("door:HOUSE", entries=[]),
      change("door:HOUSE", entries=[[]]), change("door:HOUSE", entries=[[[0]]]), change("door:HOUSE", frames=[]),
      change("door:HOUSE", entries=[[[{"tile": 4}, 0, 0, 0]]]), change("door:HOUSE", entries=[[[-1, 0, 0, 0]]]),
      change("door:HOUSE", entries=[[[{"tile": 0, "flip": "x"}, 0, 0, 0]]]),
      change("door:HOUSE", entries=[[[{"tile": 0, "palette": 16}, 0, 0, 0]]]), change("door:HOUSE", open=[]),
      change("door:HOUSE", open=[[2, 1]]), change("door:HOUSE", open=[[0, 0]]), change("door:HOUSE", open=[[0]]),
      change("door:HOUSE", sounds=[]), change("door:HOUSE", sounds={"open": "x"}), change("door:HOUSE", exit="out"),
      change("door:GATE", frames=[]), change("door:GATE", sheet={}), change("door:GATE", frames=[[["x"]]]),
      change("text:PLAIN", text=5), change("text:PLAIN", text="\u2603"), change("list:ALL", items=[]),
      change("list:ALL", items=["x"]), change("font:SMALL", font=None), change("font:SMALL", font="fonts/none.json"),
      change("font:SMALL", font="assets.json"), change("text_box:MESSAGE", font=None),
      change("text_box:MESSAGE", font="font:NONE"), change("text_box:MESSAGE", fonts={"255": "font:SMALL"}),
      change("text_box:MESSAGE", fonts=[]), change("text_box:MESSAGE", fonts={"1": 2}),
      change("text_box:MESSAGE", window=[]), change("text_box:MESSAGE", window={"bg": 4}),
      change("text_box:MESSAGE", window={"bh": 4}), change("text_box:MESSAGE", window={"typing": "slow"}),
      change("text_box:MESSAGE", window={"speedup": "fast"}), change("text_box:MESSAGE", frame={"pad_left": 32}),
      change("text_box:MESSAGE", frame=5), change("text_box:MESSAGE", frame={"image": "img/arrow.png"}),
      change("text_box:MESSAGE", frame={"image": 1}), change("text_box:MESSAGE", frame={"palette": 1}),
      change("text_box:MESSAGE", window=dict(box, arrow_image=[1])),
      change("text_box:MESSAGE", window=dict(box, arrow_image={"image": ""})),
      change("text_box:MESSAGE", window=dict(box, arrow_image={"image": "img/frame.png"})),
      change("text_box:MESSAGE", window=dict(box, arrow_image={"image": "img/arrow.png", "height": 25})),
      change("text_box:MESSAGE", window=dict(box, arrow_image={"image": "img/arrow.png", "steps": [24]})),
      change("text_box:MESSAGE", window=dict(box, arrow_image={"image": "img/arrow.png", "delay": 256})),
      change("text_box:MESSAGE", menu=1), change("text_box:MESSAGE", menu={"cursor": 255}),
      change("text_box:MESSAGE", menu={"wrap": "x"}), change("text_box:MESSAGE", menu={"cancel_keys": ["Z"]}),
      change("text_box:MESSAGE", menu={"arrow_sprite": 1}), change("tiles:DRAWN", bpp=2),
      change("tiles:DRAWN", data="raw/tiles.bin"), change("tiles:DRAWN", shapes=None, data="raw/tiles.bin"),
      change("tiles:DRAWN", width=9), change("tiles:DRAWN", block=[3, 1]), change("tiles:DRAWN", fill=256),
      change("tiles:DRAWN", shapes=1), change("tilemap:RAW", data="none.bin"), change("tilemap:RAW", data="/x"),
      change("tilemap:RAW", affine=1), change("tilemap:RAW", cells=[]), change("tilemap:CELLS", cells=[70000]),
      change("tilemap:CELLS", cells=[]), change("tilemap:RAW", columns=0), change("palette:SCREEN", colors=[]),
      change("palette:SCREEN", colors=[40000]), change("palette:SCREEN", colors=["x"]),
      dict(manifest, schema="x"), dict(manifest, other=1), dict(manifest, includes=["more/none.json"]),
      dict(manifest, includes=["more/inner.json", "more/inner.json"]), dict(manifest, palettes={"inner": ["#000000"]}),
      dict(manifest, text_tables=["assets.json"]), dict(manifest, language="fr"), dict(manifest, language=None),
      dict(manifest, fallback_language="fr"), dict(manifest, text_tables=["text/en/main.json", "text/en/main.json"])]


def compare(both: parity.Both) -> None:
   """!Compares the engine's manifests, a made one, and damaged copies of both.
   @param both  both sides
   @return None
   """
   import asset_compiler as ac
   for name, page, scripts in asset_samples.ENGINE_SAMPLES:
      path = both.engine / name
      manifest = json.loads(path.read_text(encoding="utf-8"))
      scripts = str(both.engine / scripts) if scripts and (both.engine / scripts).exists() else None
      check(both, manifest, path.parent, page, scripts)
      for _ in range(both.rounds * DAMAGED):
         check(both, both.damage(copy.deepcopy(manifest)), path.parent, page, scripts, exact_errors=False)
   with tempfile.TemporaryDirectory() as folder:
      path = asset_samples.make_game(Path(folder).resolve() / "game")
      manifest = json.loads(path.read_text(encoding="utf-8"))
      made = (path.parent, None, str(path.parent / "scripts.json"))
      for language in (None, "en", "de"):
         check(both, manifest, *made, language)
      expanded, texts = ac.expand_manifest(manifest, path.parent)
      both.check("assets.expand", lambda: [expanded, [t["key"] for t in texts]], manifest=manifest,
                 folder=str(path.parent))
      for broken in refusals(manifest):
         check(both, broken, *made)
      alone = dict(manifest, includes=[], text_tables=[])
      alone["assets"] = [a for a in manifest["assets"] if "font:DEEP" not in json.dumps(a)]
      for _ in range(both.rounds * DAMAGED_GAME):
         check(both, both.damage(copy.deepcopy(both.random.choice((manifest, alone)))), *made, exact_errors=False)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
