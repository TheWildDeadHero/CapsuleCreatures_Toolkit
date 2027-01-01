using System.Numerics;
using System.Text.Json;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Bestiaries;

/// <summary>The values of a bestiary as the user reads and types them.</summary>
public static class BestiaryTexts
{
   /// <summary>What stands for no value.</summary>
   public const string NONE = "-";

   private const int PERCENT = 100;
   private const char SEPARATOR = ',';
   private const char FLAG_SEPARATOR = '+';
   private const string LEAST = ">=";
   private const string JOINED = ", ";

   /// <summary>The names in a text, separated by commas.</summary>
   public static List<string> split(string text, char separator = SEPARATOR)
   {
      return text.Trim() is "" or NONE
         ? []
         : text.Split(separator, StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries).ToList();
   }

   // -- values ----------------------------------------------------------------------------------------------------

   /// <summary>A parameter's value as its text says.</summary>
   /// <param name="declaration">The parameter.</param>
   /// <param name="text">The text.</param>
   /// <exception cref="DocumentError">It is no number where one is needed.</exception>
   public static object parse_value(JsonObject declaration, string text)
   {
      return declaration.text("kind") switch
      {
         TEXT => text,
         LIST => new JsonArray(split(text).Select(item => declaration.text("of") == FLAGS
            ? new JsonArray(split(item, FLAG_SEPARATOR))
            : scalar(declaration.text("of"), item))),
         string kind => scalar(kind, text),
         null => text.Trim(),
      };
   }

   /// <summary>A parameter's value as text.</summary>
   public static string format_value(JsonObject declaration, object? value)
   {
      return value switch
      {
         null => "",
         JsonArray list when declaration.text("kind") is FLAGS or LIST => string.Join(JOINED, list.Select(
            item => item is JsonArray flags && declaration.text("of") == FLAGS
               ? string.Join(FLAG_SEPARATOR, flags.Select(Rules.text_of))
               : Rules.text_of(item))),
         _ => Rules.text_of(value),
      };
   }

   /// <summary>An entry's value for the table: its own, else the default in brackets.</summary>
   public static string shown_value(this Bestiary bestiary, string key, string parameter)
   {
      JsonObject declaration = bestiary.parameter(parameter);
      return bestiary.value(key, parameter) is object own ? format_value(declaration, own)
           : declaration.get("default") is object given ? $"({format_value(declaration, given)})"
           : "";
   }

   private static object scalar(string? kind, string text)
   {
      return kind switch
      {
         NUMBER => whole(text) ?? throw new DocumentError($"a number, got {JsonText.repr(text)}"),
         FLAGS => new JsonArray(split(text, text.Contains(FLAG_SEPARATOR) ? FLAG_SEPARATOR : SEPARATOR)),
         _ => text.Trim(),
      };
   }

   /// <summary>A whole number as manifests hold it, or null.</summary>
   public static object? whole(string text)
   {
      return PythonText.parse_integer(text) switch
      {
         null => null,
         { } number when number >= long.MinValue && number <= long.MaxValue => (long)number,
         { } number => number,
      };
   }

   // -- shares ----------------------------------------------------------------------------------------------------

   /// <summary>A tier's least share: "20%" and "1/5" stay texts, 0.2 and 0 are numbers.</summary>
   public static object parse_share(string text)
   {
      string trimmed = text.Trim();

      if (trimmed.Length == 0)
      {
         throw new DocumentError("a tier needs a min: the least share of a table, e.g. 20%, 1/5, 0.2 or 0");
      }

      try
      {
         return JsonText.parse(trimmed) is object number and (long or double or BigInteger) ? number : trimmed;
      }
      catch (JsonException)
      {
         return trimmed;
      }
   }

   /// <summary>A tier's least share as text.</summary>
   public static string format_share(object? value) => value as string ?? JsonText.format_flat(value);

   /// <summary>A share as "12.5%".</summary>
   public static string percent(Fraction share)
   {
      return PythonText.one_decimal(share.to_double() * PERCENT).TrimEnd('0').TrimEnd('.') + "%";
   }

   // -- conditions ------------------------------------------------------------------------------------------------

   /// <summary>A reveal rule's condition: "seen", "caught", "COUNTER>=N" and "research_level>=N", with commas.</summary>
   public static object parse_when(string text)
   {
      string word_list = string.Join(JOINED, BestiaryReveal.words);
      List<object> conditions = split(text).Select(object (part) =>
      {
         int mark = part.IndexOf(LEAST, StringComparison.Ordinal);

         if (mark < 0)
         {
            return BestiaryReveal.words.Contains(part) ? part : throw new DocumentError(
               $"{JsonText.repr(part)}: a condition is {word_list}, COUNTER{LEAST}N or {RESEARCH_LEVEL}{LEAST}N");
         }

         string counter = part[..mark].Trim();
         object least = whole(part[(mark + LEAST.Length)..]) ?? throw new DocumentError(
            $"{JsonText.repr(part)}: COUNTER{LEAST}N takes a whole number");
         return counter == RESEARCH_LEVEL
            ? new JsonObject { [RESEARCH_LEVEL] = least }
            : new JsonObject { ["param"] = counter, [AT_LEAST] = least };
      }).ToList();
      return conditions.Count switch
      {
         0 => throw new DocumentError($"a rule needs a condition: {word_list} or COUNTER{LEAST}N"),
         1 => conditions[0],
         _ => new JsonArray(conditions),
      };
   }

   /// <summary>A reveal rule's condition as text.</summary>
   public static string format_when(object? when)
   {
      return string.Join(JOINED, (when as JsonArray ?? [when]).Select(condition => condition switch
      {
         JsonObject asked when asked.ContainsKey(RESEARCH_LEVEL) =>
            $"{RESEARCH_LEVEL}{LEAST}{Rules.text_of(asked.get(RESEARCH_LEVEL))}",
         JsonObject asked => $"{Rules.text_of(asked.get("param"))}{LEAST}{Rules.text_of(asked.get(AT_LEAST))}",
         _ => Rules.text_of(condition),
      }));
   }

   /// <summary>Counters for a preview: "COUNTER=N, ...".</summary>
   public static Dictionary<string, long> parse_counters(string text)
   {
      Dictionary<string, long> counters = [];

      foreach (string part in split(text))
      {
         int mark = part.IndexOf('=');
         counters[(mark < 0 ? part : part[..mark]).Trim()] =
            mark >= 0 && whole(part[(mark + 1)..]) is long value ? value : throw new DocumentError(
               $"{JsonText.repr(part)}: COUNTER=N with a whole number");
      }

      return counters;
   }

   // -- numbers ---------------------------------------------------------------------------------------------------

   /// <summary>Whole numbers separated by commas.</summary>
   /// <param name="text">The text.</param>
   /// <param name="what">What they are, for a refusal.</param>
   public static JsonArray parse_numbers(string text, string what)
   {
      return new JsonArray(split(text).Select(part => whole(part) ?? throw new DocumentError(
         $"{what}: whole numbers joined with ',', got {JsonText.repr(text)}")));
   }

   /// <summary>A task's points: a number for every step, or one per step.</summary>
   public static object parse_points(string text)
   {
      JsonArray numbers = parse_numbers(text, "points");
      return numbers.Count switch
      {
         0 => throw new DocumentError("points: a number, or one number per step"),
         1 => numbers[0]!,
         _ => numbers,
      };
   }

   /// <summary>Numbers as text.</summary>
   public static string format_numbers(object? value)
   {
      return value is null ? "" : string.Join(JOINED, (value as JsonArray ?? [value]).Select(Rules.text_of));
   }
}
