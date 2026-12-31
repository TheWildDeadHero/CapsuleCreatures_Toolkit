using Jade.Core.Compilers.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.TestSaves;

/// <summary>A creature in a test save: its species and level, and an egg's steps left.</summary>
internal static class SavedCreature
{
   public const string SLOT = "slot";
   public const string SPECIES = "species";
   public const string LEVEL = "level";
   public const string HATCH = "hatch";
   private const string SPECIES_KEY = "species_key";

   /// <summary>The level of a new one.</summary>
   public const long NEW_LEVEL = 5;

   private const string COUNTER = "counter";

   /// <summary>The highest level a record holds.</summary>
   public static long most_level(BattleProject project)
   {
      return project.compile().battle is BattleInfo battle
         ? RecordCodec.highest(battle.transfer, battle.layout.find(LEVEL)!.Value.id) : NEW_LEVEL;
   }

   /// <summary>The most steps an egg can have left; 0 without eggs.</summary>
   public static long most_steps(BattleProject project)
   {
      return Nurseries.eggs(project)?.text(COUNTER) is string role && Nurseries.role_choices(project).Contains(role)
         ? Record.role_max(project, role) : 0;
   }

   /// <summary>Refuses a species the battle doesn't have.</summary>
   public static void check_species(BattleProject project, string species)
   {
      if (!project.names(SPECIES).Contains(species))
      {
         throw new DocumentError($"no species {Checks.quote(species)}");
      }
   }

   /// <summary>Makes a creature an egg with some steps left, or no egg for null.</summary>
   public static void set_hatch(BattleProject project, JsonObject creature, long? steps)
   {
      if (steps is long left)
      {
         _ = Nurseries.eggs(project) ?? throw new DocumentError("the structure states no eggs");
         creature[HATCH] = within(left, 0, most_steps(project), "hatch counter");
      }
      else
      {
         creature.Remove(HATCH);
      }
   }

   /// <summary>What is wrong with a creature.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="creature">The creature.</param>
   /// <param name="where">What messages call it.</param>
   public static IEnumerable<string> problems(BattleProject project, JsonObject creature, string where)
   {
      if (creature.text(SPECIES) is not string species || !project.names(SPECIES).Contains(species))
      {
         yield return $"{where}: unknown species {JsonText.repr(creature.get(SPECIES))}";
      }

      if (creature.get(LEVEL) is not (>= 1L and <= (long)Checks.U8_MAX))
      {
         yield return $"{where}: level {JsonText.repr(creature.get(LEVEL))}";
      }

      if (!creature.TryGetValue(HATCH, out object? hatch))
      {
         yield break;
      }

      if (Nurseries.eggs(project) is null)
      {
         yield return $"{where}: an egg, but the structure states no eggs";
      }
      else if (hatch is not long steps || steps < 0 || steps > most_steps(project))
      {
         yield return $"{where}: hatch counter {JsonText.repr(hatch)} (0-{most_steps(project)})";
      }
   }

   /// <summary>The creature's record as a save keeps it.</summary>
   /// <exception cref="DocumentError">The battle can't hold it.</exception>
   public static byte[] record(BattleInfo battle, JsonObject creature, long missing_level)
   {
      string? species = creature.text(SPECIES);
      SpeciesInfo found = battle.species.Find(one => one.name == species) ??
                          throw new DocumentError($"{species}: {Checks.quote(species)}");
      JsonObject values = new() { [SPECIES_KEY] = (long)found.key, [LEVEL] = creature.integer(LEVEL, missing_level) };

      if (creature.get(HATCH) is long steps)
      {
         EggInfo eggs = battle.combine.eggs ?? throw new DocumentError($"{species}: the structure has no eggs section");
         values[eggs.role_name] = 1L;
         values[eggs.counter_name] = Math.Clamp(steps, 0, eggs.counter_max);
      }

      try
      {
         return RecordCodec.pack(battle.transfer, values);
      }
      catch (DocumentError error)
      {
         throw new DocumentError($"{species}: {error.Message}");
      }
   }

   /// <summary>A number within bounds.</summary>
   /// <exception cref="DocumentError">It is outside.</exception>
   public static long within(long value, long lowest, long highest, string what)
   {
      return value >= lowest && value <= highest ? value
         : throw new DocumentError($"{what}: {lowest} to {highest} (got {value})");
   }

   /// <summary>The number of a place, or -1 when it says none.</summary>
   public static long slot_of(JsonObject creature) => creature.integer(SLOT, -1);
}
