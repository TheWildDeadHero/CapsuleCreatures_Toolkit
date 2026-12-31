using Jade.Core.Compilers.Battles;
using Jade.Core.Json;
using static Jade.Core.Battles.Bench.ScenarioWords;

namespace Jade.Core.Battles.Bench;

/// <summary>Checks the names and pools of a scenario against a compiled battle.</summary>
/// <param name="battle">The battle.</param>
internal sealed class ScenarioNameCheck(BattleInfo battle)
{
   private const string RESOURCES = "resources";

   private readonly List<string> problems = [];
   private readonly Dictionary<string, VolatileInfo> volatiles =
      battle.names["volatiles"].Zip(battle.volatiles).ToDictionary(one => one.First, one => one.Second);
   private readonly OrderedDictionary<string, StageInfo> stages =
      new(battle.stages.Select(one => KeyValuePair.Create(one.name, one)));

   /// <summary>What is wrong with a scenario that has the right form.</summary>
   public List<string> check(JsonObject scenario)
   {
      foreach ((int i, JsonObject party) in scenario.objects(PARTIES).Index())
      {
         problems.AddRange((party.child("bag") ?? []).Keys.Where(name => !battle.names["items"].Contains(name)).Select(
            name => $"{PARTIES}[{i}].bag.{name}: unknown item {Checks.quote(name)}"));

         foreach ((int m, JsonObject member) in party.objects(MEMBERS).Index())
         {
            check_resources($"{PARTIES}[{i}].{MEMBERS}[{m}]", member, true);
         }
      }

      foreach ((int i, JsonObject poke) in scenario.objects(POKES).Index())
      {
         check_poke($"{POKES}[{i}]", poke);
      }

      return problems;
   }

   private void check_poke(string where, JsonObject poke)
   {
      check_resources(where, poke, false);

      foreach ((string key, string list) in new[] { ("status", "statuses"), (ITEM, "items") })
      {
         if (poke.text(key) is string name && !battle.names[list].Contains(name))
         {
            problems.Add($"{where}.{key}: unknown {key} {Checks.quote(name)}");
         }
      }

      problems.AddRange(poke.texts("volatiles").Index().Where(one => !volatiles.ContainsKey(one.Item)).Select(
         one => $"{where}.volatiles[{one.Index}]: unknown volatile {Checks.quote(one.Item)}"));

      foreach (string name in (poke.child("counters") ?? []).Keys)
      {
         if (!volatiles.TryGetValue(name, out VolatileInfo? found))
         {
            problems.Add($"{where}.counters.{name}: unknown volatile {Checks.quote(name)}");
         }
         else if (found.counter == Checks.NONE8)
         {
            problems.Add($"{where}.counters.{name}: the volatile {name} has no counter");
         }
      }

      check_stages(where, poke.child("stages") ?? []);
   }

   private void check_stages(string where, JsonObject given)
   {
      foreach ((string name, object? value) in given)
      {
         if (!stages.TryGetValue(name, out StageInfo? stage))
         {
            problems.Add($"{where}.stages.{name}: unknown stage {Checks.quote(name)} ({Checks.listed(stages.Keys)})");
         }
         else if (value is long number && (number < stage.scale.range.low || number > stage.scale.range.high))
         {
            problems.Add($"{where}.stages.{name}: {stage.scale.range.low} to {stage.scale.range.high} (the stage's " +
                         $"range)");
         }
      }
   }

   private void check_resources(string where, JsonObject from, bool is_record)
   {
      foreach ((string name, object? value) in from.child(RESOURCES) ?? [])
      {
         string place = $"{where}.{RESOURCES}.{name}";

         if (battle.resources.Find(one => one.name == name) is not ResourceInfo resource)
         {
            problems.Add($"{place}: unknown resource {Checks.quote(name)} " +
                         $"({Checks.listed(battle.resources.Select(one => one.name))})");
            continue;
         }

         if (resource.of_moves != value is JsonArray)
         {
            problems.Add($"{place}: {(resource.of_moves ? "a list, one value per move slot" : "a number")}");
         }
         else if (value is JsonArray list && list.Any(one => one is long and > Checks.U8_MAX))
         {
            problems.Add($"{place}: 0 to {Checks.U8_MAX} (a move pool is 8 bits)");
         }

         if (is_record && resource.persist_name is null)
         {
            problems.Add($"{place}: refilled every battle (no persist role); poke it with pokes[].resources");
         }
      }
   }
}
