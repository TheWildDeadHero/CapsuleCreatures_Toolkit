using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What happens to a creature: it turns into a species, takes a form, or is held back.</summary>
/// <param name="kind">"species", "form" or "blocked".</param>
/// <param name="name">The species or the form.</param>
/// <param name="form">The number of the form.</param>
/// <param name="also">A species that comes beside it, or null.</param>
/// <param name="takes_item">Whether the held item is used up.</param>
internal sealed record GrowthChange(string kind, string name, int form = 0, string? also = null,
                                    bool takes_item = false)
{
   public const string BLOCKED = "blocked";
   public const string SPECIES = "species";
   public const string FORM = "form";

   /// <summary>The change in words.</summary>
   public static string text_of(GrowthChange? change)
   {
      return change switch
      {
         null => "nothing happens",
         { kind: BLOCKED } => "blocked (the structure's blocked expression holds)",
         { kind: FORM } => $"takes the form {change.name} (form {change.form})",
         _ => $"becomes {change.name}" + (change.also is null ? "" : $" (and {change.also} joins the party)") +
              (change.takes_item ? ", using up the held item" : ""),
      };
   }
}

/// <summary>What conditions about creatures read from a record, and what they decide.</summary>
internal static class GrowthValues
{
   private const string SPECIES = "species";
   private const string SPECIES_KEY = "species_key";
   private const string LEVEL = "level";
   private const string TRAIT = "trait";

   private static readonly string[] stat_roles = ["stat_genes", "stat_training", "stat_awaken"];

   /// <summary>The number of a record's species.</summary>
   public static int species_of(BattleInfo battle, JsonObject record)
   {
      int found = record.text(SPECIES) is string name ? battle.species.FindIndex(one => one.name == name)
         : battle.species.FindIndex(one => one.key == record.integer(SPECIES_KEY, 0));
      return found >= 0 ? found : throw new DocumentError(
         $"the record does not fit the layout: {JsonText.repr(record.get(SPECIES))}");
   }

   /// <summary>The form a record has.</summary>
   public static int form_of(BattleInfo battle, JsonObject record)
   {
      return battle.growth_rules.transformation.form_role_name is not string role ? 0
         : (int)(record.ContainsKey(role) ? record.integer(role, 0) : derived(battle, record).integer(role, 0));
   }

   /// <summary>The values of derived roles for a record.</summary>
   public static JsonObject derived(BattleInfo battle, JsonObject record)
   {
      Dictionary<string, long> values = inputs(battle, record);
      JsonObject made = [];

      foreach (GenerationEntry entry in battle.generation.Where(one => one.kind == GenerationCompiler.DERIVED))
      {
         made[entry.role] = shaped(battle, entry, values);
      }

      return made;
   }

   /// <summary>A record with its derived roles computed again.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="record">The record.</param>
   /// <param name="kept">The roles to leave.</param>
   public static JsonObject derived_again(BattleInfo battle, JsonObject record, IReadOnlyCollection<string> kept)
   {
      JsonObject made = JsonValues.copy_object(record);

      foreach (GenerationEntry entry in battle.generation.Where(
                  one => one.kind == GenerationCompiler.DERIVED && !kept.Contains(one.role) &&
                         battle.layout.find(one.role) is not null))
      {
         made[entry.role] = shaped(battle, entry, inputs(battle, made));
      }

      return made;
   }

   /// <summary>The stats of a record.</summary>
   public static List<long> stats(BattleInfo battle, JsonObject record)
   {
      int species = species_of(battle, record);
      int form = form_of(battle, record);
      IReadOnlyList<FormInfo> forms = battle.growth_rules.species[species].forms;
      IReadOnlyList<int> values = form >= 1 && form <= forms.Count ? forms[form - 1].base_stats
         : battle.species[species].base_stats;
      List<List<long>> own = stat_roles.Select(
         role => battle.stats.Select(stat => record.child(role)?.integer(stat.name, 0) ?? 0).ToList()).ToList();
      long trait = record.integer(TRAIT, 0);
      long level = Math.Max(1, Math.Min(record.integer(LEVEL, 1), battle.rules.level_max));
      return battle.stats.Select((stat, i) => Math.Max(1, Math.Min(Checks.U16_MAX, stat_of(
         battle, i, values[i], own[0][i], own[1][i], own[2][i], level,
         trait < battle.traits.Count ? battle.traits[(int)trait].percent[i] : Checks.PERCENT)))).ToList();
   }

   /// <summary>A stat by its formula.</summary>
   public static long stat_of(BattleInfo battle, int stat, long of, long gene, long training, long awaken, long level,
                              long percent)
   {
      return battle.ruleset.stat_formulas[battle.stats[stat].formula].run(new Dictionary<string, long>
      {
         ["base"] = of, ["gene"] = gene, ["training"] = training, ["awaken"] = awaken, ["level"] = level,
         ["trait_pct"] = percent,
      });
   }

   /// <summary>The stats of a species at a level.</summary>
   public static List<long> stats_of(BattleInfo battle, string species, long level, IReadOnlyList<long>? genes = null,
                                     IReadOnlyList<long>? training = null, string? trait = null,
                                     IReadOnlyList<long>? awaken = null)
   {
      SpeciesInfo one = battle.species.First(one => one.name == species);
      List<int>? percent = trait is null ? null : battle.traits[battle.names["traits"].ToList().IndexOf(trait)].percent;
      return battle.stats.Select((_, i) => stat_of(battle, i, one.base_stats[i], genes?[i] ?? 0, training?[i] ?? 0,
                                                   awaken?[i] ?? 0, level, percent?[i] ?? Checks.PERCENT)).ToList();
   }

   /// <summary>What conditions read from a record at a moment.</summary>
   public static Dictionary<string, long> of(BattleInfo battle, JsonObject record, string trigger, string? item = null,
                                             JsonObject? context = null)
   {
      return of(battle, battle.growth_rules.scope, record, trigger, item, context, null);
   }

   /// <summary>What the conditions of a scope read from a record at a moment.</summary>
   public static Dictionary<string, long> of(BattleInfo battle, WhenScope scope, JsonObject record, string trigger,
                                             string? item, JsonObject? context,
                                             IReadOnlyDictionary<string, long>? game)
   {
      JsonObject full = derived(battle, record);

      foreach ((string key, object? value) in record)
      {
         full[key] = value;
      }

      Lazy<List<long>> stats_now = new(() => stats(battle, record));
      SpeciesInfo species = battle.species[species_of(battle, record)];
      Dictionary<string, long> values = [];

      foreach ((string name, WhenInput input) in scope.inputs)
      {
         values[name] = input.kind switch
         {
            InputKind.Role => part_of(full.get(input.part!.role), input.part, battle),
            InputKind.Stat => stats_now.Value[input.index],
            InputKind.Field => species.fields[battle.species_fields[input.index].name],
            InputKind.Trigger => Checks.position(GrowthCompiler.TRIGGERS, trigger),
            InputKind.Item => item is not null && WhenRules.ITEM_TRIGGERS.Contains(trigger)
               ? battle.names["items"].ToList().IndexOf(item) + 1 : 0,
            InputKind.Context => context_value(battle.growth_rules.transformation.contexts[input.index], context),
            _ => MemberValues.of(battle, input, record, game),
         };
      }

      return values;
   }

   /// <summary>Whether a condition holds.</summary>
   public static bool holds(BattleInfo battle, int rule, IReadOnlyDictionary<string, long> values)
   {
      return battle.growth_rules.rules[rule].holds(values);
   }

   /// <summary>What happens to a creature at a moment, or null.</summary>
   public static GrowthChange? change_of(BattleInfo battle, JsonObject record, string trigger, string? item = null,
                                         JsonObject? context = null)
   {
      GrowthInfo growth = battle.growth_rules;
      Dictionary<string, long> values = of(battle, record, trigger, item, context);
      int bit = 1 << Checks.position(GrowthCompiler.TRIGGERS, trigger);

      if (growth.blocked is int blocked && holds(battle, blocked, values))
      {
         return new GrowthChange(GrowthChange.BLOCKED, "");
      }

      SpeciesGrowth species = growth.species[species_of(battle, record)];

      if (species.transforms.FirstOrDefault(one => (one.triggers & bit) != 0 && holds(battle, one.rule, values)) is
          TransformInfo into)
      {
         return new GrowthChange(GrowthChange.SPECIES, into.into_name, 0, into.also_name, into.takes_item);
      }

      int now = form_of(battle, record);

      foreach ((int i, FormInfo form) in species.forms.Index())
      {
         if (form.rule is int rule && (form.triggers & bit) != 0 && i + 1 != now && holds(battle, rule, values))
         {
            return new GrowthChange(GrowthChange.FORM, form.name, i + 1);
         }
      }

      return now != 0 && species.base_rule is int own && (species.base_triggers & bit) != 0 &&
             holds(battle, own, values) ? new GrowthChange(GrowthChange.FORM, GrowthCompiler.BASE_FORM) : null;
   }

   /// <summary>The training a creature has after a victory.</summary>
   public static List<long> trained(BattleInfo battle, IReadOnlyList<long> training, string foe, long level)
   {
      List<long> made = [.. training];

      if (battle.growth_rules.training is not TrainingInfo rules)
      {
         return made;
      }

      SpeciesInfo species = battle.species.First(one => one.name == foe);
      long total = made.Sum();

      foreach ((int i, int field) in rules.yields.Index())
      {
         long given = field == Checks.NONE8 ? 0 : species.fields[battle.species_fields[field].name];

         if (given == 0)
         {
            continue;
         }

         long gain = battle.ruleset.formulas[rules.gain].run([given, made[i], total, level]);
         gain = Math.Min(gain, Math.Min(rules.total_cap - total, rules.stat_cap - made[i]));

         if (gain > 0)
         {
            made[i] += gain;
            total += gain;
         }
      }

      return made;
   }

   /// <summary>The value of a derived role's element.</summary>
   internal static long derive(GenerationEntry entry, Dictionary<string, long> values, int element)
   {
      return entry.formula!.run(new Dictionary<string, long>(values) { [GenerationCompiler.ELEMENT] = element });
   }

   /// <summary>What derived roles read from a record.</summary>
   internal static Dictionary<string, long> inputs(BattleInfo battle, JsonObject record)
   {
      Dictionary<string, long> values = [];

      foreach ((string name, RecordInput input) in GenerationCompiler.inputs_of(battle.layout))
      {
         values[name] = (record.integer(input.role, 0) >> input.shift) & input.mask;
      }

      SpeciesInfo? species = battle.species.LastOrDefault(one => one.key == record.integer(SPECIES_KEY, 0));

      foreach (SpeciesField field in battle.species_fields)
      {
         values[GenerationCompiler.SPECIES_PREFIX + field.name] = species?.fields[field.name] ?? field.usual;
      }

      return values;
   }

   private static object? shaped(BattleInfo battle, GenerationEntry entry, Dictionary<string, long> values)
   {
      List<object?> made = Enumerable.Range(0, Math.Max(entry.count, 1))
                                     .Select(i => (object?)derive(entry, values, i)).ToList();
      return entry.count == 1 ? made[0]
         : RecordLayout.PER_STAT_ROLES.Contains(entry.role)
            ? new JsonObject(battle.stats.Zip(made, (stat, value) => KeyValuePair.Create(stat.name, value)))
            : new JsonArray(made);
   }

   private static long part_of(object? value, RecordPart part, BattleInfo battle)
   {
      if (part.is_one_of_many)
      {
         return value switch
         {
            JsonArray list when part.element < list.Count => number(list[part.element]),
            JsonObject stats when RecordLayout.PER_STAT_ROLES.Contains(part.role) =>
               stats.integer(battle.stats[part.element].name, 0),
            _ => 0,
         };
      }

      return part.mask == 0 ? number(value) : (number(value) >> part.shift) & part.mask;
   }

   internal static long context_value(ContextValue value, JsonObject? context)
   {
      return context?.get(value.name) switch
      {
         null => value.usual,
         string word => value.values.Contains(word) ? Checks.position(value.values, word)
            : throw new DocumentError($"{JsonText.repr(word)} is not in list"),
         object given => number(given),
      };
   }

   internal static long number(object? value) => value is long given ? given : 0;
}
