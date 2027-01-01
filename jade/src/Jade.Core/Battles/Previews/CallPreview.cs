using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What a call does: whether it can be made, its odds, its fee and what it changes.</summary>
internal sealed record CallOutcome
{
   /// <summary>Whether the call's condition holds.</summary>
   public required bool holds { get; init; }

   /// <summary>The odds that it is answered; null is always.</summary>
   public required long? odds { get; init; }

   /// <summary>What the odds are out of.</summary>
   public required int out_of { get; init; }

   /// <summary>What it costs.</summary>
   public required long fee { get; init; }

   /// <summary>The steps until the creature arrives, or null if it does not come.</summary>
   public required long? after { get; init; }

   /// <summary>The odds that it arrives; null is always.</summary>
   public required long? arrive_odds { get; init; }

   /// <summary>What those odds are out of.</summary>
   public required int arrive_out_of { get; init; }

   /// <summary>The steps until the next call.</summary>
   public required long rest { get; init; }

   /// <summary>The roles that change, by the moment.</summary>
   public required OrderedDictionary<string, OrderedDictionary<string, long>> changes { get; init; }
}

/// <summary>Works out what a call does, as the engine does it.</summary>
/// <param name="battle">The battle.</param>
/// <param name="callee">The creature that is called.</param>
/// <param name="caller">The one that calls, or null.</param>
internal sealed class CallPreview(BattleInfo battle, JsonObject callee, JsonObject? caller)
{
   private const int NO_EXPRESSION = Checks.NONE16;
   private const string CALLS = "calls";
   private const string UNANSWERED = "unanswered";

   /// <summary>What a call does.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="name">The call method.</param>
   /// <param name="callee">The creature that is called.</param>
   /// <param name="caller">The one that calls, or null.</param>
   /// <param name="parts">The contact's numbers: calls, contacts, alike, coming.</param>
   public static CallOutcome of(BattleInfo battle, string name, JsonObject callee, JsonObject? caller,
                                IReadOnlyDictionary<string, long> parts)
   {
      CallMethod method = battle.calls?.methods.FirstOrDefault(one => one.name == name) ??
         throw new ManifestError($"{CallCompiler.KEY}.{CallCompiler.METHODS}: no {Checks.quote(name)}");
      return new CallPreview(battle, callee, caller).run(method, parts);
   }

   /// <summary>The outcome in a line.</summary>
   public static string text_of(CallOutcome outcome)
   {
      List<string> parts = outcome.holds ? [] : ["the condition does not hold"];
      parts.AddRange([$"odds {odds_text(outcome.odds, outcome.out_of)}", $"fee {outcome.fee}",
                      $"rest {outcome.rest} steps"]);

      if (outcome.after is long after)
      {
         parts.Add($"arrives after {after} steps, {odds_text(outcome.arrive_odds, outcome.arrive_out_of)}");
      }

      parts.AddRange(outcome.changes.Where(one => one.Value.Count > 0).Select(
                        one => $"{one.Key}: " +
                               string.Join(", ", one.Value.Select(role => $"{role.Key} {role.Value}"))));
      return string.Join("; ", parts);
   }

   private static string odds_text(long? odds, int out_of)
   {
      return odds is long value ? $"{Math.Min(value, out_of)} in {out_of}" : "always";
   }

   private CallOutcome run(CallMethod method, IReadOnlyDictionary<string, long> before)
   {
      Dictionary<string, long> answered = new(before)
      {
         [CALLS] = Math.Min(RulesetLimits.U16_MAX, before.GetValueOrDefault(CALLS) + 1),
      };
      OrderedDictionary<string, OrderedDictionary<string, long>> changes = [];

      foreach ((string moment, List<CallChange> rows) in CallCompiler.MOMENTS.Zip(method.changes))
      {
         changes[moment] = changed(rows, moment == UNANSWERED ? before : answered);
      }

      return new CallOutcome
      {
         holds = value(method.requires, before, callee) is not 0, odds = value(method.odds, before, callee),
         out_of = method.out_of, fee = value(method.fee, before, callee) ?? 0,
         after = method.arrives ? short_of(method.after, answered) : null,
         arrive_odds = value(method.arrive_odds, answered, callee), arrive_out_of = method.arrive_out_of,
         rest = short_of(method.rest, before), changes = changes,
      };
   }

   private OrderedDictionary<string, long> changed(List<CallChange> rows, IReadOnlyDictionary<string, long> parts)
   {
      JsonObject record = JsonValues.copy_object(callee);

      foreach (CallChange row in rows)
      {
         record[row.role_name] = Math.Min(row.top, value(row.value, parts, record) ?? 0);
      }

      OrderedDictionary<string, long> made = [];

      foreach (CallChange row in rows)
      {
         made[row.role_name] = record.integer(row.role_name, 0);
      }

      return made;
   }

   private long short_of(int expression, IReadOnlyDictionary<string, long> parts)
   {
      return Math.Min(RulesetLimits.U16_MAX, value(expression, parts, callee) ?? 0);
   }

   private long? value(int expression, IReadOnlyDictionary<string, long> parts, JsonObject record)
   {
      if (expression == NO_EXPRESSION)
      {
         return null;
      }

      Dictionary<string, long> values = CombineValues.of_inputs(battle, CallCompiler.RECORDS, [0, 1],
                                                                caller is null ? [record] : [record, caller]);

      foreach (string part in CallCompiler.PARTS)
      {
         values[part] = parts.GetValueOrDefault(part);
      }

      return Math.Clamp(CombineValues.value_of(battle, expression, values), 0, RulesetLimits.COMBINE_VALUE_MAX);
   }
}
