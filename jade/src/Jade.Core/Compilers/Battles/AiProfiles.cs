using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A rule of an AI profile.</summary>
/// <param name="kind">Its kind's number.</param>
/// <param name="first">Its first number.</param>
/// <param name="second">Its second number, or an item.</param>
internal sealed record AiRule(int kind, int first, int second);

/// <summary>How an opponent chooses.</summary>
/// <param name="name">Its name.</param>
/// <param name="rules">What scores its moves.</param>
/// <param name="switching">When it switches.</param>
/// <param name="items">When it uses items.</param>
internal sealed record AiProfile(string name, IReadOnlyList<AiRule> rules, IReadOnlyList<AiRule> switching,
                                 IReadOnlyList<AiRule> items);

/// <summary>A number a rule takes.</summary>
/// <param name="key">Its key.</param>
/// <param name="second">Whether it is the rule's second number.</param>
/// <param name="lowest">Its lowest value.</param>
/// <param name="highest">Its highest value.</param>
/// <param name="usual">The value where nothing is said; null: the rule never vetoes.</param>
internal sealed record AiArgument(string key, bool second, int lowest, int highest, int? usual);

/// <summary>The AI profiles of a battle.</summary>
internal sealed class AiProfiles
{
   /// <summary>Most profiles.</summary>
   public const int MAX_PROFILES = 32;

   /// <summary>Most rules of a list.</summary>
   public const int MAX_RULES = 16;

   /// <summary>The number of a rule that never vetoes.</summary>
   public const int NO_VETO = short.MinValue;

   /// <summary>The ruleset's pipeline a rule can run.</summary>
   public const string PIPELINE = "ai_score";

   /// <summary>The rules that score moves, with their numbers, by number.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<AiArgument>> RULES = new()
   {
      ["noise"] = [new("max", false, 1, short.MaxValue, 16)],
      ["damage"] = [new("weight", false, 0, 255, 4), new("ko_bonus", true, 0, short.MaxValue, 40)],
      ["avoid_useless"] = [], ["status"] = [new("score", false, short.MinValue, short.MaxValue, 60)],
      ["status_move"] = [new("score", false, short.MinValue, short.MaxValue, 8)],
      ["save_resources"] = [new("whole_pool", false, 0, short.MaxValue, 40)],
      ["pipeline"] = [new("veto_below", false, short.MinValue + 1, short.MaxValue, null)], [HOOK] = [],
   };

   /// <summary>The rules for switching, by number after the others.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<AiArgument>> SWITCH_RULES = new()
   {
      ["below"] = [new("score", false, short.MinValue, short.MaxValue, 0)], [HOOK] = [],
   };

   /// <summary>The rules for items, by number after the others.</summary>
   public static readonly OrderedDictionary<string, IReadOnlyList<AiArgument>> ITEM_RULES = new()
   {
      ["below_hp"] = [new("percent", false, 1, 100, 25)],
      [HOOK] = [new("margin", false, short.MinValue, short.MaxValue, 0)],
   };

   private const string HOOK = "hook";
   private const string RULE = "rule";
   private const string ITEM = "item";
   private const string MIGRATION = "party AI flags are a profile now: run tools/battle_ai.py BATTLE.json";
   private const string DEFAULTS = """[{"name": "default", "rules": [{"rule": "noise"}, {"rule": "status_move"}]}]""";
   private static readonly HashSet<string> profile_keys = ["name", "default", "rules", "switching", "items"];

   private static readonly HashSet<string> rule_keys =
      [RULE, "max", "weight", "ko_bonus", "score", "whole_pool", "veto_below", "percent", "margin", ITEM];

   /// <summary>The profiles.</summary>
   public required IReadOnlyList<AiProfile> profiles { get; init; }

   /// <summary>The number of the one a party gets that names none.</summary>
   public required int usual { get; init; }

   /// <summary>Whether the battle states them.</summary>
   public required bool given { get; init; }

   /// <summary>Their names.</summary>
   public List<string> names => profiles.Select(profile => profile.name).ToList();

   /// <summary>The profile of a battle that states none.</summary>
   public static JsonArray implicit_profiles() => (JsonArray)JsonText.parse(DEFAULTS)!;

   /// <summary>The names of all kinds of rules, by number.</summary>
   public static IEnumerable<string> every_kind => [.. RULES.Keys, .. SWITCH_RULES.Keys, .. ITEM_RULES.Keys];

   private static int first_item_kind => RULES.Count + SWITCH_RULES.Count;

   /// <summary>Checks the profiles.</summary>
   /// <param name="value">The profiles, or null.</param>
   /// <param name="where">The battle's file.</param>
   /// <param name="pipelines">The names of the ruleset's pipelines.</param>
   /// <param name="items">The names of the items.</param>
   public static AiProfiles compile(object? value, string where, IReadOnlyCollection<string> pipelines,
                                    IReadOnlyList<string> items)
   {
      if ((value ?? implicit_profiles()) is not JsonArray { Count: >= 1 and <= MAX_PROFILES } entries)
      {
         throw new ManifestError($"{where}: ai_profiles must be a list of 1 to {MAX_PROFILES} profiles");
      }

      List<AiProfile> profiles = [];
      int? usual = null;

      for (int i = 0; i < entries.Count; i++)
      {
         string place = $"{where}: ai_profiles[{i}]";
         JsonObject entry = check_keys(entries[i], profile_keys, place);

         if (entry.get("name") is not string { Length: > 0 } name || profiles.Any(other => other.name == name))
         {
            throw new ManifestError($"{place}: needs a name of its own");
         }

         if (entry.get("default", false) is not bool chosen)
         {
            throw new ManifestError($"{place}.default: true or false");
         }

         if (chosen && usual is int other_one)
         {
            throw new ManifestError($"{place}.default: only one profile is the default " +
                                    $"({quote(profiles[other_one].name)} is)");
         }

         usual = chosen ? i : usual;
         profiles.Add(profile(name, entry, pipelines, items, place));
      }

      return new AiProfiles { profiles = profiles, usual = usual ?? 0, given = value is not null };
   }

   /// <summary>The number of a party's profile.</summary>
   public int of_party(object? name, string where)
   {
      if (name is null)
      {
         return usual;
      }

      if (name is JsonArray)
      {
         throw new ManifestError($"{where}.ai: {MIGRATION}");
      }

      int index = position(names, name);
      return index >= 0
         ? index
         : throw new ManifestError($"{where}.ai: unknown AI profile {quote(name)} (ai_profiles: " +
                                   $"{string.Join(", ", names)})");
   }

   /// <summary>Checks that the items the profiles use can be used in battle.</summary>
   /// <param name="fields">The items' fields; the first one is none.</param>
   /// <param name="has_score">Whether an item's logic scores its own use.</param>
   /// <param name="item_names">The items' names.</param>
   /// <param name="where">The battle's file.</param>
   public void check_items(IReadOnlyList<ItemFields?> fields, Func<int, bool> has_score,
                           IReadOnlyList<string> item_names, string where)
   {
      foreach (AiProfile profile in profiles)
      {
         foreach ((int i, AiRule rule) in profile.items.Index())
         {
            string place = $"{where}: ai_profiles {quote(profile.name)} items[{i}]";
            string name = quote(item_names[rule.second - 1]);

            if (fields[rule.second]?.in_battle != true)
            {
               throw new ManifestError($"{place}: {name} is not used in battle (its use is battle or both)");
            }

            if (rule.kind == first_item_kind + ITEM_RULES.IndexOf(HOOK) && !has_score(rule.second))
            {
               throw new ManifestError($"{place}: a hook rule runs {name}'s own ai_score handler; it has none");
            }
         }
      }
   }

   /// <summary>The engine's tables.</summary>
   public List<string> write()
   {
      List<string> kinds = every_kind.ToList();
      List<string> rules = [];
      List<string> rows = [];

      foreach (AiProfile profile in profiles)
      {
         IEnumerable<string> lines(IEnumerable<AiRule> some)
         {
            return some.Select(rule => $"    {{static_cast<AiRuleKind>({rule.kind}), 0, {rule.first}, " +
                                       $"{rule.second}}},   // {profile.name}: {kinds[rule.kind]}");
         }

         rows.Add($"    {{{rules.Count}, {rules.Count + profile.rules.Count}, {profile.rules.Count}, " +
                  $"{profile.switching.Count}, {profile.items.Count}, 0}},   // {profile.name}");
         rules.AddRange(lines(profile.rules.Concat(profile.switching).Concat(profile.items)));
      }

      return
      [
         "const AiRuleData kAiRules[] = {", .. rules.Count > 0 ? rules : ["    {AiRuleKind::Noise, 0, 1, 0},"], "};",
         "const AiProfileData kAiProfiles[] = {", .. rows, "};",
         $"static_assert({profiles.Count} <= kMaxAiProfiles);",
         $"static_assert(static_cast<int>(AiRuleKind::NUM_KINDS) == {kinds.Count}, " +
         "\"AI rule kinds differ from battlec.ai.RULES / SWITCH_RULES / ITEM_RULES\");",
      ];
   }

   private static AiProfile profile(string name, JsonObject entry, IReadOnlyCollection<string> pipelines,
                                    IReadOnlyList<string> items, string place)
   {
      List<AiRule> rules = list(entry, "rules", place).Select(
         (rule, i) => compile_rule(rule, RULES, 0, $"{place}.rules[{i}]")).ToList();

      if (rules.Any(rule => rule.kind == RULES.IndexOf("pipeline")) && !pipelines.Contains(PIPELINE))
      {
         throw new ManifestError($"{place}.rules: a pipeline rule runs the ruleset's {PIPELINE} pipeline; the " +
                                 "ruleset has none");
      }

      List<AiRule> switching = list(entry, "switching", place).Select(
         (rule, i) => compile_rule(rule, SWITCH_RULES, RULES.Count, $"{place}.switching[{i}]")).ToList();
      List<AiRule> using_items = list(entry, "items", place).Select(
         (rule, i) => item_rule(rule, items, $"{place}.items[{i}]")).ToList();
      return new AiProfile(name, rules, switching, using_items);
   }

   private static JsonArray list(JsonObject entry, string key, string place)
   {
      return entry.get(key, new JsonArray()) as JsonArray is { Count: <= MAX_RULES } rules
         ? rules
         : throw new ManifestError($"{place}.{key}: a list of at most {MAX_RULES} rules");
   }

   private static AiRule compile_rule(object? value, OrderedDictionary<string, IReadOnlyList<AiArgument>> kinds,
                                      int first, string where)
   {
      JsonObject rule = check_keys(value, rule_keys, where);

      if (rule.get(RULE) is not string name || !kinds.TryGetValue(name, out IReadOnlyList<AiArgument>? arguments))
      {
         throw new ManifestError($"{where}.rule: one of {string.Join(", ", kinds.Keys)}");
      }

      if (rule.ContainsKey(ITEM) && kinds != ITEM_RULES)
      {
         throw new ManifestError($"{where}: only an item-use rule names an {quote(ITEM)}");
      }

      string? wrong = rule.Keys.Where(key => key is not (RULE or ITEM) && arguments.All(one => one.key != key))
         .Order(Text.PythonText.order).FirstOrDefault();

      if (wrong is not null)
      {
         throw new ManifestError($"{where}: a {name} rule takes " +
                                 $"{listed(arguments.Select(one => one.key), "no numbers")}" +
                                 $" (not {quote(wrong)})");
      }

      int number(bool second)
      {
         return arguments.FirstOrDefault(one => one.second == second) is not AiArgument one ? 0
            : rule.ContainsKey(one.key) ? integer(rule[one.key], one.lowest, one.highest, $"{where}.{one.key}")
            : one.usual ?? NO_VETO;
      }

      return new AiRule(first + kinds.IndexOf(name), number(false), number(true));
   }

   private static AiRule item_rule(object? value, IReadOnlyList<string> items, string where)
   {
      AiRule rule = compile_rule(value, ITEM_RULES, first_item_kind, where);
      object? name = ((JsonObject)value!).get(ITEM);
      int index = position(items, name);
      return index >= 0
         ? rule with { second = index + 1 }
         : throw new ManifestError($"{where}.{ITEM}: an item of the battle ({listed(items)}), got {quote(name)}");
   }
}
