using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Battles.Bench.ScenarioWords;

namespace Jade.Core.Battles.Bench;

/// <summary>Checks that a scenario has the form the bench reads.</summary>
internal sealed class ScenarioShape
{
   private const string MOVES = "moves";
   private const string RESOURCES = "resources";
   private const string STAGES = "stages";
   private const string COUNTERS = "counters";
   private const string VOLATILES = "volatiles";
   private const string FLAGS = "flags";
   private const string CONTROLLER = "controller";
   private const string BAG = "bag";
   private const string SPECIES = "species";
   private const string LEVEL = "level";
   private const string STEP_LIMIT = "step_limit";
   private const string OBJECT = "an object";
   private const string YES_OR_NO = "true or false";

   private static readonly string[] scenario_keys =
   [
      "schema", "name", "description", EXPECT, GENERATOR, FORMAT, SEED, NO_ESCAPE, FIELD, PARTIES, POKES, CHOICES,
      ANSWERS, STOP, STEP_LIMIT, TRACE, OWNER_TEXTS,
   ];

   private static readonly string[] party_keys =
      ["side", CONTROLLER, PARTY_DATA, MEMBERS, FLAGS, "rank", "ai", BAG];

   private static readonly string[] item_keys = [ITEM, "member", "slot", TARGET];

   private static readonly (string key, long most)[] member_numbers =
   [
      (SEED, uint.MaxValue), ("passive_slot", Checks.U8_MAX), ("hp", Checks.U16_MAX),
      ("status_counter", Checks.U8_MAX), ("experience", uint.MaxValue),
   ];

   private static readonly string[] member_keys =
      [SPECIES, LEVEL, MOVES, RESOURCES, "trait", ITEM, "status", .. member_numbers.Select(one => one.key)];

   private static readonly (string key, long most)[] poke_numbers =
   [
      ("party", MAX_PARTIES - 1), ("member", Checks.U8_MAX), ("hp", Checks.U16_MAX),
      ("status_counter", Checks.U8_MAX), ("status_aux", Checks.U8_MAX),
   ];

   private static readonly string[] poke_keys =
      [.. poke_numbers.Select(one => one.key), "status", COUNTERS, ITEM, VOLATILES, STAGES, RESOURCES];

   private readonly List<string> problems = [];

   /// <summary>What is wrong with a scenario.</summary>
   public List<string> check(JsonObject scenario)
   {
      has_keys("", scenario, scenario_keys);
      require(scenario.text("schema") == ScenarioFiles.SCHEMA, $"schema: '{ScenarioFiles.SCHEMA}'");
      new[] { "name", "description", EXPECT }.ToList().ForEach(
         key => require(!scenario.ContainsKey(key) || scenario[key] is string, $"{key}: a string"));
      require(!scenario.ContainsKey(GENERATOR) || Checks.is_identifier(scenario[GENERATOR]),
              "rng: a generator name (lower-case letters, digits and _; \"default\": the engine's)");
      name(scenario, FORMAT, "");
      require(scenario.ContainsKey(SEED), "scenario: a scenario needs \"seed\"");
      number(scenario, SEED, "", 0, uint.MaxValue);
      flag(scenario, NO_ESCAPE, "");
      flag(scenario, OWNER_TEXTS, "");
      check_field(scenario.get(FIELD, new JsonObject()));
      check_parties(scenario.get(PARTIES));
      each(scenario, POKES, check_poke);
      each(scenario, ANSWERS, check_answer);
      each(scenario, CHOICES, check_turn);
      check_stop(scenario.get(STOP, STOP_END));
      number(scenario, STEP_LIMIT, "", 1, uint.MaxValue >> 1);

      if (has_keys(TRACE, scenario.get(TRACE, new JsonObject()), TRACES) is JsonObject trace)
      {
         trace.Keys.ToList().ForEach(key => flag(trace, key, TRACE + "."));
      }

      return problems;
   }

   private void require(bool is_right, string problem)
   {
      if (!is_right)
      {
         problems.Add(problem);
      }
   }

   private JsonObject? has_keys(string where, object? value, IReadOnlyList<string> allowed)
   {
      if (value is not JsonObject given)
      {
         problems.Add($"{where}: {OBJECT}");
         return null;
      }

      problems.AddRange(given.Keys.Where(key => !allowed.Contains(key))
                             .Select(key => $"{(where.Length > 0 ? where + "." : "")}{key}: unknown member"));
      return given;
   }

   private void number(JsonObject from, string key, string where, long lowest, long highest)
   {
      if (from.ContainsKey(key))
      {
         number(where + key, from[key], lowest, highest);
      }
   }

   private void number(string where, object? value, long lowest, long highest)
   {
      require(value is long given && given >= lowest && given <= highest, $"{where}: an integer {lowest}..{highest}");
   }

   private void flag(JsonObject from, string key, string where)
   {
      require(!from.ContainsKey(key) || from[key] is bool, $"{where}{key}: {YES_OR_NO}");
   }

   private void name(JsonObject from, string key, string where, bool or_null = false)
   {
      if (from.ContainsKey(key))
      {
         name(where + key, from[key], or_null);
      }
   }

   private void name(string where, object? value, bool or_null = false)
   {
      require(value is string || (or_null && value is null), $"{where}: a name{(or_null ? " or null" : "")}");
   }

   private void each(JsonObject scenario, string key, Action<string, object?> check)
   {
      if (scenario.get(key, new JsonArray()) is not JsonArray given)
      {
         problems.Add($"{key}: a list");
         return;
      }

      foreach ((int i, object? one) in given.Index())
      {
         check($"{key}[{i}]", one);
      }
   }

   private void check_field(object? value)
   {
      if (has_keys(FIELD, value, [WEATHER, WEATHER_TURNS]) is JsonObject field)
      {
         name(field, WEATHER, FIELD + ".", true);
         number(field, WEATHER_TURNS, FIELD + ".", 0, Checks.U8_MAX);
      }
   }

   private void check_parties(object? value)
   {
      if (value is not JsonArray { Count: >= 1 and <= MAX_PARTIES } parties)
      {
         problems.Add($"{PARTIES}: a list of 1 to {MAX_PARTIES} parties");
         return;
      }

      foreach ((int i, object? party) in parties.Index())
      {
         check_party($"{PARTIES}[{i}]", party);
      }
   }

   private void check_party(string where, object? value)
   {
      if (has_keys(where, value, party_keys) is not JsonObject party)
      {
         return;
      }

      require(party.ContainsKey("side"), $"{where}: a party needs \"side\"");
      number(party, "side", where + ".", 0, Checks.U8_MAX);
      require(party.get(CONTROLLER, DEFAULT_CONTROLLER) is string player && CONTROLLERS.Contains(player),
              $"{where}.{CONTROLLER}: one of {string.Join(", ", CONTROLLERS)}");
      number(party, "rank", where + ".", 0, Checks.U8_MAX);
      name(party, "ai", where + ".");
      check_numbers(party, BAG, where, "item name -> count", 1, Checks.U16_MAX);
      require(party.get(FLAGS, new JsonArray()) is JsonArray flags &&
              flags.All(one => one is string flag && PARTY_FLAGS.Contains(flag)),
              $"{where}.{FLAGS}: a list of {string.Join(", ", PARTY_FLAGS)}");
      check_members(where, party);
   }

   private void check_members(string where, JsonObject party)
   {
      if (party.ContainsKey(PARTY_DATA) == party.ContainsKey(MEMBERS))
      {
         problems.Add($"{where}: either \"data\" (a party of the data) or \"members\" (records)");
      }
      else if (party.ContainsKey(PARTY_DATA))
      {
         name(party, PARTY_DATA, where + ".");
      }
      else if (party[MEMBERS] is not JsonArray { Count: > 0 } members)
      {
         problems.Add($"{where}.{MEMBERS}: a non-empty list");
      }
      else
      {
         foreach ((int i, object? member) in members.Index())
         {
            check_member($"{where}.{MEMBERS}[{i}]", member);
         }
      }
   }

   private void check_member(string where, object? value)
   {
      const string RETIRED = "pp";

      if ((value as JsonObject)?.ContainsKey(RETIRED) == true)
      {
         problems.Add($"{where}.{RETIRED}: PP is a resource now: \"resources\": {{\"pp\": [n per move slot]}}");
      }

      if (has_keys(where, value, [.. member_keys, RETIRED]) is not JsonObject member)
      {
         return;
      }

      string inside = where + ".";
      require(member.ContainsKey(SPECIES) && member.ContainsKey(LEVEL),
              $"{where}: a member needs \"species\" and \"level\"");
      name(member, SPECIES, inside);
      number(member, LEVEL, inside, 1, Checks.U8_MAX);
      name(member, "trait", inside);
      name(member, ITEM, inside, true);
      name(member, "status", inside, true);
      member_numbers.ToList().ForEach(one => number(member, one.key, inside, 0, one.most));
      check_names(member, MOVES, where, "move names", true);
      check_resources(member, where);
   }

   private void check_names(JsonObject from, string key, string where, string what, bool or_null)
   {
      if (from.ContainsKey(key) && from[key] is not JsonArray)
      {
         problems.Add($"{where}.{key}: a list of {what}");
      }

      foreach ((int i, object? one) in (from.array(key) ?? []).Index())
      {
         name($"{where}.{key}[{i}]", one, or_null);
      }
   }

   private void check_numbers(JsonObject from, string key, string where, string what, long lowest, long highest)
   {
      if (from.ContainsKey(key) && from[key] is not JsonObject)
      {
         problems.Add($"{where}.{key}: an object of {what}");
      }

      foreach ((string name, object? value) in from.child(key) ?? [])
      {
         number($"{where}.{key}.{name}", value, lowest, highest);
      }
   }

   private void check_resources(JsonObject from, string where)
   {
      if (from.ContainsKey(RESOURCES) && from[RESOURCES] is not JsonObject)
      {
         problems.Add($"{where}.{RESOURCES}: an object of resource name: value (or a list, one per move slot)");
      }

      foreach ((string name, object? value) in from.child(RESOURCES) ?? [])
      {
         foreach ((int i, object? one) in (value as JsonArray ?? new JsonArray([value])).Index())
         {
            number($"{where}.{RESOURCES}.{name}{(value is JsonArray ? $"[{i}]" : "")}", one, 0, Checks.U16_MAX);
         }
      }
   }

   private void check_poke(string where, object? value)
   {
      problems.AddRange(ScenarioFiles.RETIRED_POKE_KEYS.Where(one =>
         (value as JsonObject)?.ContainsKey(one.old) == true).Select(
         one => $"{where}.{one.old}: the poke key is '{one.now}' now (the engine's generic name)"));

      if (has_keys(where, value, poke_keys) is not JsonObject poke)
      {
         return;
      }

      string inside = where + ".";
      require(poke.ContainsKey("party") && poke.ContainsKey("member"),
              $"{where}: a poke needs \"party\" and \"member\"");
      poke_numbers.ToList().ForEach(one => number(poke, one.key, inside, 0, one.most));
      name(poke, "status", inside, true);
      name(poke, ITEM, inside, true);
      check_numbers(poke, COUNTERS, where, "volatile name: counter value", 0, Checks.U8_MAX);
      check_names(poke, VOLATILES, where, "volatile names", false);
      check_resources(poke, where);
      check_numbers(poke, STAGES, where, "stage name: value", -RulesetLimits.STAGE_LIMIT, RulesetLimits.STAGE_LIMIT);
   }

   private void check_answer(string where, object? value)
   {
      if (value is JsonObject { Count: 1 } answer && ANSWER_KINDS.Contains(answer.GetAt(0).Key))
      {
         number($"{where}.{answer.GetAt(0).Key}", answer.GetAt(0).Value, 0, Checks.U8_MAX);
      }
      else
      {
         problems.Add($"{where}: {{kind: value}} with kind one of {string.Join(", ", ANSWER_KINDS)}");
      }
   }

   private void check_turn(string where, object? value)
   {
      if (value is not JsonArray choices)
      {
         check_choice(where, value);
         return;
      }

      require(choices.Count > 0, $"{where}: a non-empty list of choices");

      foreach ((int i, object? choice) in choices.Index())
      {
         check_choice($"{where}[{i}]", choice);
      }
   }

   private void check_choice(string where, object? value)
   {
      if (value is FIRST_MOVE or RUN_AWAY)
      {
         return;
      }

      JsonObject? choice = value as JsonObject;

      if (choice?.ContainsKey(ITEM) == true)
      {
         require(choice.Keys.All(item_keys.Contains), $"{where}: an item choice has {string.Join(", ", item_keys)}");
         name(choice, ITEM, where + ".");
         new[] { TARGET, "member", "slot" }.ToList().ForEach(
            key => number(choice, key, where + ".", 0, Checks.U8_MAX));
         return;
      }

      if (choice is null || choice.Keys.Any(key => key is not (MOVE or TARGET or SWITCH)) ||
          choice.ContainsKey(MOVE) == choice.ContainsKey(SWITCH))
      {
         problems.Add($"{where}: \"first\", \"run\", {{\"move\": slot or name, \"target\": n}} or " +
                      "{\"switch\": member}");
         return;
      }

      require(!choice.ContainsKey(MOVE) || choice[MOVE] is string or long, $"{where}.move: a slot or a move name");
      number(choice, TARGET, where + ".", 0, Checks.U8_MAX);
      number(choice, SWITCH, where + ".", 0, Checks.U8_MAX);
   }

   private void check_stop(object? value)
   {
      if (value is STOP_END)
      {
         return;
      }

      if (value is JsonObject { Count: 1 } stop && STOP_KINDS.Skip(1).Contains(stop.GetAt(0).Key))
      {
         number($"{STOP}.{stop.GetAt(0).Key}", stop.GetAt(0).Value, 1, Checks.U16_MAX);
      }
      else
      {
         problems.Add("stop: \"end\", {\"turns\": n} or {\"steps\": n}");
      }
   }
}
