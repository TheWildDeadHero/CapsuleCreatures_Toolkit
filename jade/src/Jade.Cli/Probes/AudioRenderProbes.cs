using System.Security.Cryptography;
using Jade.Core.Audio;
using Jade.Core.Audio.Playback;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>Previews (the editor's core/audio_render.py).</summary>
internal static class AudioRenderProbes
{
   private const string SCHEMA = "capsule.audio/1";

   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("audio.preview", preview);
      table.add("audio.pair", request =>
      {
         (int first, int second) numbers = (number(request, "first"), number(request, "second"));
         SoundPair pair = Listening.pair(SoundPair.preview_of(open(request), numbers.first, numbers.second), numbers,
                                         number(request, "delay"), number(request, "frames"));
         return new JsonObject
         {
            ["channels"] = EditRun.numbers(pair.channels), ["owners"] = ListeningProbes.owners(pair),
            ["playing"] = ListeningProbes.playing(pair), ["lines"] = new JsonArray(pair.lines()),
            ["refused"] = pair.is_refused, ["same"] = pair.is_one_player,
         };
      });
   }

   private static string manifest(JsonObject request) => Path.Combine(request.text("folder")!, "audio.json");

   private static Document open(JsonObject request) => Document.open_keeping_layout(manifest(request), SCHEMA);

   private static int number(JsonObject request, string name) => (int)request.integer(name, 0);

   private static object? preview(JsonObject request)
   {
      Document document = open(request);

      if (request.text("wav") is string wav)
      {
         Samples.import_wav(document, wav, "UNSAVED", new WavOptions(), true);
         AudioEntries.edit(document, "Edit", data =>
            ((JsonObject)data.array("voice_banks")![0]!).array("voices")![0] =
               VoiceFields.create(document, "sample"));
      }

      List<PreviewSound> sounds = [];
      List<JsonObject> sets = [];

      foreach (JsonObject wanted in request.array("sounds")!.objects())
      {
         if (wanted.child("voice") is JsonObject voice)
         {
            (PreviewSound sound, JsonObject set) = PreviewSound.of_note(document, voice, number(wanted, "key"),
                                                                        number(wanted, "held"));
            sounds.Add(sound);
            sets.Add(set);
         }
         else if (wanted.get("number") is long sound)
         {
            sounds.Add(PreviewSound.of_sound(document, (int)sound));
         }
         else
         {
            sounds.Add(PreviewSound.of_song(document, wanted.text("song")!, wanted.text("player"),
                                            EditRun.integers(wanted.get("muted"))));
         }
      }

      PreviewManifest made = PreviewManifest.of(document, sounds, [.. sets]);
      JsonObject data = JsonValues.copy_object(made.data);

      foreach (JsonObject entry in data.array("samples")!.objects().Concat(data.array("songs")!.objects()))
      {
         entry["data"] = digest(made.files.GetValueOrDefault(entry.text("data")!) ??
                                File.ReadAllBytes(entry.text("data")!));
      }

      return new JsonObject
      {
         ["data"] = data, ["labels"] = new JsonArray(sounds.Select(s => s.label)),
      };
   }

   private static string digest(ReadOnlySpan<byte> bytes) => Convert.ToHexStringLower(SHA256.HashData(bytes));
}
