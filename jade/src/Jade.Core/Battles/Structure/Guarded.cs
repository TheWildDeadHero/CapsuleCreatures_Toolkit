using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>Changes that may not break a battle that compiled before them.</summary>
internal static class Guarded
{
   private const string RESOURCES = "resources";
   private const string BASE = "base";

   private static readonly string[] kept_keys = ["schema", "id", BattleSource.RULESET, BattleSource.STRUCTURE];

   private static readonly string[] record_lists =
   [
      "statuses", "weathers", "volatiles", "side_conditions", "field_conditions",
   ];

   private static readonly string[] dropped = ["terms", "passive_slots"];
   private static readonly string[] blank = ["formats", "learn", "exp_policy"];
   private static readonly string[] move_fields = ["power", "accuracy", "crit_stage"];

   /// <summary>Changes the battle; when it compiled before and doesn't now, the change is refused.</summary>
   /// <param name="project">The battle.</param>
   /// <param name="change">The change.</param>
   /// <param name="section">Compiles the section alone: its own message comes first.</param>
   public static void guarded(this BattleProject project, Action change, Action? section = null)
   {
      string? section_before = problem_of(section);
      string? before = project.problem_now();
      change();

      if (section_before is null && problem_of(section) is string own)
      {
         throw new DocumentError(own);
      }

      if (before is null && project.problem_now() is string now)
      {
         throw new DocumentError(now);
      }
   }

   /// <summary>What a compiling step refuses, or null.</summary>
   public static string? problem_of(Action? compile)
   {
      try
      {
         compile?.Invoke();
         return null;
      }
      catch (ManifestError error)
      {
         return error.Message;
      }
   }

   /// <summary>What the ruleset misses in the battle, even when something else keeps it from compiling.</summary>
   public static string? ruleset_problem(this BattleProject project)
   {
      string? problem = project.problem_now();
      string prefix = Path.GetFileName(project.ruleset.path) + ":";

      if (problem?.StartsWith(prefix, StringComparison.Ordinal) != false)
      {
         return problem;
      }

      JsonObject structure = project.structure.data;

      foreach ((bool is_plain, JsonObject tried) in new[]
               {
                  (false, structure), (true, structure), (true, binding_structure(structure)),
               })
      {
         JsonObject content = binding_content(project.battle.data, tried, is_plain);
         string? found = project.problem_of(project.options_for(null, content, tried));

         if (found?.StartsWith(prefix, StringComparison.Ordinal) != false)
         {
            return found;
         }
      }

      return null;
   }

   /// <summary>Refuses a change after which the ruleset misses something it had.</summary>
   public static void check_ruleset_kept(this BattleProject project, string what, string? before)
   {
      if (project.ruleset_problem() is string after && after != before)
      {
         throw new DocumentError($"{what} is still needed by the ruleset: {after}");
      }
   }

   // The least content the pipelines bind to: what is odd in it must not hide what the ruleset misses.
   private static JsonObject binding_content(JsonObject content, JsonObject structure, bool is_plain)
   {
      JsonObject made = new(kept_keys.Where(content.ContainsKey)
                                     .Select(key => KeyValuePair.Create(key, content[key])));
      List<string> types = content.names("types");
      made["types"] = new JsonArray(types.Select(name => new JsonObject { [Given.NAME] = name, ["color"] = 0L }));
      List<string> bases = structure.objects(RESOURCES).Where(one => one.text("scope") == ResourceInfo.MOVE)
         .Select(one => one.text(BASE)).OfType<string>().ToList();
      made["moves"] = new JsonArray(content.objects("moves").Where(one => one.text(Given.NAME) is not null)
                                           .Select(move => binding_move(move, types, bases, is_plain)));
      made["messages"] = is_plain || content.child("messages") is null
         ? new JsonObject(BattleMessages.REQUIRED_MESSAGES.Concat(content.child("messages")?.Keys.AsEnumerable() ?? [])
                                        .Distinct().Select(key => KeyValuePair.Create(key, (object?)key)))
         : content["messages"];
      return made;
   }

   private static JsonObject binding_move(JsonObject move, List<string> types, List<string> bases, bool is_plain)
   {
      JsonObject made = new() { [Given.NAME] = move[Given.NAME] };

      if (types.Count > 0)
      {
         made["type"] = move.text("type") is string type && types.Contains(type) ? type : types[0];
      }

      if (move.text("category") is string category)
      {
         made["category"] = category;
      }

      foreach (string key in move_fields.Where(move.ContainsKey))
      {
         made[key] = !is_plain ? move[key] : key switch
         {
            "power" => BattleKinds.new_entry(BattleKinds.MOVES)["power"], "accuracy" => (long)Checks.PERCENT, _ => 0L,
         };
      }

      foreach (string key in bases)
      {
         made[key] = is_plain || !move.ContainsKey(key) ? BattleKinds.NEW_RESOURCE_BASE : move[key];
      }

      return made;
   }

   private static JsonObject binding_structure(JsonObject structure)
   {
      JsonObject made = JsonValues.copy_object(structure);

      foreach (string key in record_lists.Where(key => made.array(key) is not null))
      {
         made[key] = new JsonArray(made.objects(key).Where(one => one.text(Given.NAME) is not null).Select(one =>
         {
            JsonObject entry = BattleKinds.new_entry(key);
            entry[Given.NAME] = one[Given.NAME];
            return entry;
         }));
      }

      foreach (string key in dropped)
      {
         made.Remove(key);
      }

      JsonObject usual = BlankBattle.structure;

      foreach (string key in blank.Where(usual.ContainsKey))
      {
         made[key] = usual[key];
      }

      return made;
   }
}
