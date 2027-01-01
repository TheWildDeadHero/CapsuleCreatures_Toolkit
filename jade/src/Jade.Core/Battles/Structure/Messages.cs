using Jade.Core.Battles.Logic;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Battles.Structure;

/// <summary>One message as the Messages page shows it.</summary>
internal sealed record MessageRow(string key, string kind, int? id, bool is_given, string? text,
                                  IReadOnlyList<string> arguments);

/// <summary>The battle's messages: the engine's, and those of the game's own.</summary>
internal static class Messages
{
   public const string KEY = "messages";
   public const string REQUIRED = "required";
   public const string OPTIONAL = "optional";
   public const string GAME = "game";
   public static readonly int MOST = BattleMessages.MAX_MESSAGES - BattleMessages.MESSAGES.Count;
   private const string MESSAGE = "message";
   private const string TEXTS = "texts";

   private static readonly string[] logic_lists = [KEY];

   public static JsonObject given(BattleProject project) => project.data_of(KEY).child(KEY) ?? [];

   public static List<string> given_keys(BattleProject project) => [.. given(project).Keys];

   public static string kind_of(string key)
   {
      return BattleMessages.REQUIRED_MESSAGES.Contains(key) ? REQUIRED
         : BattleMessages.OPTIONAL_MESSAGES.Contains(key) ? OPTIONAL : GAME;
   }

   /// <summary>The placeholders a message can have.</summary>
   public static List<string> arguments_of(BattleProject project, string key)
   {
      return BattleMessages.arguments(key, Combination.message_arguments(project)).Order(PythonText.order).ToList();
   }

   public static List<MessageRow> rows(BattleProject project)
   {
      JsonObject given_now = given(project);
      List<string?> declared = BattleMessages.declared_messages(given_now);
      return BattleMessages.MESSAGES.Concat(BattleMessages.game_messages(given_now)).Select((key, i) => new MessageRow(
         key, kind_of(key), declared[i] is null ? null : i, given_now.ContainsKey(key), given_now.text(key),
         arguments_of(project, key))).ToList();
   }

   /// <summary>The optional messages the battle does not give.</summary>
   public static List<string> absent(BattleProject project)
   {
      return BattleMessages.OPTIONAL_MESSAGES.Where(key => !given(project).ContainsKey(key)).ToList();
   }

   public static string? text_problem(BattleProject project, string key, string text)
   {
      return Guarded.problem_of(() => project.texts().term_text(text, $"{KEY}.{key}", arguments_of(project, key)));
   }

   /// <summary>What names a message.</summary>
   public static List<string> users(BattleProject project, string key)
   {
      return [.. LogicReferences.users(project, KEY, key), .. in_structure(project, key, null)];
   }

   public static void set_text(BattleProject project, string key, string text)
   {
      if (!BattleMessages.MESSAGES.Contains(key) && !given(project).ContainsKey(key))
      {
         throw new DocumentError($"no message {JsonText.repr(key)} (add a message of the battle's own first)");
      }

      check_text(project, key, text);
      live(project)[key] = text;
   }

   public static string add(BattleProject project, string key, string? text = null)
   {
      key = key.Trim();

      if (BattleMessages.MESSAGES.Contains(key))
      {
         if (kind_of(key) == REQUIRED || given(project).ContainsKey(key))
         {
            throw new DocumentError($"the data already has the message {JsonText.repr(key)}");
         }
      }
      else
      {
         check_key(project, key, null);

         if (BattleMessages.game_messages(given(project)).Count >= MOST)
         {
            throw new DocumentError($"a battle declares at most {MOST} messages of its own (message ids up to " +
                                    $"{BattleMessages.MAX_MESSAGES - 1})");
         }
      }

      text ??= BlankBattle.battle.child(KEY)?.text(key) ?? "";
      check_text(project, key, text);
      live(project)[key] = text;
      return key;
   }

   public static void remove(BattleProject project, string key)
   {
      if (!given(project).ContainsKey(key))
      {
         throw new DocumentError($"no message {JsonText.repr(key)}");
      }

      if (kind_of(key) == REQUIRED)
      {
         throw new DocumentError($"{JsonText.repr(key)} is a message the engine always says (it cannot be removed)");
      }

      if (users(project, key) is { Count: > 0 } found)
      {
         throw new DocumentError($"the message {JsonText.repr(key)} is still used by: {string.Join(", ", found)}");
      }

      live(project).Remove(key);
   }

   /// <returns>The places that followed.</returns>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = name.Trim();

      if (!given(project).ContainsKey(old) || kind_of(old) != GAME)
      {
         throw new DocumentError($"{JsonText.repr(old)} is not a message of the battle's own (engine messages keep " +
                                 "their keys)");
      }

      if (name == old)
      {
         return [];
      }

      check_key(project, name, old);
      List<string> places =
      [
         .. LogicReferences.follow(project, logic_lists, old, name, "Rename message"),
         .. in_structure(project, old, name),
      ];
      live(project).rename_key(old, name);
      return places;
   }

   private static JsonObject live(BattleProject project) => project.data_of(KEY).child_or_new(KEY);

   private static List<string> in_structure(BattleProject project, string key, string? name)
   {
      List<string> found = [];
      JsonObject? chart = project.data_of(Chart.KEY).child(Chart.KEY);

      foreach (string option in chart?.child(KEY)?.Keys.ToList() ?? [])
      {
         chart!.child(KEY).follow(option, key, name, $"chart: {KEY}.{option}", found);
      }

      foreach (JsonObject tier in chart?.objects("tiers") ?? [])
      {
         tier.follow(MESSAGE, key, name, $"chart: tier {JsonText.repr(tier.get(Given.NAME))}", found);
      }

      foreach ((string list, string kind) in Conditions.LISTS)
      {
         foreach (JsonObject one in project.data_of(list).objects(list))
         {
            foreach (string slot in one.child(TEXTS)?.Keys.ToList() ?? [])
            {
               one.child(TEXTS)!.child(slot).follow(
                  MESSAGE, key, name, $"{kind} {JsonText.repr(one.get(Given.NAME))}: text {slot}", found);
            }
         }
      }

      found.AddRange(Recruit.message_uses(project, key, name));
      found.AddRange(StepEffects.message_uses(project, key, name));
      found.AddRange(Combination.message_uses(project, key, name));
      return found;
   }

   private static void check_text(BattleProject project, string key, string text)
   {
      if (text_problem(project, key, text) is string problem)
      {
         throw new DocumentError(problem);
      }
   }

   private static void check_key(BattleProject project, string key, string? current)
   {
      string? problem = !RulesetCompiler.is_rule_name(key)
         ? $"a message of the battle's own needs a lower-case identifier for its key, got {JsonText.repr(key)}"
         : key == BattleMessages.RETIRED_MESSAGE ? BattleMessages.RETIRED_MESSAGE_WHY
         : BattleMessages.MESSAGES.Contains(key)
            ? $"{JsonText.repr(key)} is an engine message (add an optional one with its own key)"
         : key != current && given(project).ContainsKey(key) ? $"there is already a message {JsonText.repr(key)}"
            : null;

      if (problem is not null)
      {
         throw new DocumentError(problem);
      }
   }
}
