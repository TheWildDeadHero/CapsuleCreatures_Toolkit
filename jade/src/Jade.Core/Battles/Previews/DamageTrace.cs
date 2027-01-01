using Jade.Core.Battles.Structure;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>A hit to work out.</summary>
/// <param name="attacker">Who uses the move.</param>
/// <param name="defender">Who is hit.</param>
/// <param name="move">The move.</param>
internal sealed record HitChoice(BattlerChoice attacker, BattlerChoice defender, string move)
{
   /// <summary>The number that random draws give.</summary>
   public long roll { get; init; }

   /// <summary>Whether it is a critical hit.</summary>
   public bool is_critical { get; init; }

   /// <summary>Whether it hits several at once.</summary>
   public bool is_spread { get; init; }

   /// <summary>The weather, or null.</summary>
   public string? weather { get; init; }
}

/// <summary>A step that ran.</summary>
/// <param name="index">Its place in the pipeline.</param>
/// <param name="variable">The variable it set.</param>
/// <param name="before">The value a point was given, or null for another step.</param>
/// <param name="value">The variable's value after it.</param>
/// <param name="text">What it does.</param>
internal readonly record struct ShownStep(int index, string variable, long? before, long value, string text);

/// <summary>What a hit does, step by step.</summary>
/// <param name="damage">The damage.</param>
/// <param name="decisive">The kind of a chart tier that decided alone, or null.</param>
/// <param name="inputs">What the pipeline was given.</param>
/// <param name="steps">The steps.</param>
/// <param name="hit_type">The type of the hit.</param>
/// <param name="own_type">The move's own type.</param>
internal sealed record DamageTrace(long damage, string? decisive, OrderedDictionary<string, long> inputs,
                                   IReadOnlyList<ShownStep> steps, string hit_type, string own_type)
{
   private const string DAMAGE = "damage";
   private const string NO_DAMAGE = "zero";

   /// <summary>Works out a hit.</summary>
   /// <exception cref="DocumentError">The battle does not compile, or lacks something that was named.</exception>
   public static DamageTrace of(BattleProject project, HitChoice hit)
   {
      BattleInfo battle = project.compiled_or_throw();
      check(project, hit);
      int move = BattlerView.index_of(battle, "moves", hit.move, "move")!.Value;
      int weather = BattlerView.index_of(battle, "weathers", hit.weather, "weather") ?? Checks.NONE8;
      BattlerView user = new(battle, hit.attacker);
      BattlerView target = new(battle, hit.defender);
      MoveInfo used = battle.moves[move];
      CategoryInfo category = battle.categories[used.category];

      if (!category.is_damaging)
      {
         throw new DocumentError($"{hit.move}'s category {battle.names["categories"][used.category]} is not damaging");
      }

      (int offense, long offense_stage) = staged(battle, user, category.offense, hit.attacker.stage);
      (int defense, long defense_stage) = staged(battle, target, category.defense, hit.defender.stage);
      int type = new PointRunner(battle, user, target, move, weather).hit_type();
      TypeEffect effect = battle.chart.effect(type, target.types);
      OrderedDictionary<string, long> inputs = new()
      {
         ["level"] = user.level, ["move_power"] = used.power, ["offense_raw"] = user.stats[category.offense],
         ["offense_stage"] = offense_stage, ["defense_raw"] = target.stats[category.defense],
         ["defense_stage"] = defense_stage, ["crit"] = hit.is_critical ? 1 : 0, ["spread"] = hit.is_spread ? 1 : 0,
         ["same_type"] = user.types.Contains(type) ? 1 : 0, ["type_exp"] = effect.exp, ["offense_stage_id"] = offense,
         ["defense_stage_id"] = defense,
      };
      string hit_type = battle.names["types"][type];
      string own_type = battle.names["types"][used.type];

      if (effect.decisive is string kind)
      {
         return new DamageTrace(kind == NO_DAMAGE ? 0 : target.hp, kind, inputs, [], hit_type, own_type);
      }

      PointRunner points = new(battle, user, target, move, weather, hit.is_critical, type);
      (long damage, List<ShownStep> steps) = run(battle.pipelines, inputs, points, hit.roll, effect.factors);
      return new DamageTrace(damage, null, inputs, steps, hit_type, own_type);
   }

   /// <summary>The moves that do damage.</summary>
   public static List<string> moves_of(BattleInfo battle)
   {
      return battle.names["moves"].Zip(battle.moves).Where(one => battle.categories[one.Second.category].is_damaging)
         .Select(one => one.First).ToList();
   }

   /// <summary>The stages the stats of a move can have.</summary>
   public static (Bounds offense, Bounds defense) stages_of(BattleInfo battle, string move)
   {
      int at = Checks.position(battle.names["moves"], move);
      CategoryInfo? category = at < 0 ? null : battle.categories[battle.moves[at].category];
      return category?.is_damaging != true ? (default, default)
         : (range_of(battle, category.offense), range_of(battle, category.defense));
   }

   private static Bounds range_of(BattleInfo battle, int stat)
   {
      int stage = battle.stats[stat].stage;
      return stage == Checks.NONE8 ? default : battle.stages[stage].scale.range;
   }

   private static (int stage, long value) staged(BattleInfo battle, BattlerView battler, int stat, long value)
   {
      int stage = battle.stats[stat].stage;

      if (stage == Checks.NONE8)
      {
         return (stage, 0);
      }

      battler.stages[stage] = battle.stages[stage].scale.range.clamp(value);
      return (stage, battler.stages[stage]);
   }

   private static (long damage, List<ShownStep> steps) run(BoundRuleset rules, OrderedDictionary<string, long> inputs,
                                                           PointRunner points, long roll, IReadOnlyList<long> factors)
   {
      Queue<long> given = [];
      PipelineRun made = RulesetBinder.run_pipeline(rules, DAMAGE, inputs, (name, value) =>
      {
         given.Enqueue(value);
         return points.run(name, value);
      }, RulesetBinder.fixed_roll(roll), factors);
      List<PipelineStep> steps = rules.pipelines[DAMAGE].steps.ToList();
      return (made.outputs[DAMAGE], made.trace.Select(one => new ShownStep(
                 one.index, one.variable, one.kind == StepKind.Point ? given.Dequeue() : null, one.value,
                 Pipelines.text_of(steps[one.index]))).ToList());
   }

   private static void check(BattleProject project, HitChoice hit)
   {
      LevelRules.check(project, hit.attacker.level);
      LevelRules.check(project, hit.defender.level, "defender level");

      foreach (BattlerChoice one in new[] { hit.attacker, hit.defender })
      {
         Record.check_stat_input(project, "gene", [one.gene]);
         Record.check_stat_input(project, "training", [one.training]);
      }
   }
}
