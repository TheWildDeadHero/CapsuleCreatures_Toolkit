using System.Numerics;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>How a MIDI file becomes a song.</summary>
public sealed partial record MidiOptions
{
   /// <summary>Ticks of a quarter note.</summary>
   public const int CLOCKS_PER_BEAT = 24;

   /// <summary>How much finer the finer ticks are.</summary>
   public const int FINE_FACTOR = 2;

   private const int DEFAULT_VOLUME = 127;
   private const int WORD_HEAD = 2;
   private const string FLAGS = "EXN";
   private const string VALUES = "GLPRV";
   private const string SET_PREFIX = "instruments:";

   /// <summary>The song's volume, 127 for unchanged.</summary>
   public BigInteger volume { get; set; } = DEFAULT_VOLUME;

   /// <summary>Its instrument set.</summary>
   public string instruments { get; set; } = "instruments:dummy";

   /// <summary>Its priority.</summary>
   public BigInteger priority { get; set; } = 0;

   /// <summary>The echo it sets, or null to leave it.</summary>
   public BigInteger? reverb { get; set; }

   /// <summary>1, or 2 for ticks half as long.</summary>
   public int factor { get; set; } = 1;

   /// <summary>Whether notes keep their exact length.</summary>
   public bool exact_gate { get; set; }

   /// <summary>Whether what repeats is left out.</summary>
   public bool compress { get; set; } = true;

   /// <summary>The song's name, or null for the caller's.</summary>
   public string? name { get; set; }

   /// <summary>Reads options written as a command line has them.</summary>
   /// <exception cref="ManifestError">One is unknown or has no value.</exception>
   public static MidiOptions parse(string text)
   {
      string[] words = text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries);
      MidiOptions options = new();

      for (int i = 0; i < words.Length; i++)
      {
         string word = words[i];

         if (!word.StartsWith('-') || word.Length == 1)
         {
            // A file's name.
            continue;
         }

         char letter = char.ToUpperInvariant(word[1]);

         if (FLAGS.Contains(letter))
         {
            options.set_flag(letter);
            continue;
         }

         if (!VALUES.Contains(letter))
         {
            throw new ManifestError($"unknown option {JsonText.repr(word)}");
         }

         if (word.Length == WORD_HEAD && i + 1 == words.Length)
         {
            throw new ManifestError($"{word}: missing value");
         }

         options.set_value(letter, word.Length > WORD_HEAD ? word[WORD_HEAD..] : words[++i]);
      }

      return options;
   }

   /// <summary>The options of a manifest's song: its "options" text, then its own fields.</summary>
   /// <exception cref="ManifestError">One is wrong.</exception>
   public static MidiOptions of(JsonObject entry)
   {
      MidiOptions options = parse(PythonValues.text_of(entry.get("options", "")));

      if (entry.ContainsKey("volume"))
      {
         options.volume = whole(entry.get("volume")) ?? throw new ManifestError("'volume' must be an integer");
      }

      if (entry.ContainsKey("priority"))
      {
         options.priority = whole(entry.get("priority")) ?? throw new ManifestError("'priority' must be an integer");
      }

      if (entry.TryGetValue("reverb", out object? reverb))
      {
         options.reverb = reverb is null
            ? null : whole(reverb) ?? throw new ManifestError("'reverb' must be an integer or null");
      }

      if (entry.ContainsKey("instruments"))
      {
         options.instruments = PythonValues.text_of(entry.get("instruments"));
      }

      if (entry.TryGetValue("clocks_per_beat", out object? clocks))
      {
         const int FINE_CLOCKS = CLOCKS_PER_BEAT * FINE_FACTOR;
         options.factor = clocks switch
         {
            (long)CLOCKS_PER_BEAT or (double)CLOCKS_PER_BEAT => 1,
            (long)FINE_CLOCKS or (double)FINE_CLOCKS => FINE_FACTOR,
            _ => throw new ManifestError($"'clocks_per_beat' must be {CLOCKS_PER_BEAT} or {FINE_CLOCKS}"),
         };
      }

      options.exact_gate = PythonValues.is_true(entry.get("exact_gate", options.exact_gate));
      options.compress = PythonValues.is_true(entry.get("compress", options.compress));
      return options;
   }

   /// <summary>The options as a command line has them.</summary>
   public string text()
   {
      string sign = volume.Sign < 0 ? "-" : "";
      string digits = BigInteger.Abs(volume).ToString().PadLeft(3 - sign.Length, '0');
      List<string> words = [$"-V{sign}{digits}", $"-G{instruments[(instruments.IndexOf(':') + 1)..]}", $"-P{priority}"];

      if (reverb is not null)
      {
         words.Add($"-R{reverb}");
      }

      if (factor != 1)
      {
         words.Add("-X");
      }

      if (exact_gate)
      {
         words.Add("-E");
      }

      if (!compress)
      {
         words.Add("-N");
      }

      return string.Join(" ", words);
   }

   private static BigInteger? whole(object? value)
   {
      return value is long or bool or BigInteger ? PythonValues.whole(value) : null;
   }

   private void set_flag(char letter)
   {
      switch (letter)
      {
         case 'E':
            exact_gate = true;
            break;

         case 'X':
            factor = FINE_FACTOR;
            break;

         default:
            compress = false;
            break;
      }
   }

   private void set_value(char letter, string value)
   {
      switch (letter)
      {
         case 'G':
            instruments = SET_PREFIX + (value.StartsWith('_') ? value[1..] : value);
            break;

         case 'L':
            name = value;
            break;

         case 'P':
            priority = number(value, letter);
            break;

         case 'R':
            reverb = number(value, letter);
            break;

         default:
            volume = number(value, letter);
            break;
      }
   }

   private static BigInteger number(string text, char letter)
   {
      Match found = leading_number().Match(text);
      return found.Success ? BigInteger.Parse(found.Value.Trim())
         : throw new ManifestError($"-{letter}: not a number: {JsonText.repr(text)}");
   }

   [GeneratedRegex(@"^\s*[+-]?[0-9]+")]
   private static partial Regex leading_number();
}
