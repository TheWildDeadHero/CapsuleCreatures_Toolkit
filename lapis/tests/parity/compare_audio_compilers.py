#!/usr/bin/env python3
"""!Compares the native audio compilers with the engine's: songs, MIDI files, WAV files and whole manifests.

   python3 compare_audio_compilers.py --engine ENGINE --native PROGRAM [--rounds N] [--only CALL] [--game DIR ...]
"""
from __future__ import annotations

import argparse
import json
import random
import shutil
import struct
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

from parity_tools import damaged

## Seed of the random calls: a difference can be run again.
SEED = 23
## Characters of a value that differs.
LONGEST_VALUE = 300
## Differences shown.
MOST_SHOWN = 8
## Calls given to one run of the native program.
BATCH = 200
## Words damaged manifests get.
WORDS = [
   "pcm8", "dpcm4", "sample", "split", "drums", "wave", "noise", "square", "square_sweep", "none", "mono", "stereo",
   "song:A", "sample:A", 13379, 5734, 127, 128, "music", "0x10", "C4", {
      "kind": "none"
   }, {
      "kind": "sample",
      "sample": "sample:A"
   }
]
## Pieces of song texts.
SONG_PIECES = [
   "PROGRAM 0", "VOLUME 100", "PAN 64", "NOTE 24 60 v100", "NOTE 0 c4 v127", "NOTE 96 72", "NOTE 4", "WAIT 24",
   "WAIT 96", "WAIT 3", "NOTE_OFF", "NOTE_OFF 60", "END", "JUMP @loop", "CALL @sub", "RETURN", "REPEAT 3 @loop",
   "TEMPO 75", "TEMPO 0", "BEND 80", "BEND_RANGE 12", "RUN 80", "LFO_SPEED 30", "LFO_DELAY 3", "MOD_DEPTH 20",
   "MOD_TYPE 1", "FINE_TUNE 60", "TRANSPOSE -3", "PRIORITY 9", "HOLD 10", "HOLD 300", "RELEASE 3", "ECHO_VOLUME 2",
   "START_OFFSET 100000", "ATTACK 3", "SWEEP 0x18", "VAR 0 1 2", "VAR 8 1 2 @loop", "NOTE 24 a#3 v9 +4", "TRACK",
   "# only a note", "wait 0x18 ; note"
]
## Pieces with something wrong.
WRONG_PIECES = [
   "bogus 1", "NOTE 97 60", "NOTE 24 h4", "NOTE 24 60 v200", "NOTE 12 60 v100 2", "VOLUME", "VOLUME 300",
   "JUMP @nowhere", "JUMP loop", "WAIT -1", "RUN", "@loop:", "VAR 8 1 2", "VAR 1 1 2 @loop", "VAR 30 1 2", "HOLD 70000",
   "HOLD", "TRANSPOSE 200", "PAN x", "END 1", "TRACK 1", "NOTE 24 200", "NOTE", "@:", "REPEAT @loop"
]
## MIDI options.
MIDI_OPTIONS = [
   "", "", "-E -G5", "-X -V80", "-N", "-R0 -P255", "-V90", "-G12", "-P10 -R20", "-E", "-X", "-N", "-E -X -N", "-L boss",
   "-V 300", "-R 200", "-Q", "-G", "-V x", "-V100 -Gx_y -E", "V90", "-v90 -e"
]


class Engine:
   """!Runs the calls with the engine's modules."""

   def __init__(self, engine: Path) -> None:
      """!Loads them.
      @param engine  the checkout
      """
      sys.path[:0] = [str(engine / "tools"), str(engine / "tools" / "audio")]
      import audio_compiler
      import dpcm
      import midi_song
      import wav_sample
      ## The table's compiler.
      self.table_compiler = audio_compiler
      ## The manifest and its songs.
      self.format = audio_compiler.audio_format
      ## MIDI files.
      self.songs = midi_song
      ## WAV files.
      self.waves = wav_sample
      ## Compressed samples.
      self.packed = dpcm

   def run(self, call: dict[str, Any]) -> dict[str, Any]:
      """!Runs a call.
      @param call  the call
      @return "ok" with the result, "error" with the message, "crash" when the engine's program breaks off
      """
      try:
         return {"ok": json.loads(json.dumps(getattr(self, f"_{call['call']}")(call)))}
      except (self.format.FormatError, self.songs.MidiError, self.waves.WavError) as e:
         return {"error": str(e)}
      except Exception as e:   # noqa: BLE001 (a crash of the engine's program)
         return {"crash": repr(e)}

   def _table(self, call: dict[str, Any]) -> Any:
      manifest = Path(call["file"])
      with tempfile.TemporaryDirectory() as holder:
         out = Path(holder) / "out.cpp"
         kept, sys.stderr = sys.stderr, open(Path(holder) / "notes", "w+", encoding="utf-8")
         try:
            read = self.table_compiler.compile_manifest(manifest, out, call["parts"], call["part_bytes"])
            sys.stderr.seek(0)
            notes = [line.removeprefix(f"{manifest}: ") for line in sys.stderr.read().splitlines()]
         finally:
            sys.stderr.close()
            sys.stderr = kept
         parts = [self.table_compiler.part_path(out, i + 1).read_text(encoding="utf-8") for i in range(call["parts"])]
         depends = " ".join(p.resolve().as_posix().replace(" ", "\\ ") for p in read)
         return {
            "main": out.read_text(encoding="utf-8"),
            "parts": parts,
            "notes": notes,
            "depends": f"out.cpp: {depends}\n",
            "used": self.table_compiler.audio_usage(manifest)
         }

   def _assemble(self, call: dict[str, Any]) -> Any:
      song = self.format.assemble(call["text"], "song")
      return {"data": bytes(song.data).hex(), "tracks": list(song.tracks)}

   def _decode(self, call: dict[str, Any]) -> Any:
      data = bytes.fromhex(call["data"])
      return {
         "commands": [[c.at, c.text, c.target, getattr(c, "error", None)] for c in self.format.decode(data)],
         "text": self.format.disassemble(data, call["tracks"]),
         "problems": self.format.check_song(data, call["tracks"], "song")
      }

   def _midi(self, call: dict[str, Any]) -> Any:
      song = self.songs.convert(bytes.fromhex(call["data"]), self.songs.parse_options(call["options"]))
      return {"entry": song.entry("x.seq"), "data": song.data.hex(), "listing": self.songs.listing(song),
              "frames": self.songs.frames_to_end(self.songs.run_song(song))}

   def _wav(self, call: dict[str, Any]) -> Any:
      info = self.waves.read_wav(bytes.fromhex(call["data"]))
      sample = self.waves.convert(info, call["format"] == "dpcm4", call["lookahead"], call["pad"], call["loop_start"],
                                  call["length"], call["cents"], call["key"])
      return {"entry": sample.entry("sample:X", "x.bin"), "data": sample.data.hex()}

   def _unpack(self, call: dict[str, Any]) -> Any:
      return self.packed.decode(bytes.fromhex(call["data"]), call["count"])


def vlq(value: int) -> bytes:
   """!A MIDI file's number of varying length.
   @param value  the number
   @return its bytes
   """
   out = [value & 0x7F]
   while value := value >> 7:
      out.append(value & 0x7F | 0x80)
   return bytes(reversed(out))


def midi_track(rng: random.Random, division: int) -> bytes:
   """!A random MIDI track.
   @param rng       random numbers
   @param division  clocks of a beat
   @return its chunk
   """
   body = b""
   delta = lambda: vlq(
      rng.choice(
         [0, 0, division // 4, division // 2, division, division * 3,
          rng.randrange(1, 40),
          rng.randrange(1, 4000)]))
   phrase: list[bytes] = []
   for _ in range(rng.randrange(1, 60)):
      channel = rng.choice([0, 0, 0, 1, 9])
      key = rng.randrange(30, 90)
      kind = rng.random()
      if kind < 0.5:
         held = vlq(rng.choice([division, division // 2, rng.randrange(1, 500), division * 40]))
         event = delta() + bytes([0x90 | channel, key, rng.randrange(1, 128)]) + held + bytes([0x80 | channel, key, 0])
      elif kind < 0.72:
         number = rng.choice([1, 7, 10, 12, 13, 14, 15, 16, 17, 20, 21, 22, 24, 26, 27, 29, 30, 31, 33, 64, 100, 101])
         event = delta() + bytes([0xB0 | channel, number, rng.randrange(128)])
      elif kind < 0.78:
         event = delta() + bytes([0xC0 | channel, rng.randrange(128)])
      elif kind < 0.84:
         event = delta() + bytes([0xE0 | channel, rng.randrange(128), rng.randrange(128)])
      elif kind < 0.88:
         event = delta() + b"\xFF\x51\x03" + rng.randrange(200_000, 1_500_000).to_bytes(3, "big")
      elif kind < 0.91:
         event = delta() + b"\xFF\x58\x04" + bytes([rng.randrange(1, 8), rng.randrange(1, 4), 24, 8])
      elif kind < 0.95:
         text = rng.choice([b"[", b"]", b"][", b":", b"loopStart", b"hello", b"\xe9"])
         event = delta() + b"\xFF" + bytes([rng.choice([1, 6])]) + vlq(len(text)) + text
      elif phrase:
         event = b"".join(rng.choices(phrase, k=3)) * rng.randrange(1, 4)
      else:
         continue
      phrase.append(event)
      body += event
   body += vlq(rng.choice([0, division])) + b"\xFF\x2F\x00"
   return b"MTrk" + struct.pack(">I", len(body)) + body


def midi_file(rng: random.Random) -> bytes:
   """!A random MIDI file; some are damaged.
   @param rng  random numbers
   @return its bytes
   """
   division = rng.choice([24, 48, 96, 120, 480, 7])
   tracks = [midi_track(rng, division) for _ in range(rng.randrange(1, 5))]
   data = b"MThd" + struct.pack(">IHHH", 6, rng.choice([0, 1, 1, 1, 1, 1, 1, 1, 1, 2]), len(tracks),
                                division) + b"".join(tracks)
   return broken(rng, data) if rng.random() < 0.3 else data


def broken(rng: random.Random, data: bytes) -> bytes:
   """!Data with a byte changed, or cut off.
   @param rng   random numbers
   @param data  the data
   @return the copy
   """
   out = bytearray(data)
   if rng.random() < 0.3:
      return bytes(out[:rng.randrange(len(out) + 1)])
   for _ in range(rng.randrange(1, 4)):
      out[rng.randrange(len(out))] = rng.choice([0, 1, 0x7F, 0x80, 0xFF, rng.randrange(256)])
   return bytes(out)


def wav_file(rng: random.Random) -> bytes:
   """!A random WAV file; some are damaged.
   @param rng  random numbers
   @return its bytes
   """
   kind, bits, form = rng.choice([(1, 8, "B"), (1, 16, "<h"), (1, 24, None), (1, 32, "<i"), (3, 32, "<f"),
                                  (3, 64, "<d"), (0xFFFE, 16, "<h")])
   count = rng.choice([0, 1, 5, 63, 64, 65, 200, 700])
   size = bits // 8
   if kind == 3:
      body = b"".join(struct.pack(form, rng.choice([rng.uniform(-1.2, 1.2), 0.0, 1.0, -1.0])) for _ in range(count))
   else:
      level, body = 0, b""
      for _ in range(count):
         level = max(-120, min(120, level + rng.randrange(-30, 31)))
         value = level * (1 << (bits - 8)) if bits > 8 else level + 128
         body += value.to_bytes(size, "little", signed=bits > 8)
   channels = 2 if rng.random() < 0.04 else 1
   rate = rng.choice([8000, 13379, 22050, 44100, 65536])
   chunks = b"fmt " + struct.pack("<IHHIIHH", 16, kind, channels, rate, rate * size, size, bits)
   data = b"data" + struct.pack("<I", len(body)) + body + b"\0" * (len(body) & 1)
   extra = b""
   if rng.random() < 0.6:
      loops = rng.random() < 0.7
      fraction = rng.choice([0, 1 << 31, rng.randrange(1 << 32)])
      extra = b"smpl" + struct.pack("<I9I", 36 + 24 * loops, 0, 0, 0, rng.choice([60, 0, 72, 127, 200]), fraction, 0, 0,
                                    int(loops), 0)
      if loops:
         start = rng.randrange(count + 1)
         extra += struct.pack("<6I", 0, 0, start, rng.randrange(start, count + 9), 0, 0)
   for name in (b"agbp", b"agbl"):
      if rng.random() < 0.15:
         extra += name + struct.pack("<II", 4, rng.randrange(1, 900))
   inner = b"WAVE" + chunks + (extra + data if rng.random() < 0.5 else data + extra)
   whole = b"RIFF" + struct.pack("<I", len(inner)) + inner
   return broken(rng, whole) if rng.random() < 0.25 else whole


def songs(rng: random.Random) -> str:
   """!A random song text.
   @param rng  random numbers
   @return the text
   """
   lines = [
      "TRACK", "PROGRAM 1", "@loop:", *rng.choices(SONG_PIECES, k=rng.randrange(1, 30)), "END", "@sub:", "WAIT 4",
      "RETURN", "END"
   ]
   for _ in range(rng.choice([0, 0, 0, 1, 2])):
      lines[rng.randrange(len(lines))] = rng.choice(WRONG_PIECES)
   return "\n".join(lines)


def make_calls(rng: random.Random, rounds: int) -> list[dict[str, Any]]:
   """!Random calls.
   @param rng     random numbers
   @param rounds  how many of each kind
   @return the calls
   """
   calls: list[dict[str, Any]] = []
   for _ in range(rounds):
      calls.append({"call": "assemble", "text": songs(rng)})
      size = rng.randrange(0, 40)
      data = bytes(
         rng.choice([rng.randrange(0x80), rng.randrange(0xB0, 0x100),
                     rng.randrange(256)]) for _ in range(size))
      calls.append({
         "call": "decode",
         "data": data.hex(),
         "tracks": [rng.randrange(-1, size + 3) for _ in range(rng.randrange(0, 4))]
      })
      calls.append({"call": "midi", "data": midi_file(rng).hex(), "options": rng.choice(MIDI_OPTIONS)})
      calls.append({
         "call": "wav",
         "data": wav_file(rng).hex(),
         "format": rng.choice(["pcm8", "dpcm4", "dpcm4"]),
         "lookahead": rng.choice([1, 2, 3, 3, 4]),
         "pad": rng.random() < 0.7,
         "loop_start": rng.choice([None, None, 0, 10, 9999]),
         "length": rng.choice([None, None, 1, 50, 9999]),
         "key": rng.choice([None, None, 0, 48, 60, 72, 127, 200]),
         "cents": rng.choice([None, None, 0.0, 12.5, -50.0])
      })
      packed = bytes(rng.randrange(256) for _ in range(rng.choice([0, 1, 33, 40, 99])))
      calls.append({"call": "unpack", "data": packed.hex(), "count": rng.randrange(0, 70)})
   return calls


def manifests(rng: random.Random, rounds: int, folders: list[Path], holder: Path) -> list[dict[str, Any]]:
   """!Calls that compile manifests, as they are and damaged.
   @param rng      random numbers
   @param rounds   damaged copies of each
   @param folders  folders with an audio.json
   @param holder   where copies go
   @return the calls
   """
   calls = []
   for number, folder in enumerate(folders):
      copied = holder / f"game {number}"
      shutil.copytree(folder, copied)
      data = json.loads((copied / "audio.json").read_text(encoding="utf-8"))
      small = len(json.dumps(data)) < 400_000
      for parts, size in ((0, 1 << 20), (1, 1 << 20), (3, 2000), (4, 100)):
         calls.append({"call": "table", "file": str(copied / "audio.json"), "parts": parts, "part_bytes": size})
      for i in range(rounds if small else rounds // 10):
         path = copied / f"damaged {i}.json"
         one = damaged(data, rng, WORDS)
         path.write_text(json.dumps(damaged(one, rng, WORDS) if rng.random() < 0.3 else one), encoding="utf-8")
         calls.append({"call": "table", "file": str(path), "parts": 0, "part_bytes": 1 << 20})
   return calls


def native_results(native: str, calls: list[dict[str, Any]]) -> list[Any]:
   """!Runs calls with the native program.
   @param native  the program
   @param calls   the calls
   @return a result per call
   """
   out = []
   for at in range(0, len(calls), BATCH):
      with tempfile.TemporaryDirectory() as holder:
         file = Path(holder) / "calls.json"
         file.write_text(json.dumps(calls[at:at + BATCH]), encoding="utf-8")
         done = subprocess.run([native, "developer", "compile-audio", str(file)], capture_output=True, text=True)
      if done.stderr:
         print(done.stderr[:2000])
      results = [json.loads(line) for line in done.stdout.split("\n") if line]
      out += results + [None] * (len(calls[at:at + BATCH]) - len(results))
   return out


def difference(wanted: Any, found: Any, at: str = "") -> str:
   """!Where two results first differ.
   @param wanted  the engine's
   @param found   the native one
   @param at      where they are
   @return the place and both values
   """
   if isinstance(wanted, dict) and isinstance(found, dict):
      for key in [*wanted, *(k for k in found if k not in wanted)]:
         if wanted.get(key) != found.get(key):
            return difference(wanted.get(key), found.get(key), f"{at}.{key}")
   if isinstance(wanted, list) and isinstance(found, list) and len(wanted) == len(found):
      return next(difference(a, b, f"{at}[{i}]") for i, (a, b) in enumerate(zip(wanted, found)) if a != b)
   if isinstance(wanted, str) and isinstance(found, str):
      start = next((i for i, (a, b) in enumerate(zip(wanted, found)) if a != b), min(len(wanted), len(found)))
      start = max(start - 60, 0)
      wanted, found = wanted[start:], found[start:]
   return f"{at}\n      engine: {str(wanted)[:LONGEST_VALUE]!r}\n      native: {str(found)[:LONGEST_VALUE]!r}"


def compare(calls: list[dict[str, Any]], results: list[Any], wanted: Callable[[dict[str, Any]], Any]) -> int:
   """!Compares the results and tells about each kind of call.
   @param calls    the calls
   @param results  the native results
   @param wanted   runs a call with the engine
   @return how many differ
   """
   counts: dict[str, list[int]] = {}
   for call, found in zip(calls, results):
      expected = wanted(call)
      count = counts.setdefault(call["call"], [0, 0, 0, 0])
      count[0] += 1
      if "crash" in expected:
         count[2] += 1
         same = found is not None
      else:
         count[3] += "error" in expected
         same = expected == found
      if not same:
         count[1] += 1
         if count[1] <= MOST_SHOWN:
            print(f"{json.dumps(call)[:LONGEST_VALUE * 2]}\n   {difference(expected, found)}")
   for kind, (total, different, crashes, errors) in counts.items():
      print(
         f"{kind}: {total - different} of {total} calls the same ({errors} refused, {crashes} the engine crashes on)")
   return sum(count[1] for count in counts.values())


def main() -> int:
   """!Command line.
   @return exit status
   """
   ap = argparse.ArgumentParser()
   ap.add_argument("--engine", type=Path, required=True)
   ap.add_argument("--native", required=True)
   ap.add_argument("--rounds", type=int, default=300)
   ap.add_argument("--only")
   ap.add_argument("--game", type=Path, nargs="*", default=[], help="more folders with an audio.json")
   args = ap.parse_args()
   rng = random.Random(SEED)
   engine = Engine(args.engine)
   with tempfile.TemporaryDirectory() as holder:
      calls = make_calls(rng, args.rounds)
      calls += manifests(rng, args.rounds, [args.engine / "tests" / "data" / "audio", *args.game], Path(holder))
      calls = [call for call in calls if args.only in (None, call["call"])]
      return int(compare(calls, native_results(args.native, calls), engine.run) > 0)


if __name__ == "__main__":
   sys.exit(main())
