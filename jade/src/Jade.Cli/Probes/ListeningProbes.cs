using System.Runtime.InteropServices;
using System.Security.Cryptography;
using Jade.Core.Audio;
using Jade.Core.Audio.Playback;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>
/// Sounds as they are heard (the engine's apps/audio_render, which the Python editor builds and runs).
/// </summary>
internal static class ListeningProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("audio.listen", listen);
      table.add("audio.listen_pair", request =>
      {
         (int first, int second) numbers = (number(request, "first"), number(request, "second"));
         SoundPair pair = Listening.pair(SoundPair.preview_of(document_of(request), numbers.first, numbers.second),
                                         numbers, number(request, "delay"), number(request, "frames"));
         return new JsonArray(
         [
            new JsonArray(pair.lines()), pair.is_refused, pair.is_one_player, playing(pair), owners(pair),
            shown(pair.render, null),
         ]);
      });
   }

   /// <summary>Whether each of two sounds plays, for each frame.</summary>
   internal static JsonArray playing(SoundPair pair)
   {
      return new JsonArray(pair.playing.Select(on => (object?)new JsonArray([on.first, on.second])));
   }

   /// <summary>The sound and track that have each channel, for each frame.</summary>
   internal static JsonArray owners(SoundPair pair)
   {
      return new JsonArray(pair.playing.Select((_, frame) => (object?)new JsonArray(pair.channels.Select((_, i) =>
         pair.owner(frame, i) is TrackOwner owner
            ? (object?)new JsonArray([(long)owner.sound, (long)owner.track]) : null))));
   }

   private static object? listen(JsonObject request)
   {
      Document document = document_of(request);
      RenderOptions options = new()
      {
         seconds = number(request, "seconds"), is_mono = request.get("mono") is true,
         is_fine = request.get("fine") is true,
      };
      int wanted = number(request, "number");

      switch (request.text("op"))
      {
         case "saved":
            return shown(Listening.saved(document.path, wanted, options));

         case "sound":
            return shown(Listening.play(PreviewManifest.of(document, [PreviewSound.of_sound(document, wanted)]),
                                        options));

         case "clip":
            return shown(Listening.clip(PreviewManifest.of_clip(document, wanted), "a clip",
                                        clip_of(request.array("clip")!), options), null);

         case "note":
            (PreviewSound note, JsonObject own) = PreviewSound.of_note(document, request.child("voice")!, wanted,
                                                                       number(request, "held"));
            return shown(Listening.play(PreviewManifest.of(document, [note], own), options));

         default:
            PreviewSound song = PreviewSound.of_song(document, request.text("song")!, request.text("player"),
                                                     EditRun.integers(request.get("muted")));
            return shown(Listening.play(PreviewManifest.of(document, [song]), options));
      }
   }

   private static Document document_of(JsonObject request)
   {
      return new Document(request.child("manifest")!, request.text("path")!, AudioRules.SCHEMA);
   }

   private static int number(JsonObject request, string name) => (int)request.integer(name, 0);

   private static ClipOptions clip_of(JsonArray values)
   {
      int[] v = values.OfType<long>().Select(value => (int)value).ToArray();
      return new ClipOptions
      {
         volume = v[0], pan = v[1], pitch = v[2], hold = v[3], release = v[4], chorus = v[5], priority = v[6],
         offset = (uint)v[7],
      };
   }

   private static JsonArray shown(SoundRender render) => shown(render, render.summary);

   /// <summary>A sound: its ends, a hash of each frame's samples, and what each part did in each frame.</summary>
   private static JsonArray shown(SoundRender render, string? summary)
   {
      int samples = render.samples_per_frame * SoundRender.SIDES;
      return new JsonArray(
      [
         (long)render.rate, (long)(render.end.frame ?? 0), (long)(render.end.status_frame ?? 0),
         new JsonArray(render.frames.Select((_, i) => (object?)Convert.ToHexStringLower(
            MD5.HashData(MemoryMarshal.AsBytes(render.samples.AsSpan(i * samples, samples)))))),
         new JsonArray(render.frames.Select(frame => (object?)new JsonArray(
         [
            .. frame.players.SelectMany(p => (long[])[p.sound, p.status, p.clock, p.priority]),
            .. frame.tracks.SelectMany(t => (long[])[t.key, t.velocity, t.volume, t.program, t.offset,
                                                     t.is_running ? 1 : 0]),
            .. frame.channels.Where(c => c.is_on)
                    .SelectMany(c => (long[])[c.index, c.status, c.track, c.key, c.velocity, c.priority, c.level]),
         ]))), summary,
      ]);
   }
}
