using Jade.Core.Compilers;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;

namespace Jade.Core.Audio;

/// <summary>A note of a song.</summary>
/// <param name="track">Its track.</param>
/// <param name="tick">When it starts.</param>
/// <param name="length">Its ticks.</param>
/// <param name="key">The key written.</param>
/// <param name="played">The key heard, shifted by the track.</param>
/// <param name="velocity">Its velocity.</param>
/// <param name="program">Its instrument, or -1.</param>
/// <param name="is_held">Whether it sounds until it is ended.</param>
/// <param name="at">Where its command stands.</param>
public sealed record SongNote(int track, long tick, long length, int key, int played, int velocity, int program,
                              bool is_held, int at);

/// <summary>A change of the speed.</summary>
/// <param name="tick">When.</param>
/// <param name="track">The track that sets it.</param>
/// <param name="tempo">Beats per minute, halved.</param>
public sealed record TempoChange(long tick, int track, int tempo);

/// <summary>A track of a song as the editor shows it.</summary>
public sealed class TrackView
{
   /// <summary>Ticks followed of a track that neither ends nor loops.</summary>
   public const int TICK_LIMIT = 1 << 16;

   private const int HELD_LENGTH = 0;

   private TrackView(int index, int start)
   {
      this.index = index;
      this.start = start;
   }

   /// <summary>Its number.</summary>
   public int index { get; }

   /// <summary>Where it starts in the song.</summary>
   public int start { get; }

   /// <summary>What it plays.</summary>
   public IReadOnlyList<SongStep> steps { get; private set; } = [];

   /// <summary>Its notes.</summary>
   public List<SongNote> notes { get; } = [];

   /// <summary>When it ends, or null.</summary>
   public long? end_tick { get; private set; }

   /// <summary>When it jumps back, or null.</summary>
   public long? loop_tick { get; private set; }

   /// <summary>Where it jumps back to, or null.</summary>
   public int? loop_to { get; private set; }

   /// <summary>The instruments it uses.</summary>
   public List<int> programs { get; } = [];

   /// <summary>Why it can't be followed, or null.</summary>
   public string? error { get; private set; }

   /// <summary>Whether it neither ends nor loops.</summary>
   public bool runs_on { get; private set; }

   /// <summary>Follows a track.</summary>
   public static TrackView of(byte[] data, int index, int start)
   {
      TrackView view = new(index, start);

      try
      {
         view.follow(SongWalk.follow(data, start, TICK_LIMIT));
      }
      catch (ManifestError e)
      {
         view.error = e.Message;
         return view;
      }

      view.read_notes();
      return view;
   }

   private void follow(SongWalk walk)
   {
      steps = walk.steps;
      end_tick = walk.end_tick;
      loop_tick = walk.loop_tick;
      loop_to = walk.loop_to;

      if (end_tick is not null || loop_tick is not null)
      {
         return;
      }

      // A repeat with count 0 jumps every time: when it jumps back, it is the track's loop.
      int at = Enumerable.Range(0, steps.Count).FirstOrDefault(i => is_endless_repeat(steps[i]), -1);

      if (at < 0)
      {
         runs_on = true;
         return;
      }

      loop_tick = steps[at].tick;
      loop_to = (int)steps[at].arguments[1];
      steps = [.. steps.Take(at + 1)];
   }

   private static bool is_endless_repeat(SongStep step)
   {
      return step.command == SongFormat.REPEAT && step.arguments[0] == 0 && step.arguments[1] <= step.at;
   }

   private void read_notes()
   {
      int key = AudioRules.DEFAULT_KEY;
      int velocity = 0;
      int program = -1;
      int shift = 0;
      List<int> open = [];

      foreach (SongStep step in steps)
      {
         IReadOnlyList<long> given = step.arguments;

         if (SongFormat.is_note(step.command))
         {
            key = given.Count > 0 ? (int)given[0] : key;
            velocity = given.Count > 1 ? (int)given[1] : velocity;
            int length = SongFormat.LENGTHS[step.command - SongFormat.NOTE_FIRST];
            bool is_held = length == HELD_LENGTH;
            long extra = given.Count > 2 ? given[2] : 0;
            open.AddRange(is_held ? [notes.Count] : []);
            notes.Add(new SongNote(index, step.tick, length + extra, key, key + shift, velocity, program, is_held,
                                   step.at));
         }
         else if (step.command == SongFormat.NOTE_OFF)
         {
            key = given.Count > 0 ? (int)given[0] : key;
            int ended = open.FindIndex(n => notes[n].key == key);

            if (ended >= 0)
            {
               notes[open[ended]] = notes[open[ended]] with { length = step.tick - notes[open[ended]].tick };
               open.RemoveAt(ended);
            }
         }
         else if (step.command == SongFormat.PROGRAM)
         {
            program = (int)given[0];

            if (!programs.Contains(program))
            {
               programs.Add(program);
            }
         }
         else if (step.command == SongFormat.TRANSPOSE)
         {
            shift = (sbyte)given[0];
         }
      }

      long last = end_tick ?? loop_tick ?? TICK_LIMIT;

      foreach (int held in open)
      {
         // Held to the end, or the loop.
         notes[held] = notes[held] with { length = Math.Max(last - notes[held].tick, 1) };
      }
   }
}

/// <summary>A song as the editor shows it: its tracks, and the frame of each tick.</summary>
public sealed class SongView
{
   /// <summary>Ticks of a beat.</summary>
   public const int TICKS_PER_BEAT = 24;

   /// <summary>The first frame of a rendered song with sound: the one before starts it.</summary>
   public const int FIRST_RENDER_FRAME = 2;

   private const double FRAMES_PER_SECOND = 59.7275;
   private const int TICK_THRESHOLD = 150;
   private const int START_TEMPO = 150;
   private const int TEMPO_FACTOR = 2;
   private const int LARGEST_SONG = 0x10000;

   private SongView(AssembledSong song)
   {
      this.song = song;
      tracks = [.. song.tracks.Select((t, i) => TrackView.of(song.data, i, t))];
      tempo = [.. tracks.SelectMany(t => t.steps.Where(s => s.command == SongFormat.TEMPO)
                                               .Select(s => new TempoChange(s.tick, t.index, (int)s.arguments[0])))
                        .OrderBy(c => (c.tick, c.track))];
      length = tracks.Select(t => t.end_tick ?? t.loop_tick ?? 0)
                     .Concat(tracks.SelectMany(t => t.notes).Select(n => n.tick + n.length)).Append(0).Max();
      tick_frames = frames_of(tempo, length);
   }

   /// <summary>The song.</summary>
   public AssembledSong song { get; }

   /// <summary>Its tracks.</summary>
   public IReadOnlyList<TrackView> tracks { get; }

   /// <summary>The changes of its speed.</summary>
   public IReadOnlyList<TempoChange> tempo { get; }

   /// <summary>The frame on which each tick is played.</summary>
   public IReadOnlyList<int> tick_frames { get; }

   /// <summary>Its ticks.</summary>
   public long length { get; }

   /// <summary>Whether a track loops.</summary>
   public bool loops => tracks.Any(t => t.loop_tick is not null || t.runs_on);

   /// <summary>The frame it ends on, or null.</summary>
   public int? end_frame
   {
      get
      {
         if (tracks.Count == 0)
         {
            return 1;
         }

         long? end = tracks.Any(t => t.end_tick is null) ? null : tracks.Max(t => t.end_tick);
         return end < tick_frames.Count ? tick_frames[(int)end.Value] : null;
      }
   }

   /// <summary>Reads a song's bytes.</summary>
   public static SongView of(AssembledSong song) => new(song);

   /// <summary>Reads a song of a manifest.</summary>
   /// <exception cref="DocumentError">It can't be made.</exception>
   public static SongView of(Document document, string key) => new(Songs.code(document, key));

   /// <summary>The frame of a tick.</summary>
   public int frame_of(long tick)
   {
      return tick_frames.Count == 0 ? 1 : tick_frames[(int)Math.Clamp(tick, 0, tick_frames.Count - 1)];
   }

   /// <summary>The last tick played up to a frame.</summary>
   public int tick_at(int frame)
   {
      int low = 0;
      int high = tick_frames.Count;

      while (low < high)
      {
         int middle = (low + high) / 2;
         (low, high) = tick_frames[middle] <= frame ? (middle + 1, high) : (low, middle);
      }

      return Math.Max(low - 1, 0);
   }

   /// <summary>Frames as seconds.</summary>
   public static double seconds(int frames) => frames / FRAMES_PER_SECOND;

   /// <summary>A command in words.</summary>
   public static string step_text(SongStep step)
   {
      int command = step.command;
      string name = SongFormat.is_note(command) ? $"NOTE {SongFormat.LENGTHS[command - SongFormat.NOTE_FIRST]}"
         : SongFormat.is_wait(command) ? $"WAIT {SongFormat.LENGTHS[command - SongFormat.WAIT_FIRST]}"
         : command == SongFormat.EXTENDED ? "EXT"
         : command == SongFormat.NOTE_OFF ? "NOTE_OFF"
         : SongFormat.name_of(command) ?? $"0x{command:X2}";
      return $"{name} {string.Join(" ", step.arguments)}".TrimEnd();
   }

   /// <summary>What a track plays, a command a line.</summary>
   public List<string> listing(int track)
   {
      TrackView view = tracks[track];
      List<string> lines = [.. view.steps.Select(s => $"{s.tick,7} @{s.at:D5} {step_text(s)}")];

      if (view.error is not null)
      {
         lines.Add($"error: {view.error}");
      }
      else if (view.end_tick is not null)
      {
         lines.Add($"{view.end_tick,7} end");
      }
      else if (view.loop_tick is not null)
      {
         lines.Add($"{view.loop_tick,7} loops to @{view.loop_to:D5}");
      }
      else if (view.runs_on)
      {
         lines.Add($"{TrackView.TICK_LIMIT,7} runs on (no END and no jump back within {TrackView.TICK_LIMIT} ticks)");
      }

      return lines;
   }

   /// <summary>
   /// A song with some tracks silent. They still play, so the others sound as before: they run through a copy of the
   /// song whose volumes are 0.
   /// </summary>
   /// <exception cref="DocumentError">The copy does not fit.</exception>
   public static AssembledSong mute(AssembledSong song, IEnumerable<int> muted)
   {
      HashSet<int> chosen = [.. muted.Where(t => t >= 0 && t < song.tracks.Count)];
      byte[] data = song.data;

      if (chosen.Count == 0)
      {
         return song;
      }

      if (data.Length * 2 > LARGEST_SONG)
      {
         throw new DocumentError(
            $"the song's {data.Length} bytes are too many to mute a track (the copy passes 64 KiB)");
      }

      byte[] silent = [.. data];
      int running = 0;

      foreach (DecodedCommand command in SongDecoder.decode(data))
      {
         int code = data[command.at];
         bool is_run = code < SongFormat.COMMAND_FIRST;
         running = SongFormat.is_running(code) ? code : running;
         int argument = is_run ? command.at : command.at + 1;

         if ((is_run ? running : code) == SongFormat.VOLUME && argument < data.Length && command.error is null)
         {
            silent[argument] = 0;
         }

         if (command.target is int target && !is_run && command.at + command.size <= data.Length)
         {
            // A target is always the last part of its command.
            int at = command.at + command.size - SongFormat.TARGET_BYTES;
            silent[at] = (byte)(target + data.Length);
            silent[at + 1] = (byte)((target + data.Length) >> 8);
         }
      }

      return new AssembledSong([.. data, .. silent],
                               [.. song.tracks.Select((t, i) => chosen.Contains(i) ? t + data.Length : t)]);
   }

   /// <summary>The silent tracks when some are heard alone.</summary>
   public static SortedSet<int> silent_tracks(int count, IReadOnlyCollection<int> solo, IReadOnlyCollection<int> muted)
   {
      return [.. Enumerable.Range(0, count).Where(t => muted.Contains(t) || (solo.Count > 0 && !solo.Contains(t)))];
   }

   private static List<int> frames_of(IReadOnlyList<TempoChange> tempo, long length)
   {
      List<int> frames = [];
      int rate = START_TEMPO;
      int counter = 0;
      int next = 0;

      for (int frame = 1; frames.Count <= length; frame++)
      {
         for (counter += rate; counter >= TICK_THRESHOLD && frames.Count <= length; counter -= TICK_THRESHOLD)
         {
            for (; next < tempo.Count && tempo[next].tick <= frames.Count; next++)
            {
               rate = tempo[next].tempo * TEMPO_FACTOR;
            }

            frames.Add(frame);
         }

         if (rate == 0 && counter < TICK_THRESHOLD)
         {
            break;
         }
      }

      return frames;
   }
}
