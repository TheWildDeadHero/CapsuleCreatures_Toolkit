using Jade.Core.Battles.Logic;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A delayed hit as lists show it.</summary>
/// <param name="name">Its name.</param>
/// <param name="at_use">What is taken from the moment of use.</param>
/// <param name="is_typed">Whether types count.</param>
/// <param name="is_crit">Whether it can be critical.</param>
/// <param name="accuracy">Its chance to land, or 0 for no check.</param>
/// <param name="miss_message">What is said when it misses.</param>
/// <param name="users">What uses it.</param>
internal sealed record DelayedHitRow(string name, List<string> at_use, bool is_typed, bool is_crit, long accuracy,
                                     string miss_message, List<string> users);

/// <summary>Hits that land some turns after their use.</summary>
internal static class DelayedHitEdits
{
   private const string AT_USE = "at_use";
   private const string TYPED = "typed";
   private const string CRIT = "crit";
   private const string ACCURACY = "accuracy";
   private const string MISS = "miss_message";

   /// <summary>The list of the delayed hits.</summary>
   public static readonly NamedList LIST = new("delayed_hits", "delayed hit", int.MaxValue, compile);

   /// <summary>The delayed hits as lists show them.</summary>
   public static List<DelayedHitRow> rows(BattleProject project)
   {
      return LIST.all(project).Select(one => new DelayedHitRow(
         one.text(Given.NAME)!, one.ContainsKey(AT_USE) ? one.texts(AT_USE) : [.. DelayedHits.AT_USE],
         one.get(TYPED) is not false, one.get(CRIT) is not false, one.get(ACCURACY) as long? ?? 0,
         one.text(MISS) ?? DelayedHits.DEFAULT_MISS_MESSAGE, users(project, one.text(Given.NAME)!))).ToList();
   }

   /// <summary>What uses a delayed hit.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      return LogicReferences.per_owner(LogicReferences.users(project, LIST.key, name));
   }

   /// <summary>The messages a miss may show.</summary>
   public static List<string> message_choices(BattleProject project) => LogicNames.lists(project)["messages"];

   /// <summary>Adds a delayed hit.</summary>
   public static void add(BattleProject project, string name, int? at = null)
   {
      LIST.insert(project, new JsonObject { [Given.NAME] = LIST.check_name(project, name) }, at);
   }

   /// <summary>Removes a delayed hit that nothing uses.</summary>
   public static void remove(BattleProject project, string name)
   {
      LIST.entry(project, name);

      if (users(project, name) is { Count: > 0 } found)
      {
         throw new DocumentError($"delayed hit {JsonText.repr(name)} is used by {string.Join(", ", found)}");
      }

      LIST.remove(project, name);
   }

   /// <summary>Renames a delayed hit; the effect logic follows.</summary>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = LIST.check_name(project, name, old);
      JsonObject one = LIST.entry(project, old);
      List<string> found = [];
      LIST.change(project, () =>
      {
         one[Given.NAME] = name;
         found = LogicReferences.follow(project, [LIST.key], old, name, "Rename delayed hit");
      });
      return found;
   }

   /// <summary>Changes what is taken from the moment of use.</summary>
   public static void set_at_use(BattleProject project, string name, IReadOnlyList<string> values)
   {
      List<string> unknown = values.Where(one => !DelayedHits.AT_USE.Contains(one)).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"at_use: {string.Join(", ", DelayedHits.AT_USE)} (not {string.Join(", ", unknown)})");
      }

      List<string> ordered = DelayedHits.AT_USE.Where(values.Contains).ToList();
      LIST.set(project, name, AT_USE, ordered.Count == DelayedHits.AT_USE.Count ? null : new JsonArray(ordered));
   }

   /// <summary>Changes whether types count, or whether the hit can be critical.</summary>
   public static void set_flag(BattleProject project, string name, string flag, bool value)
   {
      if (!DelayedHits.HIT_FLAGS.Contains(flag))
      {
         throw new DocumentError($"a delayed hit's flags are {string.Join(", ", DelayedHits.HIT_FLAGS)} " +
                                 $"(not {JsonText.repr(flag)})");
      }

      LIST.set(project, name, flag, value ? null : false);
   }

   /// <summary>Changes the chance to land; 0 for no check.</summary>
   public static void set_accuracy(BattleProject project, string name, long accuracy)
   {
      if (accuracy is < 0 or > Checks.PERCENT)
      {
         throw new DocumentError($"a landing accuracy is 0 to {Checks.PERCENT} (got {accuracy})");
      }

      LIST.set(project, name, ACCURACY, accuracy, 0L);
   }

   /// <summary>Changes what is said when it misses.</summary>
   public static void set_miss_message(BattleProject project, string name, string message)
   {
      if (message_choices(project) is { Count: > 0 } choices && !choices.Contains(message))
      {
         throw new DocumentError($"miss_message: one of the battle's messages (not {JsonText.repr(message)})");
      }

      LIST.set(project, name, MISS, message, DelayedHits.DEFAULT_MISS_MESSAGE);
   }

   private static void compile(BattleProject project)
   {
      DelayedHits.compile(Manifests.strip(project.structure.data.get(LIST.key)), "structure",
                          BattleMessages.declared_messages(project.battle.data.get("messages")));
   }
}
