using System.Diagnostics;
using Jade.Core.Audio.Playback;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Audio.Editors;

/// <summary>Renders a sound beside the user interface and plays it. It refreshes alone.</summary>
/// <param name="name">Its name, also that of its WAV file.</param>
/// <param name="render">Starts a render.</param>
public sealed class RenderBar(string name, Action render) : Panel
{
   private const string FOLDER_NAME = "capsule-studio-sounds";
   private const string WAV_SUFFIX = ".wav";
   private const string NOTHING_YET = "Not rendered yet";
   private const int LONGEST = 600;
   private const int PLAYHEAD_MS = 30;
   private const int STATUS_LETTERS = 180;

   private readonly Stopwatch clock = new();
   private IDisposable? sound;
   private IDisposable? timer;
   private string detail = "";

   /// <summary>Counts what was started, so an answer that comes too late is dropped.</summary>
   private int started;

   /// <summary>The folder the WAV files are written to.</summary>
   public static string folder => Path.Combine(Path.GetTempPath(), FOLDER_NAME);

   /// <inheritdoc/>
   public override string id { get; } = name;

   /// <inheritdoc/>
   public override string title => "Render";

   /// <summary>The label of the button that renders.</summary>
   public string action { get; init; } = "Render";

   /// <summary>Whether the length and the mix can be chosen.</summary>
   public bool has_options { get; init; } = true;

   /// <summary>Whether it plays as soon as it is ready.</summary>
   public bool plays_at_once { get; init; }

   /// <summary>More controls behind the button, or null.</summary>
   public Func<Node?>? extra { get; init; }

   /// <summary>Told the time while the sound plays; -1 when it ends.</summary>
   public Action<double>? tick { get; init; }

   /// <summary>The last render, or null.</summary>
   public SoundRender? last { get; private set; }

   /// <summary>Its WAV file. Two running editors have files of their own.</summary>
   public string wav_path => Path.Combine(folder, $"{id}-{Environment.ProcessId}{WAV_SUFFIX}");

   /// <summary>How the next sound is rendered.</summary>
   public RenderOptions options { get; private set; } = new();

   /// <summary>What happened last.</summary>
   public string message { get; private set; } = NOTHING_YET;

   /// <summary>Whether a render runs.</summary>
   public bool is_busy { get; private set; }

   /// <summary>Whether the sound plays.</summary>
   public bool is_playing => timer is not null;

   /// <inheritdoc/>
   public override Node view()
   {
      bool has_sound = last is not null && !is_busy;
      return new Column(
         new Row(
            new Button(action, render)
            {
               key = "render", enabled = !is_busy, primary = true, tip = "Render it as the game plays it",
            },
            extra?.Invoke(), new Button("Play", play) { enabled = has_sound, tip = "Play the WAV" },
            new Button("Stop", stop) { enabled = has_sound },
            new Button("Open in player", () => host.open_outside(wav_path))
            {
               enabled = has_sound, tip = "Open the WAV in the system's player",
            },
            new Button("Save WAV as...", () => attempt(save)) { enabled = has_sound },
            has_options ? new NumberField("Length (s)", options.seconds, 1, LONGEST,
                                          value => choose(options with { seconds = (int)value }))
            {
               tip = "Render at most this long (a looping song renders this long)",
            } : null,
            has_options ? new Check("Mono", options.is_mono, on => choose(options with { is_mono = on })) : null,
            has_options ? new Check("HQ", options.is_fine, on => choose(options with { is_fine = on }))
            {
               tip = "The optional high-quality desktop mix (4x the samples, 16-bit sums); the GBA and parity runs " +
                     "use the normal mix",
            } : null) { wraps = true },
         new Label(message) { key = "render status", tip = detail.Length > 0 ? detail : null, selectable = true });
   }

   /// <summary>Shows a line below the buttons.</summary>
   public void tell(string text)
   {
      message = text.Length > STATUS_LETTERS ? text[..STATUS_LETTERS] + "..." : text;
      detail = text;
      refresh();
   }

   /// <summary>Forgets the last render, and one that still runs.</summary>
   public void forget()
   {
      stop();
      started++;
      is_busy = false;
      last = null;
      tell(NOTHING_YET);
   }

   /// <summary>Renders on another thread; what goes wrong is shown below the buttons.</summary>
   /// <param name="what">What is rendered.</param>
   /// <param name="work">Renders; it must not touch the open documents.</param>
   /// <param name="done">Told the render when it is there.</param>
   public async void start(string what, Func<SoundRender> work, Action<SoundRender>? done = null)
   {
      if (is_busy)
      {
         return;
      }

      stop();
      int number = ++started;
      string path = wav_path;
      is_busy = true;
      tell($"Rendering {what}...");
      (SoundRender? made, string problem) = await host.background(() => run(work, path));

      // The bar may have been told to forget it meanwhile.
      if (number != started)
      {
         return;
      }

      is_busy = false;

      if (made is null)
      {
         tell($"Render failed: {problem}");
         return;
      }

      last = made;
      message = made.summary;
      detail = $"{made.summary}\n{path}";
      refresh();
      done?.Invoke(made);

      if (plays_at_once)
      {
         play();
      }
   }

   /// <summary>Plays the last render. Without a sound device only the playhead runs.</summary>
   public void play()
   {
      if (last is null)
      {
         return;
      }

      stop();

      try
      {
         sound = host.play_sound(wav_path);
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         tell($"Playhead without sound; {e.Message}");
      }

      clock.Restart();
      timer = host.repeat(TimeSpan.FromMilliseconds(PLAYHEAD_MS), advance);
   }

   /// <inheritdoc/>
   public override void stop()
   {
      bool did_play = is_playing;
      sound?.Dispose();
      sound = null;
      timer?.Dispose();
      timer = null;

      if (did_play)
      {
         tick?.Invoke(-1);
      }
   }

   private static (SoundRender? made, string problem) run(Func<SoundRender> work, string path)
   {
      try
      {
         SoundRender made = work();
         Directory.CreateDirectory(folder);
         File.WriteAllBytes(path, made.to_wav());
         return (made, "");
      }
      catch (Exception e) when (e is DocumentError or ManifestError or IOException or UnauthorizedAccessException)
      {
         return (null, e.Message);
      }
   }

   private void choose(RenderOptions chosen)
   {
      options = chosen;
      refresh();
   }

   private void advance()
   {
      double seconds = clock.Elapsed.TotalSeconds;

      if (last is null || seconds >= last.seconds)
      {
         stop();
      }
      else
      {
         tick?.Invoke(seconds);
      }
   }

   private async Task save()
   {
      if (await host.save_file(new FileQuestion("Save WAV", WAV_SUFFIX) { name = "render.wav" }) is not string path)
      {
         return;
      }

      try
      {
         File.Copy(wav_path, path, true);
         tell($"Saved {Path.GetFileName(path)}");
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         tell(e.Message);
      }
   }
}
