using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Previews;

/// <summary>What a preview's battler is, beside its species and level.</summary>
internal sealed record BattlerChoice
{
   public required string species { get; init; }
   public required long level { get; init; }
   public string? trait { get; init; }
   public string? passive { get; init; }
   public string? status { get; init; }
   public string? item { get; init; }
   public long gene { get; init; }
   public long training { get; init; }
   public long hp_percent { get; init; } = Checks.PERCENT;

   /// <summary>The stage of the stat the move uses.</summary>
   public long stage { get; init; }

   public IReadOnlyList<string> volatiles { get; init; } = [];
   public IReadOnlyList<string> side_conditions { get; init; } = [];

   /// <summary>How many battlers its side has.</summary>
   public int active { get; init; } = 1;
}

/// <summary>A battler as rule points read it.</summary>
internal sealed class BattlerView
{
   private const string NAMES_OF_PASSIVES = "passives";

   /// <summary>Makes a battler.</summary>
   /// <param name="battle">The compiled battle.</param>
   /// <param name="choice">What it is.</param>
   public BattlerView(BattleInfo battle, BattlerChoice choice)
   {
      SpeciesInfo own = battle.species.FirstOrDefault(one => one.name == choice.species) ??
                        throw new DocumentError($"no species {JsonText.repr(choice.species)}");
      index_of(battle, "traits", choice.trait, "trait");
      List<long> each = battle.stats.Select(_ => choice.gene).ToList();
      stats = GrowthValues.stats_of(battle, choice.species, choice.level, each,
                                    battle.stats.Select(_ => choice.training).ToList(), choice.trait);
      level = choice.level;
      max_hp = stats[battle.stats.FindIndex(stat => stat.pool)];
      hp = max_hp * choice.hp_percent / Checks.PERCENT;
      stages = new long[battle.stages.Count];
      types = own.types.Where(type => type != Checks.NONE8).ToList();
      passive = index_of(battle, NAMES_OF_PASSIVES, choice.passive, "passive") ?? first_passive(battle, own);
      status = index_of(battle, "statuses", choice.status, "status");
      item = index_of(battle, "items", choice.item, "item");
      genes = each;
      volatiles = bits(battle, "volatiles", choice.volatiles, "volatile");
      side_conditions = bits(battle, "side_conditions", choice.side_conditions, "side condition");
      active = choice.active is >= 1 and <= TurnCompiler.MAX_POSITIONS ? choice.active : throw new DocumentError(
         $"battlers on a side: 1 to {TurnCompiler.MAX_POSITIONS}, got {choice.active}");
   }

   public List<long> stats { get; }
   public long level { get; }
   public long max_hp { get; }
   public long hp { get; }
   public long[] stages { get; }
   public List<int> types { get; }
   public int passive { get; }
   public int? status { get; }
   public int? item { get; }
   public List<long> genes { get; }
   public uint volatiles { get; }
   public uint side_conditions { get; }
   public int active { get; }

   /// <summary>The number of a name in one of the battle's lists.</summary>
   /// <exception cref="DocumentError">It has none.</exception>
   public static int? index_of(BattleInfo battle, string list, string? name, string what)
   {
      if (name is null)
      {
         return null;
      }

      int found = Checks.position(battle.names[list], name);
      return found >= 0 ? found : throw new DocumentError($"no {what} {JsonText.repr(name)}");
   }

   private static uint bits(BattleInfo battle, string list, IReadOnlyList<string> names, string what)
   {
      return names.Aggregate(0u, (all, name) => all | (1u << index_of(battle, list, name, what)!.Value));
   }

   // A creature's first own passive, or the first one it could have been drawn with.
   private static int first_passive(BattleInfo battle, SpeciesInfo species)
   {
      if (species.passives.FirstOrDefault(Checks.NONE8) is int own && own != Checks.NONE8)
      {
         return own;
      }

      return battle.passive_slots.Zip(species.passives).Where(one => one.First.rolled && one.Second != Checks.NONE8)
                   .Select(one => one.Second).FirstOrDefault(Checks.NONE8);
   }
}

/// <summary>Runs the rule points of a battle as the engine does.</summary>
/// <param name="battle">The compiled battle.</param>
/// <param name="user">The user, or null.</param>
/// <param name="target">The target, or null.</param>
/// <param name="move">The move's number, or null.</param>
/// <param name="weather">The weather's number, or none.</param>
/// <param name="is_critical">Whether it is a critical hit.</param>
/// <param name="move_type">The type of the hit, or null for the move's own.</param>
internal sealed class PointRunner(BattleInfo battle, BattlerView? user, BattlerView? target, int? move = null,
                                  int weather = Checks.NONE8, bool is_critical = false, int? move_type = null)
{
   private readonly MoveInfo? used = move is int index ? battle.moves[index] : null;

   private int type => move_type ?? used!.type;

   private int category => category_of(battle, move!.Value, type);

   /// <summary>The category of a hit of a type.</summary>
   public static int category_of(BattleInfo battle, int move, int type)
   {
      MoveInfo one = battle.moves[move];
      return battle.hit_categories is not { } table || type == one.type || type < 0 || type >= table.Count ||
             !battle.categories[one.category].is_damaging ? one.category : table[type];
   }

   /// <summary>The type of the move's hits: a point can change it.</summary>
   public int hit_type()
   {
      int own = used!.type;
      return battle.pipelines.points.ContainsKey(PipelineContracts.MOVE_TYPE_POINT) &&
             run(PipelineContracts.MOVE_TYPE_POINT, own) is long made && made >= 0 && made < battle.types.Count
         ? (int)made : own;
   }

   /// <summary>What a point makes of a value; null when nothing handles it.</summary>
   public long? run(string name, long value)
   {
      RulePoint point = battle.pipelines.points[name];
      Bounds range = PipelineContracts.POINT_VALUE_RANGE;
      long? made = null;

      foreach (string source in point.sources)
      {
         foreach ((LogicOwner owner, BattlerView? holder, BattlerView? other) in owners(source))
         {
            foreach (HandlerRef handler in battle.points.handlers.Skip(owner.first_handler).Take(owner.handler_count)
                        .Where(one => one.hook == PointHandlers.POINT_BASE + point.id))
            {
               made = battle.points.entries[handler.first].function.run(
                  range.clamp(made ?? value),
                  (asks, index, subject, argument) => read(asks, index, subject, argument, holder, other));
            }
         }
      }

      return made;
   }

   private IEnumerable<(LogicOwner owner, BattlerView? holder, BattlerView? other)> owners(string source)
   {
      if (source == "move")
      {
         return user is not null && used is not null ? [(used, user, target)] : [];
      }

      if (source == "weather")
      {
         return weather < battle.weathers.Count ? [(battle.weathers[weather], user, target)] : [];
      }

      string[] parts = source.Split('.');
      (BattlerView? holder, BattlerView? other) = parts[0] == "user" ? (user, target) : (target, user);

      if (holder is null)
      {
         return [];
      }

      IEnumerable<LogicOwner> found = parts[1] switch
      {
         "volatile" => set_in(holder.volatiles, battle.volatiles),
         "side" => set_in(holder.side_conditions, battle.side_conditions),
         "passive" => holder.passive < battle.passives.Count ? [battle.passives[holder.passive]] : [],
         "item" => holder.item is int item ? [battle.items[item]] : [],
         _ => holder.status is int status ? [battle.statuses[status]] : [],
      };
      return found.Select(one => (one, (BattlerView?)holder, other));
   }

   private static IEnumerable<LogicOwner> set_in(uint bits, IReadOnlyList<LogicOwner> owners)
   {
      return owners.Where((_, i) => ((bits >> i) & 1) != 0);
   }

   private long read(bool asks, int index, int subject, int argument, BattlerView? holder, BattlerView? other)
   {
      if (asks)
      {
         return has(EffectRefs.HAS_KINDS[index], battler(EffectRefs.HAS_KINDS[index] == "side_cond"), argument) ? 1 : 0;
      }

      string name = EffectRefs.REFS[index];
      return of_move(name, argument) ?? of_battler(name, battler(name == "side_active"), argument);

      BattlerView? battler(bool of_side)
      {
         if ((subject & EffectSubjects.SIDE) != 0 && !of_side)
         {
            return null;
         }

         return (subject & EffectSubjects.BASE_MASK) switch
         {
            EffectSubjects.HOLDER => holder, EffectSubjects.OTHER => other, EffectSubjects.USER => user,
            EffectSubjects.TARGET => target, _ => null,
         };
      }
   }

   private bool has(string what, BattlerView? battler, int argument)
   {
      return what switch
      {
         "move_flag" => used is not null && ((used.flags >> argument) & 1) == 1,
         "status" => battler?.status == argument,
         "volatile" => (((battler?.volatiles ?? 0) >> argument) & 1) == 1,
         "type" => battler?.types.Contains(argument) == true,
         "side_cond" => (((battler?.side_conditions ?? 0) >> argument) & 1) == 1,
         _ => false,
      };
   }

   private long? of_move(string name, int argument)
   {
      return name switch
      {
         "move_base" => used is not null && argument < battle.resources.Count &&
                        battle.resources[argument] is { of_moves: true } resource ? used.bases[resource.slot] : 0,
         "move_cost" => used?.cost.Where(one => one.resource == argument).Select(one => (long)one.amount)
                             .FirstOrDefault() ?? 0,
         "move_type" => used is null ? Checks.NONE8 : type,
         "move_category" => used is null ? Checks.NONE8 : category,
         "move_power" => used?.power ?? 0,
         "move_accuracy" => used?.accuracy ?? 0,
         "move_priority" => used?.priority ?? 0,
         "weather_id" => weather,
         "weather_turns" => 0,
         "turn" => 1,
         "crit" => is_critical ? 1 : 0,
         "move" => move ?? Checks.NONE16,
         _ => null,
      };
   }

   private static long of_battler(string name, BattlerView? battler, int argument)
   {
      if (battler is null || name == "battler")
      {
         return name switch
         {
            "status" or "passive" or "type" or "battler" => Checks.NONE8,
            "item" or "species" or "last_move" => Checks.NONE16,
            _ => 0,
         };
      }

      return name switch
      {
         "status" => battler.status ?? Checks.NONE8,
         "item" => battler.item ?? Checks.NONE16,
         "stat" => battler.stats.ElementAtOrDefault(argument),
         "stage" => battler.stages.ElementAtOrDefault(argument),
         "gene" => battler.genes.ElementAtOrDefault(argument),
         "type" => argument < battler.types.Count ? battler.types[argument] : Checks.NONE8,
         "alive" => battler.hp > 0 ? 1 : 0,
         "hp" => battler.hp,
         "max_hp" => battler.max_hp,
         "level" => battler.level,
         "passive" => battler.passive,
         "side_active" => battler.active,
         _ => 0,
      };
   }
}
