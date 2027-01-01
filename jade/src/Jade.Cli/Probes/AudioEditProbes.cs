using Jade.Core.Audio;
using Jade.Core.Compilers.Audio;
using Jade.Core.Compilers.Audio.Midi;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The audio editor's edits and views (the editor's core/audio.py and core/audio_song.py).</summary>
internal static class AudioEditProbes
{
   private static readonly Dictionary<string, EditOperation> operations = new()
   {
      ["save"] = (d, _) => EditRun.nothing(() => d.save()),
      ["problems"] = (d, _) => new JsonArray(AudioEntries.validate(d)),
      ["remove"] = (d, a) => EditRun.nothing(() => AudioEntries.remove(d, text(a, 0))),
      ["references"] = (d, a) => new JsonArray(AudioEntries.references(d, text(a, 0))),
      ["window"] = (d, a) => new JsonArray(Instruments.window(d, text(a, 0), number(a, 1)).Select(w => new JsonArray
      {
         (long)w.index, w.container, (long)w.position, VoiceFields.summary(w.voice),
      })),
      ["readers"] = (d, a) => new JsonArray(Instruments.sets_reading(d, text(a, 0), number(a, 1))),
      ["set_voice"] = (d, a) => EditRun.nothing(
         () => Instruments.set_voice(d, text(a, 0), number(a, 1), (JsonObject)a[2]!)),
      ["set_voice_field"] = (d, a) => EditRun.nothing(
         () => Instruments.set_voice_field(d, text(a, 0), number(a, 1), text(a, 2), a[3])),
      ["new_voice"] = (d, a) => VoiceFields.create(d, text(a, 0), a[1] as JsonObject),
      ["add_set"] = (d, a) => Instruments.add_set(d, text(a, 0), a[1] as string, number(a, 2)),
      ["add_bank"] = (d, a) => Instruments.add_bank(d, text(a, 0)),
      ["append_voice"] = (d, a) => (long)Instruments.append_voice(d, text(a, 0), (JsonObject)a[1]!),
      ["set_window"] = (d, a) => EditRun.nothing(() => Instruments.set_window_offset(d, text(a, 0), number(a, 1))),
      ["bank_windows"] = (d, _) => new JsonArray(Instruments.bank_windows(d).Select(b => new JsonArray
      {
         b.key, (long)b.length, new JsonArray(b.windows.Select(w => new JsonArray { w.set, (long)w.offset })),
         new JsonArray(Instruments.overlaps(b).Select(o => new JsonArray { o.first, o.second, (long)o.shared })),
      })),
      ["add_keymap"] = (d, a) => Instruments.add_keymap(d, text(a, 0), number(a, 1)),
      ["set_keymap_range"] = (d, a) => EditRun.nothing(
         () => Instruments.set_keymap_range(d, text(a, 0), number(a, 1), number(a, 2), number(a, 3))),
      ["split_targets"] = (d, a) => new JsonArray(Instruments.split_targets(d, (JsonObject)a[0]!).Select(
         t => new JsonArray { (long)t.first, (long)t.last, (long)t.value, VoiceFields.summary(t.voice) })),
      ["add_wave"] = (d, a) => Samples.add_wave(d, text(a, 0), EditRun.integers(a[1])),
      ["import_wav"] = (d, a) => Samples.import_wav(d, path(d, a, 0), text(a, 1), wav_options((JsonObject)a[2]!),
                                                    a[3] is true),
      ["levels"] = (d, a) => EditRun.numbers(Samples.levels(d, text(a, 0), EditRun.integer(a[1]))),
      ["set_sample"] = (d, a) => EditRun.nothing(() => Samples.set_field(d, text(a, 0), text(a, 1), a[2])),
      ["import_midi"] = import_midi,
      ["set_song"] = (d, a) => EditRun.nothing(() => Songs.set_field(d, text(a, 0), text(a, 1), a[2])),
      ["sounds"] = (d, _) => new JsonArray(SoundTable.sounds(d).Select(s => new JsonArray
      {
         (long)s.number, s.song, s.player, (long)s.player_index, s.name, s.priority, s.start_check,
      })),
      ["find_sound"] = (d, a) => (long)SoundTable.find(d, text(a, 0)),
      ["set_sound_song"] = (d, a) => EditRun.nothing(() => SoundTable.set_song(d, number(a, 0), a[1] as string)),
      ["set_sound"] = (d, a) => EditRun.nothing(
         () => SoundTable.set(d, number(a, 0), a[1] as string, text(a, 2), a[3] as string)),
      ["set_sound_player"] = (d, a) => EditRun.nothing(() => SoundTable.set_player_of(d, number(a, 0), text(a, 1))),
      ["set_sound_name"] = (d, a) => EditRun.nothing(() => SoundTable.set_name(d, number(a, 0), a[1] as string)),
      ["add_sound"] = (d, a) => (long)SoundTable.add(d, a[0] as string, text(a, 1), a[2] as string),
      ["remove_sound"] = (d, a) => EditRun.nothing(() => SoundTable.remove(d, number(a, 0))),
      ["set_player"] = (d, a) => EditRun.nothing(() => SoundTable.set_player(
         d, number(a, 0), a[1] as string, EditRun.integer(a[2]), a[3] as bool?)),
      ["add_player"] = (d, a) => (long)SoundTable.add_player(d, text(a, 0), number(a, 1), a[2] is true),
      ["track_total"] = (d, _) => SoundTable.track_total(d),
      ["set_mixer"] = (d, a) => EditRun.nothing(() => SoundTable.set_mixer(d, text(a, 0), a[1])),
      ["song_view"] = (d, a) => view(SongView.of(d, text(a, 0))),
      ["mute"] = (d, a) => song(SongView.mute(Songs.code(d, text(a, 0)), EditRun.integers(a[1]))),
      ["silent"] = (_, a) => EditRun.numbers(
         SongView.silent_tracks(number(a, 0), EditRun.integers(a[1]), EditRun.integers(a[2]))),
   };

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("audio.edits", request => EditRun.run(request, operations));
      table.add("audio.envelope", request =>
      {
         (List<int> levels, int highest) = Envelopes.of(request.child("voice")!, (int)request.integer("held", 0));
         return new JsonArray { EditRun.numbers(levels), (long)highest };
      });
      table.add("audio.view", request => view(SongView.of(new AssembledSong(
         Convert.FromHexString(request.text("data")!), EditRun.integers(request.get("tracks"))))));
   }

   private static string text(JsonArray arguments, int at) => EditRun.text(arguments, at);

   private static int number(JsonArray arguments, int at) => (int)(long)arguments[at]!;

   private static string path(Document document, JsonArray arguments, int at)
   {
      return Path.Combine(document.folder, text(arguments, at));
   }

   private static WavOptions wav_options(JsonObject given)
   {
      WavOptions usual = new();
      return usual with
      {
         format = given.text("format") ?? usual.format, lookahead = (int)given.integer("lookahead", usual.lookahead),
         pad = given.get("pad", usual.pad) is true, loop_start = EditRun.integer(given.get("loop_start")),
         length = EditRun.integer(given.get("length")), key = EditRun.integer(given.get("key")),
         tune_cents = given.get("tune_cents") as double?,
      };
   }

   private static object? import_midi(Document document, JsonArray arguments)
   {
      JsonObject given = (JsonObject)arguments[1]!;
      (JsonObject entry, int? sound) = Songs.import_midi(document, path(document, arguments, 0), new MidiImport
      {
         name = given.text("name")!, options = given.text("options") ?? "", fields = given.child("fields") ?? [],
         form = given.text("form") ?? Songs.FORMS[0], player = given.text("player"), sound = given.text("sound_name"),
         replace = given.get("replace") is true,
      });
      byte[] data = AudioEntries.file_bytes(document, entry.text("midi") ?? entry.text("data")!);
      MidiSong song = Songs.convert_midi(File.ReadAllBytes(path(document, arguments, 0)),
                                         Songs.options(given.text("options") ?? "", given.child("fields")));
      return new JsonArray
      {
         entry, (long?)sound, Convert.ToHexStringLower(data), new JsonArray(MidiReport.of(song).lines()),
         MidiReport.listing(song),
      };
   }

   private static JsonObject song(AssembledSong song)
   {
      return new JsonObject { ["data"] = Convert.ToHexStringLower(song.data),
                             ["tracks"] = EditRun.numbers(song.tracks) };
   }

   private static JsonObject view(SongView view)
   {
      return new JsonObject
      {
         ["tracks"] = new JsonArray(view.tracks.Select((t, i) => new JsonObject
         {
            ["notes"] = new JsonArray(t.notes.Select(n => new JsonArray
            {
               n.tick, n.length, (long)n.key, (long)n.played, (long)n.velocity, (long)n.program, n.is_held, (long)n.at,
            })),
            ["ends"] = new JsonArray { t.end_tick, t.loop_tick, (long?)t.loop_to, t.error, t.runs_on },
            ["programs"] = EditRun.numbers(t.programs), ["listing"] = new JsonArray(view.listing(i)),
         })),
         ["tempo"] = new JsonArray(view.tempo.Select(t => new JsonArray { t.tick, (long)t.track, (long)t.tempo })),
         ["frames"] = EditRun.numbers(view.tick_frames), ["length"] = view.length, ["loops"] = view.loops,
         ["end"] = (long?)view.end_frame,
         ["places"] = EditRun.numbers(((int[])[-1, 0, 5, 77, 9999]).SelectMany(v =>
            (int[])[view.frame_of(v), view.tick_at(v)])),
      };
   }
}
