namespace Jade.Core.Compilers.Audio;

/// <summary>A command read from a song's bytes.</summary>
/// <param name="at">Where it starts.</param>
/// <param name="size">Its bytes.</param>
/// <param name="text">It as a listing writes it, without the target.</param>
/// <param name="target">The place it goes to.</param>
/// <param name="error">What is wrong with it.</param>
public sealed record DecodedCommand(int at, int size, string text, int? target = null, string? error = null);

/// <summary>Reads a song's bytes from front to back: listings and checks.</summary>
public sealed class SongDecoder
{
   private readonly byte[] data;
   private readonly List<DecodedCommand> commands = [];
   private int position;
   private int? running;
   private int? target;
   private string? error;

   private SongDecoder(byte[] data)
   {
      this.data = data;
   }

   /// <summary>Every command.</summary>
   public static IReadOnlyList<DecodedCommand> decode(byte[] data)
   {
      SongDecoder decoder = new(data);

      while (decoder.position < data.Length)
      {
         decoder.read_command();
      }

      return decoder.commands;
   }

   /// <summary>A listing the assembler reads.</summary>
   public static string disassemble(byte[] data, IReadOnlyList<int> tracks)
   {
      IReadOnlyList<DecodedCommand> commands = decode(data);
      HashSet<int> labels = [.. commands.Where(c => c.target is not null).Select(c => c.target!.Value)];
      HashSet<int> starts = [.. tracks];
      List<string> lines = [];

      foreach (DecodedCommand command in commands)
      {
         if (starts.Contains(command.at))
         {
            lines.Add("TRACK");
         }

         if (labels.Contains(command.at))
         {
            lines.Add($"@l{command.at}:");
         }

         lines.Add(command.target is int target ? $"{command.text} @l{target}".Replace("  ", " ") : command.text);
      }

      return string.Join("\n", lines) + "\n";
   }

   /// <summary>What is wrong with a song.</summary>
   /// <param name="song">The song.</param>
   /// <param name="where">What messages call it.</param>
   public static List<string> check(AssembledSong song, string where)
   {
      List<string> problems = [];
      byte[] data = song.data;

      if (song.tracks.Count > SongAssembler.MAX_TRACKS)
      {
         problems.Add($"{where}: {song.tracks.Count} tracks (0-{SongAssembler.MAX_TRACKS})");
      }

      foreach (int track in song.tracks)
      {
         if (track < 0 || track >= data.Length)
         {
            problems.Add($"{where}: track offset {track} outside the {data.Length} bytes");
         }
         else if (data[track] < SongFormat.COMMAND_FIRST)
         {
            problems.Add($"{where}: track at {track} starts with an argument byte");
         }
      }

      foreach (DecodedCommand command in decode(data))
      {
         if (command.error is not null)
         {
            problems.Add($"{where}: at {command.at}: {command.error}");
         }

         if (command.target >= data.Length)
         {
            problems.Add($"{where}: at {command.at}: target {command.target} outside the data");
         }
      }

      return problems;
   }

   private void read_command()
   {
      int start = position;
      int command = data[position];
      bool is_run = command < SongFormat.COMMAND_FIRST;
      target = null;
      error = null;

      if (is_run && running is null)
      {
         commands.Add(new DecodedCommand(position, 1, $"BYTES {command}", null,
                                         "argument byte with no running command"));
         position++;
         return;
      }

      if (is_run)
      {
         command = running!.Value;
      }
      else
      {
         position++;
         running = SongFormat.is_running(command) ? command : running;
      }

      string text = command_text(command, is_run);

      if (position > data.Length)
      {
         error ??= "the command runs past the data's end";
      }

      commands.Add(new DecodedCommand(start, Math.Min(position, data.Length) - start, text.Trim(), target, error));
   }

   private string command_text(int command, bool is_run)
   {
      string run = "RUN ";

      if (SongFormat.is_note(command))
      {
         return (is_run ? run : $"NOTE {SongFormat.LENGTHS[command - SongFormat.NOTE_FIRST]} ") + note_text();
      }

      if (SongFormat.is_wait(command))
      {
         return $"WAIT {SongFormat.LENGTHS[command - SongFormat.WAIT_FIRST]}";
      }

      if (command == SongFormat.NOTE_OFF)
      {
         string key = has_argument ? SongFormat.key_name(data[position++]) : "";
         return (is_run ? run : "NOTE_OFF ") + key;
      }

      if (command == SongFormat.EXTENDED)
      {
         return extended_text(is_run);
      }

      if (command == SongFormat.VARIABLE)
      {
         return variable_text();
      }

      if (SongFormat.name_of(command) is string name)
      {
         return (is_run ? run : $"{name} ") + arguments_text(SongFormat.COMMANDS[name]);
      }

      error = $"reserved command byte 0x{command:X2}";
      return $"BYTES {command}";
   }

   private bool has_argument => position < data.Length && data[position] < SongFormat.COMMAND_FIRST;

   private string note_text()
   {
      List<string> parts = [];

      while (parts.Count < SongFormat.NOTE_ARGUMENTS && has_argument)
      {
         int value = data[position++];
         parts.Add(parts.Count switch
         {
            0 => SongFormat.key_name(value),
            1 => $"v{value}",
            _ => $"+{value}",
         });
      }

      return string.Join(" ", parts);
   }

   private string extended_text(bool is_run)
   {
      int? code = position < data.Length ? data[position] : null;
      position++;

      if (code is null || SongFormat.extended_name_of(code.Value) is not string name)
      {
         string shown = code?.ToString() ?? "None";
         error = $"unknown EXT sub-command {shown}";
         return $"BYTES {SongFormat.EXTENDED} {shown}";
      }

      uint value = number(SongFormat.bytes_of(SongFormat.EXTENDED_COMMANDS[name].arguments[0]));

      if (is_run)
      {
         error = "EXT by running status is not written by the assembler";
      }

      return $"{name} {value}";
   }

   private string variable_text()
   {
      uint operation = number(1);
      uint address = number(1);
      uint value = number(1);

      if (operation >= SongFormat.VARIABLE_OPERATIONS)
      {
         error = $"VAR operation {operation} (0-{SongFormat.VARIABLE_OPERATIONS - 1})";
      }
      else if (address >= SongFormat.VARIABLES)
      {
         error = $"VAR address {address} (0-{SongFormat.VARIABLES - 1})";
      }
      else if (operation >= SongFormat.VARIABLE_FIRST_JUMP)
      {
         target = (int)number(SongFormat.TARGET_BYTES);
      }

      return $"VAR {operation} {address} {value}";
   }

   private string arguments_text(SongCommand command)
   {
      List<long> values = [];

      foreach (SongArgument argument in command.arguments)
      {
         uint value = number(SongFormat.bytes_of(argument));

         if (argument == SongArgument.target)
         {
            target = (int)value;
         }
         else
         {
            values.Add(argument == SongArgument.signed_byte ? (sbyte)value : value);
         }
      }

      if (command.code == SongFormat.PROGRAM && values[0] > SongFormat.ARGUMENT_MAX)
      {
         error = $"PROGRAM {values[0]} (0-{SongFormat.ARGUMENT_MAX})";
      }

      return string.Join(" ", values);
   }

   // Bytes past the end count as 0; the caller sees that the position went too far.
   private uint number(int size)
   {
      uint value = 0;

      for (int i = 0; i < size; i++, position++)
      {
         value |= position < data.Length ? (uint)data[position] << (i * 8) : 0;
      }

      return value;
   }
}
