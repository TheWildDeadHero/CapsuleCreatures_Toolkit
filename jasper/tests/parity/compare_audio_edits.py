#!/usr/bin/env python3
"""!Compares Jasper's audio edits, song views and envelopes with the Python editor's core/audio.py and
core/audio_song.py (see parity.py for how to run it)."""
from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

import audio_samples
import edit_run
import parity
from parity import Json

## Runs of edits per round.
RUNS = 25
## Edits of a run.
STEPS = 40
## Random songs and envelopes per round.
RANDOM = 200
## What Jasper says about a track that never ends.
ENDLESS = "a track repeats without waiting"
## Settings of the mixer that are tried.
MIXER = (("rate", 13379), ("rate", 21024), ("rate", 5), ("channels", 12), ("channels", 13), ("output", "mono"),
         ("output", "x"), ("dac_bits", 6), ("volume", 3), ("master_volume", 0))


def operations() -> dict[str, edit_run.Operation]:
   """!The Python editor's edits under the names of Jasper's probe.
   @return them
   """
   from capsule_studio.core import audio, audio_song

   def view(sv: audio_song.SongView) -> Json:
      """!A song's view as the probe has it."""
      return {"tracks": [{"notes": [[n.tick, n.length, n.key, n.played, n.velocity, n.program, n.held, n.offset]
                                    for n in t.notes],
                          "ends": [t.end_tick, t.loop_tick, t.loop_to, t.error, t.runs_on], "programs": t.programs,
                          "listing": audio_song.listing(sv, i)} for i, t in enumerate(sv.views)],
              "tempo": [[t.tick, t.track, t.bpm] for t in sv.tempo], "frames": sv.tick_frames, "length": sv.length,
              "loops": sv.loops, "end": sv.end_frame,
              "places": [f(v) for v in (-1, 0, 5, 77, 9999) for f in (sv.frame_of, sv.tick_at)]}

   def import_midi(doc: Json, path: str, given: Json) -> Json:
      """!An import, the bytes it keeps and its report."""
      entry, sound = audio.add_midi_song(doc, doc.base_dir / path, **given)
      song = audio.convert_midi((doc.base_dir / path).read_bytes(),
                                audio.midi_options(given.get("options", ""), given.get("fields")))
      return [entry, sound, doc.file_bytes(entry.get("midi") or entry["data"]).hex(), audio.midi_report(song).lines(),
              audio.midi().listing(song)]

   def mute(doc: Json, key: str, muted: list[int]) -> Json:
      """!A song with silent tracks."""
      data, tracks = audio_song.mute(*audio.song_code(doc, key), muted)
      return {"data": data.hex(), "tracks": tracks}

   def keeping(change: edit_run.Operation) -> edit_run.Operation:
      """!An import that keeps the unsaved files when it is refused. The Python editor leaves the refused file and
      writes it over the old one with the next save; Jasper does not.
      """
      def run(doc: Json, *arguments: Json) -> Json:
         """!The import."""
         before = dict(doc.pending_files)
         try:
            return change(doc, *arguments)
         except Exception:
            doc.pending_files.clear()
            doc.pending_files.update(before)
            raise
      return run

   return {
      "view": view, "save": lambda d: d.save(), "problems": audio.validate, "remove": audio.remove_entry,
      "references": audio.references,
      "window": lambda d, s, n: [[w.index, w.container, w.position, audio.voice_summary(w.voice)]
                                 for w in audio.window(d, s, n)],
      "readers": audio.sets_reading, "set_voice": audio.set_voice, "set_voice_field": audio.set_voice_field,
      "new_voice": audio.new_voice, "add_set": audio.add_set, "add_bank": audio.add_bank,
      "append_voice": audio.append_voice, "set_window": audio.set_window_offset,
      "bank_windows": lambda d: [[b.key, b.length, [w[:2] for w in b.windows], audio.overlaps(b.windows)]
                                 for b in audio.bank_windows(d)],
      "add_keymap": audio.add_keymap, "set_keymap_range": audio.set_keymap_range,
      "split_targets": lambda d, v: [[a, b, n, audio.voice_summary(t)] for a, b, n, t in audio.split_targets(d, v)],
      "add_wave": audio.add_wave,
      "import_wav": keeping(
         lambda d, p, n, o, r: audio.import_wav(d, d.base_dir / p, n, audio.WavOptions(**o), r)),
      "levels": audio.sample_levels, "set_sample": audio.set_sample_field, "import_midi": keeping(import_midi),
      "set_song": audio.set_song_field,
      "sounds": lambda d: [[s.number, s.song, s.player, s.player_index, s.name, s.priority, s.start_check]
                           for s in audio.sounds(d)],
      "find_sound": audio.find_sound, "set_sound_song": lambda d, n, s: audio.set_sound(d, n, song=s),
      "set_sound_player": lambda d, n, p: audio.set_sound(d, n, player=p),
      "set_sound_name": lambda d, n, name: audio.set_sound(d, n, name=name), "add_sound": audio.add_sound,
      "set_sound": audio.set_sound, "remove_sound": audio.remove_sound, "set_player": audio.set_player,
           "add_player": audio.add_player,
      "track_total": audio.track_total, "set_mixer": audio.set_mixer,
      "song_view": lambda d, k: view(audio_song.song_view(d, k)), "mute": mute,
      "silent": lambda _d, n, s, m: sorted(audio_song.solo_mutes(n, set(s), set(m)))}


def random_step(both: parity.Both, manifest: Json) -> list[Json]:
   """!An edit with values that are often right.
   @param both      both sides
   @param manifest  the manifest at the start
   @return (operation, arguments...)
   """
   rng = both.random
   made = ("NEW", "TUNE", "SHORT", "MADE", "", "a/b")

   def key(section: str, kind: str) -> str:
      """!A key of a section, or one that may not be there."""
      known = [e["key"] for e in manifest[section]]
      return rng.choice(known) if rng.random() < 0.85 else f"{kind}:{rng.choice(made)}"

   def voice() -> Json:
      """!A voice of the manifest, sometimes a damaged one."""
      found = dict(rng.choice(rng.choice(manifest["voice_banks"])["voices"]))
      if rng.random() < 0.3:
         found[rng.choice(list(found))] = rng.choice((0, 7, 15, 300, None, "x", "sample:SHORT"))
      return found

   name = rng.choice(made)
   sets, song, sample = key("instrument_sets", "instruments"), key("songs", "song"), key("samples", "sample")
   player = rng.choice([p["name"] for p in manifest["players"]] + ["nobody"])
   any_key = rng.choice((sets, song, sample, key("waves", "wave"), key("keymaps", "keymap"), key("clips", "clip"),
                         key("voice_banks", "bank"), "thing:X", "x"))
   wav: Json = {"format": rng.choice(("pcm8", "dpcm4", "pcm8", "mp3"))}
   for field, values in (("lookahead", (1, 2)), ("pad", (True, False)), ("loop_start", (0, 9)), ("length", (5, 80)),
                         ("key", (60, 72)), ("tune_cents", (12.5, -30.0))):
      if rng.random() < 0.2:
         wav[field] = rng.choice(values)
   midi: Json = {"name": name, "options": rng.choice(("", "-E", f"-G{sets.split(':')[1]} -P3", "-Q")),
                 "fields": {"instruments": sets}, "form": rng.choice(("midi", "compiled", "x")),
                 "player": rng.choice((None, player)), "sound_name": rng.choice((None, "HIT", "sound:B")),
                 "replace": rng.random() < 0.5}
   number = rng.choice((-1, 0, 1, 2, 3, 9, len(manifest["song_table"]) - 1, 500))
   return rng.choice((
      ["save"], ["problems"], ["remove", any_key], ["references", any_key], ["window", sets, rng.choice((3, 128, 256))],
      ["readers", rng.choice((sets, key("voice_banks", "bank"))), rng.randrange(200)],
      ["set_voice", sets, rng.choice((0, 1, 5, 127, 128, 60)), voice()],
      ["set_voice_field", sets, rng.randrange(12), rng.choice(("key", "attack", "sample", "duty", "sustain")),
       rng.choice((None, 0, 5, 200, "sample:SHORT"))],
      ["new_voice", rng.choice(("none", "sample", "square_sweep", "square", "wave", "noise", "split", "drums", "x")),
       rng.choice((None, voice()))],
      ["add_set", name, rng.choice((None, key("voice_banks", "bank"))), rng.choice((0, 3, 70000))], ["add_bank", name],
      ["append_voice", rng.choice((sets, key("voice_banks", "bank"))), voice()],
      ["set_window", sets, rng.choice((0, 5, -1, 70000))], ["bank_windows"], ["add_keymap", name,
                                                                              rng.choice((0, 9, 300))],
      ["set_keymap_range", key("keymaps", "keymap"), rng.choice((0, 5, 60)), rng.choice((4, 60, 127, 128)),
       rng.choice((0, 3, 256))],
      ["split_targets", {"kind": "split", "instruments": sets, "keymap": key("keymaps", "keymap")}],
      ["add_wave", name, [rng.randrange(16) for _ in range(rng.choice((32, 32, 31)))] + rng.choice(([], [16]))],
      ["import_wav", f"{rng.randrange(8)}.wav", name, wav, rng.random() < 0.5],
      ["levels", sample, rng.choice((None, 10, 5000))],
      ["set_sample", sample, rng.choice(("pitch", "loop", "loop_start", "length", "format", "data")),
       rng.choice((True, False, 0, 5, 9000, "dpcm4"))],
      ["import_midi", f"{rng.randrange(8)}.mid", midi],
      ["set_song", song, rng.choice(("instruments", "priority", "reverb", "options", "data")),
       rng.choice((None, 5, 300, sets, "-E"))],
      ["sounds"], ["find_sound", rng.choice(("0", "007", "999", "sound:TUNE", song, "x", ""))],
      ["set_sound_song", number, rng.choice((None, song))], ["set_sound_player", number, player],
      ["set_sound", number, rng.choice((None, song)), player, rng.choice((None, "HIT", "sound:X"))],
      ["set_sound_name", number, rng.choice((None, "", "HIT", "sound:X"))],
      ["add_sound", rng.choice((None, song)), player, rng.choice((None, "", "HIT"))], ["remove_sound", number],
      ["set_player", rng.choice((0, 1, 9)), rng.choice((None, player, "other")), rng.choice((None, 3, 17)),
       rng.choice((None, True))],
      ["add_player", rng.choice((player, "extra")), rng.choice((1, 4, 30)), True], ["track_total"],
      ["set_mixer", *rng.choice(MIXER)], ["song_view", song], ["mute", song, [0, rng.randrange(6)]],
      ["silent", 5, rng.choice(([], [1], [2, 9])), rng.choice(([], [2]))]))


def compare(both: parity.Both) -> None:
   """!Compares edits, views and envelopes.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.engine / "tools" / "audio"))
   from capsule_studio.core import audio, audio_song
   ours = operations()
   rng = both.random
   with tempfile.TemporaryDirectory(prefix="jasper_audio_") as name:
      game = Path(name) / "game"
      manifest = audio_samples.make_game(both.engine, game, rng)
      for i in range(8):
         (game / f"{i}.wav").write_bytes(audio_samples.wav_file(rng))
         (game / f"{i}.mid").write_bytes(audio_samples.midi_file(rng))
      for _ in range(both.rounds * RUNS):
         steps = [random_step(both, manifest) for _ in range(STEPS)] + [["save"]]
         edit_run.check(both, "audio.edits", game, "audio.json", "capsule.audio/1", steps, ours, audio.open_audio)
   for _ in range(both.rounds * RANDOM):
      voice = {"kind": rng.choice(("sample", "square", "noise"))}
      high = 255 if voice["kind"] == "sample" else 7
      for field in ("attack", "decay", "sustain", "release"):
         voice[field] = rng.choice((0, high, rng.randrange(high + 1), rng.randrange(high + 1)))
      held = rng.choice((0, 1, 5, 60, 200))
      both.check("audio.envelope", lambda v=voice, h=held: audio.envelope_of(v, h), voice=voice, held=held)
      data = bytes(rng.choice((rng.randrange(0xB2, 0xE2), rng.randrange(0x80, 0xB0), rng.randrange(0x80), 0xE9, 60,
                               0xEB,
                               0xEA, 0xF6, 0xE3, 0xE6, 0, 5)) for _ in range(40)) + b"\xb3\xe2"
      tracks = [0, rng.randrange(40)]

      # The Python editor follows a track that repeats without waiting until the memory is full; Jasper refuses it.
      if ENDLESS in json.dumps(both.probe.ask("audio.view", {"data": data.hex(), "tracks": tracks})):
         continue

      both.check("audio.view", lambda d=data, t=tracks: ours["view"](audio_song.analyse(d, t)), data=data.hex(),
                 tracks=tracks)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
