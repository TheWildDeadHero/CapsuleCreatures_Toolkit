using Jade.Core.Compilers.Rulesets;

namespace Jade.Core.Compilers.Battles;

/// <summary>A value the game gives to conditions.</summary>
/// <param name="name">Its name.</param>
/// <param name="values">The names of its values.</param>
/// <param name="range">Its values.</param>
/// <param name="usual">Its value before the game sets it.</param>
/// <param name="source">Where it is from: the game or the clock.</param>
internal sealed record ContextValue(string name, IReadOnlyList<string> values, Bounds range, int usual, int source);

/// <summary>A condition about a creature.</summary>
/// <param name="tree">Its formula.</param>
/// <param name="expr">The formula as it is written.</param>
/// <param name="triggers">The moments it can hold at, a bit each.</param>
/// <param name="scope">What it can read.</param>
/// <param name="owner">What it belongs to.</param>
internal sealed record GrowthRule(FormulaNode tree, string expr, int triggers, WhenScope scope, string owner)
{
   /// <summary>The inputs it reads.</summary>
   public HashSet<string> used { get; } = tree.used_inputs();

   /// <summary>Whether it holds.</summary>
   public bool holds(IReadOnlyDictionary<string, long> values)
   {
      return FormulaMath.evaluate(tree, values, scope.constants) != 0;
   }
}

/// <summary>A change into another species.</summary>
/// <param name="into">The number of the species.</param>
/// <param name="into_name">Its name.</param>
/// <param name="also">The number of a species that comes beside it, or none.</param>
/// <param name="also_name">Its name.</param>
/// <param name="rule">The number of its condition.</param>
/// <param name="takes_item">Whether it takes the item.</param>
/// <param name="triggers">Its moments.</param>
internal sealed record TransformInfo(int into, string into_name, int also, string? also_name, int rule, bool takes_item,
                                     int triggers);

/// <summary>A form of a species.</summary>
internal sealed record FormInfo
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>The number of its name.</summary>
   public int name_id { get; init; }

   /// <summary>Its values for the stats.</summary>
   public required IReadOnlyList<int> base_stats { get; init; }

   /// <summary>Its types.</summary>
   public required IReadOnlyList<int> types { get; init; }

   /// <summary>Its passives.</summary>
   public required IReadOnlyList<int> passives { get; init; }

   /// <summary>Its picture from the front.</summary>
   public required uint front { get; init; }

   /// <summary>Its picture from the back.</summary>
   public required uint back { get; init; }

   /// <summary>The number of its condition, or null.</summary>
   public int? rule { get; init; }

   /// <summary>Its moments.</summary>
   public int triggers { get; init; }
}

/// <summary>How a species changes.</summary>
/// <param name="name">The species.</param>
/// <param name="transforms">Its changes into others.</param>
/// <param name="forms">Its forms.</param>
/// <param name="base_rule">The condition of its own form, or null.</param>
/// <param name="base_triggers">That one's moments.</param>
internal sealed record SpeciesGrowth(string name, IReadOnlyList<TransformInfo> transforms,
                                     IReadOnlyList<FormInfo> forms,
                                     int? base_rule, int base_triggers);

/// <summary>How creatures change in general.</summary>
/// <param name="contexts">The values from the game.</param>
/// <param name="cancel">The moments a player can stop a change at, a bit each.</param>
/// <param name="learn">Whether a changed creature learns moves.</param>
/// <param name="form_role">The number of the role that is the form, or null.</param>
/// <param name="form_role_name">Its name.</param>
/// <param name="form_stored">Whether the record holds it.</param>
/// <param name="blocked">The condition that stops changes, or null.</param>
internal sealed record TransformationInfo(IReadOnlyList<ContextValue> contexts, int cancel, bool learn, int? form_role,
                                          string? form_role_name, bool form_stored, object? blocked);

/// <summary>How creatures are trained.</summary>
/// <param name="gain">The formula of a gain.</param>
/// <param name="stat_cap">The most for a stat.</param>
/// <param name="total_cap">The most for all stats.</param>
/// <param name="yields">The number of each stat's species field, or none.</param>
/// <param name="point">The point that changes a gain, or null.</param>
internal sealed record TrainingInfo(string gain, int stat_cap, int total_cap, IReadOnlyList<int> yields, string? point);

/// <summary>The growth rules of a battle.</summary>
internal sealed class GrowthInfo
{
   /// <summary>How creatures change in general.</summary>
   public required TransformationInfo transformation { get; init; }

   /// <summary>How they are trained, or null.</summary>
   public required TrainingInfo? training { get; init; }

   /// <summary>Every condition, by number; other parts of a battle add theirs.</summary>
   public required List<GrowthRule> rules { get; init; }

   /// <summary>How each species changes.</summary>
   public required IReadOnlyList<SpeciesGrowth> species { get; init; }

   /// <summary>The names of the forms, by number.</summary>
   public required IReadOnlyList<string> form_names { get; init; }

   /// <summary>The number of the condition that stops changes, or null.</summary>
   public required int? blocked { get; init; }

   /// <summary>The roles that are computed again after a change.</summary>
   public required IReadOnlyList<string> rederive { get; init; }

   /// <summary>What the conditions can read.</summary>
   public required WhenScope scope { get; init; }

   /// <summary>Whether something reads species fields.</summary>
   public bool reads_fields => training?.yields.Any(one => one != Checks.NONE8) == true || rules.Any(
      rule => rule.used.Any(name => name.StartsWith(GenerationCompiler.SPECIES_PREFIX, StringComparison.Ordinal)));

   /// <summary>Adds a condition; gives its number.</summary>
   public int add(GrowthRule rule)
   {
      rules.Add(rule);
      return rules.Count - 1;
   }
}
