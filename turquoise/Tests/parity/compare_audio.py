#!/usr/bin/env python3
"""!Compares ProjectTurquoise's audio converters with the engine's tools/audio.

audio_parity.py tells how to run it.
"""
from __future__ import annotations

import base64
import struct
import sys
from typing import Any

import audio_parity as parity

## Random samples, files and songs per round.
CASES = 150
## Commands that go back (a repeat, a jump on a variable), by byte.
TIMELESS_LOOPS = frozenset((0xE6, 0xF1))
## Ticks a random track is followed for.
WALK_LIMIT = 2000
## Lines of song text, right and wrong.
LINES = ("TRACK", "@a:", "@b:", "@a b:", "NOTE 24 c4 v100 +2", "NOTE 0 60", "NOTE 5", "NOTE 25", "NOTE",
         "NOTE 96 c-1 127 1", "NOTE 1 c4 v1 +1 9", "note 12 F#3 v0x10", "RUN 62 v90", "RUN", "RUN 3 4", "WAIT 24",
         "WAIT", "WAIT 0b11", "WAIT 1_2", "END", "JUMP @a", "JUMP a", "CALL @b", "RETURN", "REPEAT 2 @a", "REPEAT 2",
         "VAR 0 1 2", "VAR 6 1 2 @a", "VAR 6 1 2", "VAR 0 1 2 @a", "VAR 18 0 0", "VAR 1 16 0", "PRIORITY 255",
         "PRIORITY 256", "TEMPO 75", "TRANSPOSE -5", "TRANSPOSE -129", "PROGRAM 127", "PROGRAM 128", "VOLUME 100",
         "PAN 64", "BEND 0x40", "BEND_RANGE 2", "LFO_SPEED 1", "MOD_TYPE 1", "FINE_TUNE 64", "NOTE_OFF", "NOTE_OFF c4",
         "NOTE_OFF c99", "ECHO_VOLUME 3", "HOLD 65535", "HOLD 65536", "START_OFFSET 4294967295", "RELEASE", "SWEEP 8",
         "BYTES 0x80 60", "BYTES 256", "BYTES", "wrong 1", "# remark", "VOLUME 90 ; remark", "", "   ", "\x0cEND",
         "NOTE 24 g9", "NOTE 24 gs9", "NOTE 24 b5\x1cv3")
## Values controllers get in random songs, by number: those with a meaning.
CONTROLLERS = (1, 7, 10, 12, 13, 14, 15, 16, 17, 20, 21, 22, 24, 26, 29, 30, 31, 33, 39, 64)
## Fields of songs in the manifest, right and wrong.
ENTRIES: tuple[dict[str, Any], ...] = (
   {}, {"options": "-E -R50 -G_set -V080"}, {"options": "-X -N -P 5 -L name"}, {"options": "-q"}, {"options": "-V"},
   {"options": "-Vx"}, {"options": "file.mid -V 90x"}, {"volume": 300}, {"volume": "9"}, {"priority": True},
   {"reverb": None}, {"reverb": 128}, {"reverb": "x"}, {"clocks_per_beat": 48}, {"clocks_per_beat": 24.0},
   {"clocks_per_beat": 25}, {"exact_gate": 1, "compress": []},
   {"instruments": "instruments:a", "volume": 64}, {"options": 5})


def text_of(data: bytes) -> str:
   """!Bytes as JSON can hold them.
   @param data  the bytes
   @return base64
   """
   return base64.b64encode(data).decode("ascii")


def chunk(name: bytes, body: bytes) -> bytes:
   """!A chunk of a WAV file.
   @param name  its four letters
   @param body  its bytes
   @return the chunk, filled up to an even length
   """
   return name + struct.pack("<I", len(body)) + body + b"\0" * (len(body) & 1)


def random_wav(both: parity.Both) -> bytes:
   """!A WAV file of a random kind, sometimes broken.
   @param both  both sides
   @return the file
   """
   r = both.random
   tag, width = r.choice([(1, 1), (1, 2), (1, 3), (1, 4), (3, 4), (3, 8), (1, 5) if r.random() < 0.1 else (1, 2)])
   count = r.randrange(200)
   if tag == 3:
      raw = struct.pack(f"<{count}{'f' if width == 4 else 'd'}", *(r.uniform(-1.2, 1.2) for _ in range(count)))
   else:
      raw = bytes(r.randrange(256) for _ in range(count * width + r.randrange(2)))
   channels = 2 if r.random() < 0.03 else 1
   parts = [chunk(b"fmt ", struct.pack("<HHIIHH", tag, channels, r.choice([13379, 22050, 44100]), 0, width, width * 8))]
   if r.random() < 0.5:
      loops = r.choice([0, 1, 1, 1, 2])
      parts.append(chunk(b"smpl",
                         struct.pack("<9I", 0, 0, 0, r.choice([60, 60, 48, 200]), r.choice([0, 1 << 31]), 0, 0, loops,
                                              0) + struct.pack("<6I", 0, int(r.random() < 0.05), r.randrange(100),
                                                               r.choice([r.randrange(300), 0xFFFFFFFF]), 0, 0)))
   for name in (b"agbp", b"agbl", b"LIST"):
      if r.random() < 0.2:
         parts.append(chunk(name, struct.pack("<I", r.randrange(1 << 20))[:r.choice([4, 4, 3])]))
   parts.insert(r.randrange(len(parts) + 1), chunk(b"data", raw))
   body = b"WAVE" + b"".join(parts)
   data = b"RIFF" + struct.pack("<I", len(body)) + body
   return data[:r.randrange(len(data))] if r.random() < 0.05 else data


def number(value: int) -> bytes:
   """!A number as MIDI files write lengths.
   @param value  the number
   @return its bytes
   """
   out = [value & 0x7F]
   while value > 0x7F:
      value >>= 7
      out.insert(0, 0x80 | (value & 0x7F))
   return bytes(out)


def random_track(both: parity.Both, is_first: bool, ticks: int) -> bytes:
   """!A track with notes that repeat, controllers, loops and time signatures.
   @param both      both sides
   @param is_first  whether it may hold the song's own events
   @param ticks     ticks in a beat
   @return the track's bytes
   """
   r = both.random
   out = bytearray()
   wait = 0
   channels = r.sample(range(16), r.choice([1, 1, 2, 3]))
   measure = [(r.choice([0, ticks // 2, ticks, ticks // 3]), r.randrange(40, 80), r.choice([64, 100, 101]),
               r.choice([ticks // 4, ticks // 2, ticks, ticks * 5])) for _ in range(r.randrange(1, 6))]

   def add(data: bytes) -> None:
      """!Adds an event after the wait so far."""
      nonlocal wait
      out.extend(number(wait) + data)
      wait = 0

   for _ in range(r.randrange(1, 9)):
      if is_first and r.random() < 0.4:
         kind = r.randrange(5)
         if kind == 0:
            add(b"\xff\x51\x03" + r.choice([500000, 451128, 300001, 1, 260000]).to_bytes(3, "big"))
         elif kind == 1:
            add(b"\xff\x58\x04" + bytes([r.choice([3, 4, 4, 6]), r.choice([2, 2, 3]), 24, 8]))
         elif kind == 2:
            text = r.choice([b"[", b"]", b"][", b":", b"name", b"x"])
            add(b"\xff" + bytes([r.randrange(1, 8), len(text)]) + text)
         elif kind == 3:
            add(b"\xf0\x02ab")
         else:
            add(b"\xff\x20\x01\x00")
      channel = r.choice(channels)
      for gap, key, velocity, length in measure if r.random() < 0.7 else measure[:1]:
         wait += gap
         if r.random() < 0.3:
            add(bytes([0xB0 | channel, r.choice(CONTROLLERS), r.choice([0, 1, 5, 8, 9, 64, 127])]))
         if r.random() < 0.1:
            add(bytes([0xC0 | channel, r.randrange(128)]))
         if r.random() < 0.1:
            add(bytes([0xE0 | channel, 0, r.randrange(128)]))
         add(bytes([0x90 | channel, key, velocity]))
         wait += length
         add(bytes([0x80 | channel, key, 0]) if r.random() < 0.5 else bytes([0x90 | channel, key, 0]))
   add(b"\xff\x2f\x00")
   return bytes(out)


def random_midi(both: parity.Both) -> bytes:
   """!A MIDI file, sometimes broken.
   @param both  both sides
   @return the file
   """
   r = both.random
   ticks = r.choice([24, 48, 96, 100, 480])
   tracks = [random_track(both, i == 0, ticks) for i in range(r.randrange(1, 4))]
   data = b"MThd" + struct.pack(">IHHH", 6, 1, len(tracks), ticks)
   data += b"".join(b"MTrk" + struct.pack(">I", len(t)) + t for t in tracks)
   if r.random() < 0.15:
      broken = bytearray(data)
      for _ in range(r.randrange(1, 4)):
         broken[r.randrange(len(broken))] = r.randrange(256)
      return bytes(broken)
   return data


def run_values(run: Any) -> list[Any]:
   """!A walked track, as the probe gives it.
   @param run  midi_song.TrackRun
   @return its values
   """
   return [[[s.tick, s.offset, s.command, s.args] for s in run.steps], run.end_tick, run.loop_tick, run.loop_to,
           run.max_depth]


def compare(both: parity.Both) -> None:
   """!Compares every converter.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.engine / "tools" / "audio"))
   import dpcm
   import format as fmt
   import midi_song
   import wav_sample
   r = both.random

   def coded(levels: list[int], lookahead: int, pad: bool, read: int) -> dict[str, Any]:
      """!Levels compressed and read again."""
      data = dpcm.encode(levels, lookahead, pad)
      return {"data": text_of(data), "levels": dpcm.decode(data, read)}

   for _ in range(both.rounds * CASES // 3):
      levels = [max(-128, min(127, int(r.gauss(0, 60)))) for _ in range(r.randrange(140))]
      depth, pad = r.choice([0, 1, 1, 2, 3]), r.random() < 0.5
      read = max(0, len(levels) - r.randrange(3))
      both.check("audio.dpcm", lambda: coded(levels, depth, pad, read), levels=levels, lookahead=depth, pad=pad,
                 read=read)
   for _ in range(both.rounds * CASES):
      data = random_wav(both)
      options = {"loop_start": r.choice([None, None, 5, 500]), "loop_end": r.choice([None, None, 64, 9999]),
                 "tune": r.choice([None, None, -12.5, 100.0]), "key": r.choice([None, None, 72, 200]),
                 "rate": r.choice([None, None, 8000])}
      is_dpcm, depth, pad = r.random() < 0.3, r.choice([1, 2]), r.random() < 0.5

      def converted() -> list[Any]:
         """!The converted sample's values."""
         s = wav_sample.convert(wav_sample.read_wav(data), is_dpcm, depth, pad, **options)
         return [s.format, s.pitch, s.loop, s.loop_start, s.length, text_of(s.data), s.samples]
      both.check("audio.wav", converted, file=text_of(data), dpcm=is_dpcm, lookahead=depth, pad=pad, **options)

   def assembled(text: str) -> list[Any]:
      """!A text's bytes."""
      song = fmt.assemble(text)
      return [text_of(song.data), song.tracks]
   for line in LINES:
      both.check("audio.assemble", lambda t=line: assembled(t), text=line)
      text = f"TRACK\n@a:\nNOTE 24 c4\n{line}\r\n@b:\nEND"
      both.check("audio.assemble", lambda t=text: assembled(t), text=text)
   for _ in range(both.rounds * CASES * 2):
      text = "\n".join(["TRACK", "@a:"] + r.choices(LINES, k=r.randrange(8)) + ["@b:"])
      both.check("audio.assemble", lambda t=text: assembled(t), text=text)
   for _ in range(both.rounds * CASES * 2):
      data = bytes(r.choice([r.randrange(256), r.randrange(0xE2, 0xF7), r.randrange(8)])
                   for _ in range(r.randrange(40)))
      tracks = [r.randrange(-1, 42) for _ in range(r.choice([1, 2, 17]))]
      both.check("audio.decode", lambda: [fmt.disassemble(data, tracks), fmt.check_song(data, tracks, "here")],
                 data=text_of(data), tracks=tracks)
      # A repeat or a jump on a variable without a wait inside would run for ever in Python.
      if data and TIMELESS_LOOPS.isdisjoint(data):
         start = r.randrange(len(data))
         both.check("audio.walk", lambda: run_values(midi_song.walk(data, start, WALK_LIMIT)), data=text_of(data),
                    start=start,
                    limit=WALK_LIMIT)

   for _ in range(both.rounds * CASES):
      # The wait after the label keeps every loop from running without time.
      lines = [line for line in r.choices(LINES, k=r.randrange(2, 9)) if ":" not in line]
      text = "\n".join(["TRACK", "@a:", "WAIT 24"] + lines + ["END", "@b:", "WAIT 6", "RETURN", "END"])
      try:
         song = fmt.assemble(text)
      except fmt.FormatError:
         continue
      both.check("audio.walk", lambda: run_values(midi_song.walk(song.data, 0, WALK_LIMIT)), data=text_of(song.data),
                 start=0,
                 limit=WALK_LIMIT)

   def song_of(data: bytes, entry: dict[str, Any]) -> list[Any]:
      """!A converted MIDI file and what its tracks do."""
      s = midi_song.convert(data, midi_song.options_from_entry(entry))
      runs = midi_song.run_song(s)
      return [s.name, s.instruments, s.priority, s.reverb, [text_of(s.data), s.tracks], s.sources,
              [run_values(run) for run in runs], midi_song.frames_to_end(runs), midi_song.listing(s)]
   files = [p.read_bytes() for p in sorted(both.engine.rglob("*.mid"))]
   for data in files + [random_midi(both) for _ in range(both.rounds * CASES * 2)]:
      entry = r.choice(ENTRIES)
      both.check("audio.midi", lambda: song_of(data, entry), file=text_of(data), entry=entry)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
