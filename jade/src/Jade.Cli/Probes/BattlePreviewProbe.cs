using Jade.Core;
using Jade.Core.Battles;
using Jade.Core.Battles.Previews;
using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>What the panels of a battle work out to show, without changing the battle.</summary>
internal static class BattlePreviewProbe
{
   /// <summary>Adds the probes.</summary>
   public static void add(ProbeTable table)
   {
      table.add("battle.derived", request => derived(open(request), request.text("species"), request.child("values")!));
      table.add("battle.transfer", request => transfer(open(request), request));
      table.add("battle.combine", request => combine(open(request), request));
      table.add("battle.call", request => call(open(request).compiled_or_throw(), request));
      table.add("battle.party", request => party(open(request).compiled_or_throw(), request));
      table.add("battle.damage", request => damage(open(request), request));
   }

   /// <summary>Opens the battle a request names.</summary>
   internal static BattleProject open(JsonObject request)
   {
      return BattleProject.open(request.text("path")!, new Workspace(), new object());
   }

   private static JsonObject derived(BattleProject project, string? species, JsonObject values)
   {
      return new JsonObject
      {
         ["roles"] = new JsonArray(RecordPreview.input_roles(project)),
         ["rows"] = new JsonArray(RecordPreview.derived(project, species, values).Select(row => new JsonArray
         {
            (long)row.index, row.role, row.state, RecordPreview.text_of(row.value),
            RecordPreview.text_of(row.rederived),
         })),
      };
   }

   private static JsonObject transfer(BattleProject project, JsonObject request)
   {
      SentRecord sent = RecordPreview.transfer(project, request.text("species"), request.child("values")!,
                                               request.text("sender"));
      return new JsonObject
      {
         ["record"] = sent.record, ["received"] = new JsonArray(sent.made.received.Order(StringComparer.Ordinal)),
         ["flags"] = new JsonArray(sent.made.flags), ["rederived"] = new JsonArray(sent.rederived),
         ["bytes"] = (long)sent.bytes,
      };
   }

   private static JsonObject combine(BattleProject project, JsonObject request)
   {
      List<JsonObject> records = request.objects("records").ToList();
      (JsonObject context, Dictionary<string, long> game) = CombineTexts.read_state(request.text("state") ?? "");
      CombineOutcome outcome = CombineTexts.preview(project, request.text("name")!, records, context, game);
      return new JsonObject
      {
         ["text"] = CombineTexts.text_of(outcome, records), ["status"] = outcome.status,
         ["by_chance"] = outcome.by_chance, ["chances"] = new JsonArray(outcome.chances.Select(one =>
                                                                                               (object?)(long)one)),
         ["options"] = new JsonArray(outcome.options.Select(one => new JsonArray
         {
            (long)one.rule, one.species, (long?)one.group, one.level, one.fee, one.weight, one.by_chance,
         })),
      };
   }

   private static string call(BattleInfo battle, JsonObject request)
   {
      return CallPreview.text_of(CallPreview.of(battle, request.text("name")!, request.child("callee")!,
                                                request.child("caller"), numbers(request.child("parts")!)));
   }

   private static JsonObject party(BattleInfo battle, JsonObject request)
   {
      long level = request.integer("level", 1);
      string? species = request.text("species");
      JsonObject made = new()
      {
         ["actions"] = new JsonObject(PartyPreviews.users_of_actions(
            battle, request.objects("records").ToList(), numbers(request.child("game")!)).Select(
               one => KeyValuePair.Create(one.Key, (object?)(long?)one.Value))),
         ["fees"] = new JsonArray(battle.combine.nurseries.Select(one => (object?)PartyPreviews.fee_of(
            battle, one.name, request.integer("gained", 0), level, 1, species))),
         ["gains"] = new JsonArray(battle.combine.nurseries.Select(one => (object?)PartyPreviews.gain_of(
            battle, one.name, level, 0, 1, species))),
      };
      return made;
   }

   private static Dictionary<string, long> numbers(JsonObject given)
   {
      return given.ToDictionary(one => one.Key, one => given.integer(one.Key, 0));
   }

   private static JsonObject damage(BattleProject project, JsonObject request)
   {
      DamageTrace made = DamageTrace.of(project, new HitChoice(battler(request.child("attacker")!),
                                                               battler(request.child("defender")!),
                                                               request.text("move")!)
      {
         roll = request.integer("roll", 0), is_critical = request.get("crit") is true,
         is_spread = request.get("spread") is true, weather = request.text("weather"),
      });
      return new JsonObject
      {
         ["damage"] = made.damage, ["decisive"] = made.decisive, ["hit_type"] = made.hit_type,
         ["own_type"] = made.own_type,
         ["inputs"] = new JsonObject(made.inputs.Select(one => KeyValuePair.Create(one.Key, (object?)one.Value))),
         ["steps"] = new JsonArray(made.steps.Select(
            one => new JsonArray { (long)one.index, one.variable, one.before, one.value, one.text })),
      };
   }

   private static BattlerChoice battler(JsonObject given)
   {
      return new BattlerChoice
      {
         species = given.text("species")!, level = given.integer("level", 1), trait = given.text("trait"),
         passive = given.text("passive"), status = given.text("status"), item = given.text("item"),
         gene = given.integer("genes", 0), training = given.integer("training", 0),
         hp_percent = given.integer("hp_pct", Checks.PERCENT), stage = given.integer("stage", 0),
         volatiles = given.texts("volatiles"), side_conditions = given.texts("side"),
         active = (int)given.integer("active", 1),
      };
   }
}
