#!/usr/bin/env python3
"""!Compares what Jade's own player gives with the engine's audio_render, sample by sample (see parity.py).

The engine's program is built as the Python editor builds it (core/audio_render.py), so this needs CMake and a C++
compiler. Each round builds it once for a manifest with random songs and voices. Jade
needs none of it: its audio core is compared, not a build.
"""
from __future__ import annotations

import copy
import hashlib
import json
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import audio_samples
import parity

## Random songs, renders of single notes, songs with silent tracks and pairs of sounds per round.
SONGS, NOTES, MUTED, PAIRS = 24, 6, 6, 10
## Random songs in the text form per round, with commands the others do not have.
LISTINGS = 8
## Seconds rendered at most.
SECONDS = 6
## Bytes of a stereo sample.
SAMPLE_BYTES = 4
## Random voices in the random set.
VOICES = 40


def compare(both: parity.Both) -> None:
   """!Compares sounds, clips, notes and pairs.
   @param both  both sides
   @return None
   """
   with tempfile.TemporaryDirectory() as folder:
      base = Path(folder).resolve() / "audio"
      shutil.copytree(both.engine / "tests" / "data" / "audio", base, copy_function=shutil.copyfile)
      for path in [base, *base.rglob("*")]:
         path.chmod(0o755 if path.is_dir() else 0o644)
      good = json.loads((base / "audio.json").read_text(encoding="utf-8"))
      for number in range(both.rounds):
         compare_round(both, base, copy.deepcopy(good), number)


def random_voice(both: parity.Both, manifest: dict[str, Any]) -> dict[str, Any]:
   """!A voice the build takes.
   @param both      both sides
   @param manifest  the manifest
   @return the voice
   """
   r = both.random
   kind = r.choice(["sample", "sample", "sample", "square_sweep", "square", "wave", "noise", "drums", "split", "none"])
   key = r.choice([60, r.randrange(128)])
   if kind == "none":
      return {"kind": kind}
   if kind == "sample":
      voice: dict[str, Any] = {"kind": kind, "sample": r.choice(manifest["samples"])["key"], "key": key,
                               "attack": r.choice([255, r.randrange(256)]), "decay": r.randrange(256),
                               "sustain": r.randrange(256), "release": r.choice([0, r.randrange(256)])}
      if r.random() < 0.2:
         voice["reverse"] = True
      elif r.random() < 0.2:
         voice["fixed_rate"] = True
   elif kind in ("drums", "split"):
      voice = {"kind": kind, "instruments": "instruments:main"}
      if kind == "split":
         voice["keymap"] = manifest["keymaps"][0]["key"]
      return voice
   else:
      voice = {"kind": kind, "key": key, "attack": r.randrange(8), "decay": r.randrange(8), "sustain": r.randrange(16),
               "release": r.randrange(8), "even_pitch": r.random() < 0.3}
      voice["length"] = r.choice([0, 0, r.randrange(64)])
      if kind == "wave":
         voice["wave"] = r.choice(manifest["waves"])["key"]
      elif kind == "noise":
         voice["period"] = r.randrange(2)
      else:
         voice["duty"] = r.randrange(4)
      if kind == "square_sweep":
         voice["sweep"] = r.choice([0, r.randrange(128)])
   if r.random() < 0.3 and kind != "square_sweep":
      voice["pan_sweep"] = r.choice([0, 128 + r.randrange(128)])
   return voice


def random_track(both: parity.Both) -> bytes:
   """!A track's commands: notes, waits and everything that changes them.
   @param both  both sides
   @return the bytes
   """
   r = both.random
   out = [0xEB, r.randrange(VOICES), 0xEC, r.randrange(40, 128)]
   for _ in range(r.randrange(10, 60)):
      choice = r.randrange(22)
      seven = r.randrange(128)
      if choice < 7:
         out += [0x80 + r.randrange(49), r.randrange(20, 110), r.randrange(30, 128)]
         out += [r.randrange(1, 20)] if r.random() < 0.2 else []
      elif choice < 13:
         out.append(0xB1 + r.randrange(1, 30))
      elif choice == 13:
         out += [r.choice([0xEC, 0xED, 0xEE, 0xF4]), seven]
      elif choice == 14:
         out += [0xEB, r.randrange(VOICES)]
      elif choice == 15:
         out += [0xEF, r.randrange(24)]
      elif choice == 16:
         out += [0xF0, r.randrange(80), 0xF2, seven, 0xF3, r.randrange(3)]
      elif choice == 17:
         out += [0xF5, r.choice([0, 1, 2, 5, 6, 7]), r.choice([0, r.randrange(128)])]
      elif choice == 18:
         out += [0xF5, r.choice([8, 9]), r.randrange(64)]
      elif choice == 19:
         out += [0xE8, r.randrange(100)]
      elif choice == 20:
         out += r.choice([[0xE9, r.randrange(20, 128)], [0xEA, r.randrange(256)], [0xF1, r.randrange(10)]])
      else:
         out += r.choice([[0xF6], [0xF5, 3, 5, 0], [0xF5, 4, r.randrange(256), r.randrange(4), 0, 0]])
   return bytes([*out, 0xE2])


def add_songs(both: parity.Both, base: Path, manifest: dict[str, Any]) -> None:
   """!Adds a set of random voices, random songs on it, and their sound numbers.
   @param both      both sides
   @param base      the manifest's folder
   @param manifest  the manifest
   @return None
   """
   r = both.random
   manifest["instrument_sets"].append(
      {"key": "instruments:random", "voices": [random_voice(both, manifest) for _ in range(VOICES)]})
   for number in range(SONGS):
      data, tracks = b"", []
      for _ in range(r.randrange(1, 7)):
         tracks.append(len(data))
         data += random_track(both)
      file = f"songs/random_{number}.bin"
      (base / file).write_bytes(data)
      manifest["songs"].append({"key": f"song:random_{number}", "instruments": "instruments:random",
                                "priority": r.randrange(40), "reverb": r.choice([None, 0, r.randrange(128)]),
                                "data": file, "tracks": tracks})
      manifest["song_table"].append({"song": f"song:random_{number}", "player": r.choice(manifest["players"])["name"]})
   for number in range(LISTINGS):
      file = f"songs/listing_{number}.cseq"
      (base / file).write_text(audio_samples.played_song(r), encoding="utf-8")
      manifest["songs"].append({"key": f"song:listing_{number}", "instruments": r.choice(["instruments:main",
                                "instruments:random"]), "priority": r.randrange(4),
                                "reverb": r.choice([None, 0, 40, 127]), "asm": file})
      manifest["song_table"].append({"song": f"song:listing_{number}",
                                     "player": r.choice(manifest["players"])["name"]})


def with_line(result: Any) -> list[Any]:
   """!A render as the probe gives it, with its summary.
   @param result  RenderResult
   @return the values
   """
   return [*shown(result), result.lines()[0]]


def shown(result: Any, number: int | None = None) -> list[Any]:
   """!A render as the probe gives it.
   @param result  RenderResult
   @param number  the sound's number in a whole table, where Jade plays it as number 0
   @return the values
   """
   raw = result.wav_path.read_bytes()[44:]
   size = int(result.summary["output_samples_per_frame"]) * SAMPLE_BYTES
   timeline = result.timeline()
   hashes = [hashlib.md5(raw[at:at + size]).hexdigest() for at in range(0, len(raw), size)]
   states = []
   for frame in timeline.frames:
      row = []
      for sound, *rest in frame.players:
         row += [0 if sound == number else sound, *rest]
      for track, running in zip(frame.tracks, frame.running):
         row += [*track, int(running)]
      for c in frame.channels:
         if c.status & 0xC7:
            row += [c.index, c.status, c.track, c.key, c.velocity, c.priority, c.env]
      states.append(row)
   return [int(result.summary["rate"]), result.end_frame, result.status_end_frame, hashes, states]


def compare_round(both: parity.Both, base: Path, manifest: dict[str, Any], number: int) -> None:
   """!Builds the engine's program for one manifest and compares sounds.
   @param both      both sides
   @param base      the manifest's folder
   @param manifest  the engine's test manifest
   @param number    the round
   @return None
   """
   from capsule_studio.core import audio, audio_render as ar
   r = both.random
   add_songs(both, base, manifest)
   if number:
      manifest["mixer"] = {"rate": r.choice(audio.fmt().RATES), "channels": r.randrange(1, 13),
                           "master_volume": r.randrange(16), "dac_bits": 8, "output": r.choice(["stereo", "mono"])}
   path = base / "audio.json"
   path.write_text(json.dumps(manifest), encoding="utf-8")
   document = audio.open_audio(path)
   renderer = ar.Renderer(document, base.parent / "build")
   common = {"manifest": manifest, "path": str(path), "seconds": SECONDS}
   options = ar.RenderOptions(seconds=SECONDS, mono=r.random() < 0.3)

   for sound in range(len(manifest["song_table"])):
      heard = renderer.sound(sound, options, saved=True)
      both.check("audio.listen", lambda: [*shown(heard), heard.lines()[0]], op="saved", number=sound,
                 mono=options.mono, note=f"saved sound {sound}", **common)
      line = heard.lines()[0].replace(f"sound {sound} (", "").replace("None)", "the empty song)", 1)
      line = line.replace(")", "", 1).replace(", saved table", "", 1)
      both.check("audio.listen", lambda: [*shown(heard, sound), line], op="sound", number=sound, mono=options.mono,
                 note=f"sound {sound}", **common)

   def heard_clip(clip: int, values: list[int]) -> list[Any]:
      """!A clip as the probe gives it. The engine's program looks for the clip's tracks in the wrong player (its
      summary says that each clip ends on frame 2), so only the frame in which its channel ends is compared.
      @param clip    its number
      @param values  its options
      @return the values
      """
      found = shown(renderer.clip(clip, ar.ClipOptions(*values), options), clip)
      found[1] = found[2]
      return [*found, None]

   for clip in range(len(manifest["clips"])):
      values = [r.randrange(128), r.randrange(-64, 64), r.randrange(30, 90) * 256 + r.randrange(256),
                r.choice([0, r.randrange(100)]),
                r.randrange(256), r.choice([0, r.randrange(20)]), r.randrange(256), r.choice([0, r.randrange(500)])]
      both.check("audio.listen", lambda: heard_clip(clip, values), op="clip",
                 number=clip, clip=values, mono=options.mono, note=f"clip {clip}", **common)
   for _ in range(NOTES):
      voice, key, held = random_voice(both, manifest), r.randrange(24, 100), r.randrange(1, 200)
      both.check("audio.listen", lambda: with_line(renderer.note(voice, key, held, options)), op="note", voice=voice,
                 number=key, held=held, mono=options.mono, note="note", **common)
   for _ in range(MUTED):
      song, muted = f"song:random_{r.randrange(SONGS)}", sorted(r.sample(range(6), 2))
      # The fine mix of the engine only fits the usual rate.
      fine = manifest["mixer"]["rate"] == 13379
      heard = ar.RenderOptions(seconds=SECONDS, mono=options.mono, hq=fine)
      both.check("audio.listen", lambda: with_line(renderer.song(song, "music", set(muted), heard)), op="song",
                 song=song,
                 player="music", muted=muted, mono=options.mono, fine=fine, note="song", **common)
   for _ in range(PAIRS):
      first, second = (r.randrange(len(manifest["song_table"])) for _ in range(2))
      delay, frames = r.randrange(60), 150

      def pair() -> list[Any]:
         """!Two sounds as the probe gives them.
         @return the values
         """
         found = renderer.priority(first, second, delay, frames)
         return [found.lines(), found.refused, found.same_player, [list(on) for on in found.playing],
                 [[list(o) if o else None for o in row] for row in found.owners],
                 [*shown(found.render)[:1], 0, 0, *shown(found.render)[3:], None]]

      both.check("audio.listen_pair", pair, first=first, second=second, delay=delay, frames=frames, note="pair",
                 **common)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
