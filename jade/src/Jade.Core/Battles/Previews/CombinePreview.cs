using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What a combination method makes of some inputs, worked out as the engine does it, with nothing
/// drawn.</summary>
internal sealed class CombinePreview
{
   private const int NO_EXPRESSION = Checks.NONE16;
   private const int MAX_OPTIONS = 16;
   private const string HELD = "held";

   private readonly BattleInfo battle;
   private readonly CombineMethod method;
   private readonly int index;
   private readonly IReadOnlyList<JsonObject> records;
   private readonly JsonObject? context;
   private readonly IReadOnlyDictionary<string, long>? game;

   private CombinePreview(BattleInfo battle, string name, IReadOnlyList<JsonObject> records, JsonObject? context,
                          IReadOnlyDictionary<string, long>? game)
   {
      this.battle = battle;
      this.records = records;
      this.context = context;
      this.game = game;
      (index, method) = CombineValues.method_of(battle, name);
   }

   private bool offers => method.result_chooser != CombineCompiler.RESULT_CHOOSERS[0];

   /// <summary>What a method makes of its inputs.</summary>
   /// <param name="battle">The battle.</param>
   /// <param name="name">The method.</param>
   /// <param name="records">The inputs: creatures, or {"item": name, "held": how many the bag holds}.</param>
   /// <param name="context">Values from the game, by their names.</param>
   /// <param name="game">The game's flags and variables ("flag.NAME", "var.NAME").</param>
   public static CombineOutcome of(BattleInfo battle, string name, IReadOnlyList<JsonObject> records,
                                   JsonObject? context = null, IReadOnlyDictionary<string, long>? game = null)
   {
      CombinePreview one = new(battle, name, records, context, game);
      return one.run() with { chooser = one.method.result_chooser };
   }

   private CombineOutcome run()
   {
      CombineOutcome outcome = new();

      if (records.Count < method.record.min || records.Count > method.record.max)
      {
         return outcome with { status = "wrong_count" };
      }

      if (records.Where((record, i) => method.slots[i].takes_item != CombineValues.is_item(record)).Any())
      {
         return outcome with { status = "bad_input" };
      }

      List<int> items = records.Select((record, i) => method.slots[i].takes_item
                                          ? CombineValues.item_of(battle, record) : 0).ToList();
      List<Dictionary<string, long>> read = records.Select(
         (record, i) => items[i] == 0 ? CombineValues.of_record(battle, record, context, game) : []).ToList();

      if (first_unfit(items, read) is int unfit)
      {
         return outcome with { status = "unfit", slot = unfit };
      }

      Dictionary<string, long> values = CombineValues.of_inputs(battle, method.record.roles, method.record.places,
                                                                records, context, game);
      outcome = with_quantities(outcome, items, values);

      if (outcome.status != CombineOutcome.OK)
      {
         return outcome;
      }

      CombineInputs given = new(battle, method, values,
                                records.Select((record, i) => items[i] == 0 ? GrowthValues.species_of(battle, record)
                                                  : (int?)null).ToList(), read, items);
      CombinePrices prices = new(given, index);
      outcome = outcome with { odds = prices.odds() };
      return outcome.odds <= 0 ? outcome with { status = "incompatible" }
         : offers ? settled(offered(outcome, given, prices), prices) : first_result(outcome, given, prices);
   }

   private int? first_unfit(List<int> items, List<Dictionary<string, long>> read)
   {
      for (int i = 0; i < records.Count; i++)
      {
         CombineSlot slot = method.slots[i];

         if ((slot.takes_item && !slot.takes_any && !slot.items.Contains(items[i])) ||
             (slot.condition != NO_EXPRESSION && !GrowthValues.holds(battle, slot.condition, read[i])))
         {
            return i;
         }
      }

      return null;
   }

   /// <summary>How many of each item it takes, or a refusal if the bag holds too few.</summary>
   private CombineOutcome with_quantities(CombineOutcome outcome, List<int> items, Dictionary<string, long> values)
   {
      List<long> quantities = [];

      foreach ((int i, int item) in items.Index())
      {
         long wanted = method.slots[i].quantity == NO_EXPRESSION ? 1
            : CombineValues.value_of(battle, method.slots[i].quantity, values);
         quantities.Add(item == 0 ? 0 : Math.Clamp(wanted, 1, Checks.NONE16));
         long needed = quantities.Where((_, other) => items[other] == item).Sum();

         if (item != 0 && needed > records[i].integer(HELD, needed))
         {
            return outcome with { status = "not_enough", slot = i, quantities = quantities };
         }
      }

      return outcome with { quantities = quantities };
   }

   /// <summary>The chance of a rule: null if it does not hold, or whether it is sure.</summary>
   private bool? is_sure(CombineRule rule, Dictionary<string, long> values)
   {
      if (rule.when != NO_EXPRESSION && CombineValues.value_of(battle, rule.when, values) == 0)
      {
         return null;
      }

      long chance = rule.chance == NO_EXPRESSION ? rule.out_of
         : CombineValues.value_of(battle, rule.chance, values);
      return chance <= 0 ? null : chance >= rule.out_of;
   }

   /// <summary>The first rule that surely holds, and the ones before it that hold by chance.</summary>
   private CombineOutcome first_result(CombineOutcome outcome, CombineInputs given, CombinePrices prices)
   {
      List<CombineOption> options = [];
      List<int> chances = [];
      long highest = 0;

      foreach ((int i, CombineRule rule) in method.rules.Index())
      {
         if (is_sure(rule, given.values) is not bool sure || CombineMatching.result_of(given, rule) is not
             RuleResult result)
         {
            continue;
         }

         (long level, long fee) = prices.of(result);
         add(options, option_of(prices, i, result, sure));

         if (sure)
         {
            bool is_drawn = result.kind == ResultKind.Drawn;
            return outcome with
            {
               level = level, fee = Math.Max(fee, highest), rule = i, group = is_drawn ? result.value : null,
               species = is_drawn ? null : battle.species[result.value].name, by_chance = chances.Count > 0,
               chances = chances, options = options,
            };
         }

         chances.Add(i);
         highest = Math.Max(highest, fee);
      }

      return chances.Count == 0 ? outcome with { status = "refused", options = options }
         : outcome with
         {
            level = prices.level_of(null), fee = highest, by_chance = true, chances = chances, options = options,
         };
   }

   /// <summary>Everything the rules offer.</summary>
   private CombineOutcome offered(CombineOutcome outcome, CombineInputs given, CombinePrices prices)
   {
      List<CombineOption> options = [];
      List<int> chances = [];

      foreach ((int i, CombineRule rule) in method.rules.Index())
      {
         if (is_sure(rule, given.values) is not bool sure || CombineMatching.result_of(given, rule) is not
             RuleResult result)
         {
            continue;
         }

         if (!sure)
         {
            chances.Add(i);
         }

         IEnumerable<RuleResult> all = result.kind == ResultKind.Every
            ? result.pool.Select(one => new RuleResult(ResultKind.Species, one, result.pool)) : [result];

         foreach (RuleResult one in all)
         {
            add(options, option_of(prices, i, one, sure));
         }
      }

      return outcome with { options = options, chances = chances };
   }

   private CombineOption option_of(CombinePrices prices, int rule, RuleResult result, bool sure)
   {
      (long level, long fee) = prices.of(result);
      bool is_drawn = result.kind == ResultKind.Drawn;
      return new CombineOption(rule, is_drawn ? null : battle.species[result.value].name,
                               is_drawn ? result.value : null, level, fee,
                               prices.weight_of(method.rules[rule], result, level), !sure);
   }

   /// <summary>Adds a result, unless its species is there; a sure one replaces one by chance.</summary>
   private static void add(List<CombineOption> options, CombineOption option)
   {
      if (option.weight == 0)
      {
         return;
      }

      int same = option.species is null ? -1 : options.FindIndex(one => one.species == option.species);

      if (same >= 0)
      {
         if (options[same].by_chance && !option.by_chance)
         {
            options[same] = option;
         }
      }
      else if (options.Count < MAX_OPTIONS)
      {
         options.Add(option);
      }
   }

   /// <summary>What is known about the result while someone or something still picks it.</summary>
   private CombineOutcome settled(CombineOutcome outcome, CombinePrices prices)
   {
      IReadOnlyList<CombineOption> options = outcome.options;

      if (options.Count == 0)
      {
         return outcome with { status = "refused" };
      }

      int known = options.Count == 1 && !options[0].by_chance ? 0 : -1;

      if (method.result_chooser == CombineCompiler.RESULT_CHOOSERS[^1])
      {
         known = options.Index().Where(one => !one.Item.by_chance).OrderByDescending(one => one.Item.weight)
                        .Select(one => one.Index).FirstOrDefault(-1);
      }

      List<CombineOption> possible = [.. options];

      if (known < 0)
      {
         outcome = outcome with { level = prices.level_of(null) };
      }
      else
      {
         CombineOption best = options[known];
         outcome = outcome with
         {
            rule = best.rule, species = best.species, group = best.group, level = best.level, fee = best.fee,
         };
         possible = options.Where((one, i) => one.by_chance && (one.weight > best.weight ||
                                                                (one.weight == best.weight && i < known))).ToList();
      }

      return outcome with
      {
         by_chance = possible.Any(one => one.by_chance),
         fee = possible.Select(one => one.fee).Append(outcome.fee).Max(),
      };
   }
}
