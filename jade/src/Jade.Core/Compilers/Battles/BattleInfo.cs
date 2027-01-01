using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;

namespace Jade.Core.Compilers.Battles;

/// <summary>A compiled battle. The compiler fills it in step by step; each step reads what is there.</summary>
internal sealed class BattleInfo
{
   /// <summary>The name of the battle's file.</summary>
   public required string name { get; init; }

   /// <summary>The name of its structure's file.</summary>
   public required string structure_name { get; init; }

   /// <summary>The name of its ruleset's file.</summary>
   public required string ruleset_name { get; init; }

   /// <summary>The ruleset.</summary>
   public required Ruleset ruleset { get; init; }

   /// <summary>The names of its lists.</summary>
   public BattleNames names { get; set; } = null!;

   /// <summary>The stats.</summary>
   public List<StatInfo> stats { get; set; } = null!;

   /// <summary>The places for passives.</summary>
   public List<PassiveSlot> passive_slots { get; set; } = null!;

   /// <summary>The layout of a record.</summary>
   public RecordLayout layout { get; set; } = null!;

   /// <summary>What a record needs to be traded.</summary>
   public TransferTable transfer { get; set; } = null!;

   /// <summary>The stages.</summary>
   public List<StageInfo> stages { get; set; } = null!;

   /// <summary>The categories of moves.</summary>
   public List<CategoryInfo> categories { get; set; } = null!;

   /// <summary>The rules.</summary>
   public RulesInfo rules { get; set; } = null!;

   /// <summary>The course of a turn.</summary>
   public TurnInfo turn { get; set; } = null!;

   /// <summary>The resources.</summary>
   public List<ResourceInfo> resources { get; set; } = null!;

   /// <summary>The types.</summary>
   public List<TypeInfo> types { get; set; } = null!;

   /// <summary>The type chart.</summary>
   public ChartInfo chart { get; set; } = null!;

   /// <summary>The names of the moves' flags.</summary>
   public List<string> move_flags { get; set; } = null!;

   /// <summary>The statuses, without the empty first one.</summary>
   public List<StatusInfo> statuses { get; set; } = null!;

   /// <summary>The weathers.</summary>
   public List<WeatherInfo> weathers { get; set; } = null!;

   /// <summary>The conditions of a creature in battle.</summary>
   public List<VolatileInfo> volatiles { get; set; } = null!;

   /// <summary>The conditions of a side.</summary>
   public List<SideConditionInfo> side_conditions { get; set; } = null!;

   /// <summary>The conditions of the field.</summary>
   public List<FieldConditionInfo> field_conditions { get; set; } = null!;

   /// <summary>The tags that keep the weather away, a bit each.</summary>
   public int weather_suppress_tags { get; set; }

   /// <summary>The hits that come later.</summary>
   public List<DelayedHit> delayed_hits { get; set; } = null!;

   /// <summary>The lasting effects of the field.</summary>
   public List<FieldEffect> field_effects { get; set; } = null!;

   /// <summary>The step effects.</summary>
   public List<StepEffect> step_effects { get; set; } = null!;

   /// <summary>The combination methods as they are written.</summary>
   public List<MethodRecord> combine_records { get; set; } = null!;

   /// <summary>The AI profiles.</summary>
   public AiProfiles ai { get; set; } = null!;

   /// <summary>The category each type's hits have, or null.</summary>
   public List<int>? hit_categories { get; set; }

   /// <summary>The moves.</summary>
   public List<MoveInfo> moves { get; set; } = null!;

   /// <summary>The species fields.</summary>
   public List<SpeciesField> species_fields { get; set; } = null!;

   /// <summary>What a battle can be about.</summary>
   public OrderedDictionary<string, List<string>> context { get; set; } = null!;

   /// <summary>The passives.</summary>
   public List<HolderInfo> passives { get; set; } = null!;

   /// <summary>The items, without the empty first one.</summary>
   public List<HolderInfo> items { get; set; } = null!;

   /// <summary>The point handlers.</summary>
   public PointHandlers points { get; set; } = null!;

   /// <summary>The texts for logic.</summary>
   public List<List<int>> texts { get; set; } = null!;

   /// <summary>The names logic can use.</summary>
   public EffectCatalog catalog { get; set; } = null!;

   /// <summary>The compiled logic.</summary>
   public EffectBank bank { get; set; } = null!;

   /// <summary>The pockets, items and shops.</summary>
   public InventoryInfo inventory { get; set; } = null!;

   /// <summary>The traits.</summary>
   public List<TraitInfo> traits { get; set; } = null!;

   /// <summary>The names of the growth curves.</summary>
   public List<string> growth_names { get; set; } = null!;

   /// <summary>The growth curves.</summary>
   public List<List<long>> growth { get; set; } = null!;

   /// <summary>The species.</summary>
   public List<SpeciesInfo> species { get; set; } = null!;

   /// <summary>The names of the species, by number. The lists of names keep the order of the file.</summary>
   public IReadOnlyList<string> species_names => species.Select(one => one.name).ToList();

   /// <summary>The items of creatures without an owner, or null.</summary>
   public UnownedItems? unowned_items { get; set; }

   /// <summary>The formats.</summary>
   public List<FormatInfo> formats { get; set; } = null!;

   /// <summary>The presenters.</summary>
   public List<PresenterInfo> presenters { get; set; } = null!;

   /// <summary>The parties.</summary>
   public List<PartyInfo> parties { get; set; } = null!;

   /// <summary>How moves are learned.</summary>
   public LearnInfo learn { get; set; } = null!;

   /// <summary>How experience is shared.</summary>
   public ExperienceInfo experience { get; set; } = null!;

   /// <summary>How a new record is filled in.</summary>
   public List<GenerationEntry> generation { get; set; } = null!;

   /// <summary>How creatures are recruited, or null.</summary>
   public RecruitInfo? recruit { get; set; }

   /// <summary>The boxes.</summary>
   public StorageInfo storage { get; set; } = null!;

   /// <summary>How creatures change and train.</summary>
   public GrowthInfo growth_rules { get; set; } = null!;

   /// <summary>The flags and variables expressions read, by number.</summary>
   public IReadOnlyList<GameReference> references { get; set; } = [];

   /// <summary>What the structure says about the field.</summary>
   public FieldInfo field { get; set; } = null!;

   /// <summary>The combination methods.</summary>
   public CombineInfo combine { get; set; } = null!;

   /// <summary>The calls, or null.</summary>
   public CallInfo? calls { get; set; }

   /// <summary>The ruleset with its pipelines bound to this battle.</summary>
   public BoundRuleset pipelines { get; set; } = null!;

   /// <summary>The messages.</summary>
   public List<List<int>?> messages { get; set; } = null!;

   /// <summary>The names of the formulas of the resources, by number.</summary>
   public List<string> resource_formulas { get; set; } = null!;

   /// <summary>Whether a point has a handler.</summary>
   public bool has_handler(string point)
   {
      return ruleset.points.TryGetValue(point, out RulePoint? found) &&
         points.handlers.Any(one => one.hook == PointHandlers.POINT_BASE + found.id);
   }
}
