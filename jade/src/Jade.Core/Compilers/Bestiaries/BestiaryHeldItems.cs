using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;
using BattleNames = Jade.Core.Compilers.Overworld.BattleNames;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>An item a creature without an owner may hold.</summary>
/// <param name="item">Its name.</param>
/// <param name="number">Its number, the first is 1.</param>
/// <param name="share">Its share of the draw's outcomes.</param>
/// <param name="chance">Its chance.</param>
public sealed record EntryItem(string item, int number, int share, Fraction chance)
{
   /// <summary>Its chance as "5%", "12.5%" or "1/3".</summary>
   public string chance_text => chance.to_percent();
}

/// <summary>What creatures without an owner hold, as the battle data's species say.</summary>
/// <param name="out_of">The outcomes of the draw.</param>
/// <param name="entries">Per entry its items.</param>
public sealed record BestiaryHeldItems(int out_of, IReadOnlyList<IReadOnlyList<EntryItem>> entries)
{
   private const string ITEMS = "items";
   private const string STRUCTURE = "structure";

   /// <summary>Reads what each entry's species holds.</summary>
   internal static BestiaryHeldItems read(BattleNames battle, IReadOnlyList<BestiaryEntry> entries, string where)
   {
      JsonObject merged = new() { [UnownedItems.ROLL_KEY] = battle.structure.get(UnownedItems.ROLL_KEY) };

      foreach (string key in new[] { ITEMS, SPECIES }.Where(battle.battle.ContainsKey))
      {
         merged[key] = battle.battle[key];
      }

      if (UnownedItems.read(merged, battle.file, STRUCTURE) is not UnownedItems held)
      {
         return new BestiaryHeldItems(1, entries.Select(IReadOnlyList<EntryItem> (_) => []).ToList());
      }

      Dictionary<uint, List<UnownedItem>> by_key = held.by_species.ToDictionary(
         species => Manifests.asset_key(SPECIES, species.Key, SPECIES), species => species.Value);
      List<IReadOnlyList<EntryItem>> found = entries.Select(IReadOnlyList<EntryItem> (entry) =>
         entry.species is string species &&
         by_key.TryGetValue(Manifests.asset_key(SPECIES, species, "entry species"), out List<UnownedItem>? items)
            ? items.Select(one => new EntryItem(battle.items[one.item - 1], one.item, one.share, one.chance)).ToList()
            : []).ToList();
      int records = found.Sum(items => items.Count);
      return records <= MAX_RECORDS ? new BestiaryHeldItems(held.out_of, found)
         : throw new ManifestError($"{where}: {records} held item records; at most {MAX_RECORDS}");
   }
}
