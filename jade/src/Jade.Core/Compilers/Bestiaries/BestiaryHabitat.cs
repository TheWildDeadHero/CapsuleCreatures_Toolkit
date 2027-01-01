using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Compilers.Bestiaries;

/// <summary>An area a species lives in.</summary>
/// <param name="area">The area's number.</param>
/// <param name="methods">The ways it is met there, as bits; 0: the entry adds the area.</param>
/// <param name="conditions">The conditions every one of its places needs, as bits.</param>
/// <param name="shares">Its best share of a table by each method, in the methods' order.</param>
/// <param name="tiers">The tier of each share; empty without tiers.</param>
public sealed record HabitatPlace(int area, uint methods, uint conditions, IReadOnlyList<Fraction> shares,
                                  IReadOnlyList<int> tiers);

/// <summary>Where an entry's species lives.</summary>
/// <param name="computed">What the encounters give.</param>
/// <param name="places">The same with the entry's changes.</param>
/// <param name="changes">The entry's changes, or null.</param>
public sealed record EntryHabitat(IReadOnlyList<HabitatPlace> computed, IReadOnlyList<HabitatPlace> places,
                                  HabitatOverride? changes)
{
   /// <summary>Whether the game shows it as unknown.</summary>
   public bool is_hidden => changes?.is_hidden == true;
}

/// <summary>The habitats of a bestiary.</summary>
/// <param name="entries">Per entry.</param>
/// <param name="methods">The world's encounter methods.</param>
/// <param name="conditions">Its conditions.</param>
/// <param name="tiers">The tiers' names.</param>
/// <param name="unplaced">Maps with encounters that are in no area.</param>
public sealed record BestiaryHabitat(IReadOnlyList<EntryHabitat> entries, IReadOnlyList<string> methods,
                                     IReadOnlyList<string> conditions, IReadOnlyList<string> tiers,
                                     IReadOnlyList<string> unplaced)
{
   private const int MAX_TIER_VALUES = 0xFFFF;

   /// <summary>Computes the habitats from the world's encounters.</summary>
   /// <param name="encounters">The encounters, of the maps with their tree's rules.</param>
   /// <param name="areas">The areas.</param>
   /// <param name="entries">The entries.</param>
   /// <param name="changes">Each entry's changes, or null.</param>
   /// <param name="tiers">The tiers.</param>
   /// <param name="where">The file.</param>
   internal static BestiaryHabitat compute(CompiledEncounters encounters, IReadOnlyList<BestiaryArea> areas,
                                           IReadOnlyList<BestiaryEntry> entries,
                                           IReadOnlyList<HabitatOverride?> changes, IReadOnlyList<RarityTier> tiers,
                                           string where)
   {
      List<string> unplaced = [];
      Dictionary<uint, Dictionary<int, Found>> found = find(encounters, areas, unplaced);
      List<EntryHabitat> made = entries.Zip(changes, (entry, change) =>
      {
         Dictionary<int, Found> given = entry.species is string species
            ? found.GetValueOrDefault(Manifests.asset_key(SPECIES, species, "entry species")) ?? []
            : [];
         List<HabitatPlace> computed = given.OrderBy(area => area.Key)
                                            .Select(area => area.Value.place(area.Key, tiers)).ToList();
         return new EntryHabitat(computed, changed(computed, change), change);
      }).ToList();
      int records = made.Sum(entry => entry.places.Count);
      int values = made.Sum(entry => entry.places.Sum(place => place.tiers.Count));
      return records > MAX_RECORDS
         ? throw new ManifestError($"{where}: {records} habitat records; at most {MAX_RECORDS}")
         : values > MAX_TIER_VALUES
            ? throw new ManifestError($"{where}: {values} habitat tier values; at most {MAX_TIER_VALUES}")
            : new BestiaryHabitat(made, encounters.methods.Select(method => method.name).ToList(),
                                  encounters.conditions, tiers.Select(tier => tier.name).ToList(),
                                  unplaced.Order(PythonText.order).ToList());
   }

   /// <summary>
   /// Each species' best share of a table: for each of its entries' conditions, its weight over that of all entries
   /// that can appear then.
   /// </summary>
   public static Dictionary<int, Fraction> shares_of(EncounterTable table)
   {
      Dictionary<int, Fraction> best = [];

      foreach (uint active in table.entries.Select(entry => entry.requires).Distinct())
      {
         List<EncounterEntry> there = table.entries
            .Where(entry => (entry.requires & ~active) == 0 && (entry.excludes & active) == 0).ToList();
         int total = there.Sum(entry => entry.weight);

         foreach (IGrouping<int, EncounterEntry> species in there.GroupBy(entry => entry.species))
         {
            Fraction share = Fraction.of(species.Sum(entry => entry.weight), total);
            best[species.Key] = greater(best.GetValueOrDefault(species.Key, share), share);
         }
      }

      return best;
   }

   private static Fraction greater(Fraction a, Fraction b) => a.CompareTo(b) >= 0 ? a : b;

   private static List<HabitatPlace> changed(List<HabitatPlace> computed, HabitatOverride? change)
   {
      return change is null ? computed
         : change.is_hidden ? []
         : computed.Where(place => !change.removed.Contains(place.area))
                   .Concat(change.added.Distinct().Where(area => computed.All(place => place.area != area))
                                 .Select(area => new HabitatPlace(area, 0, 0, [], [])))
                   .OrderBy(place => place.area).ToList();
   }

   private static Dictionary<uint, Dictionary<int, Found>> find(CompiledEncounters encounters,
                                                                IReadOnlyList<BestiaryArea> areas,
                                                                List<string> unplaced)
   {
      ILookup<string, int> areas_of = areas.Index().SelectMany(area => area.Item.maps.Select(map => (map, area.Index)))
                                           .ToLookup(pair => pair.map, pair => pair.Index);
      Dictionary<int, Dictionary<int, Fraction>> shares = [];
      Dictionary<uint, Dictionary<int, Found>> found = [];

      foreach ((string map, IReadOnlyList<(int slot, int method, int table)> refs) in encounters.refs)
      {
         if (refs.Count > 0 && !areas_of.Contains(map))
         {
            unplaced.Add(map);
            continue;
         }

         foreach ((_, int method, int number) in refs)
         {
            EncounterTable table = encounters.tables[number];
            shares.TryAdd(number, shares_of(table));

            foreach (EncounterEntry entry in table.entries)
            {
               uint key = Manifests.asset_key(SPECIES, encounters.species[entry.species], "encounter species");
               found.TryAdd(key, []);

               foreach (int area in areas_of[map])
               {
                  found[key].TryAdd(area, new Found(entry.requires));
                  found[key][area].add(method, entry.requires, shares[number][entry.species]);
               }
            }
         }
      }

      return found;
   }

   /// <summary>What is known of a species in an area.</summary>
   private sealed class Found(uint conditions)
   {
      private readonly SortedDictionary<int, Fraction> best = [];
      private uint needed = conditions;

      public void add(int method, uint requires, Fraction share)
      {
         needed &= requires;
         best[method] = best.TryGetValue(method, out Fraction known) ? greater(known, share) : share;
      }

      public HabitatPlace place(int area, IReadOnlyList<RarityTier> tiers)
      {
         return new HabitatPlace(area, best.Keys.Aggregate(0u, (mask, method) => mask | 1u << method), needed,
                                 best.Values.ToList(),
                                 tiers.Count > 0 ? best.Values.Select(share => RarityTier.of(share, tiers)).ToList()
                                                 : []);
      }
   }
}
