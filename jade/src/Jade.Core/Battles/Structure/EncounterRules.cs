using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>Which creature leads when others are met, and the logic of meeting them.</summary>
internal static class EncounterRules
{
   /// <summary>The rule for the creature whose level counts.</summary>
   public const string WHEN = "when";

   /// <summary>The rule for the creature whose logic runs.</summary>
   public const string HOOK_WHEN = FieldCompiler.HOOK_WHEN;

   private const string KEY = FieldCompiler.LEAD;

   private static readonly string[] pipelines = ["encounter_rate", "encounter_level"];
   private static readonly string[] hooks = [EffectHooks.ENCOUNTER, EffectHooks.ENCOUNTER_MADE];

   /// <summary>A lead rule, or null.</summary>
   public static string? rule(BattleProject project, string key) => project.data_of(KEY).child(KEY)?.text(key);

   /// <summary>A lead rule in words.</summary>
   public static string describe(BattleProject project, string key)
   {
      return rule(project, key) is string text ? $"the first party member for which `{text}` holds"
         : key == WHEN ? "the first party member that can battle (hit points above 0)" : "the lead";
   }

   /// <summary>Changes a lead rule; an empty text takes it away.</summary>
   public static void set_rule(BattleProject project, string key, string text)
   {
      text = text.Trim();
      JsonObject data = project.data_of(KEY);
      string? before = project.problem_now();

      if (text.Length > 0)
      {
         data.child_or_new(KEY)[key] = text;
      }
      else
      {
         data.child(KEY)?.Remove(key);

         if (data.child(KEY) is not { Count: > 0 })
         {
            data.Remove(KEY);
         }
      }

      if (project.problem_now() is string after && (before is null || after.Contains($": {KEY}")))
      {
         throw new DocumentError(after);
      }
   }

   /// <summary>The logic that handles meeting creatures, the game's own rules first.</summary>
   public static List<HandlerUse> handlers(BattleProject project)
   {
      return StepEffects.handlers(project, hooks).OrderBy(use => use.kind != EffectHooks.GLOBAL).ToList();
   }

   /// <summary>The pipelines of encounters, and whether the ruleset states them.</summary>
   public static OrderedDictionary<string, bool> pipelines_stated(BattleProject project)
   {
      OrderedDictionary<string, bool> stated = [];

      foreach (string name in pipelines)
      {
         stated[name] = !Pipelines.is_engine_default(project.ruleset, name);
      }

      return stated;
   }

   /// <summary>Adds a rule of the game that handles meeting creatures.</summary>
   /// <returns>The source it is in.</returns>
   public static string add_global_rule(BattleProject project, string name, string label = "Add global rule")
   {
      name = name.Trim();

      if (name.Length == 0)
      {
         throw new DocumentError("a global rule needs a name");
      }

      if (LogicOwners.has(project, EffectHooks.GLOBAL, name))
      {
         throw new DocumentError($"there is already a global rule {JsonText.repr(name)}");
      }

      return LogicOwners.add(project, EffectHooks.GLOBAL, name, null, label,
                             new JsonArray([new JsonObject { ["on"] = hooks[0], ["body"] = new JsonArray() }]));
   }

   /// <summary>The creature of a party that leads, or null.</summary>
   public static int? lead_preview(BattleProject project, string party, bool is_for_hooks)
   {
      BattleInfo battle = project.compiled_or_throw();
      List<JsonObject> records = FieldActions.party_records(project, party);
      int lead = is_for_hooks && battle.field.hook_lead_rule != Checks.NONE16
         ? battle.field.hook_lead_rule : battle.field.lead_rule;

      if (lead == Checks.NONE16)
      {
         return records.Count > 0 ? 0 : null;
      }

      int found = records.FindIndex(record => Previews.GrowthValues.holds(
         battle, lead, Previews.GrowthValues.of(battle, record, FieldCompiler.LEAD_TRIGGER)));
      return found >= 0 ? found : null;
   }
}
