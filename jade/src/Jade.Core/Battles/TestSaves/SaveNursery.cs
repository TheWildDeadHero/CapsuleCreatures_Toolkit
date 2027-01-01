using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Battles.TestSaves.SavedCreature;

namespace Jade.Core.Battles.TestSaves;

/// <summary>What a nursery of a save holds, by the numbers of its places, and its waiting result.</summary>
internal sealed record NurseryRecords(SortedDictionary<long, (long level, long gained, byte[] record)> held,
                                      byte[]? result);

/// <summary>The nurseries of a test save. Changes work inside <see cref="Document.edit"/>.</summary>
internal static class SaveNursery
{
   public const string GAINED = "gained";
   private const string HELD = "nursery";
   private const string HOME = "nursery";
   private const string RESULT = "nursery_result";
   private const string RESULTS = "nursery_results";

   /// <summary>The most places a nursery has.</summary>
   public static long slots(BattleProject project, string? name) => Nurseries.row(project, name)?.slots ?? 0;

   /// <summary>The creatures left at a nursery.</summary>
   /// <param name="save">The test save.</param>
   /// <param name="project">The battle.</param>
   /// <param name="name">The nursery, or null for the first one.</param>
   public static List<JsonObject> held(Document save, BattleProject project, string? name)
   {
      return all(save).Where(one => home(project, one.text(HOME)) == home(project, name)).ToList();
   }

   /// <summary>The result that waits at a nursery, or null.</summary>
   public static JsonObject? result(Document save, BattleProject project, string? name)
   {
      return results(save).FirstOrDefault(one => home(project, one.name) == home(project, name)).result;
   }

   /// <summary>Leaves a creature at a nursery; one that is there goes.</summary>
   /// <param name="save">The test save.</param>
   /// <param name="project">The battle.</param>
   /// <param name="name">The nursery, or null for the first one.</param>
   /// <param name="slot">The place.</param>
   /// <param name="creature">Its species, level and gained experience.</param>
   public static void put(Document save, BattleProject project, string? name, long slot,
                          (string species, long level, long gained) creature)
   {
      need(project, name);
      within(slot, 0, slots(project, name) - 1, "nursery slot");
      check_species(project, creature.species);
      within(creature.level, 1, Checks.U8_MAX, "level");
      within(creature.gained, 0, uint.MaxValue, "experience gained");

      if (find(save, project, name, slot) is not null)
      {
         take(save, project, name, slot);
      }

      JsonObject made = [];
      made.put(HOME, Nurseries.is_named(project) ? home(project, name) : null);
      (made[SLOT], made[SPECIES], made[LEVEL]) = (slot, creature.species, creature.level);
      made.put(GAINED, creature.gained > 0 ? creature.gained : null);
      save.data.array_or_new(HELD).Add(made);
   }

   /// <summary>Takes a creature back.</summary>
   /// <exception cref="DocumentError">The place is empty.</exception>
   public static void take(Document save, BattleProject project, string? name, long slot)
   {
      JsonObject found = find(save, project, name, slot) ?? throw new DocumentError($"nursery slot {slot} is empty");
      JsonArray list = save.data.array(HELD)!;
      list.Remove(found);
      save.data.put(HELD, list.Count > 0 ? list : null);
   }

   /// <summary>Lets a result wait at a nursery: a creature of level 1, or an egg with some steps left.</summary>
   /// <param name="save">The test save.</param>
   /// <param name="project">The battle.</param>
   /// <param name="name">The nursery, or null for the first one.</param>
   /// <param name="species">Its species, or null for no result.</param>
   /// <param name="hatch">The egg's steps, or null for no egg.</param>
   public static void set_result(Document save, BattleProject project, string? name, string? species, long? hatch)
   {
      JsonObject? made = null;

      if (species is not null)
      {
         need(project, name);
         check_species(project, species);
         made = new JsonObject { [SPECIES] = species, [LEVEL] = 1L };
         set_hatch(project, made, hatch);
      }

      drop_result(save, project, name);

      if (made is not null && Nurseries.is_named(project))
      {
         save.data.child_or_new(RESULTS)[home(project, name)!] = made;
      }
      else if (made is not null)
      {
         save.data[RESULT] = made;
      }
   }

   /// <summary>What doesn't fit the battle.</summary>
   public static List<string> problems(Document save, BattleProject project)
   {
      List<string> found = [];
      List<string> names = Nurseries.names(project);
      List<JsonObject> held = all(save);
      List<(string? name, JsonObject result)> waiting = results(save);

      if (held.Count + waiting.Count > 0 && Nurseries.find(project) is null)
      {
         found.Add("nursery records, but the structure states no nursery");
      }

      HashSet<(string?, long)> seen = [];

      foreach (JsonObject one in held)
      {
         found.AddRange(problems_of(project, one, names, seen));
      }

      HashSet<string?> homes = [];

      foreach ((string? name, JsonObject one) in waiting)
      {
         string? place = home(project, name);
         string what = $"{called(name)} result";

         if (place is not null && !names.Contains(place))
         {
            found.Add($"{what}: the structure states no nursery {Checks.quote(place)}");
         }
         else if (homes.Contains(place))
         {
            found.Add($"{what}: twice");
         }

         homes.Add(place);
         found.AddRange(SavedCreature.problems(project, one, what));
      }

      return [.. found, .. SaveBoxes.of(save).Where(one => one.ContainsKey(HATCH)).SelectMany(
         one => SavedCreature.problems(project, one, $"boxes: slot {Checks.shown(one.get(SLOT))}"))];
   }

   /// <summary>The records of each nursery, by its number.</summary>
   /// <exception cref="DocumentError">The battle can't hold one.</exception>
   public static Dictionary<int, NurseryRecords> records(Document save, BattleInfo battle)
   {
      Dictionary<int, NurseryRecords> made = [];

      foreach (JsonObject one in all(save))
      {
         int at = number_of(battle, one.text(HOME));
         made.TryAdd(at, new NurseryRecords([], null));
         made[at].held[slot_of(one)] = (one.integer(LEVEL, 0), one.integer(GAINED, 0), record(battle, one, 1));
      }

      foreach ((string? name, JsonObject one) in results(save))
      {
         int at = number_of(battle, name);
         made[at] = new NurseryRecords(made.GetValueOrDefault(at)?.held ?? [], record(battle, one, 1));
      }

      return made;
   }

   private static IEnumerable<string> problems_of(BattleProject project, JsonObject one, List<string> names,
                                                  HashSet<(string?, long)> seen)
   {
      string? place = home(project, one.text(HOME));
      string what = called(one.text(HOME));
      string slot = Checks.shown(one.get(SLOT));
      long count = slots(project, place);

      if (place is not null && !names.Contains(place))
      {
         yield return $"{what}: the structure states no nursery {Checks.quote(place)}";
      }

      if (one.get(SLOT) is not long at || at < 0 || at >= count)
      {
         yield return $"{what}: slot {JsonText.repr(one.get(SLOT))} (the nursery has {count} slots)";
      }
      else if (seen.Contains((place, at)))
      {
         yield return $"{what}: slot {slot} twice";
      }

      seen.Add((place, slot_of(one)));

      foreach (string problem in SavedCreature.problems(project, one, $"{what} slot {slot}"))
      {
         yield return problem;
      }

      if (one.get(GAINED, 0L) is not (>= 0L and <= (long)uint.MaxValue))
      {
         yield return $"{what} slot {slot}: experience gained {JsonText.repr(one.get(GAINED))}";
      }
   }

   private static List<JsonObject> all(Document save) => save.data.objects(HELD).OrderBy(slot_of).ToList();

   private static List<(string? name, JsonObject result)> results(Document save)
   {
      IEnumerable<(string?, JsonObject)> named = (save.data.child(RESULTS) ?? []).Where(one => one.Value is JsonObject)
         .Select(one => ((string?)one.Key, (JsonObject)one.Value!));
      return save.data.child(RESULT) is JsonObject single ? [(null, single), .. named] : [.. named];
   }

   private static JsonObject? find(Document save, BattleProject project, string? name, long slot)
   {
      return save.data.objects(HELD).FirstOrDefault(
         one => one.get(SLOT) is long at && at == slot && home(project, one.text(HOME)) == home(project, name));
   }

   private static void drop_result(Document save, BattleProject project, string? name)
   {
      if (home(project, null) == home(project, name))
      {
         save.data.Remove(RESULT);
      }

      if (save.data.child(RESULTS) is JsonObject named)
      {
         named.Remove(home(project, name) ?? "");
         save.data.put(RESULTS, named.Count > 0 ? named : null);
      }
   }

   private static void need(BattleProject project, string? name)
   {
      if (Nurseries.find(project, name) is null)
      {
         throw new DocumentError("the structure states no nursery" + (name is null ? "" : $" {Checks.quote(name)}"));
      }
   }

   private static string? home(BattleProject project, string? stated)
   {
      return stated ?? Nurseries.names(project).FirstOrDefault();
   }

   private static string called(string? stated) => stated is null ? "nursery" : $"nursery {stated}";

   private static int number_of(BattleInfo battle, string? stated)
   {
      int at = stated is null ? 0 : battle.combine.nurseries.ToList().FindIndex(one => one.name == stated);
      return at >= 0 ? at : throw new DocumentError(
         $"the test save's nursery {Checks.quote(stated)}: the structure states none of that name");
   }
}
