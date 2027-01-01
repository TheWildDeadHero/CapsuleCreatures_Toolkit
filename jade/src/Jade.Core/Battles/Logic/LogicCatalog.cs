using System.Text.RegularExpressions;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>A hook as the logic page offers it.</summary>
/// <param name="hook">What it is.</param>
/// <param name="owners">The kinds of owners that can handle it, sorted.</param>
/// <param name="yields">Whether its handlers may pause.</param>
internal sealed record HookChoice(HookSpec hook, IReadOnlyList<string> owners, bool yields)
{
   /// <summary>Its name.</summary>
   public string name => hook.name;

   /// <summary>Whether it is a phase of a move.</summary>
   public bool is_phase => EffectHooks.MOVE_PHASES.Contains(hook.name);

   /// <summary>Whether its handlers can run once for each foe.</summary>
   public bool can_repeat => EffectHooks.PER_FOE_HOOKS.Contains(hook.name);

   /// <summary>What it is, in lines.</summary>
   public string text
   {
      get
      {
         List<string> lines =
         [
            hook.binds,
            hook.value is Compilers.Rulesets.Bounds value ? $"value: {value.low}..{value.high}"
               : $"value: {LogicCatalog.NO_VALUE} (no modify)",
            $"verdicts: {LogicCatalog.listed(hook.results.Order(StringComparer.Ordinal))}",
            $"engine draws: {(hook.draws.Length > 0 ? hook.draws : "none")}",
            $"may yield / ask: {(yields ? "yes" : "no")}",
         ];

         if (can_repeat)
         {
            lines.Add("per_foe: runs once per foe");
         }

         lines.Add($"held by: {string.Join(", ", owners)}");
         return string.Join('\n', lines);
      }
   }
}

/// <summary>A point of the ruleset as the logic page offers it.</summary>
internal sealed record PointChoice(string name, int number, string holder, IReadOnlyList<string> sources,
                                   IReadOnlyList<object?> range)
{
   /// <summary>What it is, in lines.</summary>
   public string text => string.Join('\n', $"point {number}: modifies the ruleset value, pure code",
                                     $"holder: {holder}",
                                     $"sources: {LogicCatalog.listed(sources)}",
                                     $"range: {(range.Count > 1 ? $"{range[0]}..{range[1]}" : LogicCatalog.NO_VALUE)}",
                                     "draws: none (pure)", "may yield / ask: no");
}

/// <summary>A function of effect logic.</summary>
internal sealed record FunctionChoice(string name, int least, int most, string signature, string text);

/// <summary>What effect logic can be written with.</summary>
internal static partial class LogicCatalog
{
   /// <summary>What stands for nothing.</summary>
   public const string NO_VALUE = "-";

   private const string MORE = "...";
   private const string ODDS = "odds";
   private const int FIRST_CREATURE = 2;
   private static readonly IReadOnlyList<string> odds_creatures = ["user", "target"];

   private static readonly Dictionary<string, (string[] names, string text)> function_texts = new()
   {
      ["min"] = (["a", "b"], "the smaller of a and b"), ["max"] = (["a", "b"], "the larger of a and b"),
      ["clamp"] = (["v", "lo", "hi"], "v kept within [lo, hi]"), ["abs"] = (["v"], "v without its sign"),
      ["pick"] = (["i", "a", "b", MORE], "the i-th of the values after it (from 0)"),
      ["scale"] = (["v", "q8"], "v times q8 / 256"),
      ["chance"] = (["n", "m"], "true n times in m (draws a random number unless certain)"),
      ["between"] = (["lo", "hi"], "a random number from lo to hi"),
      ["rand"] = (["n"], "a random number from 0 to n - 1"),
      ["is_foe"] = (["a", "b"], "whether battler b is a foe of battler a"),
      ["is_ally"] = (["a", "b"], "whether battler b is an ally of battler a"),
      [ODDS] = (["n", "m", "by", "on"], "true n times in m as the ruleset's effect_odds pipeline scales them, by " +
                "battler `by` on battler `on` (default user on target; the pipeline reads the odds stat of both); " +
                "without the pipeline: the plain odds, as chance()"),
   };

   /// <summary>The functions, by name.</summary>
   public static readonly IReadOnlyList<FunctionChoice> FUNCTIONS =
      EffectActions.FUNCTIONS.OrderBy(one => one.Key, StringComparer.Ordinal)
         .Select(one => function(one.Key, one.Value.least, one.Value.most)).ToList();

   /// <summary>The subjects an expression can read, each with the group of what it has.</summary>
   public static readonly IReadOnlyList<(string subject, OrderedDictionary<string, RefSpec> has)> SUBJECTS =
   [
      .. battlers().Select(one => (one, EffectRefs.OF_BATTLER)), ("move", EffectRefs.OF_MOVE),
      ("field", EffectRefs.OF_FIELD), ("side(holder)", EffectRefs.OF_SIDE), ("side(other)", EffectRefs.OF_SIDE),
      ("(global)", EffectRefs.GLOBAL),
   ];

   /// <summary>The words of the creatures of a run.</summary>
   public static IReadOnlyList<string> battlers() => EffectRefs.BATTLERS;

   /// <summary>The hooks, of one kind of owner or all.</summary>
   public static List<HookChoice> hooks(string? kind = null)
   {
      return EffectHooks.HOOKS.Select(hook => new HookChoice(hook, owners_of(hook), may_yield(hook.name)))
         .Where(one => one.owners.Count > 0 && (kind is null || one.owners.Contains(kind))).ToList();
   }

   /// <summary>The points of the ruleset.</summary>
   public static List<PointChoice> points(BattleProject project)
   {
      return Pipelines.point_names(project.ruleset).Index().Select(one =>
      {
         JsonObject point = Pipelines.point(project.ruleset, one.Item);
         return new PointChoice(one.Item, one.Index, point.text("holder") ?? odds_creatures[0], point.texts("sources"),
                                point.array("range") ?? []);
      }).ToList();
   }

   /// <summary>A call of a function to start from.</summary>
   /// <exception cref="DocumentError">There is no such function.</exception>
   public static string call(string name, int count)
   {
      FunctionChoice function = FUNCTIONS.FirstOrDefault(one => one.name == name) ?? throw new DocumentError(
         $"unknown function {JsonText.repr(name)} (functions: {string.Join(", ", FUNCTIONS.Select(one => one.name))})");
      string[] values = Enumerable.Repeat("1", Math.Clamp(count, function.least, function.most)).ToArray();

      if (name == ODDS)
      {
         values[1] = "2";

         for (int i = FIRST_CREATURE; i < values.Length; i++)
         {
            values[i] = odds_creatures[(i - FIRST_CREATURE) % odds_creatures.Count];
         }
      }

      return $"{name}({string.Join(", ", values)})";
   }

   /// <summary>The words offered while typing an expression.</summary>
   public static List<string> words(BattleProject project)
   {
      IEnumerable<string> reads = SUBJECTS.Where(one => !one.subject.Contains('(')).SelectMany(
         one => one.has.Keys.Select(field => $"{one.subject}.{field}"));
      IEnumerable<string> names = LogicNames.lists(project).Values.SelectMany(list => list)
         .Where(name => identifier().IsMatch(name));
      return
      [
         .. CONTEXT.Concat(EffectActions.FUNCTIONS.Keys).Concat(["and", "or", "not", "true", "false"]).Concat(reads)
            .Concat(names).Distinct().Order(StringComparer.Ordinal),
      ];
   }

   /// <summary>The words that say what a value is of.</summary>
   public static readonly IReadOnlySet<string> CONTEXT =
      EffectRefs.BATTLERS.Concat(EffectRefs.GLOBAL.Keys).Concat(["field", "side", EffectRefs.NONE]).ToHashSet();

   /// <summary>The words that say how something is done.</summary>
   public static readonly IReadOnlySet<string> MODES =
      EffectActions.ALL.Values.SelectMany(action => action.parts).SelectMany(part => part.choices ?? [])
         .Concat(EffectRefs.BATTLER_SETS).Concat(EffectActions.ASK_KINDS)
         .Concat([EffectHooks.PER_FOE, "true", "false", "announce", "at", "about", "value", "heal"]).ToHashSet();

   /// <summary>The names an argument of a read can be.</summary>
   public static List<string> arguments(OrderedDictionary<string, List<string>> names, string? argument)
   {
      return argument switch
      {
         null => [], "index" => ["0", "1"],
         "has" => EffectRefs.HAS_LISTS.SelectMany(one => names.GetValueOrDefault(one.list) ?? []).Distinct().ToList(),
         _ => names.GetValueOrDefault(argument) ?? [],
      };
   }

   /// <summary>Some names as a text.</summary>
   public static string listed(IEnumerable<string> names)
   {
      return string.Join(", ", names) is { Length: > 0 } text ? text : NO_VALUE;
   }

   private static List<string> owners_of(HookSpec hook)
   {
      return LogicOwners.KINDS.Where(kind => hook.owners.Contains(kind) &&
                                             (kind != EffectHooks.GLOBAL ||
                                              Compilers.Battles.LogicSources.GLOBAL_HOOKS.Contains(hook.name)))
         .Order(StringComparer.Ordinal).ToList();
   }

   private static bool may_yield(string hook) => EffectHooks.YIELD_PHASES.Contains(hook);

   private static FunctionChoice function(string name, int least, int most)
   {
      (string[] names, string text) = function_texts[name];
      List<string> shown = names.Where(one => one != MORE).ToList();
      List<string> optional = shown.Skip(least).ToList();

      if (names.Contains(MORE))
      {
         optional.Add(MORE);
      }

      string rest = optional.Count > 0 ? $"[, {string.Join(", ", optional)}]" : "";
      return new FunctionChoice(name, least, most, $"{name}({string.Join(", ", shown.Take(least))}{rest})", text);
   }

   [GeneratedRegex(@"\A[A-Za-z_][A-Za-z0-9_]*\z", RegexOptions.CultureInvariant)]
   private static partial Regex identifier();
}
