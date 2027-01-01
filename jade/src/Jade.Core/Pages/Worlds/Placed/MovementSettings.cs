using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The settings of an object's movement: what it chooses from, its delays, legs and pace.</summary>
internal static class MovementSettings
{
   private const string CHOICES = "choices";
   private const string LEGS = "legs";
   private const string DEFAULT_FACING = "up";
   private const string DEFAULT_PACE = "walk";
   private const string ANY_CLASS = "";
   private const int TABLE = 4;
   private const int TWO = 2;

   private static readonly string[] counts = [$"{TWO}", $"{TABLE}"];

   private static readonly (string key, string text)[] flags =
   [
      ("watch_runner", "turns to a running player in its sight"), ("clockwise", "turns clockwise"),
      ("keep_facing", "keeps a facing a script gives it"),
   ];

   /// <summary>The settings a movement takes, or null when it takes none.</summary>
   /// <param name="movement">The movement.</param>
   /// <param name="given">Its settings now, or null.</param>
   /// <param name="classes">The world's movement modes.</param>
   /// <param name="set">Called with the new settings; null when all are the defaults.</param>
   public static Column? view(string movement, JsonObject? given, IReadOnlyList<string> classes,
                              Action<JsonObject?> set)
   {
      IReadOnlyList<string> takes = ObjectEdits.arguments_of(movement);

      if (takes.Count == 0)
      {
         return null;
      }

      JsonObject shown = given ?? [];
      List<string> table = directions(shown, takes);

      void change(string key, object? value)
      {
         JsonObject changed = JsonValues.copy_object(shown);
         changed[key] = value;
         set(tidied(changed, takes));
      }

      Node? choice(string key, string label, IReadOnlyList<string> names, string start, string? tip = null)
      {
         return !takes.Contains(key) ? null
            : Choice.of(label, names, shown.text(key) ?? start, name => change(key, name)) with
         {
            tip = tip,
         };
      }

      return new Column([
         takes.Contains(CHOICES)
            ? Choice.of("Choose from", counts, $"{table.Count}",
                        count => change(CHOICES, list(resized(table, int.Parse(count))))) with
            {
               tip = "A turn draws one of 2 or 4 directions (4 may repeat one to weight it)",
            }
            : null,
         takes.Contains(CHOICES) ? table_row("Choices", table, all => change(CHOICES, list(all))) : null,
         takes.Contains(LEGS) ? table_row("Legs", table, all => change(LEGS, list(all))) : null,
         choice("delays", "Delays", ObjectCompiler.DELAYS, ObjectCompiler.DELAYS[0],
                "medium: 32-128 frames between turns; short: 32-80"),
         choice("facing", "Reference facing", Rules.DIRECTIONS, DEFAULT_FACING,
                "The player's moves are turned by the angle from the player's facing at spawn to this"),
         choice("keep_to", "Keeps to", [ANY_CLASS, .. classes], ANY_CLASS,
                "The vehicle class whose terrain the mirror keeps to (none: any cell it may enter)"),
         choice("pace", "Pace", ObjectCompiler.PACES, DEFAULT_PACE),
         .. flags.Where(flag => takes.Contains(flag.key)).Select(
            flag => new Check(flag.text, shown.get(flag.key) is true, on => change(flag.key, on))),
      ]);
   }

   private static Row table_row(string label, List<string> table, Action<List<string>> set)
   {
      return new Row([
         new Label(label),
         .. table.Select((direction, i) => Choice.of(null, Rules.DIRECTIONS, direction, name =>
         {
            List<string> changed = [.. table];
            changed[i] = name;
            set(changed);
         }) with
         {
            key = $"{label} {i}",
         }),
      ])
      {
         wraps = true,
      };
   }

   /// <summary>The directions of the table shown: two or four of them.</summary>
   private static List<string> directions(JsonObject given, IReadOnlyList<string> takes)
   {
      List<string> named = given.array(takes.Contains(LEGS) ? LEGS : CHOICES)?.OfType<string>().ToList() ?? [];
      return resized(named, named.Count == TWO && !takes.Contains(LEGS) ? TWO : TABLE);
   }

   private static List<string> resized(List<string> table, int count)
   {
      return Enumerable.Range(0, count).Select(i => i < table.Count ? table[i] : Rules.DIRECTIONS[i]).ToList();
   }

   private static JsonArray list(IEnumerable<string> names) => new(names);

   /// <summary>The settings that are not the defaults, or null.</summary>
   private static JsonObject? tidied(JsonObject given, IReadOnlyList<string> takes)
   {
      JsonObject kept = [];

      foreach ((string key, object? value) in given)
      {
         bool is_default = value is null or false || key switch
         {
            CHOICES => value is JsonArray table && table.SequenceEqual(Rules.DIRECTIONS),
            "delays" => value is string word && word == ObjectCompiler.DELAYS[0],
            "facing" => value is DEFAULT_FACING,
            "keep_to" => value is ANY_CLASS,
            "pace" => value is DEFAULT_PACE,
            _ => false,
         };

         if (takes.Contains(key) && !is_default)
         {
            kept[key] = value;
         }
      }

      if (takes.Contains(LEGS))
      {
         kept[LEGS] = list(directions(given, takes));
      }

      return kept.Count > 0 ? kept : null;
   }
}
