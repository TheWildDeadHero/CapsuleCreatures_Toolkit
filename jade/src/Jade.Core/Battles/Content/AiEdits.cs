using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>A rule of an AI profile.</summary>
/// <param name="index">Its place.</param>
/// <param name="rule">Its kind.</param>
/// <param name="numbers">Its numbers; null where the rule never vetoes.</param>
/// <param name="stated">Which of them are written.</param>
/// <param name="item">The item it uses, or null.</param>
internal sealed record AiRuleRow(int index, string rule, OrderedDictionary<string, long?> numbers, List<string> stated,
                                 string? item);

/// <summary>An AI profile.</summary>
internal sealed record AiProfileRow(string name, bool is_default, int rules, int switching, int items,
                                    List<string> parties);

/// <summary>How the battle's opponents choose: the AI profiles and their rules.</summary>
internal static class AiEdits
{
   public const string KEY = "ai_profiles";
   public const string PARTY = "ai";
   public const string RULES = "rules";
   public const string SWITCHING = "switching";
   public const string ITEMS = "items";
   private const string DEFAULT = "default";
   private const string RULE = "rule";
   private const string ITEM = "item";
   private const string WHERE = "battle";

   /// <summary>The lists of rules a profile has.</summary>
   public static readonly IReadOnlyList<string> LISTS = [RULES, SWITCHING, ITEMS];

   public static OrderedDictionary<string, IReadOnlyList<AiArgument>> kinds_of(string list)
   {
      return list switch
      {
         SWITCHING => AiProfiles.SWITCH_RULES,
         ITEMS => AiProfiles.ITEM_RULES,
         _ => AiProfiles.RULES,
      };
   }

   /// <summary>What the rules of a list are for.</summary>
   public static string word_of(string list)
   {
      return list switch { SWITCHING => "switching", ITEMS => "item-use", _ => "scoring" };
   }

   public static bool is_stated(BattleProject project) => project.data_of(KEY).ContainsKey(KEY);

   public static List<JsonObject> profiles(BattleProject project)
   {
      return project.data_of(KEY).array(KEY) is JsonArray given
         ? given.objects().Where(one => one.text(Given.NAME) is not null).ToList() : [implicit_profile()];
   }

   public static List<string> names(BattleProject project)
   {
      return profiles(project).Select(one => one.text(Given.NAME)!).ToList();
   }

   /// <summary>The profile of the parties that name none.</summary>
   public static string? default_name(BattleProject project)
   {
      List<JsonObject> all = profiles(project);
      return (all.FirstOrDefault(one => one.get(DEFAULT) is true) ?? all.FirstOrDefault())?.text(Given.NAME);
   }

   /// <summary>The parties that still list flags of an older format.</summary>
   public static List<string> flag_parties(BattleProject project)
   {
      return parties(project).Where(one => one.array(PARTY) is not null)
                             .Select(one => one.text(Given.NAME) ?? "").ToList();
   }

   public static string? of_party(BattleProject project, string party)
   {
      return BattleEntries.entry(project, BattleKinds.PARTIES, party).text(PARTY);
   }

   public static List<string> users(BattleProject project, string name)
   {
      bool is_default = default_name(project) == name;
      return parties(project).Where(one => one.text(PARTY) == name || (is_default && !one.ContainsKey(PARTY)))
                             .Select(one => $"party {one.text(Given.NAME)}").ToList();
   }

   public static List<AiProfileRow> rows(BattleProject project)
   {
      string? usual = default_name(project);
      return profiles(project).Select(one => new AiProfileRow(
         one.text(Given.NAME)!, one.text(Given.NAME) == usual, one.array(RULES)?.Count ?? 0,
         one.array(SWITCHING)?.Count ?? 0, one.array(ITEMS)?.Count ?? 0,
         users(project, one.text(Given.NAME)!))).ToList();
   }

   public static List<AiRuleRow> rules(BattleProject project, string name, string list)
   {
      return (profile(project, name).array(list) ?? []).Select((value, i) =>
      {
         JsonObject one = value as JsonObject ?? [];
         IReadOnlyList<AiArgument> known = kinds_of(list).GetValueOrDefault(one.text(RULE) ?? "") ?? [];
         return new AiRuleRow(i, Checks.shown(one.get(RULE)), new OrderedDictionary<string, long?>(known.Select(
                                 argument => KeyValuePair.Create(argument.key, one.get(argument.key) as long? ??
                                                                               argument.usual))),
                              known.Select(argument => argument.key).Where(one.ContainsKey).ToList(),
                              list == ITEMS && one.get(ITEM) is object item ? Checks.shown(item) : null);
      }).ToList();
   }

   /// <summary>The items an item rule can use: those used in battle.</summary>
   public static List<string> item_choices(BattleProject project)
   {
      return project.battle.data.objects(BattleKinds.ITEMS).Where(one => one.text("use") is "battle" or "both")
                    .Select(one => one.text(Given.NAME) ?? "").ToList();
   }

   public static void add(BattleProject project, string name, string? like = null, int? at = null)
   {
      name = checked_name(project, name);

      if (names(project).Count >= AiProfiles.MAX_PROFILES)
      {
         throw new DocumentError($"at most {AiProfiles.MAX_PROFILES} AI profiles");
      }

      JsonObject made = JsonValues.copy_object(like is null ? implicit_profile() : profile(project, like));
      made.Remove(DEFAULT);
      made.put_first(Given.NAME, name);
      guarded(project, () => live(project).insert(made, at));
   }

   public static void remove(BattleProject project, string name)
   {
      List<string> named = parties(project).Where(one => one.text(PARTY) == name)
                                           .Select(one => $"party {one.text(Given.NAME)}").ToList();

      if (named.Count > 0)
      {
         throw new DocumentError($"AI profile {JsonText.repr(name)} is used by {string.Join(", ", named)}");
      }

      if (names(project).Count <= 1)
      {
         throw new DocumentError("a battle keeps at least one AI profile");
      }

      profile(project, name);
      guarded(project, () => live(project).take(profile(project, name)));
   }

   /// <returns>The bench scenarios' places that followed.</returns>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = checked_name(project, name, old);
      profile(project, old);
      guarded(project, () =>
      {
         live(project);
         profile(project, old)[Given.NAME] = name;

         foreach (JsonObject party in parties(project).Where(one => one.text(PARTY) == old))
         {
            party[PARTY] = name;
         }
      });
      return Bench.ScenarioFiles.follow(project, KEY, old, name, "Rename AI profile");
   }

   public static void move(BattleProject project, string name, int by)
   {
      if (!names(project).Contains(name))
      {
         throw new DocumentError($"no AI profile {JsonText.repr(name)}");
      }

      guarded(project, () => live(project).move(profile(project, name), by));
   }

   public static void set_default(BattleProject project, string name)
   {
      profile(project, name);
      guarded(project, () =>
      {
         foreach (JsonObject one in live(project).objects())
         {
            one.put(DEFAULT, one.text(Given.NAME) == name ? true : null);
         }
      });
   }

   public static void set_of_party(BattleProject project, string party, string? name)
   {
      if (name is not null)
      {
         profile(project, name);
      }

      JsonObject one = BattleEntries.entry(project, BattleKinds.PARTIES, party);
      guarded(project, () => one.put(PARTY, name));
   }

   public static void add_rule(BattleProject project, string name, string list, string rule, string? item = null,
                               int? at = null)
   {
      arguments(list, rule);
      JsonObject made = new() { [RULE] = rule };

      if (list == ITEMS)
      {
         made[ITEM] = checked_item(project, item ?? item_choices(project).FirstOrDefault());
      }

      if ((profile(project, name).array(list)?.Count ?? 0) >= AiProfiles.MAX_RULES)
      {
         throw new DocumentError($"at most {AiProfiles.MAX_RULES} {word_of(list)} rules per profile");
      }

      guarded(project, () => live_rules(project, name, list).insert(made, at));
   }

   public static void remove_rule(BattleProject project, string name, string list, int index)
   {
      rule_at(project, name, list, index);
      guarded(project, () => live_rules(project, name, list).RemoveAt(index));
   }

   public static void move_rule(BattleProject project, string name, string list, int index, int by)
   {
      rule_at(project, name, list, index);
      guarded(project, () => live_rules(project, name, list).move(rule_at(project, name, list, index), by));
   }

   public static void set_number(BattleProject project, string name, string list, int index, string key, long? value)
   {
      string rule = rule_at(project, name, list, index).text(RULE) ?? "";
      IReadOnlyList<AiArgument> known = arguments(list, rule);
      AiArgument argument = known.FirstOrDefault(one => one.key == key) ?? throw new DocumentError(
         $"a {rule} rule takes {Checks.listed(known.Select(one => one.key), "no numbers")} (not " +
         $"{JsonText.repr(key)})");

      if (value < argument.lowest || value > argument.highest)
      {
         throw new DocumentError($"{rule}.{key}: {argument.lowest} to {argument.highest} (got {value})");
      }

      guarded(project, () => rule_at(project, name, list, index).put(key, value));
   }

   public static void set_item(BattleProject project, string name, int index, string item)
   {
      rule_at(project, name, ITEMS, index);
      checked_item(project, item);
      guarded(project, () => rule_at(project, name, ITEMS, index)[ITEM] = item);
   }

   /// <summary>Lets the item rules follow an item's new name.</summary>
   public static void follow_item(BattleProject project, string old, string? name, List<string> found)
   {
      foreach (JsonObject one in project.data_of(KEY).objects(KEY))
      {
         foreach ((int i, object? rule) in (one.array(ITEMS) ?? []).Index())
         {
            (rule as JsonObject).follow(ITEM, old, name,
                                        $"AI profile {Checks.shown(one.get(Given.NAME))} item rule {i}", found);
         }
      }
   }

   private static JsonObject implicit_profile() => (JsonObject)AiProfiles.implicit_profiles()[0]!;

   private static List<JsonObject> parties(BattleProject project)
   {
      return project.battle.data.objects(BattleKinds.PARTIES).ToList();
   }

   private static JsonObject profile(BattleProject project, string name)
   {
      return profiles(project).FirstOrDefault(one => one.text(Given.NAME) == name) ?? throw new DocumentError(
         $"no AI profile {JsonText.repr(name)} (profiles: {Checks.listed(names(project))})");
   }

   private static string checked_name(BattleProject project, string name, string? current = null)
   {
      name = Given.is_filled(name) ? name.Trim() : throw new DocumentError("an AI profile needs a name");
      return name == current || !names(project).Contains(name) ? name
         : throw new DocumentError($"there is already an AI profile {JsonText.repr(name)}");
   }

   private static string checked_item(BattleProject project, string? item)
   {
      List<string> choices = item_choices(project);
      return item is not null && choices.Contains(item) ? item : throw new DocumentError(
         $"an item-use rule names an item used in battle ({Checks.listed(choices)}), got {JsonText.repr(item)}");
   }

   private static IReadOnlyList<AiArgument> arguments(string list, string rule)
   {
      return kinds_of(list).GetValueOrDefault(rule) ?? throw new DocumentError(
         $"no {word_of(list)} rule {JsonText.repr(rule)} (rules: {string.Join(", ", kinds_of(list).Keys)})");
   }

   // The profiles, written into the battle when it had only the engine's one.
   private static JsonArray live(BattleProject project)
   {
      JsonObject data = project.data_of(KEY);

      if (data.array(KEY) is null)
      {
         data[KEY] = new JsonArray([implicit_profile()]);
      }

      return data.array(KEY)!;
   }

   private static JsonArray live_rules(BattleProject project, string name, string list)
   {
      live(project);
      return profile(project, name).array_or_new(list);
   }

   private static JsonObject rule_at(BattleProject project, string name, string list, int index)
   {
      JsonArray given = profile(project, name).array(list) ?? [];
      return index >= 0 && index < given.Count && given[index] is JsonObject rule ? rule : throw new DocumentError(
         $"AI profile {JsonText.repr(name)} has no {word_of(list)} rule {index} ({given.Count} rules)");
   }

   private static void guarded(BattleProject project, Action change)
   {
      project.guarded(change, () => check(project));
   }

   private static void check(BattleProject project)
   {
      AiProfiles compiled = AiProfiles.compile(Manifests.strip(project.data_of(KEY).get(KEY)), WHERE,
                                               project.ruleset.data.child("pipelines")?.Keys.ToList() ?? [],
                                               project.names(BattleKinds.ITEMS));

      foreach (JsonObject party in parties(project))
      {
         compiled.of_party(party.get(PARTY), $"{WHERE}: party {JsonText.repr(party.get(Given.NAME))}");
      }
   }
}
