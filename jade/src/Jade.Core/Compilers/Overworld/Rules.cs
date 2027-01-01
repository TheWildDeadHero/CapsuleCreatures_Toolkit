using System.Collections.Frozen;
using System.Text;
using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>Words and small checks the world's compilers share.</summary>
public static partial class Rules
{
   /// <summary>The four directions, in the engine's order.</summary>
   public static readonly IReadOnlyList<string> DIRECTIONS = ["down", "up", "left", "right"];

   /// <summary>Highest elevation of a cell.</summary>
   public const int MAX_ELEVATION = 15;

   /// <summary>A "no flag", "no script" or "no variable" id.</summary>
   public const int NONE = 0xFFFF;

   /// <summary>Lowest map coordinate.</summary>
   public const int MIN_COORDINATE = short.MinValue;

   /// <summary>Highest map coordinate.</summary>
   public const int MAX_COORDINATE = short.MaxValue;

   /// <summary>Lowest coordinate of an event's or object's cell.</summary>
   public const int MIN_CELL = -16384;

   /// <summary>Highest coordinate of an event's or object's cell.</summary>
   public const int MAX_CELL = 16383;

   /// <summary>Prefix of a sprite reference.</summary>
   public const string SPRITE = "sprite:";

   /// <summary>Prefix of a door reference.</summary>
   public const string DOOR = "door:";

   /// <summary>Whether a text is an identifier: letters, digits and underscores, no digit first.</summary>
   public static bool is_identifier(string? text)
   {
      return text is { Length: > 0 } && (text[0] == '_' || char.IsLetter(text[0])) &&
             text.All(c => c == '_' || char.IsLetterOrDigit(c));
   }

   /// <summary>Whether a text is a name of the worlds tree: ASCII letters, digits and underscores, a letter first.
   /// </summary>
   public static bool is_plain_name(string? text) => text is not null && plain_name().IsMatch(text);

   /// <summary>Whether a value counts as true where the engine's tools only ask for "something".</summary>
   public static bool is_set(object? value)
   {
      return value switch
      {
         null => false,
         bool flag => flag,
         long number => number != 0,
         double number => number != 0,
         string text => text.Length > 0,
         JsonArray list => list.Count > 0,
         JsonObject entries => entries.Count > 0,
         _ => true,
      };
   }

   /// <summary>Whether a list holds a value that is a text.</summary>
   public static bool holds(this IReadOnlyCollection<string> names, object? value)
   {
      return value is string text && names.Contains(text);
   }

   /// <summary>The position of a name, or -1.</summary>
   public static int position(this IReadOnlyList<string> names, object? value)
   {
      for (int i = 0; value is string && i < names.Count; i++)
      {
         if (names[i].Equals(value))
         {
            return i;
         }
      }

      return -1;
   }

   /// <summary>Names one after the other, or a remark when there are none.</summary>
   public static string listed(this IReadOnlyCollection<string> names, string none = "none declared")
   {
      return names.Count > 0 ? string.Join(", ", names) : none;
   }

   /// <summary>Whether a list holds only texts that aren't empty, each once.</summary>
   public static bool are_distinct_names(JsonArray list)
   {
      return list.All(n => n is string { Length: > 0 }) && list.Distinct().Count() == list.Count;
   }

   /// <summary>True or false, or a default when the key is missing.</summary>
   public static bool flag(JsonObject from, string key, bool missing, string message)
   {
      return from.get(key, missing) as bool? ?? throw new ManifestError(message);
   }

   /// <summary>Refuses anything but an object with known keys.</summary>
   public static JsonObject keys(object? value, FrozenSet<string> allowed, string where)
   {
      return Manifests.check_keys(value, allowed, where);
   }

   /// <summary>The [x, y] an event or object stands on.</summary>
   public static (int x, int y) cell(JsonObject entry, string where)
   {
      if (entry.array("at") is not { Count: 2 } at)
      {
         throw new ManifestError($"{where}: at must be [x, y]");
      }

      return (Manifests.integer(at[0], MIN_CELL, MAX_CELL, $"{where} at"),
              Manifests.integer(at[1], MIN_CELL, MAX_CELL, $"{where} at"));
   }

   /// <summary>The key of an asset reference such as "sprite:HERO".</summary>
   public static uint key_of(string reference, string where)
   {
      string[] parts = reference.Split(':', 2);
      return parts.Length == 2 ? Manifests.asset_key(parts[0], parts[1], where) : throw new ManifestError(
         $"{where}: asset reference must be 'namespace:NAME', got {JsonText.repr(reference)}");
   }

   /// <summary>A name as a part of a C++ identifier: capitals, everything else as underscores.</summary>
   public static string id_name(string name)
   {
      StringBuilder text = new();

      foreach (Rune c in name.EnumerateRunes())
      {
         text.Append(c.IsAscii && Rune.IsLetterOrDigit(c) ? c.ToString().ToUpperInvariant() : "_");
      }

      return text.Length > 0 ? text.ToString() : "_";
   }

   /// <summary>A value as Python's str() writes it.</summary>
   public static string text_of(object? value) => value as string ?? JsonText.repr(value);

   [GeneratedRegex(@"^[A-Za-z][A-Za-z0-9_]*\z")]
   private static partial Regex plain_name();
}
