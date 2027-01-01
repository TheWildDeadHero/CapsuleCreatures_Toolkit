using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What the result of a combination can take over from its inputs: moves and lists.</summary>
/// <param name="battle">The battle.</param>
/// <param name="method">The method.</param>
/// <param name="result">The species that comes out.</param>
/// <param name="records">The inputs.</param>
internal sealed class CombinePassing(BattleInfo battle, CombineMethod method, int result,
                                     IReadOnlyList<JsonObject> records)
{
   private const int NO_EXPRESSION = Checks.NONE16;
   private const string KNOWN = "known";
   private const string LEARNED = "combine_moves";
   private const string SHARED = "shared_level_up";

   private readonly List<JsonObject> creatures =
      records.Where((_, i) => method.record.places[i] is not null).ToList();

   /// <summary>The moves it can take over.</summary>
   public List<string> moves()
   {
      List<List<int>> known = creatures.Select(one => MemberValues.moves_of(battle, one)).ToList();
      List<int> found = [];

      foreach (MoveSource source in method.moves.sources.Where(one => one.is_on))
      {
         int taken = 0;

         foreach (int move in moves_of(source, known))
         {
            if (found.Contains(move) || found.Count >= CombineLists.MAX_CANDIDATES)
            {
               continue;
            }

            if (source.limit != 0 && taken >= source.limit)
            {
               break;
            }

            found.Add(move);
            taken++;
         }
      }

      return found.Select(move => battle.names["moves"][move]).ToList();
   }

   /// <summary>What it can take over in each list.</summary>
   public List<PassedList> lists(JsonObject? context, IReadOnlyDictionary<string, long>? game)
   {
      Dictionary<string, long> values = CombineValues.of_inputs(battle, method.record.roles, method.record.places,
                                                                records, context, game);
      values = CombineValues.with(values, CombineValues.of_species(battle, result, ValueScope.RESULT));
      values[$"{ValueScope.RESULT}.level"] = Math.Clamp(
         CombineValues.value_of(battle, method.level, values), 1, battle.rules.level_max);
      return method.lists.Select(list => new PassedList(list.role, list.limit, list.chooser,
                                                        entries(list, values))).ToList();
   }

   private IEnumerable<int> moves_of(MoveSource source, List<List<int>> known)
   {
      SpeciesInfo species = battle.species[result];
      IReadOnlyList<int> learned = battle.combine.moves[result];
      List<int> by_level = species.learnset.Select(one => one.move).ToList();
      List<int> teachable = species.teachable ?? [];

      if (source.from is not null)
      {
         List<int> one = source.from_place < known.Count ? known[source.from_place] : [];
         return source.kind switch
         {
            KNOWN => one,
            LEARNED => one.Where(learned.Contains),
            SHARED => one.Where(by_level.Contains),
            _ => one.Where(teachable.Contains),
         };
      }

      return source.kind switch
      {
         KNOWN => known.SelectMany(list => list),
         LEARNED => learned.Where(move => source.takes_all || known.Any(list => list.Contains(move))),
         SHARED => by_level.Where(move => known.All(list => list.Contains(move))),
         _ => teachable.Where(move => known.Any(list => list.Contains(move))),
      };
   }

   private List<PassedEntry> entries(CombineList list, Dictionary<string, long> values)
   {
      JsonObject usual = usual_record(list);
      List<JsonObject> read = creatures.Where((_, i) => list.from_place == Checks.NONE8 || i == list.from_place)
                                       .ToList();
      List<PassedEntry> found = [];
      HashSet<long> seen = [];

      foreach (long value in read.SelectMany(record => list.by_place
                                                ? Enumerable.Range(0, list.count).Select(i => (long)i)
                                                : elements(record, list.role, list.count)))
      {
         if ((value == 0 && !list.by_place) || found.Count >= CombineLists.MAX_CANDIDATES || !seen.Add(value))
         {
            continue;
         }

         long amount = amount_of(list, value, read.Select(record => held(record, list, value)).ToList(),
                                 held(usual, list, value), values);

         if (amount >= (list.by_place ? 0 : 1))
         {
            found.Add(new PassedEntry(value, name_of(list, value), Math.Min(amount, list.top)));
         }
      }

      return found;
   }

   private long amount_of(CombineList list, long value, List<long> amounts, long own, Dictionary<string, long> values)
   {
      long[] parts = [value, amounts.Max(), amounts.Sum(), amounts.Count(one => one > 0), own];
      return list.amount == NO_EXPRESSION ? parts[1] : CombineValues.value_of(
         battle, list.amount, CombineValues.with(values, ValueScope.ENTRY_PARTS.Zip(parts).ToDictionary(
            one => $"{ValueScope.ENTRY}.{one.First}", one => one.Second)));
   }

   private JsonObject usual_record(CombineList list)
   {
      JsonObject made = [];

      foreach (string role in new[] { list.role, list.amounts }.OfType<string>())
      {
         long usual = battle.layout.custom.FirstOrDefault(one => one.name == role)?.default_value ?? 0;
         made[role] = new JsonArray(Enumerable.Repeat((object?)usual, list.count));
      }

      return made;
   }

   /// <summary>How much of an entry a creature has.</summary>
   private long held(JsonObject record, CombineList list, long value)
   {
      List<long> values = elements(record, list.role, list.count);

      if (list.by_place)
      {
         return values[(int)value];
      }

      List<long> amounts = list.amounts is string beside ? elements(record, beside, list.count)
         : Enumerable.Repeat(1L, list.count).ToList();
      return values.Zip(amounts).Where(one => one.First == value).Select(one => one.Second).DefaultIfEmpty(0).Max();
   }

   private List<long> elements(JsonObject record, string role, int count)
   {
      IEnumerable<long> given = record.get(role) switch
      {
         JsonObject stats => battle.stats.Select(stat => stats.integer(stat.name, 0)),
         JsonArray list => list.Select(GrowthValues.number),
         _ => [],
      };
      return given.Concat(Enumerable.Repeat(0L, count)).Take(count).ToList();
   }

   private string name_of(CombineList list, long value)
   {
      long number = list.by_place ? value + 1 : value;
      IReadOnlyList<string> names = list.name_kind switch
      {
         CombineLists.OWN_NAMES => list.names,
         "numbers" => [],
         "species" => battle.species_names,
         _ => battle.names[list.name_kind],
      };
      return number >= 1 && number <= names.Count ? names[(int)number - 1] : $"{number}";
   }
}
