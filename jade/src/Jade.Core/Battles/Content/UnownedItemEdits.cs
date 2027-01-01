using System.Globalization;
using System.Numerics;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>The items creatures without an owner may hold.</summary>
internal static class UnownedItemEdits
{
   public const string KEY = UnownedItems.KEY;
   public const string ITEM = "item";
   public const string CHANCE = "chance";
   private const string OUT_OF = "out_of";
   private const string EMPTY = "empty";

   public static string chance_text(object? value)
   {
      try
      {
         return chance_of(value).to_percent();
      }
      catch (DocumentError)
      {
         return Checks.shown(value);
      }
   }

   public static List<JsonObject> of(BattleProject project, string species)
   {
      return BattleEntries.entry(project, BattleKinds.SPECIES, species).objects(KEY).ToList();
   }

   public static string describe(BattleProject project, string species)
   {
      return string.Join(", ", of(project, species).Select(
         one => $"{Checks.shown(one.get(ITEM))} {chance_text(one.get(CHANCE))}"));
   }

   /// <summary>The draw as the structure states it.</summary>
   public static (long? out_of, string empty) roll(BattleProject project)
   {
      JsonObject? given = project.data_of(UnownedItems.ROLL_KEY).child(UnownedItems.ROLL_KEY);
      return (given?.get(OUT_OF) as long?, given?.text(EMPTY) ?? UnownedItems.EMPTY_PLACES[0]);
   }

   public static UnownedItems? table(BattleProject project)
   {
      try
      {
         return UnownedItems.read(project.merged(), "battle", "battle");
      }
      catch (ManifestError)
      {
         return null;
      }
   }

   public static string draw_text(BattleProject project)
   {
      return table(project) is UnownedItems found
         ? $"a draw of {found.out_of}, nothing {(found.empty_first ? "first" : "last")}" : "";
   }

   /// <summary>The draw in words: the outcomes of each species.</summary>
   public static List<string> draw_lines(BattleProject project)
   {
      if (table(project) is not UnownedItems found)
      {
         return
         [
            "No species lists unowned held items (Content > Species: Unowned items), so a battle draws nothing; " +
            "the layout waits for them.",
         ];
      }

      List<string> items = project.names(BattleKinds.ITEMS);
      string source = roll(project).out_of is null ? "the least common multiple of the chances" : "given";
      return
      [
         $"At a battle's start, each unowned battler holding nothing draws once: 0 to {found.out_of - 1} " +
         $"({found.out_of} outcomes, {source}); the share of no item lies " +
         $"{(found.empty_first ? "before" : "after")} the items' shares.",
         .. found.by_species.Select(one => $"{one.Key}: {outcomes(found, one.Value, items)}"),
      ];
   }

   public static void set(BattleProject project, string species, string item, object chance)
   {
      if (!project.names(BattleKinds.ITEMS).Contains(item))
      {
         throw new DocumentError($"no item {JsonText.repr(item)}");
      }

      if (chance_of(chance).numerator.IsZero)
      {
         throw new DocumentError("a chance above 0 (remove the item instead)");
      }

      JsonObject one = BattleEntries.entry(project, BattleKinds.SPECIES, species);
      JsonObject? row = one.objects(KEY).FirstOrDefault(row => row.text(ITEM) == item);

      if (row is null && one.objects(KEY).Count() >= UnownedItems.MAX_ITEMS)
      {
         throw new DocumentError($"{species} lists {UnownedItems.MAX_ITEMS} items already (the most)");
      }

      if (row is not null && JsonValues.same(row.get(CHANCE), chance))
      {
         return;
      }

      project.guarded(() =>
      {
         if (row is null)
         {
            one.array_or_new(KEY).Add(row = new JsonObject { [ITEM] = item });
         }

         row[CHANCE] = chance;
      });
   }

   public static void remove(BattleProject project, string species, string item)
   {
      JsonObject one = BattleEntries.entry(project, BattleKinds.SPECIES, species);

      if (one.objects(KEY).FirstOrDefault(row => row.text(ITEM) == item) is not JsonObject row)
      {
         return;
      }

      project.guarded(() =>
      {
         one.array(KEY)!.take(row);
         one.put(KEY, one.array(KEY) is { Count: > 0 } left ? left : null);
      });
   }

   public static void move(BattleProject project, string species, string item, int by)
   {
      JsonObject one = BattleEntries.entry(project, BattleKinds.SPECIES, species);

      if (one.objects(KEY).FirstOrDefault(row => row.text(ITEM) == item) is JsonObject row)
      {
         one.array(KEY)!.move(row, by);
      }
   }

   public static void set_roll(BattleProject project, long? out_of, string empty)
   {
      if (!UnownedItems.EMPTY_PLACES.Contains(empty))
      {
         throw new DocumentError(
            $"empty: one of {string.Join(", ", UnownedItems.EMPTY_PLACES)}, got {JsonText.repr(empty)}");
      }

      if (roll(project) == (out_of, empty))
      {
         return;
      }

      project.guarded(() =>
      {
         JsonObject section = [];
         section.put(OUT_OF, out_of);
         section.put(EMPTY, empty == UnownedItems.EMPTY_PLACES[0] ? null : empty);
         project.data_of(UnownedItems.ROLL_KEY).put(UnownedItems.ROLL_KEY, section.Count > 0 ? section : null);
      });
   }

   private static Fraction chance_of(object? value)
   {
      try
      {
         (int number, int of) = Checks.odds(value, "chance");
         return Fraction.of(number, of);
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   private static string outcomes(UnownedItems found, List<UnownedItem> rows, List<string> items)
   {
      int empty = found.out_of - rows.Sum(row => row.share);

      if (rows.Count == 1 && empty == 0)
      {
         return $"holds {items[rows[0].item - 1]} without a draw (its whole share)";
      }

      List<(string name, int share, string odds)> parts = rows.Select(
         row => (items[row.item - 1], row.share,
                 $" ({row.chance.to_percent()})")).ToList();
      parts.Insert(found.empty_first ? 0 : parts.Count, ("nothing", empty, ""));
      int at = 0;
      return string.Join(", ", parts.Where(part => part.share > 0).Select(part =>
      {
         at += part.share;
         return $"{at - part.share}-{at - 1} {part.name}{part.odds}";
      }));
   }
}
