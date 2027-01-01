using System.Collections.Frozen;
using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Compilers.Audio;

/// <summary>What follows a command of a song.</summary>
public enum SongArgument
{
   /// <summary>A byte.</summary>
   byte_value,

   /// <summary>A byte with a sign.</summary>
   signed_byte,

   /// <summary>A place in the song, two bytes.</summary>
   target,

   /// <summary>A number of two bytes.</summary>
   two_bytes,

   /// <summary>A number of four bytes.</summary>
   four_bytes,
}

/// <summary>A command with a name.</summary>
/// <param name="code">Its byte (of an extended command, the byte after the first).</param>
/// <param name="arguments">What follows it.</param>
public sealed record SongCommand(byte code, params SongArgument[] arguments);

/// <summary>The bytes of a song: lengths, commands and the names a listing gives them.</summary>
public static partial class SongFormat
{
   /// <summary>Largest argument that may stand without its command.</summary>
   public const int ARGUMENT_MAX = 0x7F;

   /// <summary>First byte that is a command.</summary>
   public const int COMMAND_FIRST = 0x80;

   /// <summary>First note command.</summary>
   public const int NOTE_FIRST = 0x80;

   /// <summary>First waiting command.</summary>
   public const int WAIT_FIRST = 0xB1;

   /// <summary>Ends a track.</summary>
   public const int END = 0xE2;

   /// <summary>Goes to a place.</summary>
   public const int JUMP = 0xE3;

   /// <summary>Goes to a place and comes back.</summary>
   public const int CALL = 0xE4;

   /// <summary>Comes back from a call.</summary>
   public const int RETURN = 0xE5;

   /// <summary>Goes to a place some times.</summary>
   public const int REPEAT = 0xE6;

   /// <summary>Works on the player's variables.</summary>
   public const int VARIABLE = 0xE7;

   /// <summary>Sets the priority.</summary>
   public const int PRIORITY = 0xE8;

   /// <summary>Sets the speed.</summary>
   public const int TEMPO = 0xE9;

   /// <summary>Shifts the keys.</summary>
   public const int TRANSPOSE = 0xEA;

   /// <summary>Chooses the instrument. It is also the first command whose byte may be left out when repeated.</summary>
   public const int PROGRAM = 0xEB;

   /// <summary>Sets the volume.</summary>
   public const int VOLUME = 0xEC;

   /// <summary>Sets the side.</summary>
   public const int PAN = 0xED;

   /// <summary>Bends the pitch.</summary>
   public const int BEND = 0xEE;

   /// <summary>Sets how far bending goes.</summary>
   public const int BEND_RANGE = 0xEF;

   /// <summary>Sets the vibrato's speed.</summary>
   public const int LFO_SPEED = 0xF0;

   /// <summary>Sets when the vibrato starts.</summary>
   public const int LFO_DELAY = 0xF1;

   /// <summary>Sets the vibrato's depth.</summary>
   public const int MOD_DEPTH = 0xF2;

   /// <summary>Sets what the vibrato changes.</summary>
   public const int MOD_TYPE = 0xF3;

   /// <summary>Tunes.</summary>
   public const int FINE_TUNE = 0xF4;

   /// <summary>Starts an extended command.</summary>
   public const int EXTENDED = 0xF5;

   /// <summary>Ends a held note.</summary>
   public const int NOTE_OFF = 0xF6;

   /// <summary>First byte that is no command yet.</summary>
   public const int RESERVED_FIRST = 0xF7;

   /// <summary>Operations of a variable command.</summary>
   public const int VARIABLE_OPERATIONS = 18;

   /// <summary>The first operation that jumps.</summary>
   public const int VARIABLE_FIRST_JUMP = 6;

   /// <summary>Variables of a player.</summary>
   public const int VARIABLES = 16;

   /// <summary>Most arguments of a note: key, velocity, extra ticks.</summary>
   public const int NOTE_ARGUMENTS = 3;

   /// <summary>Bytes of a target.</summary>
   public const int TARGET_BYTES = 2;

   /// <summary>The highest key.</summary>
   public const int MAX_KEY = 127;

   /// <summary>Keys of an octave.</summary>
   public const int OCTAVE = 12;

   private const int LOWEST_OCTAVE = 1;
   private const int SHORT_LENGTHS = 25;
   private const int WHOLE_NOTE = 96;
   private static readonly int[] length_steps = [4, 6];
   private static readonly string[] key_names = ["c", "cs", "d", "ds", "e", "f", "fs", "g", "gs", "a", "as", "b"];
   private const string NATURAL_KEYS = "c d ef g a b";

   /// <summary>Ticks of each note and waiting command.</summary>
   public static readonly IReadOnlyList<int> LENGTHS =
      [.. Enumerable.Range(0, WHOLE_NOTE + 1).Where(n => n < SHORT_LENGTHS || length_steps.Any(s => n % s == 0))];

   /// <summary>The last note command.</summary>
   public static int note_last => NOTE_FIRST + LENGTHS.Count - 1;

   /// <summary>The last waiting command.</summary>
   public static int wait_last => WAIT_FIRST + LENGTHS.Count - 1;

   /// <summary>The commands with a byte of their own. The variable command's arguments are read by hand.</summary>
   public static readonly IReadOnlyDictionary<string, SongCommand> COMMANDS = new OrderedDictionary<string, SongCommand>
   {
      ["END"] = new(END), ["JUMP"] = new(JUMP, SongArgument.target), ["CALL"] = new(CALL, SongArgument.target),
      ["RETURN"] = new(RETURN), ["REPEAT"] = new(REPEAT, SongArgument.byte_value, SongArgument.target),
      ["VAR"] = new(VARIABLE), ["PRIORITY"] = new(PRIORITY, SongArgument.byte_value),
      ["TEMPO"] = new(TEMPO, SongArgument.byte_value), ["TRANSPOSE"] = new(TRANSPOSE, SongArgument.signed_byte),
      ["PROGRAM"] = new(PROGRAM, SongArgument.byte_value), ["VOLUME"] = new(VOLUME, SongArgument.byte_value),
      ["PAN"] = new(PAN, SongArgument.byte_value), ["BEND"] = new(BEND, SongArgument.byte_value),
      ["BEND_RANGE"] = new(BEND_RANGE, SongArgument.byte_value),
      ["LFO_SPEED"] = new(LFO_SPEED, SongArgument.byte_value), ["LFO_DELAY"] = new(LFO_DELAY, SongArgument.byte_value),
      ["MOD_DEPTH"] = new(MOD_DEPTH, SongArgument.byte_value), ["MOD_TYPE"] = new(MOD_TYPE, SongArgument.byte_value),
      ["FINE_TUNE"] = new(FINE_TUNE, SongArgument.byte_value),
   };

   /// <summary>The extended commands.</summary>
   public static readonly IReadOnlyDictionary<string, SongCommand> EXTENDED_COMMANDS =
      new OrderedDictionary<string, SongCommand>
   {
      ["ECHO_VOLUME"] = new(0, SongArgument.byte_value), ["ECHO_LENGTH"] = new(1, SongArgument.byte_value),
      ["RELEASE"] = new(2, SongArgument.byte_value), ["HOLD"] = new(3, SongArgument.two_bytes),
      ["START_OFFSET"] = new(4, SongArgument.four_bytes), ["ATTACK"] = new(5, SongArgument.byte_value),
      ["DECAY"] = new(6, SongArgument.byte_value), ["SUSTAIN"] = new(7, SongArgument.byte_value),
      ["TONE_LENGTH"] = new(8, SongArgument.byte_value), ["SWEEP"] = new(9, SongArgument.byte_value),
   };

   private static readonly FrozenDictionary<int, string> names =
      COMMANDS.ToFrozenDictionary(c => (int)c.Value.code, c => c.Key);

   private static readonly FrozenDictionary<int, string> extended_names =
      EXTENDED_COMMANDS.ToFrozenDictionary(c => (int)c.Value.code, c => c.Key);

   /// <summary>The name of a command with a byte of its own, or null.</summary>
   public static string? name_of(int code) => names.GetValueOrDefault(code);

   /// <summary>The name of an extended command, or null.</summary>
   public static string? extended_name_of(int code) => extended_names.GetValueOrDefault(code);

   /// <summary>Whether a command is a note.</summary>
   public static bool is_note(int code) => code >= NOTE_FIRST && code < WAIT_FIRST;

   /// <summary>Whether a command waits.</summary>
   public static bool is_wait(int code) => code >= WAIT_FIRST && code < END;

   /// <summary>Whether a command's byte may be left out when it comes again.</summary>
   public static bool is_running(int code) => is_note(code) || (code >= PROGRAM && code < RESERVED_FIRST);

   /// <summary>Bytes of an argument.</summary>
   public static int bytes_of(SongArgument argument)
   {
      return argument switch
      {
         SongArgument.byte_value or SongArgument.signed_byte => 1,
         SongArgument.four_bytes => sizeof(uint),
         _ => sizeof(ushort),
      };
   }

   /// <summary>A key as a listing writes it: 60 is c4.</summary>
   public static string key_name(int key)
   {
      (int octave, int note) = Math.DivRem(key, OCTAVE);
      return $"{key_names[note]}{octave - LOWEST_OCTAVE}";
   }

   /// <summary>A key from its name ("c4", "f#3", "as2") or number.</summary>
   /// <exception cref="ManifestError">It is no key.</exception>
   public static int parse_key(string text, string where)
   {
      Match named = key_pattern().Match(text);
      BigInteger key;

      if (named.Success)
      {
         int note = NATURAL_KEYS.IndexOf(char.ToLowerInvariant(named.Groups["note"].Value[0]));
         int sharp = named.Groups["sharp"].Length;
         key = (BigInteger.Parse(named.Groups["octave"].Value) + LOWEST_OCTAVE) * OCTAVE + note + sharp;
      }
      else
      {
         key = parse_number(text, where);
      }

      return key >= 0 && key <= MAX_KEY
         ? (int)key : throw new ManifestError($"{where}: key {JsonText.repr(text)} out of 0-{MAX_KEY}");
   }

   /// <summary>A number of a listing.</summary>
   /// <exception cref="ManifestError">It is none.</exception>
   public static BigInteger parse_number(string text, string where)
   {
      return PythonText.parse_integer(text) ??
             throw new ManifestError($"{where}: {JsonText.repr(text)} is not a number");
   }

   [GeneratedRegex("^(?<note>[a-gA-G])(?<sharp>[s#]?)(?<octave>-?[0-9]+)$")]
   private static partial Regex key_pattern();
}
