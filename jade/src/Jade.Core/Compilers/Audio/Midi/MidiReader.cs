using System.Text;

namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>Reads the tracks of a MIDI file.</summary>
public sealed class MidiReader
{
   /// <summary>Channels of a file.</summary>
   public const int CHANNELS = 16;

   private const int HEADER_LENGTH = 6;
   private const int HEADER_BYTES = 14;
   private const int NAME_BYTES = 4;
   private const int STATUS = 0x80;
   private const int SYSTEM = 0xF0;
   private const int META = 0xFF;
   private const int CHANNEL_MASK = 0x0F;
   private const int NOTE_OFF = 0x8;
   private const int NOTE_ON = 0x9;
   private const int CONTROL = 0xB;
   private const int PROGRAM = 0xC;
   private const int PRESSURE = 0xD;
   private const int BEND = 0xE;
   private const int TEXT_FIRST = 1;
   private const int TEXT_LAST = 7;
   private const int END_OF_TRACK = 0x2F;
   private const int TEMPO = 0x51;
   private const int TIME_SIGNATURE = 0x58;
   private const int TEMPO_BYTES = 3;
   private const int TIME_SIGNATURE_BYTES = 4;
   private const int MARKER_LENGTH = 2;
   private const int EXPONENT_LIMIT = 16;
   private const int MEASURE_LIMIT = 0x10000;
   private const int DIVISION_FLAG = 0x8000;
   private const int SEVEN_BITS = 7;
   private const int NIBBLE_BITS = 4;
   private const long FAR = 1L << 48;

   private static readonly Dictionary<string, MidiKind> markers = new()
   {
      ["["] = MidiKind.loop_begin, ["]["] = MidiKind.loop_end_begin, ["]"] = MidiKind.loop_end,
      [":"] = MidiKind.label,
   };

   private readonly byte[] data;
   private long position;
   private int status;
   private int blocks;

   /// <summary>Reads a file's header and the tempo, measures and markers of its first track.</summary>
   /// <param name="data">The file.</param>
   /// <param name="factor">How much finer ticks are.</param>
   /// <exception cref="ManifestError">It is no MIDI file, or one of a kind that is not read.</exception>
   public MidiReader(byte[] data, int factor)
   {
      this.data = data;

      if (name_at(0) != "MThd")
      {
         throw new ManifestError("not a MIDI file");
      }

      position = NAME_BYTES;

      if (number(sizeof(uint)) != HEADER_LENGTH)
      {
         throw new ManifestError("the MIDI header's length isn't 6");
      }

      long format = number(sizeof(ushort));
      long count = number(sizeof(ushort));
      division = (int)number(sizeof(ushort));

      if (format > 1)
      {
         throw new ManifestError($"unsupported MIDI format ({format})");
      }

      if (division == 0 || (division & DIVISION_FLAG) != 0)
      {
         throw new ManifestError($"unsupported MIDI time division ({division})");
      }

      find_tracks(count);
      sequence = tracks.Count > 0 ? read_sequence(factor) : throw new ManifestError("no tracks");
   }

   /// <summary>Ticks of the file per quarter note.</summary>
   public int division { get; }

   /// <summary>Where each track starts.</summary>
   public List<long> tracks { get; } = [];

   /// <summary>The tempo, measures and markers.</summary>
   public IReadOnlyList<MidiEvent> sequence { get; }

   /// <summary>The events of one channel of a track.</summary>
   /// <param name="start">Where the track starts.</param>
   /// <param name="channel">The channel.</param>
   /// <returns>Them, and whether there is a note among them.</returns>
   public (List<MidiEvent> events, bool has_notes) read_track(long start, int channel)
   {
      position = start;
      status = 0;
      long time = 0;
      bool has_notes = false;
      List<MidiEvent> events = [];

      while (true)
      {
         time += length();
         int code = next_status();

         if (code == META)
         {
            int meta = next();
            skip(length());

            if (meta == END_OF_TRACK)
            {
               events.Add(new MidiEvent(time, MidiKind.end));
               return (events, has_notes);
            }
         }
         else if (code >= SYSTEM)
         {
            skip(length());
         }
         else if ((code & CHANNEL_MASK) == channel && read_event(code, time) is MidiEvent read)
         {
            // A note that starts with velocity 0 stays as a silent mark.
            events.Add(read);
            has_notes |= read.kind == MidiKind.note && read.second > 0;
         }
         else if ((code & CHANNEL_MASK) != channel)
         {
            position += value_count(code);
         }
      }
   }

   private void find_tracks(long count)
   {
      long at = HEADER_BYTES;

      for (long i = 0; i < count; i++)
      {
         if (name_at(at) != "MTrk")
         {
            throw new ManifestError("a track header doesn't start with MTrk");
         }

         position = at + NAME_BYTES;
         long size = number(sizeof(uint));
         tracks.Add(position);
         at = position + size;
      }
   }

   private MidiEvent? read_event(int code, long time)
   {
      switch (code >> NIBBLE_BITS)
      {
         case NOTE_ON:
            int key = next();
            int velocity = next();
            return velocity == 0
               ? new MidiEvent(time, MidiKind.silent)
               : new MidiEvent(time, MidiKind.note, key, velocity, note_length(code & CHANNEL_MASK, key));

         case CONTROL:
            return new MidiEvent(time, MidiKind.controller, 0, next(), next());

         case PROGRAM:
            return new MidiEvent(time, MidiKind.program, 0, next());

         case BEND:
            return new MidiEvent(time, MidiKind.bend, 0, next(), next());

         default:
            position += value_count(code);
            return null;
      }
   }

   private long note_length(int channel, int key)
   {
      (long back, int back_status) = (position, status);
      long ticks = 0;

      while (true)
      {
         ticks += length();
         int code = next_status();

         if (code == META)
         {
            int meta = next();
            skip(length());

            if (meta == END_OF_TRACK)
            {
               throw new ManifestError("a note doesn't end");
            }
         }
         else if (code >= SYSTEM)
         {
            skip(length());
         }
         else if ((code & CHANNEL_MASK) == channel && code >> NIBBLE_BITS is NOTE_OFF or NOTE_ON)
         {
            int ended = next();
            int velocity = next();

            if (ended == key && (code >> NIBBLE_BITS == NOTE_OFF || velocity == 0))
            {
               break;
            }
         }
         else
         {
            position += value_count(code);
         }
      }

      (position, status) = (back, back_status);
      return ticks;
   }

   private List<MidiEvent> read_sequence(int factor)
   {
      position = tracks[0];
      status = 0;
      long time = 0;
      List<MidiEvent> events = [];

      while (true)
      {
         time += length();
         int code = next_status();

         if (code < SYSTEM)
         {
            position += value_count(code);
         }
         else if (code != META)
         {
            skip(length());
         }
         else if (read_meta(time, factor) is MidiEvent read)
         {
            events.Add(read);

            if (read.kind == MidiKind.end)
            {
               return events;
            }
         }
      }
   }

   private MidiEvent? read_meta(long time, int factor)
   {
      int meta = next();
      long size = length();

      switch (meta)
      {
         case >= TEXT_FIRST and <= TEXT_LAST:
            return read_marker(time, size);

         case END_OF_TRACK:
            position += size;
            return new MidiEvent(time, MidiKind.end);

         case TEMPO:
            return size == TEMPO_BYTES
               ? new MidiEvent(time, MidiKind.tempo, 0, 0, number(TEMPO_BYTES))
               : throw new ManifestError("invalid tempo size");

         case TIME_SIGNATURE:
            return read_time_signature(time, size, factor);

         default:
            position += size;
            return null;
      }
   }

   private MidiEvent? read_marker(long time, long size)
   {
      if (size == 0)
      {
         throw new ManifestError("failed to read event text");
      }

      long start = position;
      position += size;
      string text = size > MARKER_LENGTH || start >= data.Length
         ? "" : Encoding.Latin1.GetString(data, (int)start, (int)Math.Min(size, data.Length - start));
      return markers.TryGetValue(text, out MidiKind kind)
         ? new MidiEvent(time, kind, 0, blocks++ & byte.MaxValue) : null;
   }

   private MidiEvent read_time_signature(long time, long size, int factor)
   {
      if (size != TIME_SIGNATURE_BYTES)
      {
         throw new ManifestError("invalid time signature size");
      }

      int beats = next();
      int exponent = next();

      if (exponent >= EXPONENT_LIMIT)
      {
         throw new ManifestError("invalid time signature denominator");
      }

      // The clicks of a metronome and the notes per quarter are not used.
      position += TIME_SIGNATURE_BYTES - 2;
      int measure = MidiTiming.WHOLE_NOTE * beats * factor / (1 << exponent);
      return measure is > 0 and < MEASURE_LIMIT
         ? new MidiEvent(time, MidiKind.time_signature, 0, 0, measure)
         : throw new ManifestError("invalid time signature");
   }

   private string name_at(long at)
   {
      return at + NAME_BYTES <= data.Length ? Encoding.Latin1.GetString(data, (int)at, NAME_BYTES) : "";
   }

   // Not "position += length()": that would add to the place before the length was read.
   private void skip(long bytes) => position += bytes;

   private int next()
   {
      return position < data.Length ? data[position++] : throw new ManifestError("unexpected end of file");
   }

   private long number(int size)
   {
      long value = 0;

      for (int i = 0; i < size; i++)
      {
         value = (value << 8) | (uint)next();
      }

      return value;
   }

   // A number of 7 bits per byte. One beyond every file's size stays there.
   private long length()
   {
      long value = 0;

      while (true)
      {
         int read = next();
         value = Math.Min((value << SEVEN_BITS) | (uint)(read & (STATUS - 1)), FAR);

         if (read < STATUS)
         {
            return value;
         }
      }
   }

   private int next_status()
   {
      int read = next();

      if (read < STATUS)
      {
         position--;
         read = status;
      }

      if (read < STATUS)
      {
         throw new ManifestError("invalid event (a data byte without running status)");
      }

      status = read < SYSTEM ? read : 0;
      return read;
   }

   private static int value_count(int code) => code >> NIBBLE_BITS is PROGRAM or PRESSURE ? 1 : 2;
}
