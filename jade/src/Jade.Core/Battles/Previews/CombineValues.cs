using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What the expressions of combination methods, nurseries and calls read, and their values.</summary>
internal static class CombineValues
{
   /// <summary>The key of an item among the inputs.</summary>
   public const string ITEM = "item";

   /// <summary>The number of creatures.</summary>
   public const string COUNT = ValueScope.COUNT;

   private const string LEVEL = "level";

   /// <summary>A method by its name.</summary>
   public static (int index, CombineMethod method) method_of(BattleInfo battle, string name)
   {
      foreach ((int i, CombineMethod method) in battle.combine.methods.Index())
      {
         if (method.name == name)
         {
            return (i, method);
         }
      }

      throw new ManifestError($"no combination method {Checks.quote(name)} " +
                              $"({string.Join(", ", battle.combine.methods.Select(one => one.name))})");
   }

   /// <summary>Whether an input is an item instead of a creature.</summary>
   public static bool is_item(JsonObject given) => given.ContainsKey(ITEM) && !given.ContainsKey("species");

   /// <summary>The number of a given item, from 1 on.</summary>
   public static int item_of(BattleInfo battle, JsonObject given)
   {
      if (given.get(ITEM) is not string name)
      {
         return (int)given.integer(ITEM, 0);
      }

      int found = battle.names["items"].ToList().IndexOf(name);
      return found >= 0 ? found + 1 : throw new ManifestError($"{ITEM}: {Checks.quote(name)} is not an item");
   }

   /// <summary>What conditions read from a creature.</summary>
   public static Dictionary<string, long> of_record(BattleInfo battle, JsonObject record, JsonObject? context,
                                                    IReadOnlyDictionary<string, long>? game)
   {
      return GrowthValues.of(battle, battle.combine.scope!, record, FieldCompiler.LEAD_TRIGGER, null, context, game);
   }

   /// <summary>What expressions read from the inputs of a method.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="roles">The names of the inputs.</param>
   /// <param name="places">The places of the creatures among them; null is an item.</param>
   /// <param name="records">The inputs.</param>
   /// <param name="context">Values from the game, by their names.</param>
   /// <param name="game">The game's flags and variables.</param>
   public static Dictionary<string, long> of_inputs(BattleInfo battle, IReadOnlyList<string> roles,
                                                    IReadOnlyList<int?> places, IReadOnlyList<JsonObject> records,
                                                    JsonObject? context = null,
                                                    IReadOnlyDictionary<string, long>? game = null)
   {
      Dictionary<string, long> values = [];
      List<long> levels = [];
      List<int> kinds = [];

      foreach ((int i, string role) in roles.Index())
      {
         JsonObject? record = i < records.Count ? records[i] : null;

         if (places[i] is null)
         {
            values[$"{role}.{ITEM}"] = record is null ? 0 : item_of(battle, record);
            continue;
         }

         Dictionary<string, long> read = record is null ? [] : of_record(battle, record, context, game);
         add_record(battle, values, role, read, record is null ? null : GrowthValues.species_of(battle, record));

         if (record is not null)
         {
            levels.Add(read.GetValueOrDefault(LEVEL, 1));
            kinds.Add(GrowthValues.species_of(battle, record));
         }
      }

      values[COUNT] = kinds.Count;
      values["level_sum"] = levels.Sum();
      values["level_avg"] = levels.Count > 0 ? levels.Sum() / levels.Count : 0;
      values["level_min"] = levels.Count > 0 ? levels.Min() : 0;
      values["level_max"] = levels.Count > 0 ? levels.Max() : 0;
      values["same_species"] = kinds.Distinct().Count() == 1 ? 1 : 0;

      foreach (ContextValue one in battle.growth_rules.transformation.contexts)
      {
         values[one.name] = one.range.clamp(GrowthValues.context_value(one, context));
      }

      foreach (GameReference one in battle.references)
      {
         values[$"{one.kind}.{one.name}"] = MemberValues.state_of(one, game);
      }

      return values;
   }

   /// <summary>The value of an expression.</summary>
   public static long value_of(BattleInfo battle, int expression, IReadOnlyDictionary<string, long> values)
   {
      ValueExpression one = battle.combine.expressions[expression];
      return FormulaMath.evaluate(one.tree, values, one.constants);
   }

   /// <summary>What expressions read from a species that could come out.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="species">The species; null gives 0 for everything.</param>
   /// <param name="prefix">The word before the names.</param>
   public static Dictionary<string, long> of_species(BattleInfo battle, int? species, string prefix)
   {
      Dictionary<string, long> values = [];

      foreach ((int i, string part) in WhenInput.PARTS.Index())
      {
         values[$"{prefix}.{part}"] = species is int one ? MemberValues.part_of(battle, one, i) : 0;
      }

      foreach ((int i, string type) in battle.names["types"].Index())
      {
         values[$"{prefix}.{ValueScope.type_word(type)}"] =
            species is int one && battle.species[one].types.Contains(i) ? 1 : 0;
      }

      foreach (SpeciesField field in battle.species_fields)
      {
         values[$"{prefix}.{field.name}"] = species is int one ? battle.species[one].fields[field.name] : 0;
      }

      return values;
   }

   /// <summary>Some values with others in front of them.</summary>
   public static Dictionary<string, long> with(IReadOnlyDictionary<string, long> values,
                                               IReadOnlyDictionary<string, long> others)
   {
      Dictionary<string, long> made = new(values);

      foreach ((string name, long value) in others)
      {
         made[name] = value;
      }

      return made;
   }

   private static void add_record(BattleInfo battle, Dictionary<string, long> values, string role,
                                  Dictionary<string, long> read, int? species)
   {
      foreach ((string name, WhenInput input) in battle.combine.scope!.inputs)
      {
         if (input.kind is InputKind.Role or InputKind.Stat or InputKind.Knows or InputKind.Passive or
             InputKind.HasType)
         {
            values[$"{role}.{name}"] = read.GetValueOrDefault(name);
         }
      }

      foreach ((int i, string part) in WhenInput.PARTS.Index())
      {
         values[$"{role}.{part}"] = species is int one ? MemberValues.part_of(battle, one, i) : 0;
      }

      foreach (SpeciesField field in battle.species_fields)
      {
         values[$"{role}.{field.name}"] = species is int one ? battle.species[one].fields[field.name] : 0;
      }
   }
}
