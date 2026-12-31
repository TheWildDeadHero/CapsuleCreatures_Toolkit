using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio;

/// <summary>A song's bytes.</summary>
/// <param name="data">The commands of all tracks.</param>
/// <param name="tracks">Where each track starts.</param>
public sealed record AssembledSong(byte[] data, IReadOnlyList<int> tracks);

/// <summary>Makes a song from its listing: a command per line, "@name:" labels, "#" and ";" comments.</summary>
public sealed partial class SongAssembler
{
   /// <summary>Most tracks of a song.</summary>
   public const int MAX_TRACKS = 16;

   private const int LABEL_MARKS = 2;
   private const int VARIABLE_ARGUMENTS = 3;
   private const string NOTE_USE = "NOTE <ticks> [key [vVEL [+EXTRA]]]";
   private readonly List<byte> made = [];
   private readonly List<int> tracks = [];
   private readonly Dictionary<string, int> labels = [];
   private readonly List<(int at, string name, string where)> targets = [];
   private int? running;
   private string where = "";

   private SongAssembler()
   {
   }

   /// <summary>Makes a song.</summary>
   /// <param name="text">The listing.</param>
   /// <param name="name">What messages call it.</param>
   /// <exception cref="ManifestError">A line is wrong; the message names it.</exception>
   public static AssembledSong assemble(string text, string name = "song")
   {
      SongAssembler assembler = new();
      string[] lines = line_ends().Split(text);

      for (int i = 0; i < lines.Length; i++)
      {
         assembler.where = $"{name}:{i + 1}";
         assembler.add_line(lines[i].Split('#', ';')[0].Trim());
      }

      return assembler.finish(name);
   }

   private AssembledSong finish(string name)
   {
      foreach ((int at, string label, string place) in targets)
      {
         if (!labels.TryGetValue(label, out int target))
         {
            throw new ManifestError($"{place}: unknown label @{label}");
         }

         // A song that is too long is refused below.
         made[at] = (byte)target;
         made[at + 1] = (byte)(target >> 8);
      }

      if (tracks.Count == 0 && made.Count > 0)
      {
         tracks.Add(0);
      }

      if (tracks.Count > MAX_TRACKS)
      {
         throw new ManifestError($"{name}: {tracks.Count} tracks (at most {MAX_TRACKS})");
      }

      return made.Count <= ushort.MaxValue
         ? new AssembledSong([.. made], tracks)
         : throw new ManifestError($"{name}: {made.Count} bytes (targets are u16)");
   }

   private void add_line(string line)
   {
      if (line.Length == 0)
      {
         return;
      }

      if (line.StartsWith('@') && line.EndsWith(':'))
      {
         string name = line.Length < LABEL_MARKS ? "" : line[1..^1];

         if (!labels.TryAdd(name, made.Count))
         {
            throw new ManifestError($"{where}: label @{name} defined twice");
         }

         return;
      }

      string[] words = line.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
      add_command(words[0], words[1..]);
   }

   private void add_command(string word, string[] given)
   {
      string name = word.ToUpperInvariant();

      switch (name)
      {
         case "TRACK":
            tracks.Add(made.Count);
            running = null;
            break;

         case "NOTE":
            add_note(given);
            break;

         case "WAIT":
            require(given.Length == 1, "WAIT <ticks>");
            made.Add((byte)(SongFormat.WAIT_FIRST + length_index(given[0])));
            break;

         case "RUN":
            add_running(given);
            break;

         case "BYTES":
            made.AddRange(given.Select(g => (byte)number(g, 0, byte.MaxValue)));
            break;

         case "NOTE_OFF":
            made.Add(SongFormat.NOTE_OFF);
            made.AddRange(given.Take(1).Select(g => (byte)SongFormat.parse_key(g, where)));
            running = SongFormat.NOTE_OFF;
            break;

         case "VAR":
            add_variable(given);
            break;

         default:
            add_named(name, word, given);
            break;
      }
   }

   private void add_note(string[] given)
   {
      require(given.Length > 0, NOTE_USE);
      int code = SongFormat.NOTE_FIRST + length_index(given[0]);
      made.Add((byte)code);
      add_note_arguments(given[1..]);
      running = code;
   }

   private void add_running(string[] given)
   {
      require(running is not null, "RUN with no running command before it");
      require(given.Length > 0, "RUN needs arguments");

      if (SongFormat.is_note(running!.Value))
      {
         add_note_arguments(given);
      }
      else if (running == SongFormat.NOTE_OFF)
      {
         made.Add((byte)SongFormat.parse_key(given[0], where));
      }
      else
      {
         made.AddRange(given.Select(g => (byte)number(g, 0, SongFormat.ARGUMENT_MAX)));
      }
   }

   private void add_note_arguments(string[] given)
   {
      for (int i = 0; i < given.Length; i++)
      {
         require(i < SongFormat.NOTE_ARGUMENTS, "at most key, velocity and gate extra");
         string text = given[i];

         if (i == 0)
         {
            made.Add((byte)SongFormat.parse_key(text, where));
            continue;
         }

         char mark = i == 1 ? 'v' : '+';
         made.Add((byte)number(text.StartsWith(mark) ? text[1..] : text, 0, SongFormat.ARGUMENT_MAX));
      }
   }

   private void add_variable(string[] given)
   {
      require(given.Length is VARIABLE_ARGUMENTS or VARIABLE_ARGUMENTS + 1, "VAR op addr data [@target]");
      int operation = (int)number(given[0], 0, SongFormat.VARIABLE_OPERATIONS - 1);
      bool has_target = given.Length > VARIABLE_ARGUMENTS;
      made.AddRange([SongFormat.VARIABLE, (byte)operation, (byte)number(given[1], 0, SongFormat.VARIABLES - 1),
                     (byte)number(given[2], 0, byte.MaxValue)]);
      require(operation >= SongFormat.VARIABLE_FIRST_JUMP == has_target,
              $"VAR ops {SongFormat.VARIABLE_FIRST_JUMP}-{SongFormat.VARIABLE_OPERATIONS - 1} (and only they) take a " +
              "target");

      if (has_target)
      {
         add_target(given[VARIABLE_ARGUMENTS]);
      }
   }

   private void add_named(string name, string word, string[] given)
   {
      if (SongFormat.EXTENDED_COMMANDS.TryGetValue(name, out SongCommand? extended))
      {
         require(given.Length == 1, $"{name} <value>");
         made.AddRange([SongFormat.EXTENDED, extended.code]);
         BigInteger value = SongFormat.parse_number(given[0], where);
         add_number(extended.arguments[0], value);
         running = SongFormat.EXTENDED;
         return;
      }

      if (!SongFormat.COMMANDS.TryGetValue(name, out SongCommand? command))
      {
         throw new ManifestError($"{where}: unknown command {JsonText.repr(word)}");
      }

      require(given.Length == command.arguments.Length, $"{name} takes {command.arguments.Length} argument(s)");
      made.Add(command.code);

      for (int i = 0; i < given.Length; i++)
      {
         add_argument(command, command.arguments[i], given[i]);
      }

      if (SongFormat.is_running(command.code))
      {
         running = command.code;
      }
   }

   private void add_argument(SongCommand command, SongArgument kind, string text)
   {
      if (kind == SongArgument.target)
      {
         add_target(text);
      }
      else if (kind == SongArgument.signed_byte)
      {
         made.Add((byte)(sbyte)number(text, sbyte.MinValue, sbyte.MaxValue));
      }
      else
      {
         int highest = command.code == SongFormat.PROGRAM ? SongFormat.ARGUMENT_MAX : byte.MaxValue;
         made.Add((byte)number(text, 0, highest));
      }
   }

   private void add_number(SongArgument kind, BigInteger value)
   {
      int size = SongFormat.bytes_of(kind);
      long highest = (1L << (size * 8)) - 1;
      uint number = (uint)in_range(value, 0, highest);

      for (int i = 0; i < size; i++)
      {
         made.Add((byte)(number >> (i * 8)));
      }
   }

   private void add_target(string text)
   {
      require(text.StartsWith('@'), $"a target is @label, got {JsonText.repr(text)}");
      targets.Add((made.Count, text[1..], where));
      made.AddRange(new byte[SongFormat.TARGET_BYTES]);
   }

   private int length_index(string text)
   {
      BigInteger ticks = SongFormat.parse_number(text, where);
      IReadOnlyList<int> lengths = SongFormat.LENGTHS;
      int index = lengths.TakeWhile(n => n != ticks).Count();
      require(index < lengths.Count, $"{ticks} ticks is not a length ({string.Join(", ", lengths)})");
      return index;
   }

   private BigInteger number(string text, long lowest, long highest)
   {
      return in_range(SongFormat.parse_number(text, where), lowest, highest);
   }

   private BigInteger in_range(BigInteger value, long lowest, long highest)
   {
      require(value >= lowest && value <= highest, $"{value} out of {lowest}-{highest}");
      return value;
   }

   private void require(bool holds, string message)
   {
      if (!holds)
      {
         throw new ManifestError($"{where}: {message}");
      }
   }

   [GeneratedRegex("\r\n|[\n\r\v\f\u001C-\u001E\u0085\u2028\u2029]")]
   private static partial Regex line_ends();
}
