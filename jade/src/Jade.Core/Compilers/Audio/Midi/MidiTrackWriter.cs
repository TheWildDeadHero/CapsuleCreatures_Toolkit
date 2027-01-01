namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>What a label of a track marks.</summary>
internal enum MidiLabel
{
   /// <summary>A part of the song.</summary>
   block,

   /// <summary>A measure that is called.</summary>
   pattern,

   /// <summary>A place a variable command goes to.</summary>
   var,
}

/// <summary>The bytes of a track, its labels and where it goes to them.</summary>
internal sealed class MidiTrackCode
{
   /// <summary>The bytes.</summary>
   public List<byte> code { get; } = [];

   /// <summary>Where each label is.</summary>
   public Dictionary<(MidiLabel kind, long number), int> labels { get; } = [];

   /// <summary>Where a target stands, and its label.</summary>
   public List<(int at, (MidiLabel kind, long number) label)> targets { get; } = [];

   /// <summary>A label as messages write it.</summary>
   public static string shown((MidiLabel kind, long number) label) => $"('{label.kind}', {label.number})";
}

/// <summary>Writes the commands of a track, leaving out what the player still knows.</summary>
internal sealed class MidiTrackWriter
{
   private const int NONE = -1;
   private const int VOLUME_MAX = 127;
   private const int TEMPO_DIVISOR = 2;
   private const int CONTROL_VOLUME = 7;
   private const int SELECT_ECHO_VOLUME = 8;
   private const int SELECT_ECHO_LENGTH = 9;
   private const byte ECHO_VOLUME = 0;
   private const byte ECHO_LENGTH = 1;

   private static readonly Dictionary<int, int> plain_controllers = new()
   {
      [1] = SongFormat.MOD_DEPTH, [10] = SongFormat.PAN, [20] = SongFormat.BEND_RANGE, [21] = SongFormat.LFO_SPEED,
      [22] = SongFormat.MOD_TYPE, [24] = SongFormat.FINE_TUNE, [26] = SongFormat.LFO_DELAY,
   };

   private readonly MidiOptions options;
   private readonly int volume;
   private MidiTrackCode made = new();
   private string? last_command;
   private bool keeps_command;
   private int last_key = NONE;
   private int last_velocity = NONE;
   private bool key_changed;
   private bool is_in_pattern;
   private long selected;
   private long operation;
   private long address;
   private long label;
   private int block;

   /// <summary>Prepares writing. What a controller chose stays from one track to the next.</summary>
   public MidiTrackWriter(MidiOptions options)
   {
      this.options = options;
      volume = (int)options.volume;
   }

   /// <summary>Writes a track.</summary>
   /// <param name="events">Its events.</param>
   /// <param name="wait">What to wait first.</param>
   public MidiTrackCode write(List<MidiEvent> events, long wait)
   {
      made = new MidiTrackCode();
      reset();
      MidiEvent? first = events.Find(e => e.kind == MidiKind.note ||
                                          (e.kind == MidiKind.controller && e.first == CONTROL_VOLUME));

      if (first is null or { kind: MidiKind.note })
      {
         // Nothing sets the volume before the first note.
         write_plain(SongFormat.VOLUME, volume);
      }

      write_wait(wait);
      write_plain(SongFormat.TRANSPOSE, 0);
      int loop_block = 0;

      for (int i = 0; events[i].kind != MidiKind.end; i++)
      {
         MidiEvent e = events[i];
         end_pattern(e);

         if (e.kind is MidiKind.loop_end or MidiKind.loop_end_begin)
         {
            write_plain(SongFormat.JUMP);
            write_target((MidiLabel.block, loop_block));
         }

         if (e.kind == MidiKind.pattern)
         {
            write_plain(SongFormat.CALL);
            write_target((MidiLabel.pattern, e.second));

            while (!events[i + 1].is_boundary)
            {
               i++;
            }

            reset();
            continue;
         }

         write_event(e);
         loop_block = e.kind is MidiKind.loop_begin or MidiKind.loop_end_begin ? block : loop_block;
      }

      write_plain(SongFormat.END);
      return made;
   }

   private void write_event(MidiEvent e)
   {
      switch (e.kind)
      {
         case MidiKind.note:
            write_note(e);
            break;

         case MidiKind.end_of_tie:
            write_note_end(e);
            break;

         case MidiKind.label or MidiKind.loop_end or MidiKind.loop_end_begin or MidiKind.loop_begin:
            block = e.first + 1;
            write_label((MidiLabel.block, block), e.time);
            break;

         case MidiKind.whole_note_mark:
            if ((e.second & MidiPatterns.IS_CALLED) != 0)
            {
               write_label((MidiLabel.pattern, e.second & (MidiPatterns.IS_CALLED - 1)), 0);
               is_in_pattern = true;
            }

            write_wait(e.time);
            break;

         case MidiKind.tempo:
            write_plain(SongFormat.TEMPO, MidiTempo.beats_per_minute(e.second) * options.factor / TEMPO_DIVISOR);
            write_wait(e.time);
            break;

         case MidiKind.program:
            write_running(e.time, SongFormat.PROGRAM, e.first);
            break;

         case MidiKind.bend:
            write_running(e.time, SongFormat.BEND, e.second);
            break;

         case MidiKind.controller:
            write_controller(e);
            break;

         default:
            write_wait(e.time);
            break;
      }
   }

   private void write_note(MidiEvent e)
   {
      bool is_held = e.second == NONE;
      int length = is_held ? NONE : MidiTiming.round_down(e.second);
      long extra = options.exact_gate && !is_held ? e.second - length : 0;
      int velocity = MidiTiming.round_velocity(e.first);
      int command = SongFormat.NOTE_FIRST + (is_held ? 0 : length_index(length));
      bool is_new_key = !options.compress || e.note != last_key;
      bool is_new_velocity = !options.compress || velocity != last_velocity;
      last_command = keeps_command ? last_command : null;
      keeps_command = false;
      List<long> arguments = [];

      if (is_new_key || is_new_velocity || extra > 0)
      {
         last_key = e.note;
         arguments.Add(e.note);

         if (is_new_velocity || extra > 0)
         {
            last_velocity = velocity;
            arguments.Add(velocity);
         }

         if (extra > 0)
         {
            arguments.Add(extra);
         }
      }

      write_command(e.time, $"NOTE{length}", command, arguments);
      key_changed = is_new_key;
   }

   private void write_note_end(MidiEvent e)
   {
      bool is_new_key = e.note != last_key;

      if (!is_new_key || !key_changed)
      {
         last_command = null;
      }

      bool needs_key = is_new_key || !options.compress;
      last_key = e.note;
      write_command(e.time, "NOTE_OFF", SongFormat.NOTE_OFF, needs_key ? [e.note] : []);
      key_changed = is_new_key;
   }

   private void write_controller(MidiEvent e)
   {
      long value = e.second;

      if (plain_controllers.TryGetValue(e.first, out int command))
      {
         write_running(e.time, command, value);
         return;
      }

      switch (e.first)
      {
         case CONTROL_VOLUME:
            write_running(e.time, SongFormat.VOLUME, value * volume / VOLUME_MAX);
            return;

         case 12 or 16:
            write_variable(value);
            break;

         case 13:
            operation = value;
            break;

         case 14:
            address = value;
            break;

         case 15:
            label = value;
            break;

         case 17:
            write_label((MidiLabel.var, value), e.time);
            return;

         case 29 or 31 when selected is SELECT_ECHO_VOLUME or SELECT_ECHO_LENGTH:
            // An extended command is always written in full.
            last_command = null;
            write_command(e.time, "EXT", SongFormat.EXTENDED,
                          [selected == SELECT_ECHO_VOLUME ? ECHO_VOLUME : ECHO_LENGTH, value]);
            return;

         case 30:
            // The player's own converter does not wait here either.
            selected = value;
            return;

         case 33 or 39:
            write_plain(SongFormat.PRIORITY, value);
            break;
      }

      write_wait(e.time);
   }

   private void write_variable(long value)
   {
      if (operation >= SongFormat.VARIABLE_OPERATIONS)
      {
         return;
      }

      write_plain(SongFormat.VARIABLE, operation, address, value);

      if (operation >= SongFormat.VARIABLE_FIRST_JUMP)
      {
         write_target((MidiLabel.var, label));
      }
   }

   private void end_pattern(MidiEvent e)
   {
      if (!e.is_boundary)
      {
         return;
      }

      if (is_in_pattern)
      {
         write_plain(SongFormat.RETURN);
      }

      is_in_pattern = false;
   }

   private void reset()
   {
      last_velocity = NONE;
      last_key = NONE;
      key_changed = false;
      keeps_command = false;
      last_command = null;
      is_in_pattern = false;
   }

   private void write_label((MidiLabel kind, long number) name, long wait)
   {
      if (!made.labels.TryAdd(name, made.code.Count))
      {
         throw new ManifestError($"label {MidiTrackCode.shown(name)} defined twice");
      }

      write_wait(wait);
      reset();
   }

   private void write_target((MidiLabel kind, long number) name)
   {
      made.targets.Add((made.code.Count, name));
      made.code.AddRange(new byte[SongFormat.TARGET_BYTES]);
   }

   private void write_running(long wait, int command, long value)
   {
      write_command(wait, SongFormat.name_of(command)!, command, [value]);
   }

   // A command whose byte is left out when it was the last one. Without arguments it cannot be.
   private void write_command(long wait, string name, int command, List<long> arguments)
   {
      if (arguments.Count == 0 || !options.compress || last_command != name)
      {
         write(command);
         last_command = name;
      }

      write([.. arguments]);
      write_wait(wait);
   }

   private void write_plain(params ReadOnlySpan<long> values)
   {
      write(values);
      keeps_command = true;
      key_changed = true;
   }

   private void write_wait(long ticks)
   {
      if (ticks > 0)
      {
         write_plain(SongFormat.WAIT_FIRST + length_index(ticks));
      }
   }

   private void write(params ReadOnlySpan<long> values)
   {
      foreach (long value in values)
      {
         made.code.Add(value is >= 0 and <= byte.MaxValue
            ? (byte)value : throw new ManifestError($"byte value {value} out of range"));
      }
   }

   private static int length_index(long ticks)
   {
      int index = SongFormat.LENGTHS.TakeWhile(n => n != ticks).Count();
      return index < SongFormat.LENGTHS.Count
         ? index : throw new ManifestError($"{ticks} ticks is not a length of the table");
   }
}
