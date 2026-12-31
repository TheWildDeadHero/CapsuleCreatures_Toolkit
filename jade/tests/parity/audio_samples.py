"""!Songs, MIDI files, sound files and audio manifests the audio comparisons use."""
from __future__ import annotations

import json
import random
import shutil
import struct
from pathlib import Path
from typing import Any

## A parsed JSON value.
Json = Any
## The engine's own audio manifest.
ENGINE_AUDIO = ("tests", "data", "audio")
## Listings with one mistake each, and some odd ones that are right.
LISTINGS = (
   "", "TRACK\nEND", "note 24 c4 v100 +3 ; a comment\nrun d4\nRUN e4 v3\nwait 96\nend", "NOTE 96 0x3c\nWAIT 0b11",
   "NOTE", "NOTE 25", "NOTE 24 h4", "NOTE 24 c40", "NOTE 24 c4 v128", "NOTE 24 c4 x", "NOTE 24 c4 v1 +1 5", "WAIT",
   "WAIT x", "RUN 1", "NOTE 1\nRUN", "BYTES 1 2 0xff", "BYTES 256", "NOTE_OFF c4\nRUN d4\nNOTE_OFF", "NOTE_OFF c-1",
   "@a:\nJUMP @a", "JUMP @b", "JUMP b", "@a:\n@a:", "VAR 0 1 2", "VAR 6 1 2", "VAR 6 1 2 @a\n@a:", "VAR 18 1 2",
   "VAR 0 16 0", "VAR 0 1 2 @a", "VAR 1", "HOLD 65535\nSTART_OFFSET 4294967295\nATTACK 255", "HOLD 65536", "HOLD",
   "RELEASE 3\nRUN 1 2", "TRANSPOSE -128\nTRANSPOSE 128", "PROGRAM 128", "VOLUME 255\nRUN 12", "REPEAT 2 @a\n@a:",
   "REPEAT 2", "TEMPO", "dance 1", "@:", "@", "TRACK\n" * 17, "NOTE 24 C#5\nNOTE 24 as2\nNOTE 24 b9", "WAIT 010",
   "BYTES " + "1 " * 65600, "\x0bEND\x1cWAIT 1\u2028WAIT 2")
## Bytes of a division: ticks of a quarter note in the made MIDI files.
DIVISIONS = (24, 48, 96, 100, 480)
## Controllers the converter knows, and some it does not.
CONTROLLERS = (1, 7, 7, 10, 12, 13, 14, 15, 16, 17, 20, 21, 22, 24, 26, 29, 30, 31, 33, 39, 64)
## Options of a song, right and wrong.
OPTIONS: tuple[Json, ...] = (
   {}, {"options": "-E"}, {"options": "-X"}, {"options": "-N"}, {"options": "-X -E -N -V090 -Gset -P5 -R40 file.mid"},
   {"options": "-V 80 -G _abc -L name"}, {"options": "-Q"}, {"options": "-V"}, {"options": "-Vx"},
                             {"options": "-P 300"},
   {"options": "-R200"}, {"options": "-V+12abc"}, {"volume": 100, "priority": 3, "reverb": None, "instruments": "a:b"},
   {"volume": "x"}, {"priority": 1.5}, {"reverb": "x"}, {"clocks_per_beat": 48}, {"clocks_per_beat": 30},
   {"options": "-E -N", "exact_gate": False, "compress": 1}, {"options": "-V-5"}, {"exact_gate": True})


def vlq(value: int) -> bytes:
   """!A number as MIDI files write it.
   @param value  the number
   @return its bytes
   """
   out = [value & 0x7F]
   while value > 0x7F:
      value >>= 7
      out.append(0x80 | (value & 0x7F))
   return bytes(reversed(out))


def midi_track(rng: random.Random, division: int, is_first: bool) -> bytes:
   """!A random track.
   @param rng       random numbers
   @param division  ticks of a quarter note
   @param is_first  whether it has tempo, measures and markers
   @return its chunk
   """
   grid = max(division // rng.choice((1, 2, 4, 8)), 1)
   events: list[tuple[int, int, bytes]] = []
   beats = rng.choice((4, 8, 16, 40))
   for channel in rng.sample(range(16), rng.choice((1, 1, 2, 3))):
      melody = [(rng.randrange(beats) * grid, rng.randrange(40, 80), rng.randrange(1, 128)) for _ in range(6)]
      for repeat in range(rng.choice((1, 3))):
         for at, key, velocity in melody:
            start = at + repeat * 4 * division
            length = rng.choice((grid, grid, grid // 2 + 1, division * 5, 0, 7))
            events.append((start, 5, bytes([0x90 | channel, key, velocity])))
            events.append((start + length, 4,
                           rng.choice((bytes([0x80 | channel, key, 0]), bytes([0x90 | channel, key, 0])))))
      for _ in range(rng.randrange(8)):
         number = rng.choice(CONTROLLERS)
         value = rng.choice((0, 1, 3, 7, 8, 9, 17, 18, 64, 127))
         events.append((rng.randrange(beats) * grid, 3, bytes([0xB0 | channel, number, value])))
      events.append((0, 2, bytes([0xC0 | channel, rng.randrange(128)])))
      events.append((rng.randrange(beats) * grid, 3, bytes([0xE0 | channel, 0, rng.randrange(128)])))
      if rng.random() < 0.2:
         events.append((grid, 3, bytes([0xD0 | channel, 5])))
   if rng.random() < 0.95:   # else some note may not end, which is refused
      last = max(at for at, _, _ in events) + grid
      events += [(last, 6, bytes([e[0] & 0x8F, e[1], 0])) for _, order, e in list(events) if order == 5]
   if is_first:
      for _ in range(rng.randrange(3)):
         speed = rng.choice((500000, 300000, 461538, 1000000, 250001, rng.randrange(1, 1 << 24)))
         events.append((rng.randrange(beats) * grid, 1, b"\xff\x51\x03" + speed.to_bytes(3, "big")))
      if rng.random() < 0.5:
         events.append((0, 1, b"\xff\x58\x04" + bytes([rng.choice((3, 4, 5, 6)), rng.choice((1, 2, 3)), 24, 8])))
      marks = rng.choice(((), (), (b"[", b"]"), (b"[", b"][", b"]"), (b":", b"abc", b"x"), (b"[", b"]"), (b"]",)))
      for number, mark in enumerate(marks):
         events.append(((number * beats // 2 + rng.randrange(2)) * grid, 0, b"\xff\x06" + vlq(len(mark)) + mark))
      if rng.random() < 0.2:
         events.append((3, 1, b"\xf0\x02\x01\xf7"))
   events.sort(key=lambda e: e[:2])
   body, now = b"", 0
   for at, _, event in events:
      body += vlq(at - now) + event
      now = at
   body += vlq(rng.choice((0, division, 3))) + b"\xff\x2f\x00"
   return b"MTrk" + len(body).to_bytes(4, "big") + body


def midi_file(rng: random.Random) -> bytes:
   """!A random MIDI file, sometimes a damaged one.
   @param rng  random numbers
   @return its bytes
   """
   division = rng.choice(DIVISIONS)
   count = rng.choice((1, 2, 3))
   data = b"MThd" + struct.pack(">IHHH", 6, rng.choice((0, 1)), count, division)
   data += b"".join(midi_track(rng, division, i == 0) for i in range(count))
   if rng.random() < 0.15:
      damaged = bytearray(data)
      for _ in range(rng.choice((1, 2))):
         damaged[rng.randrange(len(damaged))] = rng.choice((0, 0x7F, 0xFF, 0x90, 2))
      data = bytes(damaged)[:rng.choice((len(data), len(data), len(data) - 9))]
   return data


def wav_file(rng: random.Random) -> bytes:
   """!A random sound file, sometimes one that is refused.
   @param rng  random numbers
   @return its bytes
   """
   tag, width, bits = rng.choice(((1, 1, 8), (1, 2, 16), (1, 3, 24), (1, 4, 32), (3, 4, 32), (3, 8, 64), (1, 2, 12)))
   if bits == 12 and rng.random() < 0.7:
      tag, width, bits = 1, 2, 16
   count = rng.choice((0, 1, 5, 63, 64, 65, 130, 300))
   level = 0.0
   raw = b""
   for _ in range(count):
      level = max(-1.2, min(1.2, level + rng.uniform(-0.3, 0.3)))
      if tag == 3:
         raw += struct.pack("<f" if width == 4 else "<d", level)
      elif width == 1:
         raw += bytes([max(0, min(255, int(level * 128 + 128)))])
      else:
         top = 1 << (width * 8 - 1)
         raw += max(-top, min(top - 1, int(level * top))).to_bytes(width, "little", signed=True)
   channels = 2 if rng.random() < 0.05 else 1
   chunks = [(b"fmt ", struct.pack("<HHIIHH", tag, channels, rng.choice((8000, 13379, 44100, 5)), 0, width, bits))]
   if rng.random() < 0.4:
      loops = rng.choice((0, 1, 1, 1, 2))
      body = struct.pack("<9I", 0, 0, 0, rng.choice((60, 48, 200)), rng.choice((0, 1 << 31, 12345)), 0, 0, loops, 0)
      body += struct.pack("<6I", 0, 1 if rng.random() < 0.1 else 0, rng.choice((0, 10, 500)),
                          rng.choice((20, 100, 0xFFFFFFFF)), 0, 0) if loops else b""
      chunks.append((b"smpl", body[:rng.choice((len(body), len(body), len(body), 30))]))
   if rng.random() < 0.2:
      chunks.append((b"agbp", struct.pack("<I", 7654321)))
   if rng.random() < 0.2:
      chunks.append((b"agbl", rng.choice((struct.pack("<I", 50), b"\1"))))
   chunks.append((b"data", raw))
   if rng.random() < 0.1:
      chunks.pop(rng.randrange(len(chunks)))
   body = b"WAVE"
   for name, chunk in chunks:
      body += name + len(chunk).to_bytes(4, "little") + chunk + b"\0" * (len(chunk) & 1)
   return b"RIFF" + (len(body) + (1 if rng.random() < 0.05 else 0)).to_bytes(4, "little") + body


def make_game(engine: Path, folder: Path, rng: random.Random) -> Json:
   """!Copies the engine's audio manifest and adds what it does not have: a MIDI song, compressed samples, every field.
   @param engine  the engine
   @param folder  where to
   @param rng     random numbers
   @return the manifest
   """
   shutil.copytree(engine.joinpath(*ENGINE_AUDIO), folder)
   manifest = json.loads((folder / "audio.json").read_text(encoding="utf-8"))
   while True:
      data = midi_file(rng)
      try:
         import midi_song
         midi_song.convert(data, midi_song.Options())
         break
      except Exception:   # a damaged one
         continue
   (folder / "tune.mid").write_bytes(data)
   (folder / "short.bin").write_bytes(bytes(range(40)))
   sets = [e["key"] for e in manifest["instrument_sets"]]
   manifest["samples"].append({"key": "sample:SHORT", "format": "dpcm4", "pitch": 8000000, "loop": True,
                               "loop_start": 3,
                               "length": 100, "data": "short.bin"})
   manifest.setdefault("voice_banks", []).append({"key": "bank:MADE", "voices": [
      {"kind": "sample", "sample": "sample:SHORT", "fixed_rate": True, "reverse": True, "compressed": True,
       "attack": 255},
      {"kind": "square_sweep", "duty": 1, "sweep": 9, "even_pitch": True}, {"kind": "none"},
      {"kind": "noise", "period": 1, "pan_sweep": 3, "length": 5}, {"kind": "drums", "instruments": sets[0]}]})
   manifest["instrument_sets"].append({"key": "instruments:MADE", "bank": "bank:MADE", "offset": 2})
   manifest["songs"].append({"key": "song:TUNE", "instruments": "instruments:MADE", "priority": 4, "reverb": 9,
                             "midi": "tune.mid", "options": "-V100"})
   manifest["song_table"].append({"song": "song:TUNE", "player": manifest["players"][0]["name"], "name": "sound:TUNE"})
   manifest["song_table"].append({"song": None, "player": manifest["players"][0]["name"]})
   manifest.setdefault("clips", []).extend([
      {"key": "clip:MADE", "voice": {"kind": "sample", "sample": "sample:SHORT", "key": 50}},
      {"key": "clip:BACK", "reverse_of": "clip:MADE"}])
   (folder / "audio.json").write_text(json.dumps(manifest), encoding="utf-8")
   return manifest


def played_song(rng: random.Random) -> str:
   """!A listing that uses every command of the driver and always ends or waits.
   @param rng  random numbers
   @return the listing
   """
   def number(*edges: int) -> int:
      """!A byte argument, sometimes one of the given ones."""
      return rng.choice((*edges, rng.randrange(128), rng.randrange(128)))

   lines = []
   for track in range(rng.randrange(1, 5)):
      lines += ["TRACK", f"PROGRAM {rng.randrange(9)}", f"VOLUME {rng.choice((40, 100, 127))}"]
      if track == 0:
         lines += [f"TEMPO {rng.choice((40, 75, 100, 200))}"]
      jumps = 0
      for i in range(rng.randrange(8, 40)):
         note = f"{rng.choice((1, 2, 4, 6, 12, 24, 96))} {number(48, 60, 72)} v{number(127, 90)} +{rng.randrange(4)}"
         lines += rng.choice(([f"NOTE {note}"], [f"NOTE {note}"], [f"NOTE {note}"],
                              [f"NOTE 0 {rng.choice((50, 60))} v100", f"WAIT {rng.choice((2, 6))}", "NOTE_OFF"],
                              [f"NOTE_OFF {rng.choice((50, 60))}"],
                              [f"{rng.choice(('VOLUME', 'PAN', 'BEND', 'BEND_RANGE', 'FINE_TUNE',
                                              'MOD_DEPTH'))} {number(0, 64)}"],
                              [f"LFO_SPEED {number(0, 20)}", f"LFO_DELAY {rng.randrange(5)}",
                               f"MOD_TYPE {rng.randrange(3)}", f"MOD_DEPTH {number(0, 20)}"],
                              [f"PRIORITY {number(0)}", f"TRANSPOSE {rng.randrange(-12, 13)}"],
                              [f"PROGRAM {rng.randrange(9)}"], [f"TEMPO {rng.choice((50, 75, 120))}"],
                              [f"ECHO_VOLUME {number(0)}", f"ECHO_LENGTH {rng.randrange(20)}"],
                              [f"{rng.choice(('ATTACK', 'DECAY', 'SUSTAIN', 'RELEASE'))} {rng.randrange(256)}"],
                              [f"HOLD {rng.choice((0, 5, 300))}", f"START_OFFSET {rng.choice((0, 9, 4000))}"],
                              [f"TONE_LENGTH {rng.randrange(64)}", f"SWEEP {rng.randrange(128)}"],
                              [f"VAR {rng.randrange(6)} {rng.randrange(4)} {rng.randrange(4)}"],
                              [f"VAR {rng.randrange(6, 18)} {rng.randrange(4)} {rng.randrange(4)} @v{track}_{i}",
                               f"NOTE {note}", f"@v{track}_{i}:"]))
         if rng.random() < 0.7:
            lines.append(f"WAIT {rng.choice((1, 2, 3, 6, 12, 24))}")
         if rng.random() < 0.08:
            jumps += 1
            lines += [f"@r{track}_{i}:", f"NOTE {note}", "WAIT 4", f"REPEAT {rng.choice((2, 3))} @r{track}_{i}",
                      f"CALL @p{track}"]
      lines += rng.choice((["END"], [f"@l{track}:", "NOTE 6 60", "WAIT 12", f"JUMP @l{track}"]))
      if jumps:
         lines += [f"@p{track}:", "NOTE 3 55 v80", "WAIT 3", "RETURN"]
   return "\n".join(lines) + "\n"
