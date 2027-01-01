namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>Finds measures that repeat an earlier one: the song calls it instead.</summary>
internal static class MidiPatterns
{
   /// <summary>Marks a measure that others call; the rest of the number is the measure.</summary>
   public const long IS_CALLED = 0x80000000;

   private const int SMALLEST_SCORE = 6;
   private const int NO_VELOCITY = 0x80;
   private const int NO_KEY = 0x40;
   private const long NO_LENGTH = -(1L << 31);
   private const long HELD_LENGTH = NO_LENGTH - 1;

   /// <summary>Marks them.</summary>
   public static void find(List<MidiEvent> events)
   {
      for (int i = 0; events[i].kind != MidiKind.end; i++)
      {
         if (events[i].kind != MidiKind.whole_note_mark || score(events, i) < SMALLEST_SCORE)
         {
            continue;
         }

         for (int j = i + 1; events[j].kind != MidiKind.end; j++)
         {
            if (events[j].kind == MidiKind.whole_note_mark && is_same(events, i, j))
            {
               events[j] = events[j] with { kind = MidiKind.pattern, second = events[i].second & (IS_CALLED - 1) };
               events[i] = events[i] with { second = events[i].second | IS_CALLED };
            }
         }
      }
   }

   // About the bytes a measure takes: a call costs some, so a small one stays.
   private static int score(List<MidiEvent> events, int index)
   {
      MidiEvent last = events[index];
      int total = last.time > 0 ? 1 : 0;
      int velocity = NO_VELOCITY;
      int key = NO_KEY;
      long length = NO_LENGTH;

      for (int i = index + 1; !events[i].is_boundary; i++)
      {
         MidiEvent e = events[i];

         if (e.kind == MidiKind.note)
         {
            long looked_up = e.second < 0 ? HELD_LENGTH : MidiTiming.round_down(e.second);
            int changes = (e.note != key ? 1 : 0) + (e.first != velocity ? 1 : 0) + (looked_up != length ? 1 : 0) +
                          (e.second != looked_up ? 1 : 0);
            (key, velocity, length) = (e.note, e.first, looked_up);
            total += Math.Max(changes, 1);
         }
         else
         {
            length = NO_LENGTH;
            bool is_plain = last.kind is not (MidiKind.controller or MidiKind.end_of_tie);
            total += e.kind == last.kind && (is_plain || e.first == last.first) ? 1 : 2;
         }

         last = e;
         total += e.time != 0 ? 1 : 0;
      }

      return total;
   }

   private static bool is_same(List<MidiEvent> events, int first, int other)
   {
      if (events[first] with { second = 0 } != events[other] with { second = 0 })
      {
         return false;
      }

      do
      {
         first++;
         other++;

         if (events[first].is_boundary)
         {
            return other < events.Count && events[other].is_boundary;
         }
      }
      while (other < events.Count && events[first] == events[other]);

      return false;
   }
}
