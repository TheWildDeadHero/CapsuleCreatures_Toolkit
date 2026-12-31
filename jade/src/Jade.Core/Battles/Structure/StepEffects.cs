using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>A step effect as its page lists it.</summary>
internal sealed record StepEffectRow(string name, string label, long every, string damage,
                                     OrderedDictionary<string, string> messages, string script, string variable,
                                     List<string> users);

/// <summary>What handles steps, encounters or something else outside battles.</summary>
internal sealed record HandlerUse(string kind, string name, string file, string hook);

/// <summary>The step effects of the structure: what happens every few steps.</summary>
internal static class StepEffects
{
   public const string EVERY = "every";
   public const string DAMAGE = "damage";
   public const string MESSAGES = "messages";
   public const string SCRIPT = "script";
   public const long DEFAULT_EVERY = 4;
   public const long MAX_EVERY = Checks.U16_MAX;
   private const string HOOK = "steps";
   private const string RENAME = "Rename step effect";

   private static readonly string[] logic_lists = [FieldCompiler.STEPS];
   private static readonly string[] member_order = [EffectHooks.GLOBAL, "status", "passive", "item"];

   /// <summary>The list.</summary>
   public static readonly NamedList LIST = new(
      FieldCompiler.STEPS, "step effect", FieldCompiler.MAX_STEPS,
      project => FieldCompiler.compile_steps(project.data_of(FieldCompiler.STEPS).get(FieldCompiler.STEPS),
                                             BattleMessages.declared_messages(
                                                project.data_of(MESSAGES).child(MESSAGES) ?? []), "structure"));

   /// <summary>The rows of the page.</summary>
   public static List<StepEffectRow> rows(BattleProject project)
   {
      return LIST.all(project).Select(one =>
      {
         string name = one.text(Given.NAME)!;
         OrderedDictionary<string, string> messages = [];

         foreach ((string moment, object? value) in one.child(MESSAGES) ?? [])
         {
            if (value is string message)
            {
               messages[moment] = message;
            }
         }

         return new StepEffectRow(name, StructureWords.shown(one.get("label", name)), one.integer(EVERY, 0),
                                  StructureWords.shown(one.get(DAMAGE, FieldCompiler.DAMAGE_RULES[0])), messages,
                                  one.text(SCRIPT) ?? "", variable_of(name), users(project, name));
      }).ToList();
   }

   /// <summary>The logic that names a step effect.</summary>
   public static List<string> users(BattleProject project, string name)
   {
      return LogicReferences.per_owner(LogicReferences.follow(project, logic_lists, name));
   }

   /// <summary>The messages a battle declares.</summary>
   public static List<string> message_choices(BattleProject project)
   {
      return BattleMessages.declared_messages(project.data_of(MESSAGES).child(MESSAGES) ?? []).OfType<string>()
                           .ToList();
   }

   /// <summary>Finds a message among the step effects, and gives it a new name.</summary>
   public static List<string> message_uses(BattleProject project, string key, string? name = null)
   {
      List<string> found = [];

      foreach (JsonObject one in LIST.all(project))
      {
         foreach (string moment in one.child(MESSAGES)?.Keys.ToList() ?? [])
         {
            one.child(MESSAGES).follow(moment, key, name,
                                       $"{LIST.key} {one[Given.NAME]}: {MESSAGES}.{moment}", found);
         }
      }

      return found;
   }

   /// <summary>Adds a step effect.</summary>
   public static void add(BattleProject project, string name, long every = DEFAULT_EVERY, int? at = null)
   {
      name = LIST.check_name(project, name);
      check_every(every);
      LIST.check_room(project);
      LIST.insert(project, new JsonObject { [Given.NAME] = name, [EVERY] = every }, at);
   }

   /// <summary>Takes a step effect away.</summary>
   public static void remove(BattleProject project, string name)
   {
      LIST.entry(project, name);
      JsonObject data = project.merged();
      List<string> found = [.. users(project, name), .. Nurseries.follow_step_effect(data, name, null),
                            .. Calls.follow_step_effect(data, name, null)];

      if (found.Count > 0)
      {
         throw new DocumentError($"step effect {JsonText.repr(name)} is used by {string.Join(", ", found)}");
      }

      LIST.remove(project, name);
   }

   /// <summary>Renames a step effect; what names it follows.</summary>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = LIST.check_name(project, name, old);
      JsonObject one = LIST.entry(project, old);
      List<string> places = [];
      LIST.change(project, () =>
      {
         one[Given.NAME] = name;
         List<string> followed = [.. Nurseries.follow_step_effect(project.merged(), old, name),
                                  .. Calls.follow_step_effect(project.merged(), old, name)];
         places.AddRange(LogicReferences.follow(project, logic_lists, old, name, RENAME));
         places.AddRange(followed.Select(place => $"structure: {place}"));
      });
      return [.. places, .. ScriptUses.follow(project, "", [], old, name, [(variable_of(old), variable_of(name))])];
   }

   /// <summary>Changes how many steps it takes.</summary>
   public static void set_every(BattleProject project, string name, long every)
   {
      check_every(every);
      LIST.set(project, name, EVERY, every);
   }

   /// <summary>Changes whether its damage can make a creature faint.</summary>
   public static void set_damage(BattleProject project, string name, string damage)
   {
      LIST.set(project, name, DAMAGE, Asked.choice(damage, FieldCompiler.DAMAGE_RULES, DAMAGE),
               FieldCompiler.DAMAGE_RULES[0]);
   }

   /// <summary>Changes the message of a moment.</summary>
   public static void set_message(BattleProject project, string name, string moment, string? message)
   {
      Asked.choice(moment, FieldCompiler.STEP_MOMENTS, "moment");
      set_message(project, LIST, name, moment, message, FieldCompiler.STEP_MOMENTS);
   }

   /// <summary>Changes the message of a moment in an entry of a list.</summary>
   internal static void set_message(BattleProject project, NamedList list, string name, string moment, string? message,
                                    IReadOnlyList<string> moments)
   {
      message = string.IsNullOrEmpty(message) ? null : message;

      if (message is not null && !message_choices(project).Contains(message))
      {
         throw new DocumentError($"{JsonText.repr(message)} is not one of the battle's messages");
      }

      JsonObject one = list.entry(project, name);
      list.change(project, () =>
      {
         JsonObject given = one.child(MESSAGES) ?? [];
         given.put(moment, message);
         one.put(MESSAGES, given.Count == 0 ? null
                    : new JsonObject(moments.Where(given.ContainsKey)
                                            .Select(key => KeyValuePair.Create(key, given[key]))));
      });
   }

   /// <summary>Changes the script it starts.</summary>
   public static void set_script(BattleProject project, string name, string? script)
   {
      LIST.set(project, name, SCRIPT, Given.is_filled(script) ? script.Trim() : null);
   }

   /// <summary>The logic that handles steps.</summary>
   public static List<HandlerUse> handlers(BattleProject project)
   {
      return handlers(project, [HOOK]).OrderBy(use => Array.IndexOf(member_order, use.kind) is >= 0 and int at
                                                  ? at : member_order.Length).ToList();
   }

   /// <summary>The logic that handles some hooks.</summary>
   internal static List<HandlerUse> handlers(BattleProject project, IReadOnlyCollection<string> hooks)
   {
      return (from source in LogicSource.all(project)
              from owner in source.owners
              from handler in owner.node.objects("handlers")
              let hook = handler.text("on")
              where hook is not null && hooks.Contains(hook)
              select new HandlerUse(owner.span.kind, owner.span.name, source.file, hook)).ToList();
   }

   private static string variable_of(string name) => FieldCompiler.STEP_VARIABLE + name;

   private static void check_every(long every)
   {
      if (every is < 1 or > MAX_EVERY)
      {
         throw new DocumentError($"every: 1 to {MAX_EVERY} steps (got {every})");
      }
   }
}
