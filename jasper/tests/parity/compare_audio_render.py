#!/usr/bin/env python3
"""!Compares Jasper's previews with the Python editor's core/audio_render.py, and who gets the channels when two sounds
play with the engine's reference model (see parity.py for how to run it). compare_listening.py has the sound itself."""
from __future__ import annotations

import copy
import json
import sys
import tempfile
import zlib
from pathlib import Path

import audio_samples
import parity
from parity import Json

## Games per round.
GAMES = 3
## Previews and pairs of a game.
TRIES = 12


def digest(data: bytes) -> int:
   """!A hash of bytes, as Jasper's probes make it.
   @param data  the bytes
   @return the checksum
   """
   return zlib.crc32(data)


def described(preview: Json) -> Json:
   """!A preview of two sounds as the probe has it.
   @param preview  a PriorityPreview
   @return JSON value
   """
   return {"channels": preview.channels, "owners": preview.owners, "playing": preview.playing, "lines": preview.lines(),
           "refused": preview.refused, "same": preview.same_player}


def plain(value: Json) -> Json:
   """!A value with tuples as lists, as JSON has it.
   @param value  the value
   @return the same as JSON has it
   """
   return json.loads(json.dumps(value))


def make_game(both: parity.Both, folder: Path) -> Json:
   """!A game with random songs that use every command.
   @param both    both sides
   @param folder  where to
   @return the manifest
   """
   rng = both.random
   manifest = audio_samples.make_game(both.engine, folder, rng)
   for i in range(6):
      (folder / f"played{i}.cseq").write_text(audio_samples.played_song(rng), encoding="utf-8")
      manifest["songs"].append({"key": f"song:PLAYED{i}", "instruments": "instruments:main",
                                "priority": rng.randrange(4), "reverb": rng.choice((None, 0, 40, 127)),
                                "asm": f"played{i}.cseq"})
      manifest["song_table"].append({"song": f"song:PLAYED{i}", "player": rng.choice(manifest["players"])["name"]})
   manifest["mixer"] = {"rate": rng.choice((5734, 13379, 21024)), "channels": rng.choice((1, 3, 5, 12)),
                        "master_volume": rng.randrange(16), "dac_bits": rng.choice((6, 8, 9)),
                        "output": rng.choice(("stereo", "mono"))}
   (folder / "audio.json").write_text(json.dumps(manifest), encoding="utf-8")
   return manifest


def compare_previews(both: parity.Both, folder: Path, game: Path, manifest: Json) -> None:
   """!Compares the manifests of previews, and two sounds played by the drivers.
   @param both      both sides
   @param folder    a scratch folder
   @param game      the game
   @param manifest  its manifest
   """
   from capsule_studio.core import audio, audio_render as ar
   rng = both.random

   def preview(sounds: list[Json], wav: str | None) -> Json:
      """!A preview's manifest, its files as hashes."""
      doc = audio.open_audio(game / "audio.json")
      if wav is not None:
         audio.import_wav(doc, wav, "UNSAVED", audio.WavOptions(), True)
         with doc.edit("Edit"):
            doc.data["voice_banks"][0]["voices"][0] = audio.new_voice(doc, "sample")
      made, sets = [], []
      for s in sounds:
         if "voice" in s:
            sound, extra = ar.note_sound(doc, s["voice"], s["key"], s["held"])
            made.append(sound)
            sets.append(extra)
         elif "number" in s:
            row = audio.sounds(doc)[s["number"]]
            made.append(ar.PreviewSound(row.song, row.player))
         else:
            made.append(ar.PreviewSound(s["song"], s["player"] or ar.song_player(doc, s["song"]), set(s["muted"])))
      out = folder / "python_preview"
      data = copy.deepcopy(ar.preview_manifest(doc, made, out, sets)[0])
      for e in data["samples"] + data["songs"]:
         e["data"] = digest((out / e["data"]).read_bytes())
      labels = [f"{s.song or 'the empty song'} on {s.player}" + (f", tracks {sorted(s.muted)} muted" if s.muted else "")
                for s in made]
      return {"data": data, "labels": labels}

   def pair(first: int, second: int, delay: int, frames: int) -> Json:
      """!Two sounds by the engine's reference model."""
      try:
         return plain(described(ar.priority_preview(audio.open_audio(game / "audio.json"), first, second, delay, frames,
                                                    folder / "jasper_pair" / "preview")))
      except ar.AudioRenderError as e:
         # The model's own words follow the name of the file it was given; Jasper mixes without such a file.
         raise ar.AudioRenderError(str(e).rsplit("audio.json:\n  ", 1)[-1]) from e

   songs, count = [s["key"] for s in manifest["songs"]], len(manifest["song_table"])
   voices = [v for b in manifest["voice_banks"] for v in b["voices"]]
   wav = folder / "sound.wav"
   for _ in range(TRIES):
      wav.write_bytes(audio_samples.wav_file(rng))
      sounds = [rng.choice(({"song": rng.choice(songs), "player": rng.choice((None, "music")),
                             "muted": rng.choice(([], [0], [1, 0]))}, {"number": rng.randrange(count)}))
                for _ in range(rng.randrange(1, 4))]
      if rng.random() < 0.5:
         sounds.append({"voice": rng.choice(voices), "key": rng.randrange(128),
                        "held": rng.choice((0, 1, 60, 100, 500))})
      unsaved = str(wav) if rng.random() < 0.4 else None
      both.check("audio.preview", lambda s=sounds, w=unsaved: preview(s, w), folder=str(game),
                 sounds=sounds, wav=unsaved)
      numbers = rng.choice(([rng.choice((rng.randrange(count), rng.randrange(count - 6, count))) for _ in range(2)],
                            [9, 8]))
      delay, frames = rng.choice((0, 1, 5, 30)), rng.choice((60, 150))
      both.check("audio.pair", lambda n=numbers, d=delay, f=frames: pair(*n, d, f), folder=str(game), first=numbers[0],
                 second=numbers[1], delay=delay, frames=frames)


def compare(both: parity.Both) -> None:
   """!Compares previews and pairs.
   @param both  both sides
   """
   sys.path.insert(0, str(both.engine / "tools" / "audio"))
   with tempfile.TemporaryDirectory(prefix="jasper_audio_") as name:
      folder = Path(name)
      for i in range(both.rounds * GAMES):
         game = folder / f"game{i}"
         compare_previews(both, folder, game, make_game(both, game))


if __name__ == "__main__":
   sys.exit(parity.main(compare))
