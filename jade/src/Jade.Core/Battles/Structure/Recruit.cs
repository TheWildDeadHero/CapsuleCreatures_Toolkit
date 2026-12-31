using Jade.Core.Battles.Content;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The recruit section with its defaults.</summary>
internal sealed record RecruitSection(long checks, string? rate, OrderedDictionary<string, object?> status_bonus,
                                      string owned, List<string> keep, string? item_role,
                                      OrderedDictionary<string, string?> messages, List<string> refusal_consumes,
                                      List<string> break_free);

/// <summary>The odds of one try.</summary>
internal sealed record RecruitOdds(bool is_sure, long chance, long out_of, int checks)
{
   private const double PERCENT = 100;

   private double one => is_sure ? 1 : Math.Clamp(chance, 0, out_of) / (double)out_of;

   public double per_check => one * PERCENT;

   public double all_checks => Math.Pow(one, checks) * PERCENT;
}

/// <summary>How creatures are recruited in battle.</summary>
internal static class Recruit
{
   public const string KEY = RecruitCompiler.KEY;
   public const string RATE = "rate";
   public const string OWNED = "owned";
   public const string ITEM_ROLE = "item_role";
   public const string KEEP = "keep";
   public const string REFUSALS = "refusal_consumes";
   public const string USE_HOOK = "use_battle";
   public const long MAX_BONUS = Checks.U8_MAX;
   public const long MAX_RATE = Checks.U8_MAX;
   private const string CHECKS = "checks";
   private const string BONUS = "status_bonus";
   private const string MESSAGES = "messages";
   private const string BREAK_FREE = "break_free";
   private const string STATUSES = "statuses";
   private const string PIPELINES = "pipelines";
   private const string PRIMITIVE = "recruit";
   private const long NEW_CHECKS = 3;

   private const string NEUTRAL_PIPELINE = """
      [{"let": "chance", "expr": "clamp(recruit_rate + bonus + status_bonus, 0, 100)"},
       {"let": "out_of", "expr": "100"}, {"let": "sure", "expr": "bonus >= 100"}]
      """;

   private static readonly Dictionary<string, long> preview_values = new()
   {
      ["target_hp"] = 1, ["target_max_hp"] = 1, ["recruit_rate"] = 0, ["bonus"] = 0, [BONUS] = 0,
      ["target_level"] = 10, ["user_level"] = 10, ["turn"] = 1, ["rate_bonus"] = 0,
   };

   public static IReadOnlyList<string> pipeline_inputs => PipelineContracts.PIPELINES[RecruitCompiler.PIPELINE].inputs;

   public static bool is_stated(BattleProject project) => project.data_of(KEY).child(KEY) is not null;

   public static List<string> statuses(BattleProject project) => project.data_of(STATUSES).names(STATUSES);

   public static RecruitSection section(BattleProject project)
   {
      JsonObject given = project.data_of(KEY).child(KEY) ?? [];
      JsonObject bonus = given.child(BONUS) ?? [];
      object? none = bonus.get(RecruitCompiler.NO_STATUS, 0L);
      OrderedDictionary<string, object?> bonuses = new() { [RecruitCompiler.NO_STATUS] = none };

      foreach (string status in statuses(project))
      {
         bonuses[status] = bonus.get(status, none);
      }

      JsonObject messages = given.child(MESSAGES) ?? [];
      return new RecruitSection(
         given.integer(CHECKS, 0), given.text(RATE), bonuses, given.text(OWNED) ?? RecruitCompiler.OWNED[0],
         given.ContainsKey(KEEP) ? given.texts(KEEP) : [.. RecruitCompiler.KEEPS], given.text(ITEM_ROLE),
         new OrderedDictionary<string, string?>(RecruitCompiler.MESSAGE_MOMENTS.Select(
            moment => KeyValuePair.Create(moment, messages.text(moment)))), given.texts(REFUSALS),
         given.text(BREAK_FREE) is string one ? [one] : given.texts(BREAK_FREE));
   }

   public static bool has_pipeline(BattleProject project)
   {
      return project.ruleset.data.child(PIPELINES)?.ContainsKey(RecruitCompiler.PIPELINE) == true;
   }

   public static void enable(BattleProject project)
   {
      if (is_stated(project))
      {
         throw new DocumentError("the structure states recruitment already");
      }

      if (!has_pipeline(project))
      {
         throw new DocumentError($"the checks draw against the ruleset's {RecruitCompiler.PIPELINE} pipeline: add it " +
                                 "first (Logic > Pipelines, or the page's Add pipeline)");
      }

      project.guarded(() => project.data_of(KEY)[KEY] = new JsonObject { [CHECKS] = NEW_CHECKS });
   }

   public static void disable(BattleProject project)
   {
      live(project);
      project.guarded(() => project.data_of(KEY).Remove(KEY));
   }

   public static void add_pipeline(BattleProject project)
   {
      if (has_pipeline(project))
      {
         throw new DocumentError($"the ruleset lists {RecruitCompiler.PIPELINE} already");
      }

      project.ruleset.data.child_or_new(PIPELINES)[RecruitCompiler.PIPELINE] = JsonText.parse(NEUTRAL_PIPELINE);
   }

   public static void set_checks(BattleProject project, long checks)
   {
      if (checks is < 1 or > RecruitCompiler.MAX_CHECKS)
      {
         throw new DocumentError($"checks: 1-{RecruitCompiler.MAX_CHECKS} (got {checks})");
      }

      put(project, CHECKS, checks);
   }

   public static void set_rate(BattleProject project, string? field)
   {
      put(project, RATE, name_or_none(field, SpeciesFields.names(project), RATE));
   }

   public static void set_item_role(BattleProject project, string? role)
   {
      put(project, ITEM_ROLE, name_or_none(role, Record.role_names(project), ITEM_ROLE));
   }

   public static void set_owned(BattleProject project, string owned)
   {
      Asked.choice(owned, RecruitCompiler.OWNED, OWNED);
      put(project, OWNED, owned == RecruitCompiler.OWNED[0] ? null : owned);
   }

   public static void set_status_bonus(BattleProject project, string status, long? value)
   {
      if (status != RecruitCompiler.NO_STATUS && !statuses(project).Contains(status))
      {
         throw new DocumentError($"no status {JsonText.repr(status)} (statuses: " +
                                 $"{NamedList.or_none(statuses(project))})");
      }

      if (value is < 0 or > Checks.U8_MAX)
      {
         throw new DocumentError($"a status bonus is 0-{Checks.U8_MAX} (got {value})");
      }

      put_in(project, BONUS, status, value);
   }

   /// <summary>Sets what a recruited creature keeps from the battle.</summary>
   public static void set_keep(BattleProject project, IReadOnlyList<string> kept)
   {
      check_list(kept, RecruitCompiler.KEEPS, KEEP);
      List<string> ordered = RecruitCompiler.KEEPS.Where(kept.Contains).ToList();
      put(project, KEEP, ordered.Count == RecruitCompiler.KEEPS.Count ? null : new JsonArray(ordered));
   }

   /// <summary>Sets which refusals use the item up.</summary>
   public static void set_refusals(BattleProject project, IReadOnlyList<string> refused)
   {
      List<string> known = [.. RecruitCompiler.REFUSALS.Keys];
      check_list(refused, known, REFUSALS);
      put(project, REFUSALS, refused.Count == 0 ? null : new JsonArray(known.Where(refused.Contains)));
   }

   public static void set_message(BattleProject project, string moment, string? key)
   {
      if (!RecruitCompiler.MESSAGE_MOMENTS.Contains(moment))
      {
         throw new DocumentError($"a recruit moment is one of {string.Join(", ", RecruitCompiler.MESSAGE_MOMENTS)} " +
                                 $"(got {JsonText.repr(moment)})");
      }

      put_in(project, MESSAGES, moment, name_or_none(key, Messages.given_keys(project), $"{MESSAGES}.{moment}"));
   }

   public static void set_break_free(BattleProject project, IReadOnlyList<string> keys)
   {
      if (keys.Count > RecruitCompiler.MAX_CHECKS)
      {
         throw new DocumentError($"at most {RecruitCompiler.MAX_CHECKS} \"broke free\" messages");
      }

      foreach (string key in keys)
      {
         name_or_none(key, Messages.given_keys(project), BREAK_FREE);
      }

      put(project, BREAK_FREE, keys.Count == 0 ? null : new JsonArray(keys));
   }

   public static List<string> message_uses(BattleProject project, string key, string? name = null)
   {
      List<string> found = [];

      if (project.data_of(KEY).child(KEY) is not JsonObject given)
      {
         return found;
      }

      foreach (string moment in given.child(MESSAGES)?.Keys.ToList() ?? [])
      {
         given.child(MESSAGES).follow(moment, key, name, $"recruit: {MESSAGES}.{moment}", found);
      }

      given.follow(BREAK_FREE, key, name, $"recruit: {BREAK_FREE}", found);
      JsonArray free = given.array(BREAK_FREE) ?? [];

      foreach (int i in Enumerable.Range(0, free.Count).Where(i => free[i] as string == key))
      {
         found.Add($"recruit: {BREAK_FREE}[{i}]");
         free[i] = name ?? key;
      }

      return found;
   }

   /// <returns>Whether the section names it.</returns>
   public static bool follow_status(BattleProject project, string old, string? name)
   {
      JsonObject? bonus = project.data_of(KEY).child(KEY)?.child(BONUS);
      bool is_there = bonus?.ContainsKey(old) == true;

      if (is_there && name is not null)
      {
         bonus!.rename_key(old, name);
      }

      return is_there;
   }

   /// <returns>Whether the section names it.</returns>
   public static bool follow_field(BattleProject project, string old, string? name) =>
      follows(project, RATE, old, name);

   /// <returns>Whether the section names it.</returns>
   public static bool follow_role(BattleProject project, string old, string? name)
   {
      return follows(project, ITEM_ROLE, old, name);
   }

   /// <summary>The odds with the given inputs of the pipeline.</summary>
   public static RecruitOdds odds(BattleProject project, IReadOnlyDictionary<string, long> inputs)
   {
      BattleInfo battle = compiled(project);
      RecruitInfo made = battle.recruit ?? throw new DocumentError("the structure states no recruitment");
      Dictionary<string, long> given = new(preview_values) { [BONUS] = made.status_bonus[0] };

      foreach ((string name, long value) in inputs)
      {
         given[name] = value;
      }

      List<string> unknown = [.. given.Keys.Where(name => !pipeline_inputs.Contains(name))
                                           .Order(StringComparer.Ordinal)];

      if (unknown.Count > 0)
      {
         throw new DocumentError($"no {RecruitCompiler.PIPELINE} input {string.Join(", ", unknown)} (inputs: " +
                                 $"{string.Join(", ", pipeline_inputs)})");
      }

      try
      {
         OrderedDictionary<string, long> found =
            RulesetBinder.run_pipeline(battle.pipelines, RecruitCompiler.PIPELINE, given).outputs;
         return new RecruitOdds(found["sure"] != 0, found["chance"], Math.Max(1, found["out_of"]), made.checks);
      }
      catch (ManifestError error)
      {
         throw new DocumentError(error.Message);
      }
   }

   public static long species_rate(BattleProject project, string species)
   {
      BattleInfo battle = compiled(project);
      SpeciesInfo one = battle.species.FirstOrDefault(one => one.name == species) ??
         throw new DocumentError($"no species {JsonText.repr(species)}");
      return battle.recruit is null or { rate_field: Checks.NONE8 } ? 0
         : one.fields[battle.species_fields[battle.recruit.rate_field].name];
   }

   /// <summary>What an item's logic adds to the odds: its bonus, and what it adds to the rate.</summary>
   public static (string bonus, string? rate)? call_of(BattleProject project, string item)
   {
      const int WORDS = 3;
      const string RATE_WORD = " rate ";

      foreach (string line in (Inventory.use_logic(project, item)[USE_HOOK] ?? "").Split('\n'))
      {
         string[] words = line.Trim().TrimEnd(';').Split((char[]?)null, WORDS, StringSplitOptions.RemoveEmptyEntries);

         if (words.Length == WORDS && words[0] == PRIMITIVE)
         {
            string[] parts = words[^1].Split(RATE_WORD, 2);
            return (parts[0].Trim(), parts.Length > 1 && Given.is_filled(parts[1]) ? parts[1].Trim() : null);
         }
      }

      return null;
   }

   public static List<string> items(BattleProject project)
   {
      return project.names(BattleKinds.ITEMS).Where(name => call_of(project, name) is not null).ToList();
   }

   /// <summary>Makes an item recruit with a bonus.</summary>
   public static void set_call(BattleProject project, string item, long bonus, long? rate = null,
                               string label = "Recruit logic")
   {
      if (bonus is < 0 or > MAX_BONUS)
      {
         throw new DocumentError($"a recruit bonus is 0-{MAX_BONUS} (got {bonus})");
      }

      if (rate is < -MAX_RATE or > MAX_RATE)
      {
         throw new DocumentError($"a recruit rate addend is {-MAX_RATE} to {MAX_RATE} (got {rate})");
      }

      JsonObject statement = LogicParts.statement($"{PRIMITIVE} holder {bonus}" +
                                                  (rate is null ? "" : $" rate {rate}") + ";");
      project.guarded(() =>
      {
         Inventory.need_use(project, item, USE_HOOK);
         BattleEntries.entry(project, BattleKinds.ITEMS, item)[Inventory.TARGET] = "battler";
         LogicOwners.change(project, Inventory.owner_of(project, item, label), label, tree =>
         {
            JsonArray handlers = tree.array_or_new("handlers");
            JsonObject? own = handlers.objects().FirstOrDefault(one => one.text("on") == USE_HOOK);

            if (own is null)
            {
               handlers.Add(new JsonObject { ["on"] = USE_HOOK, ["body"] = new JsonArray([statement]) });
               return;
            }

            JsonObject stub = LogicParts.statement(Inventory.NEW_USE_BODY);
            own["body"] = new JsonArray([.. (own.array("body") ?? []).Where(
               one => !JsonValues.same(one, stub) && (one as JsonObject)?.text("stmt") != PRIMITIVE), statement]);
         });
      });
   }

   private static BattleInfo compiled(BattleProject project)
   {
      (BattleInfo? battle, string? problem) = project.compile();
      return battle ?? throw new DocumentError($"the battle data does not compile: {problem}");
   }

   private static JsonObject live(BattleProject project)
   {
      return project.data_of(KEY).child(KEY) ??
         throw new DocumentError("the structure states no recruitment: enable it first");
   }

   private static void put(BattleProject project, string key, object? value)
   {
      JsonObject given = live(project);
      project.guarded(() => given.put(key, value));
   }

   private static void put_in(BattleProject project, string part, string key, object? value)
   {
      JsonObject given = live(project);
      project.guarded(() =>
      {
         JsonObject own = given.child(part) ?? [];
         own.put(key, value);
         given.put(part, own.Count > 0 ? own : null);
      });
   }

   private static bool follows(BattleProject project, string key, string old, string? name)
   {
      List<string> found = [];
      project.data_of(KEY).child(KEY).follow(key, old, name, "", found);
      return found.Count > 0;
   }

   private static string? name_or_none(string? value, List<string> choices, string what)
   {
      return string.IsNullOrEmpty(value) ? null : choices.Contains(value) ? value : throw new DocumentError(
         $"{what}: one of {NamedList.or_none(choices)}, or none (got {JsonText.repr(value)})");
   }

   private static void check_list(IReadOnlyList<string> given, IReadOnlyList<string> known, string what)
   {
      if (given.Any(one => !known.Contains(one)) || given.Distinct().Count() != given.Count)
      {
         throw new DocumentError($"{what}: a list of {string.Join(", ", known)} (each once; got " +
                                 $"{JsonText.repr(new JsonArray(given))})");
      }
   }
}
