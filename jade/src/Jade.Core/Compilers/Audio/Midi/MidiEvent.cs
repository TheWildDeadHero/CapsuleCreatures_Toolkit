namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>What an event of a track is. At the same time a smaller number comes first.</summary>
public enum MidiKind
{
   /// <summary>Nothing: it only marks a time.</summary>
   silent = 0x00,

   /// <summary>A held note ends.</summary>
   end_of_tie = 0x01,

   /// <summary>A label.</summary>
   label = 0x11,

   /// <summary>The loop ends.</summary>
   loop_end = 0x12,

   /// <summary>A loop ends and the next begins.</summary>
   loop_end_begin = 0x13,

   /// <summary>The loop begins.</summary>
   loop_begin = 0x14,

   /// <summary>A time signature that starts off the grid of measures.</summary>
   original_time_signature = 0x15,

   /// <summary>A measure begins.</summary>
   whole_note_mark = 0x16,

   /// <summary>A measure that repeats an earlier one.</summary>
   pattern = 0x17,

   /// <summary>A time signature.</summary>
   time_signature = 0x18,

   /// <summary>A new speed.</summary>
   tempo = 0x19,

   /// <summary>A new instrument.</summary>
   program = 0x21,

   /// <summary>A controller.</summary>
   controller = 0x22,

   /// <summary>The pitch bends.</summary>
   bend = 0x23,

   /// <summary>A note.</summary>
   note = 0x40,

   /// <summary>A long wait is split here.</summary>
   time_split = 0xFE,

   /// <summary>The track ends.</summary>
   end = 0xFF,
}

/// <summary>An event of a track.</summary>
/// <param name="time">When it comes; later how long to wait after it.</param>
/// <param name="kind">What it is.</param>
/// <param name="note">Its key.</param>
/// <param name="first">Its first value: velocity, controller, program.</param>
/// <param name="second">Its second: length (-1 for a held note), the controller's value, the speed.</param>
public sealed record MidiEvent(long time, MidiKind kind, int note = 0, int first = 0, long second = 0)
{
   /// <summary>The order of events.</summary>
   public (long, int, int) order => (time, (int)kind + (kind == MidiKind.note ? note : 0),
                                     kind == MidiKind.end_of_tie ? note : 0);

   /// <summary>Whether a measure or a part of the song starts here.</summary>
   public bool is_boundary => kind is MidiKind.end or <= MidiKind.pattern;

   /// <summary>Whether it comes before another.</summary>
   public bool is_before(MidiEvent other) => order.CompareTo(other.order) < 0;
}
