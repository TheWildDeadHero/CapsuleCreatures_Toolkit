using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One battle format as the Formats page shows it.</summary>
internal sealed record FormatRow(int index, string name, List<List<long>> sides, string range,
                                 List<(long x, long y)> layout, List<(long x, long y)> stands, bool has_stands,
                                 long? party_max, string on_target_fainted, string? problem)
{
   public int positions => sides.Sum(side => side.Count);
}

/// <summary>The battle formats: their sides, and where everything stands.</summary>
internal static class Formats
{
   public const string KEY = "formats";
   public const string LAYOUT = "layout";
   public const string STANDS = "stands";
   public const string PARTY_MAX = "party_max";
   public const string RANGE = "range";
   public const string FAINTED = "on_target_fainted";
   private const string SIDES = "sides";
   private const string WHERE = "battle";

   public static List<string> names(BattleProject project) => project.data_of(KEY).names(KEY);

   public static List<FormatRow> rows(BattleProject project)
   {
      return project.data_of(KEY).objects(KEY).Select((one, i) =>
      {
         List<List<long>> sides = (one.array(SIDES) ?? []).OfType<JsonArray>()
                                                         .Select(side => side.OfType<long>().ToList()).ToList();
         List<(long x, long y)> layout = pairs(one.get(LAYOUT));
         bool has_stands = one.array(STANDS) is not null;
         List<(long x, long y)> stands = has_stands ? pairs(one.get(STANDS))
            : sides.Select(side => side.Count > 0 && side[0] >= 0 && side[0] < layout.Count ? layout[(int)side[0]]
                              : (0L, 0L)).ToList();
         return new FormatRow(i, one.text(Given.NAME) ?? "", sides, one.text(RANGE) ?? TurnCompiler.FORMAT_RANGES[0],
                              layout, stands, has_stands, one.get(PARTY_MAX) as long?,
                              one.text(FAINTED) ?? TurnCompiler.ON_TARGET_FAINTED[0], problem_of(project, one));
      }).ToList();
   }

   public static string add(BattleProject project, string name, string? copy_of = null, int? at = null)
   {
      string used = BattleEntries.add(project, KEY, name, copy_of);

      if (at is int place)
      {
         JsonArray list = project.data_of(KEY).array(KEY)!;
         object? made = list[^1];
         list.RemoveAt(list.Count - 1);
         list.insert(made, place);
      }

      return used;
   }

   public static void remove(BattleProject project, string name)
   {
      if (names(project).Count <= 1)
      {
         throw new DocumentError("battles need a format");
      }

      BattleEntries.remove(project, KEY, name);
   }

   /// <summary>Sets how many positions each side has; the places stay as far as they can.</summary>
   public static void set_sides(BattleProject project, string name, IReadOnlyList<int> counts)
   {
      if (counts.Count < TurnCompiler.MIN_SIDES || counts.Count > TurnCompiler.MAX_SIDES
          || counts.Any(one => one < 1) ||
          counts.Sum() > TurnCompiler.MAX_POSITIONS)
      {
         throw new DocumentError($"{TurnCompiler.MIN_SIDES}-{TurnCompiler.MAX_SIDES} sides of one position or more, " +
                                 $"at most {TurnCompiler.MAX_POSITIONS} positions in all");
      }

      guarded(project, name, one =>
      {
         List<(long x, long y)> layout = pairs(one.get(LAYOUT));

         if (layout.Count == 0)
         {
            layout.Add((0, 0));
         }

         JsonArray sides = [];
         List<(long x, long y)> places = [];
         List<(long x, long y)> first = [];

         foreach (int count in counts)
         {
            sides.Add(new JsonArray(Enumerable.Range(places.Count, count).Select(at => (object)(long)at)));
            first.Add(layout[Math.Min(places.Count, layout.Count - 1)]);
            places.AddRange(Enumerable.Range(places.Count, count).Select(at => layout[Math.Min(at, layout.Count - 1)]));
         }

         one[SIDES] = sides;
         one[LAYOUT] = listed(places);

         if (one.array(STANDS) is not null)
         {
            List<(long x, long y)> stands = pairs(one.get(STANDS));
            one[STANDS] = listed(first.Select((place, side) => side < stands.Count ? stands[side] : place));
         }
      });
   }

   /// <summary>Moves a position, or the place where a side's presenters stand.</summary>
   public static void set_place(BattleProject project, string name, string what, int index, long x, long y)
   {
      Asked.choice(what, [LAYOUT, STANDS], "places");

      foreach (long one in new[] { x, y }.Where(one => one is < 0 or > Checks.U8_MAX))
      {
         throw new DocumentError($"screen coordinates are 0-{Checks.U8_MAX}, got {one}");
      }

      FormatRow row = rows(project).FirstOrDefault(row => row.name == name) ??
         throw new DocumentError($"no format {JsonText.repr(name)}");
      List<(long x, long y)> places = what == LAYOUT ? row.layout : row.stands;

      if (index < 0 || index >= places.Count)
      {
         throw new DocumentError($"no {(what == LAYOUT ? "position" : "side")} {index} (0-{places.Count - 1})");
      }

      places[index] = (x, y);
      guarded(project, name, one => one[what] = listed(places));
   }

   public static void clear_stands(BattleProject project, string name)
   {
      BattleEntries.entry(project, KEY, name).Remove(STANDS);
   }

   public static void set(BattleProject project, string name, string key, object? value)
   {
      if (value is not null && key is RANGE or FAINTED)
      {
         IReadOnlyList<string> words = key == RANGE ? TurnCompiler.FORMAT_RANGES : TurnCompiler.ON_TARGET_FAINTED;

         if (value is not null && !words.Contains(value as string))
         {
            throw new DocumentError($"{key}: one of {string.Join(", ", words)}, got {JsonText.repr(value)}");
         }
      }

      if (value is not null && key == PARTY_MAX)
      {
         long most = Record.party_size(project);

         if (value is not long number || number < 1 || number > most)
         {
            throw new DocumentError($"{PARTY_MAX}: 1 to the party size {most}, got {JsonText.repr(value)}");
         }
      }

      guarded(project, name, one => one.put(key, value));
   }

   private static string? problem_of(BattleProject project, JsonObject format)
   {
      return Guarded.problem_of(() => TurnCompiler.compile_formats(
                                   (JsonArray)Manifests.strip(new JsonArray([format]))!, WHERE, project.texts(),
                                   (int)Record.party_size(project)));
   }

   private static void guarded(BattleProject project, string name, Action<JsonObject> change)
   {
      JsonObject one = BattleEntries.entry(project, KEY, name);
      string? before = problem_of(project, one);
      change(one);

      if (before is null && problem_of(project, one) is string now)
      {
         throw new DocumentError(now);
      }
   }

   private static List<(long x, long y)> pairs(object? value)
   {
      return (value as JsonArray ?? []).Select(one => Given.is_pair(one, out long x, out long y) ? (x, y) : (0L, 0L))
                                       .ToList();
   }

   private static JsonArray listed(IEnumerable<(long x, long y)> places)
   {
      return new JsonArray(places.Select(one => new JsonArray([one.x, one.y])));
   }
}
