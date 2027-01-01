#!/usr/bin/env python3
"""!Runs random `audio` commands with the Python editor and the native program on copies of the engine's test
manifest, of the editor tests' small game and of games' audio, wrong values and damaged files included, and compares
what they print, their exit status and the files they leave. With --renders it also renders songs, sounds, clips and
pairs of sounds with both and compares every file of the renders (the Python editor builds the engine's renderer for
that).

   python3 compare_audio_commands.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--series N] [--length N]
      [--renders N]
"""
from __future__ import annotations

import argparse
import json
import os
import random
import re
import shutil
import sys
import tempfile
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from command_runs import CommandRuns

## Seed of the commands: a difference can be run again.
SEED = 7
## The manifest in every folder.
MANIFEST = "audio/audio.json"
## Voice kinds, with one that is none.
VOICE_KINDS = ["none", "sample", "square_sweep", "square", "wave", "noise", "split", "drums", "horn"]
## Fields of voices, with one that is none.
VOICE_FIELDS = [
   "sample", "key", "attack", "decay", "sustain", "release", "duty", "sweep", "length", "period", "wave", "instruments",
   "keymap", "pan_sweep", "fixed_rate", "reverse", "even_pitch", "color"
]
## Files that are taken in.
WAVES = ["sine.wav", "loop.wav", "noise.wav", "bytes.wav", "cut.wav", "none.wav"]
## MIDI files that are taken in.
MIDIS = ["one.mid", "loop.mid", "cut.mid", "none.mid"]
## Actions that print, with what follows them.
SHOWING = ["check", "info", "songs", "sets", "banks", "keymaps", "waves", "samples", "sounds", "players"]


class Names:
   """!What a manifest has now, to name it in a command."""

   def __init__(self, folder: Path, rng: random.Random) -> None:
      """!Reads the manifest.
      @param folder  the folder
      @param rng     random numbers
      """
      self.rng = rng
      try:
         self.data: dict[str, Any] = json.loads((folder / MANIFEST).read_text(encoding="utf-8"))
      except ValueError:
         self.data = {}

   def key(self, section: str, prefix: str) -> str:
      """!A key of a section; sometimes one that does not exist.
      @param section  the manifest's list
      @param prefix   what its keys begin with
      @return the key
      """
      entries = self.data.get(section)
      keys = [e["key"] for e in entries
              if isinstance(e, dict) and isinstance(e.get("key"), str)] if isinstance(entries, list) else []
      if not keys or self.rng.random() < 0.06:
         return self.rng.choice([f"{prefix}:nothing", "nothing", "horn:x", f"{prefix}:"])
      return self.rng.choice(keys)

   def player(self) -> str:
      """!A player's name.
      @return the name
      """
      names = [str(p.get("name")) for p in self.data.get("players", []) if isinstance(p, dict)]
      return self.rng.choice([*names, *names, *names, "nobody"])

   def number(self, last: int) -> str:
      """!A number, mostly in a range.
      @param last  the highest one that is allowed
      @return the number
      """
      return str(self.rng.choice([0, last, last + 1, -1, *[self.rng.randrange(last + 1) for _ in range(8)]]))

   def new(self, prefix: str) -> str:
      """!A name for something new.
      @param prefix  what its key begins with
      @return the name
      """
      name = self.rng.choice(["a", "b", "new/one", "Ä", "n" + str(self.rng.randrange(1000))])
      return self.rng.choice([name, f"{prefix}:{name}", f"{prefix}:{name}", f"{prefix}:"] if self.rng.random() <
                             0.3 else [name])


def voice_fields(names: Names) -> list[str]:
   """!Fields of a voice with values.
   @param names  what there is
   @return FIELD=VALUE words
   """
   rng, out = names.rng, []
   for _ in range(rng.randrange(1, 4)):
      field = rng.choice(VOICE_FIELDS)
      value = {
         "sample": lambda: names.key("samples", "sample"),
         "wave": lambda: names.key("waves", "wave"),
         "instruments": lambda: names.key("instrument_sets", "instruments"),
         "keymap": lambda: names.key("keymaps", "keymap"),
         "fixed_rate": lambda: rng.choice(["true", "false", "1"]),
         "reverse": lambda: rng.choice(["true", "false"]),
         "even_pitch": lambda: rng.choice(["true", "false"]),
         "duty": lambda: names.number(3),
         "period": lambda: names.number(1),
         "sustain": lambda: names.number(15),
         "attack": lambda: names.number(7),
         "decay": lambda: names.number(7),
         "release": lambda: names.number(7),
         "length": lambda: names.number(63)
      }.get(field, lambda: names.number(127))()
      out.append(f"{field}={rng.choice([value] * 12 + ['-', 'null', '1.5', '[]', 'x y'])}")
   return out if rng.random() > 0.02 else [*out, "field"]


def changing(names: Names) -> list[str]:
   """!A command that changes the manifest.
   @param names  what there is
   @return its words after the manifest
   """
   rng = names.rng
   own_set, song = names.key("instrument_sets", "instruments"), names.key("songs", "song")
   choice = rng.randrange(24)
   if choice == 0:
      return [
         "mixer-set",
         *rng.choice([["rate", rng.choice(["13379", "21024", "9", "fast"])], ["channels", names.number(12)],
                      ["master_volume", names.number(15)], ["dac_bits", rng.choice(["6", "9", "12"])],
                      ["output", rng.choice(["mono", "stereo", "left"])], ["color", "1"]])
      ]
   if choice in (1, 2):
      field = rng.choice(["priority", "reverb", "instruments", "options", "tracks"])
      value = {"priority": names.number(255), "reverb": rng.choice(["none", names.number(127)]), "instruments": own_set,
               "options": rng.choice(["-", "-E -V090", "-R", "-G_" + own_set.split(":")[-1]])}.get(field, "0")
      return ["song-set", song, field, value]
   if choice == 3:
      return [
         "set-add",
         names.new("instruments"),
         *rng.choice([[], ["--bank", names.key("voice_banks", "bank"), "--offset",
                           names.number(40)]])
      ]
   if choice == 4:
      return ["set-offset", own_set, names.number(60)]
   if choice == 5:
      return ["bank-add", names.new("bank")]
   if choice in (6, 7, 8, 9):
      words = voice_fields(names)
      if rng.random() < 0.5:
         words.insert(0, f"kind={rng.choice(VOICE_KINDS)}")
      return ["voice-set", own_set, rng.choice([names.number(40), names.number(127)]), *words]
   if choice in (10, 11):
      return ["voice-add", rng.choice([own_set, names.key("voice_banks", "bank")]), rng.choice(VOICE_KINDS),
              *(voice_fields(names) if rng.random() < 0.4 else [])]
   if choice == 12:
      return ["keymap-add", names.new("keymap"), *rng.choice([[], ["--value", names.number(255)]])]
   if choice == 13:
      return [
         "keymap-set",
         names.key("keymaps", "keymap"),
         rng.choice(["c4", "cs2", "h9", "10"]),
         rng.choice(["c5", "127", "128", "e4"]),
         names.number(255)
      ]
   if choice == 14:
      return [
         "wave-add",
         names.new("wave"),
         rng.choice(["0123456789abcdefFEDCBA9876543210", "0123", "0123456789abcdefFEDCBA987654321x"])
      ]
   if choice in (15, 16):
      options = [["--dpcm"], ["--dpcm", "--lookahead", names.number(3)], ["--no-pad", "--dpcm"],
                 ["--loop-start", names.number(200)], ["--length", names.number(500)],
                 ["--key", rng.choice(["c5", "72", "z"])], ["--tune", rng.choice(["12.5", "-30", "x"])], ["--replace"],
                 ["--replace"]]
      name = rng.choice([names.new("sample"), names.key("samples", "sample")])
      return ["sample-import", rng.choice(WAVES[:4] if rng.random() < 0.8 else WAVES), name,
              *[word for option in rng.sample(options, rng.randrange(3)) for word in option]]
   if choice == 17:
      field = rng.choice(["pitch", "loop", "loop_start", "length", "format", "data"])
      value = {
         "loop": rng.choice(["true", "false"]),
         "format": rng.choice(["pcm8", "dpcm4", "ogg"])
      }.get(field, names.number(600))
      return ["sample-set", names.key("samples", "sample"), field, value]
   if choice in (18, 19):
      options = [["--instruments", own_set], ["--priority", names.number(255)],
                 ["--reverb", rng.choice(["none", names.number(127), "x"])], ["--volume", names.number(127)],
                 ["--form", rng.choice(["midi", "compiled"])], ["--player", names.player()],
                 ["--player", names.player(), "--sound-name",
                  rng.choice(["TUNE", "sound:TUNE", ""])], ["--replace"], ["--listing"], ["--report-only"],
                 [f"--options=-G{own_set.split(':')[-1]} -V090"], ["--options=-X -E"], ["--options=-Q"]]
      name = rng.choice([names.new("song"), song])
      return ["midi-import", rng.choice(MIDIS[:2] if rng.random() < 0.8 else MIDIS), name, "--instruments", own_set,
              *[word for option in rng.sample(options, rng.randrange(4)) for word in option]]
   last = len(names.data.get("song_table", []) or []) - 1
   if choice == 20:
      changes = [["--song", rng.choice([song, song.split(":")[-1], "none"])], ["--player", names.player()],
                 ["--name", rng.choice(["A", "sound:B", "-"])]]
      return [
         "sound-set",
         names.number(max(last, 0)), *[word for change in rng.sample(changes, rng.randrange(3)) for word in change]
      ]
   if choice == 21:
      return rng.choice(
         [["sound-add", rng.choice([song, "none"]),
           names.player(), *rng.choice([[], ["--name", "NEW"]])],
          ["sound-remove", rng.choice([str(last), names.number(9)])]])
   if choice == 22:
      changes = [["--name", rng.choice(["one", names.player()])], ["--tracks", names.number(16)],
                 ["--start-check", rng.choice(["yes", "off", "true"])]]
      return rng.choice([[
         "player-set",
         names.number(3), *[word for change in rng.sample(changes, rng.randrange(3)) for word in change]
      ], ["player-add",
          rng.choice(["two", names.player()]),
          names.number(16), *rng.choice([[], ["--start-check"]])]])
   section, prefix = rng.choice([("samples", "sample"), ("waves", "wave"), ("keymaps", "keymap"),
                                 ("voice_banks", "bank"), ("instrument_sets", "instruments"), ("songs", "song"),
                                 ("clips", "clip")])
   return ["remove", names.key(section, prefix)]


def showing(names: Names) -> list[str]:
   """!A command that only prints, or writes another file.
   @param names  what there is
   @return its words after the manifest
   """
   rng = names.rng
   own_set, song = names.key("instrument_sets", "instruments"), names.key("songs", "song")
   index = rng.choice([names.number(40), names.number(127)])
   return rng.choice(
      [[rng.choice(SHOWING)], [rng.choice(SHOWING)],
       [
          "song", song,
          *rng.choice([[], ["--commands"], ["--track", names.number(4)], ["--notes"],
                       ["--notes", "--limit", names.number(5)], ["--tempo"], ["--tempo", "--notes", "--limit", "0"]])
       ], ["song", song, "--notes", "--limit", "0", "--tempo"],
       ["export-song", song, rng.choice(["out.cseq", "out.seq", "missing/out.cseq"])],
       ["set", own_set, *rng.choice([[], ["--count", names.number(200)], ["--all", "--count", "50"]])],
       ["voice", own_set, index], ["envelope", own_set, index, *rng.choice([[], ["--held", names.number(300)]])],
       ["split", own_set, index], ["drums", own_set],
       [
          "sample",
          names.key("samples", "sample"),
          *rng.choice([[], ["--levels", names.number(3000)], ["--png", "wave.png", "--width",
                                                              names.number(700)]])
       ]])


def commands(rng: random.Random, folder: Path) -> list[str]:
   """!A random command.
   @param rng     random numbers
   @param folder  where it will run
   @return the command line
   """
   names = Names(folder, rng)
   return ["audio", MANIFEST, *(changing(names) if rng.random() < 0.6 else showing(names))]


def renders(rng: random.Random, folder: Path) -> list[str]:
   """!A random render.
   @param rng     random numbers
   @param folder  where it will run
   @return the command line
   """
   names = Names(folder, rng)
   sounds, clips = len(names.data.get("song_table", [])), len(names.data.get("clips", []))
   options = [["--mono"], ["--hq"], ["--no-state"], ["--tail", names.number(90)], ["--state"], ["--out", "copy"]]
   length = ["--seconds", str(rng.randrange(1, 4))]
   some = [word for option in rng.sample(options, rng.randrange(3)) for word in option]
   song = [
      "render", "--song",
      names.key("songs", "song"),
      *rng.choice([[], ["--mute", "0"], ["--solo", "0,2-3"], ["--player", names.player()]])
   ]
   sound = ["render", "--sound", names.number(max(sounds - 1, 0)), *rng.choice([[], ["--saved"]])]
   clip = [
      "render", "--clip",
      names.number(max(clips - 1, 0)), "--clip-volume",
      names.number(127), "--clip-pan",
      names.number(63), "--clip-hold",
      names.number(100), "--clip-chorus",
      rng.choice(["0", "30"]), "--clip-release",
      names.number(255)
   ]
   pair = [
      "priority",
      str(rng.randrange(max(sounds, 1))),
      str(rng.randrange(max(sounds, 1))), "--delay",
      names.number(60), "--frames",
      str(rng.randrange(20, 150)), *rng.choice([[], ["--every", "10"]]), "--wav", "pair.wav",
      *rng.choice([[], [], ["--model"]])
   ]
   line = rng.choice([song, song, sound, clip if clips else song, pair, pair, ["table"]])
   if line[0] == "render":
      line = [*line, *length, *some]
   return ["audio", MANIFEST, *line]


class RenderRuns(CommandRuns):
   """!Runs that also compare the folder renders are written to."""

   ## Where both programs write renders.
   cache: Path = Path()
   ## Whether the command renders a clip.
   is_clip = False
   ## When the command started.
   start = 0.0

   def __init__(self, engine: Path, toolkit: Path, native: str) -> None:
      """!See CommandRuns.
      @param engine   the engine's checkout
      @param toolkit  the Python editor's checkout
      @param native   the native program
      """
      super().__init__(engine, toolkit, native)
      self.clips: set[tuple] = set()   # what clips' renders sound like

   def python(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!See CommandRuns.python(). Lines about the compiler are left out.
      @param folder  where
      @param words   the command line
      @return the exit status and what it printed
      """
      self.is_clip, self.start = "--clip" in words, time.time() - 1
      os.environ["CAPSULE_STUDIO_AUDIO_CACHE"] = str(self.cache / "python")
      status, text = super().python(folder, words)
      return status, self.kept(folder, text, "python")

   def native(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!See CommandRuns.native().
      @param folder  where
      @param words   the command line
      @return the exit status and what it printed
      """
      os.environ["CAPSULE_STUDIO_AUDIO_CACHE"] = str(self.cache / "native")
      status, text = super().native(folder, words)
      return status, self.kept(folder, text, "native")

   def kept(self, folder: Path, text: str, name: str) -> str:
      """!Copies the renders into the program's folder, where they are compared, and names the cache folder the same.
      @param folder  where it ran
      @param text    what it printed
      @param name    the program's cache folder
      @return the text
      """
      made = self.cache / name / "renders"
      if "(run in the reference model)" in text:   # the Python editor's model writes no render
         shutil.rmtree(made, ignore_errors=True)
      if made.exists():
         shutil.copytree(made, folder / "renders", dirs_exist_ok=True)
         shutil.rmtree(made)
      lines = text.replace(str(self.cache / name), "{cache}").splitlines(keepends=True)
      # the engine's renderer tells a wrong end of clips
      lines = [
         re.sub(r"(, saved table: \d+ frames, ).* \d+ Hz", r"\1", line) if line.startswith("clip ") else line
         for line in lines
      ]
      return "".join(line for line in lines if not line.startswith("[configure]"))

   def content(self, path: Path) -> Any:
      """!See CommandRuns.content(). The engine tells no right end of a clip.
      @param path  the file
      @return its content
      """
      data = super().content(path)
      if path.name == "summary.json":
         told = json.loads(data)
         sounds = (told.get("frames"), told.get("l3"), told.get("l4"))
         if self.is_clip and path.stat().st_mtime >= self.start:
            self.clips.add(sounds)   # it stays in the folder, and is compared after later commands too
         if sounds in self.clips:    # the engine reads the end from a slot that is not the clip's
            return json.dumps(told | {"end_frame": 0}).encode()
      return data


def small_game(engine: Path) -> Callable[[Path], None]:
   """!Fills a folder with the editor tests' small game.
   @param engine  the checkout (not used)
   @return the function that fills it
   """
   import audio_fixture   # pylint: disable=import-outside-toplevel
   del engine

   def prepare(folder: Path) -> None:
      """!Fills it.
      @param folder  the folder
      @return nothing
      """
      audio_fixture.make_game(folder.parent, folder.name)
      add_sources(folder)
   return prepare


def copied(source: Path) -> Callable[[Path], None]:
   """!Fills a folder with a copy of a game's audio folder.
   @param source  the folder with audio.json
   @return the function that fills it
   """
   def prepare(folder: Path) -> None:
      """!Fills it.
      @param folder  the folder
      @return nothing
      """
      shutil.copytree(source, folder / "audio")
      add_sources(folder)
   return prepare


def damaged(prepare: Callable[[Path], None], rng: random.Random) -> Callable[[Path], None]:
   """!Fills a folder and spoils its manifest and a data file.
   @param prepare  fills it
   @param rng      random numbers
   @return the function that does both
   """
   def spoil(folder: Path) -> None:
      """!Fills and spoils it.
      @param folder  the folder
      @return nothing
      """
      prepare(folder)
      path = folder / MANIFEST
      data = json.loads(path.read_text(encoding="utf-8"))
      for _ in range(rng.randrange(1, 4)):
         section = rng.choice(
            ["samples", "songs", "waves", "keymaps", "instrument_sets", "song_table", "players", "clips"])
         entries = data.get(section)
         if entries:
            entry = rng.choice(entries)
            field = rng.choice(list(entry))
            if field != "key" and rng.random() < 0.5:
               entry[field] = rng.choice([-1, 70000, "x"])
            elif field not in ("key", "name"):
               entry.pop(field)
      path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
      files = [p for p in sorted((folder / "audio").rglob("*")) if p.is_file() and p.name != "audio.json"]
      if files and rng.random() < 0.7:
         file = rng.choice(files)
         file.write_bytes(file.read_bytes()[:rng.randrange(40)])
   return spoil


def add_sources(folder: Path) -> None:
   """!Writes the WAV and MIDI files the commands take in.
   @param folder  where
   @return nothing
   """
   import audio_fixture   # pylint: disable=import-outside-toplevel
   (folder / "sine.wav").write_bytes(audio_fixture.wav_bytes())
   (folder / "loop.wav").write_bytes(audio_fixture.wav_bytes("saw", 8000, 512, (100, 400), 64))
   (folder / "noise.wav").write_bytes(audio_fixture.wav_bytes("noise", 22050, 333))
   (folder / "bytes.wav").write_bytes(audio_fixture.wav_bytes("square", 11025, 200, bits=8))
   (folder / "cut.wav").write_bytes(audio_fixture.wav_bytes()[:300])
   midi = audio_fixture.midi_bytes()
   (folder / "one.mid").write_bytes(midi)
   (folder / "loop.mid").write_bytes(audio_fixture.midi_bytes(loop=True, programs=[1, 3]))
   (folder / "cut.mid").write_bytes(midi[:60])


def main() -> int:
   """!Command line.
   @return exit status
   """
   ap = argparse.ArgumentParser()
   ap.add_argument("--engine", type=Path, required=True)
   ap.add_argument("--toolkit", type=Path, required=True)
   ap.add_argument("--native", required=True)
   ap.add_argument("--series", type=int, default=6, help="series of commands on each game")
   ap.add_argument("--length", type=int, default=60, help="commands of a series")
   ap.add_argument("--renders", type=int, default=0, help="renders on each game")
   ap.add_argument("--seed", type=int, default=SEED)
   args = ap.parse_args()
   rng = random.Random(args.seed)
   sys.path.insert(0, str(args.toolkit / "editor" / "tests"))
   runs = RenderRuns(args.engine, args.toolkit, args.native) if args.renders else CommandRuns(
      args.engine, args.toolkit, args.native)
   games = [small_game(args.engine), copied(args.engine / "tests" / "data" / "audio")]
   with tempfile.TemporaryDirectory(prefix="audio_") as cache:
      if isinstance(runs, RenderRuns):
         runs.cache = Path(cache)
         for number, prepare in enumerate(games):
            # each game has its own build
            runs.cache = Path(cache) / str(number)
            runs.series(prepare, renders, rng, args.renders)
         return runs.report()
      for prepare in games:
         for number in range(args.series):
            runs.series(damaged(prepare, rng) if number % 3 == 2 else prepare, commands, rng, args.length)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
