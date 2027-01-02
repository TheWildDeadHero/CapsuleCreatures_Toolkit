#!/usr/bin/env python3
"""!Compares ProjectTurquoise's audio manifests with the Python editor's core/audio.py and audio_song.py.

audio_parity.py tells how to run it.
"""
from __future__ import annotations

import base64
import copy
import json
import re
import shutil
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

import audio_parity as parity

## Random manifests, edits and songs per round.
CASES = 120
## Saves per round, and the edits before each.
SAVES, EDITS_PER_SAVE = 24, 8
## Layouts of the files that are saved: the engine's own, then some of Python's json module.
LAYOUTS: tuple[dict[str, Any] | None, ...] = (
   None, {"indent": 2}, {"indent": 1, "ensure_ascii": False}, {}, {"indent": 4}, {"indent": 7})
## A file error of Python, and the words ProjectTurquoise uses for it.
MISSING_FILE = re.compile(r"(?:samples/none.bin: )?\[Errno 2\] No such file or directory: '([^']*)'")
## The largest value of an envelope.
BYTE_MAX = 255
## Voice fields that name another entry.
KEYED = ("kind", "sample", "wave", "instruments", "keymap")
## Kinds of voices, and one that does not exist.
KINDS = ("none", "sample", "square_sweep", "square", "wave", "noise", "split", "drums", "bell")
## Voice fields with values, right and wrong.
FIELDS = (("key", 61), ("key", 128), ("attack", 7), ("attack", 300), ("sustain", None), ("sample", "sample:none"),
          ("reverse", True), ("compressed", True), ("compressed", "x"), ("duty", 4), ("pan_sweep", 255),
          ("kind", "wave"))


def compare(both: parity.Both) -> None:
   """!Compares checks, edits and views.
   @param both  both sides
   @return None
   """
   with tempfile.TemporaryDirectory() as folder:
      source = both.engine / "tests" / "data" / "audio"
      base = Path(folder).resolve() / "audio"
      shutil.copytree(source, base, copy_function=shutil.copyfile)
      for path in [base, *base.rglob("*")]:
         path.chmod(0o755 if path.is_dir() else 0o644)
      compare_in(both, base)


def compare_saves(both: parity.Both, base: Path, edits: Callable[[], list[Any]], guarded: Callable[..., Any],
                  call_of: Callable[..., Any]) -> None:
   """!Compares the files a few edits and a save leave, byte by byte, from manifests in several layouts.
   @param both     both sides
   @param base     the folder with the audio data
   @param edits    gives each edit once, with random arguments
   @param guarded  wraps a call so its refusals have the words of the other side
   @param call_of  gives an edit's Python call
   @return None
   """
   from capsule_studio.core import audio
   r = both.random
   text = (base / "audio.json").read_text(encoding="utf-8")
   folder = base.parent / "saved"
   for number in range(both.rounds * SAVES):
      layout = LAYOUTS[number % len(LAYOUTS)]
      # What both start from: the engine's file, or it in one of Python's own layouts.
      start = text if layout is None else json.dumps({**json.loads(text), "note": "\u00fc \x7f"}, **layout) + "\n"
      chosen = r.sample(edits(), EDITS_PER_SAVE)
      files = []

      def fresh() -> Path:
         """!Copies the data and writes the manifest.
         @return the manifest's path
         """
         shutil.rmtree(folder, ignore_errors=True)
         shutil.copytree(base, folder)
         (folder / "audio.json").write_text(start, encoding="utf-8")
         return folder / "audio.json"

      def python() -> list[Any]:
         """!Edits and saves with the Python editor.
         @return the refusals
         """
         document = audio.open_audio(fresh())
         refused = []
         for given, call in chosen:
            pending = dict(document.pending_files)
            try:
               guarded(lambda c=call, g=given: call_of(g, c)(document))()
               refused.append(None)
            except audio.DocumentError as e:
               refused.append(str(e))
               # A bug of the Python editor: a refused import over another sample leaves its data to be saved.
               document.pending_files.clear()
               document.pending_files.update(pending)
         document.save()
         files.append(contents(folder))
         return refused

      path = folder / "audio.json"
      answer = python()
      fresh()
      both.check("audio.save", lambda: answer, note=str(layout), path=str(path), edits=[given for given, _ in chosen])
      ours, theirs = files[0], contents(folder)
      if ours != theirs:
         names = sorted(name for name in {*ours, *theirs} if ours.get(name) != theirs.get(name))
         both.failures.append(f"saved files differ ({layout}): {names}\n  edits:  "
                              f"{json.dumps([[given, no] for (given, _), no in zip(chosen, answer)])}")


def contents(folder: Path) -> dict[str, bytes]:
   """!Every file of a folder.
   @param folder  the folder
   @return bytes by relative path
   """
   return {str(p.relative_to(folder)): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()}


def compare_in(both: parity.Both, base: Path) -> None:
   """!Compares with a writable copy of the engine's audio data.
   @param both  both sides
   @param base  its folder
   @return None
   """
   from capsule_studio.core import audio, audio_song
   import compare_audio
   r = both.random
   path = base / "audio.json"
   good = json.loads(path.read_text(encoding="utf-8"))
   good["samples"][1]["data"] = "samples/none.bin"
   wav, midi = base / "new.wav", base / "new.mid"

   def shown(text: str) -> str:
      """!A message with file errors in the words of ProjectTurquoise.
      @param text  the message
      @return the message
      """
      return MISSING_FILE.sub(lambda m: f"{m[1].removeprefix(str(base) + '/')}: No such file or directory", text)

   def guarded(call: Callable[[], Any]) -> Callable[[], Any]:
      """!A call whose refusals are shown().
      @param call  the call
      @return the guarded call
      """
      def run() -> Any:
         """!Runs it."""
         try:
            return call()
         except audio.DocumentError as e:
            raise audio.DocumentError(shown(str(e))) from e
      return run

   def document(manifest: dict[str, Any]) -> Any:
      """!A document over a copy of a manifest.
      @param manifest  the manifest
      @return AudioDocument
      """
      return audio.AudioDocument(copy.deepcopy(manifest), path)

   for _ in range(both.rounds * CASES * 2):
      manifest = both.damage(copy.deepcopy(good))
      if r.random() < 0.4:
         both.damage(manifest)
      # Python stops on a section that is no list, where ProjectTurquoise reports it.
      if manifest.get("schema") != audio.SCHEMA or \
         not all(isinstance(manifest[name], list) for name, _ in audio.SECTIONS):
         continue
      try:
         problems = [shown(p) for p in audio.validate(document(manifest))]
      except (AttributeError, TypeError):
         continue
      if any("Errno 21" in p for p in problems):
         continue   # a folder instead of a file: each system words it in its own way
      both.check("audio.check", lambda: problems, manifest=manifest, path=str(path))

   voices = good["voice_banks"][0]["voices"]
   sets = [s["key"] for s in good["instrument_sets"]] + ["instruments:none", "instruments:own"]
   good["instrument_sets"].append({"key": "instruments:own", "voices": voices[:5]})
   keys = [e["key"] for section, _ in audio.SECTIONS for e in good[section]] + ["song:none", "thing:a"]
   songs = [s["key"] for s in good["songs"]] + ["song:none"]
   samples = [s["key"] for s in good["samples"]]
   players = [p["name"] for p in good["players"]] + ["nobody"]

   def voice() -> dict[str, Any]:
      """!A voice, sometimes a broken one.
      @return the voice
      """
      v = copy.deepcopy(r.choice(voices))
      if r.random() < 0.3:
         both.damage(v)
      # Python stops on a key that is a list or an object, and shows a kind that is no text as it is.
      is_odd = any(isinstance(v.get(name), (list, dict)) for name in KEYED) or not isinstance(v.get("kind", ""), str)
      return {"kind": "sample"} if is_odd else v

   def edits() -> list[tuple[dict[str, Any], Callable[[Any], Any]]]:
      """!Each edit once, with random arguments: the probe's arguments and the Python call.
      @return the edits
      """
      k, s, n, v = r.choice(keys), r.choice(sets), r.choice([0, 3, 60, 127, 128]), voice()
      f, value = r.choice(FIELDS)
      name = r.choice(["new", "main", "two", "tri", "", "sample:own", "a/b"])
      at, last, song, player = r.randrange(23), r.randrange(130), r.choice([*songs, None]), r.choice(players)
      flag, title = r.random() < 0.5, r.choice(["click", "sound:x", None])
      text = r.choice(["-E -R50 -G_main -V080", "-G_none", "-q", "-G_main -X -N -P9", ""])
      header = r.choice([("priority", 9), ("priority", 256), ("reverb", None), ("instruments", "x"),
                         ("options", None), ("key", "song:a")])
      setting = r.choice([("rate", 5734), ("rate", 1), ("channels", 13), ("x", 1)])
      sample = r.choice([("pitch", 5), ("loop", 1), ("loop_start", 9999), ("length", 7), ("format", "dpcm4"),
                         ("data", "x")])
      levels = [r.randrange(16) for _ in range(r.choice([32, 32, 31]))]
      return [
         ({"op": "remove", "a": k}, lambda d: audio.remove_entry(d, k)),
         ({"op": "voice", "a": s, "number": n, "value": v}, lambda d: audio.set_voice(d, s, n, v)),
         ({"op": "voice_field", "a": s, "number": at, "b": f, "value": value},
          lambda d: audio.set_voice_field(d, s, at, f, value)),
         ({"op": "append_voice", "a": r.choice(["bank:main", s]), "value": v}, None),
         ({"op": "add_set", "a": name, "b": r.choice(["bank:main", "bank:x", None]), "number": n}, None),
         ({"op": "add_bank", "a": name}, lambda d: audio.add_bank(d, name)),
         ({"op": "offset", "a": s, "number": n}, lambda d: audio.set_window_offset(d, s, n)),
         ({"op": "add_keymap", "a": name, "number": n * 3}, lambda d: audio.add_keymap(d, name, n * 3)),
         ({"op": "keymap_range", "a": "keymap:two", "number": at, "other": last, "value": n * 3},
          lambda d: audio.set_keymap_range(d, "keymap:two", at, last, n * 3)),
         ({"op": "add_wave", "a": name, "value": levels}, lambda d: audio.add_wave(d, name, levels)),
         ({"op": "sample", "a": r.choice(samples), "b": sample[0], "value": sample[1]}, None),
         ({"op": "import_wav", "a": r.choice([name, *samples]), "b": r.choice(["pcm8", "dpcm4"]), "value": flag,
           "file": str(wav)}, None),
         ({"op": "import_midi", "a": r.choice([name, *songs]), "b": text, "value": flag, "file": str(midi),
           "name": title,
           "midi": r.random() < 0.5, "player": r.choice([player, None])}, None),
         ({"op": "song", "a": r.choice(songs), "b": header[0], "value": header[1]}, None),
         ({"op": "sound_song", "number": at, "b": song}, lambda d: audio.set_sound(d, at, song)),
         ({"op": "sound_player", "number": at, "a": player}, lambda d: audio.set_sound(d, at, player=player)),
         ({"op": "sound_name", "number": at, "b": title}, lambda d: audio.set_sound(d, at, name=title)),
         ({"op": "add_sound", "a": player, "b": song, "name": title},
          lambda d: audio.add_sound(d, song, player, title)),
         ({"op": "remove_sound", "number": at}, lambda d: audio.remove_sound(d, at)),
         ({"op": "player", "number": r.randrange(5), "b": r.choice([*players, None]),
           "value": r.choice([1, 17, 16, None]),
           "check": r.choice([True, False, None])}, None),
         ({"op": "add_player", "a": player, "number": n, "value": flag},
          lambda d: audio.add_player(d, player, n, flag)),
         ({"op": "mixer", "a": setting[0], "value": setting[1]}, lambda d: audio.set_mixer(d, *setting)),
      ]

   def python_call(given: dict[str, Any]) -> Callable[[Any], Any]:
      """!The Python call of an edit whose arguments are drawn inside its list.
      @param given  the probe's arguments
      @return the call
      """
      g = given
      return {
         "append_voice": lambda d: audio.append_voice(d, g["a"], g["value"]),
         "add_set": lambda d: audio.add_set(d, g["a"], g["b"], g["number"]),
         "sample": lambda d: audio.set_sample_field(d, g["a"], g["b"], g["value"]),
         "import_wav": lambda d: audio.import_wav(d, g["file"], g["a"], audio.WavOptions(format=g["b"]),
                                                  g["value"])["key"],
         "import_midi": lambda d: imported(d, g),
         "song": lambda d: audio.set_song_field(d, g["a"], g["b"], g["value"]),
         "player": lambda d: audio.set_player(d, g["number"], g["b"], g["value"], g["check"]),
      }[g["op"]]

   def imported(d: Any, g: dict[str, Any]) -> list[Any]:
      """!Imports a MIDI file.
      @param d  the document
      @param g  the probe's arguments
      @return the song's key and its sound number
      """
      audio.midi_options(g["b"])   # The other side reads the options before the call
      item, number = audio.add_midi_song(d, g["file"], g["a"], g["b"], None, "midi" if g["midi"] else "compiled",
                                         g["player"],
                                         g["name"], g["value"])
      return [item["key"], number]

   def edited(call: Callable[[Any], Any]) -> list[Any]:
      """!What an edit leaves.
      @param call  the edit
      @return its result, the manifest, the undo label and the unsaved files
      """
      d = document(good)
      result = call(d)
      return [result, d.data, d.undo_label(), list(d.pending_files)]

   for _ in range(both.rounds * CASES // 6):
      wav.write_bytes(compare_audio.random_wav(both))
      midi.write_bytes(compare_audio.random_midi(both))
      for given, call in edits():
         run = call or python_call(given)
         both.check("audio.edit", guarded(lambda: edited(run)), note=given["op"], manifest=good, path=str(path),
                    **given)

   def looked(d: Any, given: dict[str, Any]) -> list[Any]:
      """!What the editor reads.
      @param d      the document
      @param given  the probe's arguments
      @return the values
      """
      window = audio.window(d, given["set"], given["count"])
      like = window[0].voice or {}
      return [[[w.container, w.position, audio.voice_summary(w.voice)] for w in window],
              audio.new_voice(d, given["kind"], like),
              audio.sets_reading(d, window[0].container, max(window[0].position, 0)),
              [[b.key, b.length, [w[:2] for w in b.windows], audio.overlaps(b.windows)] for b in audio.bank_windows(d)],
              [[s.number, s.song, s.player, s.player_index, s.name, s.priority, s.start_check]
               for s in audio.sounds(d)],
              audio.track_total(d), audio.sample_levels(d, given["sample"]), audio.references(d, given["sample"]),
              audio.references(d, given["set"]), audio.envelope_of(like, given["held"])]

   for _ in range(both.rounds * CASES):
      given = {"set": r.choice(sets), "count": r.choice([1, 128, 256]), "kind": r.choice(KINDS),
               "sample": r.choice(samples),
               "held": r.randrange(1, 200)}
      manifest = copy.deepcopy(good)
      own = manifest["instrument_sets"][-1]["voices"]
      own[0] = voice()
      for name, top in (("attack", 8), ("decay", 8), ("sustain", 16), ("release", 8)):
         if own[0].get("kind") in audio.tone_kinds():
            own[0][name] = r.randrange(top)
      envelope = [own[0].get(name, 0) for name in ("attack", "decay", "sustain", "release")]
      if not all(isinstance(value, (int, float)) and 0 <= value <= BYTE_MAX for value in envelope):
         continue   # Python stops on an envelope without a number, and draws one that is no byte
      both.check("audio.look", guarded(lambda: looked(document(manifest), given)), manifest=manifest, path=str(path),
                 **given)

   def viewed(data: bytes, tracks: list[int], muted: list[int], frames: list[int]) -> list[Any]:
      """!A song's view.
      @param data    its bytes
      @param tracks  its tracks
      @param muted   silent tracks
      @param frames  frames whose ticks are looked up
      @return the values
      """
      v = audio_song.analyse(data, tracks)
      quiet, starts = audio_song.mute(data, tracks, muted)
      notes = [[n.track, n.tick, n.length, n.key, n.played, n.velocity, n.program, n.held, n.offset]
               for t in v.views for n in t.notes]
      return [v.length, v.loops, v.end_frame, v.tick_frames, notes,
              [audio_song.listing(v, i) for i in range(len(tracks))],
              [t.programs for t in v.views], [v.tick_at(f) for f in frames], base64.b64encode(quiet).decode("ascii"),
              starts]

   compare_saves(both, base, edits, guarded, lambda given, call: call or python_call(given))

   codes = [audio.song_code(document(good), s["key"]) for s in good["songs"]]
   for i in range(both.rounds * CASES):
      if i < len(codes):
         data, tracks = codes[i]
      else:
         try:
            song = audio.convert_midi(compare_audio.random_midi(both),
                                      audio.midi_options(r.choice(["", "-X", "-E -N"])))
         except audio.AudioError:
            continue
         data, tracks = bytes(song.data), song.tracks
      muted = [t for t in range(len(tracks)) if r.random() < 0.4]
      frames = sorted(r.sample(range(300), 5))
      both.check("audio.song_view", lambda: viewed(data, tracks, muted, frames),
                 data=base64.b64encode(data).decode("ascii"),
                 tracks=tracks, muted=muted, frames=frames)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
