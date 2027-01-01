using System.Numerics;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>An item a creature without an owner may hold.</summary>
/// <param name="item">The item's number.</param>
/// <param name="share">Its share of the draw's outcomes.</param>
/// <param name="chance">Its chance.</param>
internal sealed record UnownedItem(int item, int share, Fraction chance);

/// <summary>The items creatures without an owner hold.</summary>
/// <param name="out_of">The outcomes of the draw.</param>
/// <param name="empty_first">Whether the outcomes without an item come first.</param>
/// <param name="by_species">Each species' items, by its name.</param>
internal sealed record UnownedItems(int out_of, bool empty_first,
                                    IReadOnlyDictionary<string, List<UnownedItem>> by_species)
{
   /// <summary>Most items of a species.</summary>
   public const int MAX_ITEMS = 4;

   /// <summary>A species' key of its items.</summary>
   public const string KEY = "unowned_items";

   /// <summary>The structure's key of the draw.</summary>
   public const string ROLL_KEY = "unowned_item_roll";

   /// <summary>Where the outcomes without an item can be.</summary>
   public static readonly IReadOnlyList<string> EMPTY_PLACES = ["last", "first"];

   private static readonly HashSet<string> item_keys = ["item", "chance"];
   private static readonly HashSet<string> roll_keys = ["out_of", "empty"];

   /// <summary>Checks the items of all species; null: no species has any.</summary>
   /// <param name="battle">The battle with its structure.</param>
   /// <param name="where">The battle's file.</param>
   /// <param name="structure_where">The structure's file.</param>
   public static UnownedItems? read(JsonObject battle, string where, string structure_where)
   {
      List<object?> items = list_of(battle, "items").objects().Select(item => item.get("name")).ToList();
      Dictionary<string, List<(int item, Fraction chance)>> lists = [];

      foreach ((int i, object? value) in list_of(battle, "species").Index())
      {
         if (value is JsonObject species && species.get(KEY) is object given)
         {
            string place = $"{where}: species[{i}] ({shown(species.get("name"))}).{KEY}";
            List<(int, Fraction)> rows = rows_of(given, items, place);

            if (rows.Count > 0)
            {
               lists[shown(species.get("name"))] = rows;
            }
         }
      }

      (int out_of, bool empty_first) = roll_of(battle.get(ROLL_KEY),
                                               lists.Values.SelectMany(rows => rows).Select(row => row.chance).ToList(),
                                               structure_where);
      return lists.Count == 0
         ? null
         : new UnownedItems(out_of, empty_first, lists.ToDictionary(
              list => list.Key, list => list.Value.Select(
                 row => new UnownedItem(row.item, (int)(row.chance * out_of).numerator, row.chance)).ToList()));
   }

   /// <summary>Checks that the items can be held.</summary>
   public void check_items(IReadOnlyList<ItemFields?> fields, IReadOnlyList<string> item_names, string where)
   {
      foreach ((string name, List<UnownedItem> rows) in by_species)
      {
         if (rows.FirstOrDefault(row => !fields[row.item]!.holdable) is UnownedItem wrong)
         {
            throw new ManifestError($"{where}: species {quote(name)} {KEY}: {quote(item_names[wrong.item - 1])} is " +
                                    "not holdable");
         }
      }
   }

   /// <summary>The engine's tables.</summary>
   public List<string> write(IReadOnlyList<SpeciesInfo> species)
   {
      List<int> first = [0];
      List<UnownedItem> rows = [];

      foreach (SpeciesInfo one in species)
      {
         rows.AddRange(by_species.GetValueOrDefault(one.name) ?? []);
         first.Add(rows.Count);
      }

      return
      [
         "namespace capsule::battle {", "", "namespace {", "",
         "/// Each species' first unowned held item (and the end).",
         $"const uint16_t kUnownedFirst[] = {{{string.Join(", ", first)}}};",
         "/// The unowned held items, species by species: {item, share of out_of}.",
         $"const UnownedItem kUnownedList[] = " +
         $"{{{string.Join(", ", rows.Select(row => $"{{{row.item}, {row.share}}}"))}}};",
         $"const UnownedItemData kUnownedItems = {{kUnownedFirst, kUnownedList, {out_of}, " +
         $"0x{(empty_first ? 1 : 0):X2}, 0}};",
         "", "} // namespace", "", "const UnownedItemData* unowned_item_data()", "{", "   return &kUnownedItems;", "}",
         "", "} // namespace capsule::battle", "",
      ];
   }

   private static List<(int item, Fraction chance)> rows_of(object given, List<object?> items, string place)
   {
      if (given is not JsonArray { Count: <= MAX_ITEMS } entries)
      {
         throw new ManifestError($"{place}: a list of up to {MAX_ITEMS} {{\"item\", \"chance\"}} entries");
      }

      List<(int item, Fraction chance)> rows = [];

      foreach ((int i, object? value) in entries.Index())
      {
         string at = $"{place}[{i}]";
         JsonObject entry = check_keys(value, item_keys, at);
         object? item = entry.get("item");
         int id = items.IndexOf(item) + 1;

         if (id == 0)
         {
            throw new ManifestError($"{at}.item: an item of the manifest, got {quote(item)}");
         }

         if (rows.Any(row => row.item == id))
         {
            throw new ManifestError($"{at}.item: {quote(item)} is listed twice (give it once, with the chances added)");
         }

         (int number, int of) = odds(entry.get("chance"), $"{at}.chance");
         rows.Add(number > 0
                     ? (id, Fraction.of(number, of))
                     : throw new ManifestError($"{at}.chance: above 0 (leave the item out instead)"));
      }

      Fraction sum = rows.Aggregate(Fraction.of(0, 1), (all, row) => all + row.chance);
      return sum.numerator <= sum.denominator ? rows : throw new ManifestError($"{place}: the chances add up to more than 1");
   }

   private static (int out_of, bool empty_first) roll_of(object? value, List<Fraction> chances, string where)
   {
      string place = $"{where}: {ROLL_KEY}";
      JsonObject given = check_keys(value ?? new JsonObject(), roll_keys, place);
      bool empty_first = choice(given.get("empty", EMPTY_PLACES[0]), EMPTY_PLACES, $"{place}.empty") == 1;

      if (given.get("out_of") is not object stated)
      {
         BigInteger all = chances.Aggregate(BigInteger.One, (so_far, chance) =>
            so_far / BigInteger.GreatestCommonDivisor(so_far, chance.denominator) * chance.denominator);
         return all <= U16_MAX
            ? ((int)all, empty_first)
            : throw new ManifestError($"{place}: the chances need a draw of {all} outcomes (above {U16_MAX}); give " +
                                      "\"out_of\" with a value every chance divides");
      }

      if (stated is not long out_of || out_of < 1 || out_of > U16_MAX)
      {
         throw new ManifestError($"{place}.out_of: an integer 1-{U16_MAX}, got {quote(stated)}");
      }

      foreach (Fraction chance in chances.Where(chance => !(chance * out_of).denominator.IsOne))
      {
         throw new ManifestError($"{place}.out_of: a chance of {chance} is not a whole share of {out_of}");
      }

      return ((int)out_of, empty_first);
   }
}
