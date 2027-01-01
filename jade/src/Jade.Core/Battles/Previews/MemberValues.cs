using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What only some conditions read from a creature: its moves, passive, species and the game's state.</summary>
internal static class MemberValues
{
   private const string MOVES = "moves";
   private const string SELECTOR = "passive_selector";

   /// <summary>The value of an input.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="input">The input.</param>
   /// <param name="record">The creature.</param>
   /// <param name="game">The game's flags and variables ("flag.NAME", "var.NAME"), or null.</param>
   public static long of(BattleInfo battle, WhenInput input, JsonObject record,
                         IReadOnlyDictionary<string, long>? game)
   {
      return input.kind switch
      {
         InputKind.Knows => moves_of(battle, record).Contains(input.index) ? 1 : 0,
         InputKind.Passive => passive_of(battle, record),
         InputKind.Game => state_of(battle.references[input.index], game),
         InputKind.Part => part_of(battle, GrowthValues.species_of(battle, record), input.index),
         InputKind.HasType => battle.species[GrowthValues.species_of(battle, record)].types.Contains(input.index)
            ? 1 : 0,
         _ => 0,
      };
   }

   /// <summary>The moves a creature knows, by number.</summary>
   public static List<int> moves_of(BattleInfo battle, JsonObject record)
   {
      List<string> names = [.. battle.names[MOVES]];
      return (record.array(MOVES) ?? []).Select(move => move is string name ? names.IndexOf(name)
                                                   : (int)GrowthValues.number(move)).Where(move => move >= 0).ToList();
   }

   /// <summary>The value of a flag or variable.</summary>
   public static long state_of(GameReference reference, IReadOnlyDictionary<string, long>? game)
   {
      return game?.GetValueOrDefault($"{reference.kind}.{reference.name}") ?? 0;
   }

   /// <summary>A species' number, its first stage's number (both from 1 on) or its first type.</summary>
   public static long part_of(BattleInfo battle, int species, int part)
   {
      return part switch
      {
         0 => species + 1,
         1 => battle.combine.first_stages[species] + 1,
         _ => battle.species[species].types[0],
      };
   }

   /// <summary>A creature's passive, from 1 on; 0 is none.</summary>
   private static long passive_of(BattleInfo battle, JsonObject record)
   {
      int species = GrowthValues.species_of(battle, record);
      int form = GrowthValues.form_of(battle, record);
      IReadOnlyList<FormInfo> forms = battle.growth_rules.species[species].forms;
      IReadOnlyList<int> passives = form >= 1 && form <= forms.Count ? forms[form - 1].passives
         : battle.species[species].passives;
      int slots = battle.passive_slots.Count;
      int mask = slots <= 1 ? 0 : (int)System.Numerics.BitOperations.RoundUpToPowerOf2((uint)slots) - 1;
      int slot = (int)record.integer(SELECTOR, 0) & mask;
      int found = slot < slots && slot < passives.Count ? passives[slot] : Checks.NONE8;

      if (found == Checks.NONE8)
      {
         found = passives.Take(slots).Where((passive, i) => battle.passive_slots[i].rolled && passive != Checks.NONE8)
                         .FirstOrDefault(Checks.NONE8);
      }

      return found == Checks.NONE8 ? 0 : found + 1;
   }
}
