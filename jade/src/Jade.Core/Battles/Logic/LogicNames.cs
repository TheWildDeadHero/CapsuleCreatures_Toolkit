using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;

namespace Jade.Core.Battles.Logic;

/// <summary>The names effect logic can use in a battle.</summary>
internal static class LogicNames
{
   private const string TEXTS = "texts";
   private const string TURNS = "turns";
   private const string COUNTERS = "counters";
   private const string WORDS = "words";

   private static readonly IReadOnlyList<string> plain =
   [
      "types", "categories", "statuses", "weathers", "moves", "items", "passives", "species", "resources", "stats",
      "volatiles", "side_conditions", "field_conditions", "species_fields", "delayed_hits", "ai_profiles",
      "field_effects", "step_effects", "combine_methods",
   ];

   /// <summary>The names by the list they belong to.</summary>
   public static OrderedDictionary<string, List<string>> lists(BattleProject project)
   {
      JsonObject data = project.merged();
      OrderedDictionary<string, List<string>> lists = [];

      foreach (string key in plain)
      {
         lists[key] = data.names(key);
      }

      lists["stages"] = Stages.names(data);
      List<JsonObject> volatiles = data.objects("volatiles").Where(one => one.text(Given.NAME) is not null).ToList();
      lists[COUNTERS] = volatiles.Where(has_counter).Select(one => one.text(Given.NAME)!).ToList();
      lists[WORDS] = volatiles.Where(one => Checks.is_true(one.get("word"))).Select(one => one.text(Given.NAME)!)
         .ToList();
      lists["move_flags"] = data.texts("move_flags");
      lists[TEXTS] = data.child(TEXTS)?.Keys.ToList() ?? [];
      lists["tags"] = data.texts("tags");
      lists["cues"] = data.texts("cues");
      lists["messages"] = BattleMessages.declared_messages(data.child("messages") ?? []).OfType<string>().ToList();
      lists["points"] = project.ruleset.data.child("points")?.Keys.ToList() ?? [];
      lists["roles"] = Record.role_names(project);
      List<MethodRecord> methods = Combination.records(data);
      lists["combine_slots"] = [.. MethodRecords.slot_roles(methods, false).Keys];
      lists["combine_items"] = item_roles(methods).Where(one => one.Value is not null)
         .Select(one => one.Key).ToList();
      lists["forms"] = GrowthCompiler.form_names(new JsonArray(data.objects("species")));

      foreach (string key in BattleContext.LISTS.Keys)
      {
         lists[key] = Contexts.names(project, key);
      }

      return lists;
   }

   /// <summary>The catalog effect logic is checked with.</summary>
   public static EffectCatalog catalog(BattleProject project)
   {
      JsonObject data = project.merged();
      OrderedDictionary<string, List<string>> names = lists(project);
      JsonObject given = [];

      foreach ((string key, List<string> list) in names.Where(one => EffectCatalog.LISTS.Contains(one.Key)))
      {
         given[key] = new JsonArray(list);
      }

      List<MethodRecord> methods = Combination.records(data);
      given["combine_slots"] = slots(MethodRecords.slot_roles(methods, false)
                                                  .Concat(MethodRecords.qualified_roles(methods, false)));
      given["combine_items"] = slots(item_roles(methods));
      given["messages"] = new JsonArray(BattleMessages.declared_messages(data.child("messages") ?? [])
                                                      .Select(one => one ?? BattleMessages.ABSENT));
      RecordLayout? layout = Record.compile(project).layout;
      given["roles"] = new JsonArray((layout?.ids ?? []).Select(
         one => role(one.Key, one.Value, layout!.unstored.Any(role => role.name == one.Key))));
      given["points"] = new JsonArray(names["points"].Select(one => new JsonObject
      {
         [Given.NAME] = one, ["range"] = new JsonArray([PipelineContracts.POINT_VALUE_RANGE.low,
                                                           PipelineContracts.POINT_VALUE_RANGE.high]),
      }));
      add_conditions(given, data);
      return new EffectCatalog(given);
   }

   private static IEnumerable<KeyValuePair<string, int?>> item_roles(List<MethodRecord> methods)
   {
      return MethodRecords.slot_roles(methods, true).Concat(MethodRecords.qualified_roles(methods, true));
   }

   private static bool has_counter(JsonObject one)
   {
      return Checks.is_true(one.get("counter")) || one.array("duration") is not null || one.ContainsKey("chain");
   }

   private static JsonObject role(string name, int id, bool is_unstored)
   {
      JsonObject role = new() { [Given.NAME] = name, ["id"] = (long)id };

      if (is_unstored)
      {
         role["stored"] = false;
      }

      return role;
   }

   private static JsonArray slots(IEnumerable<KeyValuePair<string, int?>> slots)
   {
      return new JsonArray(slots.Select(
         one => new JsonObject { [Given.NAME] = one.Key, ["input"] = one.Value is int input ? (long)input : null }));
   }

   private static void add_conditions(JsonObject lists, JsonObject data)
   {
      long next = 0;

      foreach (string key in new[] { "statuses", "weathers", "volatiles", "side_conditions", "field_conditions" })
      {
         IReadOnlyList<string>? known = key switch
         {
            "statuses" => ConditionCompiler.STATUS_TEXTS, "weathers" => ConditionCompiler.WEATHER_TEXTS, _ => null,
         };
         lists[key] = new JsonArray(data.objects(key).Where(one => one.text(Given.NAME) is not null)
                                        .Select(one => condition(key, one, known)).ToList());
      }

      JsonObject condition(string key, JsonObject one, IReadOnlyList<string>? known)
      {
         JsonObject texts = [];

         foreach ((string slot, object? value) in one.child(TEXTS) ?? [])
         {
            if (value is not null && known?.Contains(slot) != false)
            {
               texts[slot] = next++;
            }
         }

         JsonObject made = new() { [Given.NAME] = one[Given.NAME], [TEXTS] = texts };

         if (key == "volatiles")
         {
            made["counter"] = has_counter(one);
            made["word"] = Checks.is_true(one.get("word"));
         }
         else if (key != "statuses")
         {
            made[TURNS] = Math.Clamp(one.integer(TURNS, 0), 0, byte.MaxValue);
         }

         return made;
      }
   }
}
