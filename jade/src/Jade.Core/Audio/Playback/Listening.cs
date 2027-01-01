using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;

namespace Jade.Core.Audio.Playback;

/// <summary>
/// Plays sounds as the console does, with the engine's audio core in C#: no other program is needed. Everything here
/// may run on another thread.
/// </summary>
public static class Listening
{
   /// <summary>Plays the first sound of a preview.</summary>
   /// <exception cref="DocumentError">It can't be played; the message says why.</exception>
   public static SoundRender play(PreviewManifest preview, RenderOptions options)
   {
      return render(preview.bank(), options, preview.sounds[0].label, 0);
   }

   /// <summary>Plays a sound of the table as saved.</summary>
   /// <param name="path">The manifest's file.</param>
   /// <param name="number">The sound.</param>
   /// <param name="options">How it is mixed.</param>
   /// <exception cref="DocumentError">It can't be played; the message says why.</exception>
   public static SoundRender saved(string path, int number, RenderOptions options)
   {
      if (!File.Exists(path))
      {
         throw new DocumentError("the whole table renders the manifest as saved: save it first");
      }

      AudioManifest manifest;

      try
      {
         manifest = AudioManifest.load(path);
      }
      catch (Exception e) when (e is ManifestError or System.Text.Json.JsonException)
      {
         throw new DocumentError(e.Message);
      }

      List<Json.JsonObject> rows = [.. (manifest.data.array("song_table") ?? []).objects()];
      return number >= 0 && number < rows.Count
         ? render(new SoundBank(manifest), options, $"sound {number} ({rows[number].text("song") ?? "None"}) on " +
                                                    $"{rows[number].text("player")}, saved table", number)
         : throw new DocumentError($"sound {number}: the table has {rows.Count} entries");
   }

   /// <summary>Plays a clip.</summary>
   /// <param name="preview">The clip's preview.</param>
   /// <param name="what">What it is, for the summary.</param>
   /// <param name="clip">How it is played.</param>
   /// <param name="options">How it is mixed.</param>
   /// <exception cref="DocumentError">It can't be played; the message says why.</exception>
   public static SoundRender clip(PreviewManifest preview, string what, ClipOptions clip, RenderOptions options)
   {
      return render(preview.bank(), options, what, core => core.play(0, clip));
   }

   /// <summary>Plays two sounds, one some frames after the other.</summary>
   /// <param name="preview">The two sounds (see <see cref="SoundPair.preview_of"/>).</param>
   /// <param name="numbers">Their numbers in the table.</param>
   /// <param name="delay">Frames between them.</param>
   /// <param name="frames">Frames to play.</param>
   /// <exception cref="DocumentError">They can't be played; the message says why.</exception>
   public static SoundPair pair(PreviewManifest preview, (int first, int second) numbers, int delay,
                                int frames = SoundPair.DEFAULT_FRAMES)
   {
      SoundCore core = new(preview.bank(), false, false);
      Recorder recorder = new(core);
      recorder.run_frame();

      for (int frame = 0; frame < frames; frame++)
      {
         if (frame == 0)
         {
            core.play(0);
         }

         if (frame == delay)
         {
            core.play(1);
         }

         recorder.run_frame();
      }

      string what = $"sound {numbers.first} ({preview.sounds[0].song ?? "None"}), then sound {numbers.second} " +
                    $"({preview.sounds[1].song ?? "None"}) {delay} later";
      return new SoundPair(numbers, (core.player_of(0), core.player_of(1)), delay, recorder.finish(what, default));
   }

   private static SoundRender render(SoundBank bank, RenderOptions options, string what, int sound)
   {
      return render(bank, options, what, core =>
      {
         core.play(sound);
         return core.player_of(sound);
      });
   }

   /// <summary>Plays until the sound has ended and faded, or for the most frames.</summary>
   private static SoundRender render(SoundBank bank, RenderOptions options, string what, Func<SoundCore, int> start)
   {
      SoundCore core = new(bank, options.is_mono, options.is_fine);
      Recorder recorder = new(core);

      // The console's first frame comes before a game can start anything.
      recorder.run_frame();
      int player = start(core);
      SoundEnd end = default;

      while (recorder.count < options.frames)
      {
         recorder.run_frame();

         if (end.frame is null && !core.has_tracks(player))
         {
            end = end with { frame = recorder.count };
         }

         if (end.status_frame is null && core.has_ended(player))
         {
            end = end with { status_frame = recorder.count };
         }

         if (end.status_frame is int last && recorder.count >= last + options.tail)
         {
            break;
         }
      }

      return recorder.finish(what, end);
   }

   /// <summary>Keeps what a core plays.</summary>
   private sealed class Recorder(SoundCore core)
   {
      private readonly List<SoundFrame> frames = [];
      private readonly List<short[]> samples = [];

      public int count => frames.Count;

      public void run_frame()
      {
         short[] output = new short[core.output_samples * SoundCore.SIDES];
         core.run_frame(output);
         samples.Add(output);
         frames.Add(core.state(count + 1));
      }

      public SoundRender finish(string what, SoundEnd end)
      {
         short[] all = new short[samples.Sum(part => part.Length)];
         int at = 0;

         foreach (short[] part in samples)
         {
            part.CopyTo(all, at);
            at += part.Length;
         }

         return new SoundRender(what, core.output_rate, core.output_samples, all, frames, core.owners(), end);
      }
   }
}
