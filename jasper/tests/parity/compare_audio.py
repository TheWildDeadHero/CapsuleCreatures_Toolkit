#!/usr/bin/env python3
"""!Compares Jasper's audio compiler and its parts with the engine's tools/audio_compiler.py and tools/audio (see
parity.py for how to run it): listings, commands, compressed samples, sound files, MIDI files, checks and the C++."""
from __future__ import annotations

import contextlib
import copy
import io
import json
import sys
import tempfile
from dataclasses import astuple
from pathlib import Path

import audio_samples
import parity
from parity import Json

## Random songs, sound files and MIDI files per round.
RANDOM = 250
## Damaged manifests per round.
DAMAGED = 400


def compare_songs(both: parity.Both) -> None:
   """!Compares listings and the commands of songs.
   @param both  both sides
   @return None
   """
   import format as audio_format
   rng = both.random

   def assembled(text: str) -> Json:
      """!A listing's bytes."""
      song = audio_format.assemble(text)
      return {"data": song.data.hex(), "tracks": song.tracks}

   def decoded(data: bytes, tracks: list[int]) -> Json:
      """!What the bytes of a song say."""
      return {"commands": [list(astuple(c)) for c in audio_format.decode(data)],
              "text": audio_format.disassemble(data, tracks), "problems": audio_format.check_song(data, tracks, "song")}

   texts = [p.read_text(encoding="utf-8") for p in
            sorted(both.engine.joinpath(*audio_samples.ENGINE_AUDIO, "songs").glob("*.cseq"))]
   for text in [*texts, *audio_samples.LISTINGS]:
      both.check("audio.assemble", lambda t=text: assembled(t), text=text)
   for _ in range(both.rounds * RANDOM):
      words = rng.choice(texts).split("\n")
      words[rng.randrange(len(words))] = rng.choice(rng.choice(audio_samples.LISTINGS[2:40]).split("\n"))
      both.check("audio.assemble", lambda t="\n".join(words): assembled(t), text="\n".join(words))
      data = bytes(rng.choice((rng.randrange(256), rng.randrange(0x80, 0x100), 0xF5, 0xE7, 5)) for _ in range(40))
      tracks = [rng.randrange(-1, 42) for _ in range(rng.choice((0, 1, 2, 18)))]
      both.check("audio.decode", lambda d=data, t=tracks: decoded(d, t), data=data.hex(), tracks=tracks)


def compare_samples(both: parity.Both, folder: Path) -> None:
   """!Compares compressed samples and sound files.
   @param both    both sides
   @param folder  a folder for the files
   @return None
   """
   import dpcm
   import wav_sample
   rng = both.random

   def compressed(levels: list[int], lookahead: int, pad: bool) -> Json:
      """!The bytes, and the levels they give."""
      data = dpcm.encode(levels, lookahead, pad)
      return {"data": data.hex(), "levels": dpcm.decode(data, len(levels))}

   def sample(entry: Json) -> Json:
      """!A sound file's sample."""
      made = wav_sample.convert_entry(entry, folder)
      return {"entry": made.entry("sample:X", "x.bin"), "data": made.data.hex(), "header": made.header().hex(),
              "samples": made.samples}

   for _ in range(both.rounds * RANDOM // 4):
      levels = [rng.randrange(-128, 128) for _ in range(rng.choice((0, 1, 2, 63, 64, 65, 100)))]
      if rng.random() < 0.5:
         levels = [max(-128, min(127, v // 8 + i % 50)) for i, v in enumerate(levels)]
      lookahead, pad = rng.choice((0, 1, 1, 2, 3)), rng.random() < 0.5
      both.check("audio.dpcm", lambda v=levels, n=lookahead, p=pad: compressed(v, n, p), levels=levels,
                 lookahead=lookahead, pad=pad)
   for i in range(both.rounds * RANDOM):
      (folder / f"{i}.wav").write_bytes(audio_samples.wav_file(rng))
      entry: Json = {"wav": f"{i}.wav", "format": rng.choice(("pcm8", "pcm8", "dpcm4"))}
      for name, values in (("lookahead", (0, 1, 2, 3.0)), ("pad", (True, False)), ("loop_start", (0, 9, 999, 2.5)),
                           ("length", (10, 80, 9999)), ("key", (60, 72, -4, 300)), ("tune_cents", (0, 12.5, -30))):
         if rng.random() < 0.3:
            entry[name] = rng.choice(values)
      both.check("audio.sample", lambda e=entry: sample(e), entry=entry, folder=str(folder))
   for entry in ({}, {"wav": "missing.wav"}):
      both.check("audio.sample", lambda e=entry: sample(e), entry=entry, folder=str(folder))


def compare_midi(both: parity.Both) -> None:
   """!Compares MIDI files: the song's bytes and what its tracks play.
   @param both  both sides
   @return None
   """
   import midi_song
   from capsule_studio.core import audio

   def converted(data: bytes, entry: Json) -> Json:
      """!A MIDI file's song."""
      options = midi_song.options_from_entry(entry)
      song = midi_song.convert(data, options)
      runs = midi_song.run_song(song)
      return {"entry": song.entry("x.seq"), "data": song.data.hex(), "sources": song.sources,
              "walks": [{"steps": [list(astuple(s)) for s in r.steps], "end": r.end_tick, "loop": r.loop_tick,
                         "loop_to": r.loop_to} for r in runs],
              "frames": midi_song.frames_to_end(runs), "options": audio.options_text(options)}

   for _ in range(both.rounds * RANDOM * 2):
      data = audio_samples.midi_file(both.random)
      entry = both.random.choice(audio_samples.OPTIONS)
      is_exact = True
      try:
         converted(data, entry)
      except OverflowError:   # a song so long that a target does not fit: Jasper says how long it is
         is_exact = False
      except (ValueError, midi_song.MidiError, audio.AudioError):
         pass
      both.check("audio.midi", lambda d=data, e=entry: converted(d, e), exact_errors=is_exact, data=data.hex(),
                 options=entry)


def compare_manifests(both: parity.Both, folder: Path) -> None:
   """!Compares the checks of manifests and the C++ they compile to.
   @param both    both sides
   @param folder  a folder for the files
   @return None
   """
   import audio_compiler
   import format as audio_format

   def checked(manifest: Json, base: Path) -> Json:
      """!The problems of a manifest."""
      problems, found = audio_format.check(manifest, base)
      return {"problems": problems, "notes": found.notes}

   def compiled(path: Path, parts: int, part_bytes: int) -> Json:
      """!The files of a manifest."""
      out = folder / "out.cpp"
      with contextlib.redirect_stderr(io.StringIO()):
         audio_compiler.compile_manifest(path, out, parts, part_bytes)
      files = [out, *(audio_compiler.part_path(out, i + 1) for i in range(parts))]
      return {"files": [f.read_text(encoding="utf-8") for f in files], "usage": audio_compiler.audio_usage(path)}

   manifest = audio_samples.make_game(both.engine, folder / "game", both.random)
   base = folder / "game"
   for path in (both.engine.joinpath(*audio_samples.ENGINE_AUDIO, "audio.json"), base / "audio.json"):
      for parts, size in ((0, 0), (1, 100), (3, 2000), (4, 1 << 20)):
         both.check("audio.compile", lambda p=path, n=parts, s=size: compiled(p, n, s), path=str(path), parts=parts,
                    part_bytes=size)
   for wrong in (None, [], {}, {"schema": "x"}, {"schema": "capsule.audio/1"}, manifest):
      both.check("audio.check", lambda m=wrong: checked(m, base), manifest=wrong, folder=str(base))
   for i in range(both.rounds * DAMAGED):
      damaged = copy.deepcopy(manifest)
      for _damage in range(both.random.choice((1, 1, 2, 4))):
         damaged = copy.deepcopy(both.damage(damaged))
      try:
         checked(damaged, base)
      except (AttributeError, TypeError):   # Python's own words for a value it did not expect: Jasper names the place
         answer = both.probe.ask("audio.check", {"manifest": damaged, "folder": str(base)})
         both.check("audio.check", lambda a=answer: {"problems": a["result"]["problems"] or "none", "notes":
                    a["result"]["notes"]}, manifest=damaged, folder=str(base))
         continue
      both.check("audio.check", lambda m=damaged: checked(m, base), manifest=damaged, folder=str(base))
      if i % 4 == 0:
         path = base / "damaged.json"
         path.write_text(json.dumps(damaged), encoding="utf-8")
         both.check("audio.compile", lambda p=path: compiled(p, 0, 0), path=str(path), parts=0, part_bytes=0)


def compare(both: parity.Both) -> None:
   """!Compares all of it.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.engine / "tools" / "audio"))
   with tempfile.TemporaryDirectory(prefix="jasper_audio_") as name:
      folder = Path(name)
      compare_songs(both)
      compare_samples(both, folder)
      compare_midi(both)
      compare_manifests(both, folder)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
