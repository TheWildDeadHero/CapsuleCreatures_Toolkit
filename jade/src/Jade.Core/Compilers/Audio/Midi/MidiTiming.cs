namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>Brings a track's events to the player's ticks: lengths of its table, measures, held notes and
/// waits.</summary>
internal static class MidiTiming
{
   /// <summary>Ticks of a whole note, the longest length.</summary>
   public const int WHOLE_NOTE = 96;

   private const int VELOCITY_STEP = 4;
   private const int VELOCITY_MAX = 127;

   /// <summary>The events of a track with the tempo, measures and markers, and what to wait before the first.</summary>
   public static (List<MidiEvent> events, long wait) prepare(List<MidiEvent> track, IReadOnlyList<MidiEvent> sequence,
                                                             int division, MidiOptions options, bool is_first)
   {
      List<MidiEvent> events = merge(track, sequence);

      for (int i = 0; i < events.Count; i++)
      {
         events[i] = convert_time(events[i], division, options);
      }

      events = hold_long_notes(insert_marks(events, options.factor, is_first));
      events = split_gaps(events.OrderBy(e => e.order));
      return (events, to_waits(events));
   }

   /// <summary>The longest length of the table that is not longer.</summary>
   public static int round_down(long ticks) => SongFormat.LENGTHS.Last(n => n <= ticks);

   /// <summary>A velocity in steps of 4, rounded up.</summary>
   public static int round_velocity(int velocity)
   {
      return Math.Min(VELOCITY_MAX, (velocity + VELOCITY_STEP - 1) / VELOCITY_STEP * VELOCITY_STEP);
   }

   private static List<MidiEvent> merge(List<MidiEvent> track, IReadOnlyList<MidiEvent> sequence)
   {
      List<MidiEvent> merged = [];
      int i = 0;
      int j = 0;

      // Each ends with its only end.
      while (i < track.Count - 1 || j < sequence.Count - 1)
      {
         bool is_track = j == sequence.Count - 1 || (i < track.Count - 1 && track[i].is_before(sequence[j]));
         merged.Add(is_track ? track[i++] : sequence[j++]);
      }

      merged.Add(track[i].is_before(sequence[j]) ? sequence[j] : track[i]);
      return merged;
   }

   private static MidiEvent convert_time(MidiEvent e, int division, MidiOptions options)
   {
      int scale = MidiOptions.CLOCKS_PER_BEAT * options.factor;
      MidiEvent converted = e with { time = scale * e.time / division };

      if (e.kind != MidiKind.note)
      {
         return converted;
      }

      long length = Math.Max(1, scale * e.second / division);
      return converted with
      {
         first = round_velocity(e.first), second = options.exact_gate || length >= WHOLE_NOTE ? length
            : round_down(length),
      };
   }

   private static List<MidiEvent> insert_marks(List<MidiEvent> events, int factor, bool is_first)
   {
      List<MidiEvent> marked = [];
      MidiEvent mark = new(0, MidiKind.time_signature, second: WHOLE_NOTE * factor);

      foreach (MidiEvent e in events)
      {
         while (mark.is_before(e))
         {
            marked.Add(mark);
            mark = mark with { time = mark.time + mark.second };
         }

         if (e.kind == MidiKind.time_signature)
         {
            if (is_first && e.second != mark.second)
            {
               marked.Add(e with { kind = MidiKind.original_time_signature });
            }

            mark = mark with { time = e.time + e.second, second = e.second };
         }

         marked.Add(e);
      }

      return marked;
   }

   private static List<MidiEvent> hold_long_notes(List<MidiEvent> events)
   {
      List<MidiEvent> held = [];

      foreach (MidiEvent e in events)
      {
         if (e.kind == MidiKind.note && e.second > WHOLE_NOTE)
         {
            held.Add(e with { second = -1 });
            held.Add(new MidiEvent(e.time + e.second, MidiKind.end_of_tie, e.note));
         }
         else
         {
            held.Add(e);
         }
      }

      return held;
   }

   private static List<MidiEvent> split_gaps(IEnumerable<MidiEvent> events)
   {
      List<MidiEvent> split = [];
      long time = 0;

      foreach (MidiEvent e in events)
      {
         for (; e.time - time > WHOLE_NOTE; time += WHOLE_NOTE)
         {
            split.Add(new MidiEvent(time + WHOLE_NOTE, MidiKind.time_split));
         }

         long gap = e.time - time;
         int length = round_down(gap);

         if (length != gap)
         {
            split.Add(new MidiEvent(time + length, MidiKind.time_split));
         }

         time = e.time;
         split.Add(e);
      }

      return split;
   }

   private static long to_waits(List<MidiEvent> events)
   {
      long before = events[0].time;
      int measures = 0;

      for (int i = 0; events[i].kind != MidiKind.end; i++)
      {
         MidiEvent e = events[i] with { time = events[i + 1].time - events[i].time };
         events[i] = e.kind == MidiKind.time_signature
            ? e with { kind = MidiKind.whole_note_mark, second = measures++ } : e;
      }

      return before;
   }
}
