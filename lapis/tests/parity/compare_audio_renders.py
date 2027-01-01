#!/usr/bin/env python3
"""!Compares the native renderer with the engine's audio_render, built from the engine's sources: every file of a
render, byte by byte (the samples, the mixed segments, the writes to the sound chip, the state of every frame, the
summary).

   python3 compare_audio_renders.py --engine ENGINE --native PROGRAM --build FOLDER [--rounds N] [--frames N]
      [--game DIR ...]
"""
from __future__ import annotations

import argparse
import json
import random
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

## Seed of the random manifests: a difference can be run again.
SEED = 41
## The files of a render.
FILES = ("summary.json", "segments.bin", "tones.txt", "state.jsonl", "out.wav")
## The mixer's rates.
RATES = [5734, 7884, 10512, 13379, 15768, 18157, 21024, 26758, 31536, 36314, 40137, 42048]
## The rate the engine's fine mixer was made for: at the others it reads and writes past its buffers.
FINE_RATE = 13379
## Sources of the engine's renderer.
SOURCES = [
   "apps/audio_render/src/audio_render.cpp", "apps/common/audio_tour.cpp", "src/hal/headless/audio_headless.cpp",
   "src/hal/common/apu_model.cpp", "src/hal/common/audio_hook.cpp"
]
## Lengths notes and waits have.
LENGTHS = [
   *range(1, 25), 28, 30, 32, 36, 40, 42, 44, 48, 52, 54, 56, 60, 64, 66, 68, 72, 76, 78, 80, 84, 88, 90, 92, 96
]


class Reference:
   """!The engine's renderer, built once; each manifest's table is compiled and linked to it."""

   def __init__(self, engine: Path, build: Path) -> None:
      """!Compiles the sources.
      @param engine  the checkout
      @param build   where to
      """
      self.engine, self.build = engine, build
      self.flags = ["-std=c++20", "-O2", "-w", *(f"-I{engine / name}" for name in ("include", "src", "apps/common"))]
      sources = [engine / name for name in SOURCES]
      sources += sorted(p for p in (engine / "src" / "audio").glob("*.cpp") if p.name != "audio_default.cpp")
      self.objects: dict[bool, list[str]] = {}
      for fine in (False, True):
         folder = build / ("fine" if fine else "plain")
         folder.mkdir(parents=True, exist_ok=True)
         self.objects[fine] = [str(folder / f"{p.stem}.o") for p in sources]
         for source, out in zip(sources, self.objects[fine]):
            if not Path(out).exists():
               subprocess.run(
                  ["g++", *self.flags, *(["-DCAPSULE_AUDIO_HQ"] if fine else []), "-c",
                   str(source), "-o", out],
                  check=True)

   def program(self, manifest: Path, fine: bool) -> Path:
      """!Builds the renderer of a manifest.
      @param manifest  audio.json
      @param fine      whether it renders the fine sound
      @return the program
      """
      table = self.build / "table.cpp"
      subprocess.run(
         [sys.executable, str(self.engine / "tools" / "audio_compiler.py"),
          str(manifest), str(table)],
         check=True,
         capture_output=True)
      out = self.build / "table.o"
      subprocess.run(["g++", *self.flags, "-O0", "-c", str(table), "-o", str(out)], check=True)
      program = self.build / f"render{int(fine)}"
      subprocess.run(["g++", *self.objects[fine], str(out), "-o", str(program)], check=True)
      return program


def arguments(call: dict[str, Any]) -> list[str]:
   """!The arguments of the engine's program for a call.
   @param call  the call
   @return the arguments
   """
   out = ["--tail", str(call["tail"]), "--max-frames", str(call["frames"])]
   if "sound" in call:
      out += ["--sound", str(call["sound"])]
      if "then" in call:
         out += ["--then", f"{call['then']}@{call['then_frame']}"]
   else:
      out += ["--clip", str(call["clip"])]
      for name in ("volume", "pan", "pitch", "hold", "release", "chorus", "priority", "offset"):
         out += [f"--clip-{name}", str(call[name])]
   return out + (["--mono"] if call["mono"] else [])


def random_voice(rng: random.Random, data: dict[str, Any], nested: bool) -> dict[str, Any]:
   """!A random voice.
   @param rng     random numbers
   @param data    the manifest so far
   @param nested  whether it can be made of others
   @return the voice
   """
   kind = rng.choice(["sample"] * 5 + ["square_sweep", "square", "wave", "noise", "none"] +
                     (["split", "drums"] * 2 if nested else []))
   if kind == "none":
      return {"kind": "none"}
   if kind in ("split", "drums"):
      voice = {"kind": kind, "instruments": "instruments:parts"}
      return voice | ({"keymap": "keymap:a"} if kind == "split" else {})
   voice: dict[str, Any] = {"kind": kind, "key": rng.randrange(30, 90)}
   if rng.random() < 0.3:
      voice["pan_sweep"] = rng.randrange(256)
   if kind == "sample":
      sample = rng.choice(data["samples"])
      voice |= {
         "sample": sample["key"],
         "attack": rng.choice([255, 255, 40, 3]),
         "decay": rng.choice([0, 200, 250, 255]),
         "sustain": rng.choice([0, 60, 255]),
         "release": rng.choice([0, 100, 230, 250])
      }
      if rng.random() < 0.2:
         voice["fixed_rate"] = True
      elif rng.random() < 0.2 and not sample.get("loop"):
         voice["reverse"] = True
      return voice
   voice |= {
      "attack": rng.randrange(8),
      "decay": rng.randrange(8),
      "sustain": rng.randrange(16),
      "release": rng.randrange(8)
   }
   if rng.random() < 0.3:
      voice["length"] = rng.randrange(64)
   if rng.random() < 0.3:
      voice["even_pitch"] = True
   if kind == "square_sweep":
      voice["sweep"] = rng.choice([0, rng.randrange(128)])
   if kind in ("square_sweep", "square"):
      voice["duty"] = rng.randrange(4)
   if kind == "wave":
      voice["wave"] = rng.choice(["wave:a", "wave:b"])
   if kind == "noise":
      voice["period"] = rng.randrange(2)
   return voice


def random_song(rng: random.Random) -> str:
   """!A random song text that waits often enough to play.
   @param rng  random numbers
   @return the text
   """
   lines: list[str] = []
   tracks = rng.randrange(1, 7)
   for number in range(tracks):
      lines += ["TRACK", f"PROGRAM {rng.randrange(20)}", f"VOLUME {rng.randrange(40, 128)}", f"@loop{number}:"]
      if number == 0:
         lines += [f"TEMPO {rng.choice([75, 60, 75, 120, 200, 255])}"]
      count = 0
      for _ in range(rng.randrange(4, 50)):
         length = rng.choice(LENGTHS)
         key, velocity = rng.randrange(128), rng.randrange(1, 128)
         kind = rng.random()
         if kind < 0.5:
            lines += [
               rng.choice([
                  f"NOTE {length} {key} v{velocity}", f"NOTE {length} {rng.randrange(40, 80)}", f"NOTE {length}",
                  f"NOTE {length} {key} v{velocity} +3", f"NOTE 0 {key} v{velocity}"
               ])
            ]
         elif kind < 0.55:
            lines += [rng.choice(["NOTE_OFF", f"NOTE_OFF {key}"])]
         elif kind < 0.9:
            value = rng.randrange(128)
            lines += [
               rng.choice([
                  f"PROGRAM {rng.randrange(24)}", f"VOLUME {value}", f"PAN {value}", f"BEND {value}",
                  f"BEND_RANGE {rng.randrange(25)}", f"LFO_SPEED {value}", f"LFO_DELAY {rng.randrange(20)}",
                  f"MOD_DEPTH {value}", f"MOD_TYPE {rng.randrange(3)}", f"FINE_TUNE {value}",
                  f"TRANSPOSE {rng.randrange(-24, 25)}", f"PRIORITY {rng.randrange(256)}", f"HOLD {rng.randrange(30)}",
                  f"ECHO_VOLUME {value}", f"ECHO_LENGTH {rng.randrange(20)}", f"RELEASE {rng.randrange(256)}",
                  f"ATTACK {rng.randrange(256)}", f"DECAY {rng.randrange(256)}", f"SUSTAIN {rng.randrange(256)}",
                  f"TONE_LENGTH {rng.randrange(64)}", f"SWEEP {rng.randrange(256)}",
                  f"START_OFFSET {rng.choice([0, 0, 5, 100, 3000])}", f"CALL @part{number}",
                  f"VAR {rng.randrange(6)} {rng.randrange(16)} {rng.randrange(256)}", f"TEMPO {rng.randrange(20, 256)}"
               ])
            ]
         else:
            count += 1
            lines += [
               f"@again{number}x{count}:", f"NOTE {length} {key} v{velocity}", f"WAIT {rng.choice(LENGTHS[:30])}",
               rng.choice([
                  f"REPEAT {rng.randrange(1, 5)} @again{number}x{count}",
                  f"VAR {rng.randrange(6, 18)} {rng.randrange(16)} {rng.randrange(256)} @part{number}"
               ])
            ]
         if rng.random() < 0.6:
            lines += [f"WAIT {length if rng.random() < 0.7 else rng.choice(LENGTHS)}"]
      ending = rng.random()
      lines += [f"WAIT {rng.choice(LENGTHS)}", f"JUMP @loop{number}" if ending < 0.25 else "END",
                f"@part{number}:", f"NOTE 12 {rng.randrange(40, 80)} v90", "WAIT 6", "RETURN", "WAIT 1", "END"]
   return "\n".join(lines) + "\n"


def random_game(rng: random.Random, folder: Path, engine: Path) -> Path:
   """!Writes a random manifest with its samples and songs.
   @param rng     random numbers
   @param folder  where
   @param engine  the checkout: its tests' samples are used too
   @return audio.json
   """
   tested = json.loads((engine / "tests" / "data" / "audio" / "audio.json").read_text(encoding="utf-8"))
   shutil.copytree(engine / "tests" / "data" / "audio", folder)
   data: dict[str, Any] = {
      "schema":
      "capsule.audio/1",
      "mixer": {
         "rate": rng.choice([*RATES, *[FINE_RATE] * 6]),
         "channels": rng.randrange(1, 13),
         "master_volume": rng.randrange(4, 16),
         "output": rng.choice(["stereo", "stereo", "mono"])
      },
      "players": [{
         "name": "a",
         "tracks": rng.randrange(2, 11)
      }, {
         "name": "b",
         "tracks": 4,
         "start_check": True
      }, {
         "name": "c",
         "tracks": 2
      }],
      "samples":
      tested["samples"],
      "waves": [],
      "keymaps": [],
      "voice_banks": [],
      "instrument_sets": [],
      "songs": [],
      "song_table": [],
      "clips": []
   }
   for number in range(4):
      packed = rng.random() < 0.5
      length = rng.choice([1, 2, 7, 63, 64, 65, 500, 4000])
      size = (length // 64 + 1) * 33 if packed else length + 1
      (folder / f"noise{number}.bin").write_bytes(bytes(rng.randrange(256) for _ in range(size)))
      looped = rng.random() < 0.6
      data["samples"].append({
         "key": f"sample:n{number}",
         "format": "dpcm4" if packed else "pcm8",
         "length": length,
         "loop": looped,
         "pitch": rng.choice([13379, 8000, 22050, 44100]) * 1024 + rng.randrange(1000),
         "loop_start": rng.randrange(length) if looped else 0,
         "data": f"noise{number}.bin"
      })
   for name in "ab":
      data["waves"].append({"key": f"wave:{name}", "data": "".join(rng.choice("0123456789abcdef") for _ in range(32))})
   data["keymaps"].append({"key": "keymap:a", "entries": [rng.randrange(20) for _ in range(128)]})
   data["instrument_sets"] = [{
      "key": "instruments:parts",
      "voices": [random_voice(rng, data,
                              rng.random() < 0.05) for _ in range(128)]
   }, {
      "key": "instruments:main",
      "bank": "bank:main",
      "offset": 0
   }, {
      "key": "instruments:later",
      "bank": "bank:main",
      "offset": 10
   }]
   data["voice_banks"].append({"key": "bank:main", "voices": [random_voice(rng, data, True) for _ in range(30)]})
   for number in range(6):
      (folder / f"song{number}.txt").write_text(random_song(rng), encoding="utf-8")
      song = {
         "key": f"song:{number}",
         "asm": f"song{number}.txt",
         "instruments": rng.choice(["instruments:main", "instruments:later"]),
         "priority": rng.randrange(256)
      }
      if rng.random() < 0.5:
         song["reverb"] = rng.randrange(128)
      data["songs"].append(song)
      data["song_table"].append({"song": song["key"], "player": rng.choice("aaabc")})
   data["song_table"].append({"song": None, "player": "b"})
   for number in range(4):
      voice: dict[str, Any] = {"kind": "none"}
      while voice["kind"] != "sample":
         voice = random_voice(rng, data, False)
      data["clips"].append({"key": f"clip:{number}", "voice": voice})
   data["clips"].append({"key": "clip:back", "reverse_of": "clip:0"})
   path = folder / "audio.json"
   path.write_text(json.dumps(data), encoding="utf-8")
   return path


def calls_of(rng: random.Random, manifest: Path, frames: int, fine: bool) -> list[dict[str, Any]]:
   """!The renders of a manifest: every sound, pairs of sounds, and clips.
   @param rng       random numbers
   @param manifest  audio.json
   @param frames    frames at most
   @param fine      whether it is the fine sound
   @return the calls
   """
   data = json.loads(manifest.read_text(encoding="utf-8"))
   sounds, clips = len(data.get("song_table", [])), len(data.get("clips", []))
   if fine and data.get("mixer", {}).get("rate", FINE_RATE) != FINE_RATE:
      return []
   base = {"call": "render", "file": str(manifest), "frames": frames, "hq": fine}
   out = [base | {"sound": n, "tail": rng.choice([0, 30]), "mono": rng.random() < 0.3} for n in range(sounds)]
   out += [
      base | {
         "sound": rng.randrange(sounds),
         "then": rng.randrange(sounds),
         "then_frame": rng.randrange(2, 90),
         "tail": 10,
         "mono": False
      } for _ in range(3 if sounds else 0)
   ]
   out += [
      base | {
         "clip": n,
         "volume": rng.randrange(128),
         "pan": rng.randrange(-128, 128),
         "pitch": rng.choice([60 * 256, rng.randrange(-32768, 32768)]),
         "hold": rng.choice([0, 20, 140]),
         "release": rng.randrange(256),
         "chorus": rng.choice([0, 0, 20, 192]),
         "priority": rng.randrange(256),
         "offset": rng.choice([0, 0, 50]),
         "tail": 5,
         "mono": False
      } for n in range(min(clips, 12))
   ]
   return out[:40]


def main() -> int:
   """!Command line.
   @return exit status
   """
   ap = argparse.ArgumentParser()
   ap.add_argument("--engine", type=Path, required=True)
   ap.add_argument("--native", required=True)
   ap.add_argument("--build", type=Path, required=True, help="where the engine's renderer is built")
   ap.add_argument("--rounds", type=int, default=10, help="random manifests")
   ap.add_argument("--frames", type=int, default=400)
   ap.add_argument("--seed", type=int, default=SEED)
   ap.add_argument("--game", type=Path, nargs="*", default=[], help="folders with an audio.json")
   args = ap.parse_args()
   rng = random.Random(args.seed)
   reference = Reference(args.engine, args.build)
   renders = different = frames = 0
   with tempfile.TemporaryDirectory() as holder:
      manifests = [folder / "audio.json" for folder in [args.engine / "tests" / "data" / "audio", *args.game]]
      manifests += [random_game(rng, Path(holder) / f"game{n}", args.engine) for n in range(args.rounds)]
      for manifest in manifests:
         for fine in (False, True):
            calls = calls_of(rng, manifest, args.frames, fine)
            if not calls:
               continue
            for number, call in enumerate(calls):
               call["out"] = str(Path(holder) / f"native{number}")
               Path(call["out"]).mkdir(exist_ok=True)
            file = Path(holder) / "calls.json"
            file.write_text(json.dumps(calls), encoding="utf-8")
            done = subprocess.run(
               [args.native, "developer", "compile-audio", str(file)], capture_output=True, text=True)
            program = reference.program(manifest, fine)
            print(done.stderr[:2000], end="")
            refused = [line for line in done.stdout.splitlines() if not line.startswith('{"ok"')]
            if refused or len(done.stdout.splitlines()) != len(calls):
               print("not rendered:", refused[:3])
               return 1
            for call in calls:
               wanted = Path(holder) / "wanted"
               wanted.mkdir(exist_ok=True)
               subprocess.run([str(program), *arguments(call), "--out", str(wanted), "--quiet"], check=True)
               renders += 1
               frames += json.loads((wanted / FILES[0]).read_text())["frames"]
               other = [
                  name for name in FILES if content(Path(call["out"]) / name, call) != content(wanted / name, call)
               ]
               if other:
                  different += 1
                  if different <= 3:
                     tell(call, other, wanted, Path(call["out"]))
   print(f"{renders - different} of {renders} renders are the same in every file ({frames} frames)")
   return int(different > 0)


def content(file: Path, call: dict[str, Any]) -> bytes:
   """!A file's bytes. The engine's program looks for a clip's tracks among the wrong players, so it says every clip
   ended in the second frame: that number is left out.
   @param file  the file
   @param call  the render
   @return its bytes
   """
   data = file.read_bytes()
   if file.name == FILES[0] and "clip" in call:
      data = re.sub(rb'"end_frame":\d+', b"", data)
   return data


def tell(call: dict[str, Any], other: list[str], wanted: Path, found: Path) -> None:
   """!Tells where a render differs first.
   @param call    the render
   @param other   the files that differ
   @param wanted  the engine's folder
   @param found   the native one
   """
   print(call, other)
   if "state.jsonl" in other:
      for a, b in zip((wanted / "state.jsonl").read_text().splitlines(),
                      (found / "state.jsonl").read_text().splitlines()):
         if a != b:
            one, two = json.loads(a), json.loads(b)
            for key, value in one.items():
               if value != two.get(key):
                  if isinstance(value, list) and isinstance(value[0], dict):
                     for x, y in zip(value, two[key]):
                        if x != y:
                           print("  frame", one["frame"], key, x.get("index", x.get("rank")), {
                              k: (v, y.get(k))
                              for k, v in x.items() if v != y.get(k)
                           })
                  else:
                     print("  frame", one["frame"], key, value, two.get(key))
            break
   if FILES[0] in other:
      a, b = (json.loads((folder / FILES[0]).read_text()) for folder in (wanted, found))
      print("  summary", {key: (a.get(key), b.get(key)) for key in [*a, *b] if a.get(key) != b.get(key)})
   if "tones.txt" in other:
      for a, b in zip((wanted / "tones.txt").read_text().splitlines(), (found / "tones.txt").read_text().splitlines()):
         if a != b:
            print("  tones", a, "|", b)
            break


if __name__ == "__main__":
   sys.exit(main())
