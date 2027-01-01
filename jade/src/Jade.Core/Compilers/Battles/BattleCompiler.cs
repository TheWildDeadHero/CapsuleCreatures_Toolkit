using System.Diagnostics.CodeAnalysis;
using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>What a battle is compiled with.</summary>
internal sealed record BattleOptions
{
   /// <summary>Files that are open, by their full paths: what they say instead of what is on the disk.</summary>
   public IReadOnlyDictionary<string, object?>? sources { get; init; }

   /// <summary>The game's code page.</summary>
   public CodePage page { get; init; } = CodePage.DEFAULT;

   /// <summary>The platform whose limits hold.</summary>
   public string? platform { get; init; }

   /// <summary>The game's scripts manifest, whose placeholders the battle's texts can name, or null.</summary>
   public string? scripts { get; init; }
}

/// <summary>Compiles a battle: its manifest, structure, ruleset and effect sources.</summary>
internal sealed class BattleCompiler
{
   private const string SPECIES = "species";
   private const string MOVES = "moves";
   private const string ITEMS = "items";
   private const string PASSIVES = "passives";
   private const string STATUSES = "statuses";
   private const string WEATHERS = "weathers";
   private const string TYPES = "types";
   private const string CATEGORIES = "categories";
   private const string TRAITS = "traits";
   private const string FORMATS = "formats";
   private const string PRESENTERS = "presenters";
   private const string PARTIES = "parties";
   private const string MESSAGES = "messages";
   private const string PIPELINES = "pipelines";
   private const int MAX_HANDLERS = 0xFFFF;
   private const int MAX_TEXTS = LogicCompiler.CONDITION_TEXT - 1;
   private const int MAX_TAGS = 16;
   private const int MAX_CUES = 0xFF;

   /// <summary>The lists of a battle with their most entries.</summary>
   public static readonly OrderedDictionary<string, int> LIMITS = new()
   {
      [TYPES] = 32, [CATEGORIES] = 4, [STATUSES] = 63, [WEATHERS] = 255, [MOVES] = 0xFFFE, [PASSIVES] = 255,
      [ITEMS] = 0xFFFE, [TRAITS] = 32, [SPECIES] = 0xFFFE, [FORMATS] = 255, [PRESENTERS] = 254, [PARTIES] = 0xFFFE,
   };

   private readonly BattleOptions options;
   private readonly PlatformLimits limits;
   private readonly BattleSource source;
   private readonly string folder;
   private readonly JsonObject manifest;
   private readonly IReadOnlyList<string> pipelines;
   private readonly BattleInfo battle;
   private readonly string where;
   private readonly string structure_where;
   private readonly Dictionary<string, JsonArray> lists = [];
   private readonly Dictionary<string, NameIndex> indexes = [];
   private BattleTexts texts = null!;
   private IReadOnlyList<string?> message_names = [];
   private NameIndex stage_index = null!;
   private LogicSources logic = null!;
   private List<int>? type_categories;

   private BattleCompiler(string path, BattleOptions options, BattleSource source)
   {
      string full = PathText.real(path);
      this.options = options;
      this.source = source;
      folder = Path.GetDirectoryName(full)!;
      where = Path.GetFileName(full);
      manifest = source.read_battle(full);

      if (manifest.get(BattleSource.RULESET) is not string ruleset_name)
      {
         throw new ManifestError($"{where}: ruleset must name a {RulesetCompiler.SCHEMA} file");
      }

      string ruleset_path = PathText.real(Path.Combine(folder, ruleset_name));
      object? rules = source.read(ruleset_path);
      source.files.Add(ruleset_path);
      structure_where = Path.GetFileName(manifest.text(BattleSource.STRUCTURE)!);
      battle = new BattleInfo
      {
         name = where, structure_name = structure_where, ruleset_name = Path.GetFileName(ruleset_path),
         ruleset = RulesetCompiler.load(rules, Path.GetFileName(ruleset_path)),
      };
      pipelines = ((rules as JsonObject)?.child(PIPELINES) ?? []).Keys.ToList();
      limits = PlatformLimits.of(options.platform);
   }

   /// <summary>Compiles a battle. Anything wrong is a refusal.</summary>
   /// <param name="path">The path of its manifest.</param>
   /// <param name="options">What it is compiled with.</param>
   /// <param name="files">Gets the files that are read, or null.</param>
   [SuppressMessage("Design", "CA1031", Justification = "Damaged data breaks a compiler in many ways.")]
   public static BattleInfo compile(string path, BattleOptions options, List<string>? files = null)
   {
      BattleSource source = new(options.sources);

      try
      {
         return new BattleCompiler(path, options, source).compile();
      }
      catch (Exception error) when (error is InvalidCastException or KeyNotFoundException or NullReferenceException or
                                       OverflowException or ArgumentException or IndexOutOfRangeException or
                                       InvalidOperationException or FormatException)
      {
         throw new ManifestError($"{Path.GetFileName(path)}: damaged data ({error.Message})");
      }
      finally
      {
         files?.AddRange(source.files);
      }
   }

   private BattleInfo compile()
   {
      read_lists();
      compile_basics();
      compile_turns();
      compile_conditions();
      compile_field();
      compile_moves();
      name_everything();
      compile_logic();
      compile_creatures();
      check_numbers();
      compile_progress();
      compile_growth();
      compile_combinations();
      battle.calls = CallCompiler.compile(battle, manifest, limits, texts);

      if (battle.growth_rules.rules.Count > GrowthCompiler.MAX_RULES)
      {
         throw new ManifestError($"{where}: more than {GrowthCompiler.MAX_RULES} growth rules (with the lead rule)");
      }

      battle.pipelines = PipelineBinder.bind(battle, MethodRecords.fewest_creatures(battle.combine_records));
      Dictionary<string, HashSet<string>> arguments = MethodRecords.message_arguments(battle.combine_records);

      foreach ((string key, HashSet<string> more) in RecruitCompiler.message_arguments(battle.recruit))
      {
         arguments[key] = [.. arguments.GetValueOrDefault(key) ?? [], .. more];
      }

      battle.messages = BattleMessages.compile(manifest.get(MESSAGES, new JsonObject()), where, texts, arguments);
      battle.resource_formulas = ResourceChecks.formula_names(battle.resources, battle.moves);
      return battle;
   }

   private string place_of(string key) => BattleSource.STRUCTURE_KEYS.Contains(key) ? structure_where : where;

   private void read_lists()
   {
      foreach ((string key, int most) in LIMITS)
      {
         lists[key] = manifest.get(key, new JsonArray()) as JsonArray ??
            throw new ManifestError($"{place_of(key)}: {key} must be a list");

         if (lists[key].Count > most)
         {
            throw new ManifestError($"{place_of(key)}: at most {most} {key}");
         }
      }

      foreach ((string key, string what) in new[] { (TYPES, "type"), (FORMATS, "format"),
                                                   (CATEGORIES, "move category") })
      {
         if (lists[key].Count == 0)
         {
            throw new ManifestError($"{place_of(key)}: needs at least one {what}");
         }
      }

      (string key, string kind, int first)[] kinds =
      [
         (TYPES, "type", 0), (CATEGORIES, "category", 0), (STATUSES, "status", 1), (WEATHERS, "weather", 0),
         (MOVES, "move", 0), (PASSIVES, "passive", 0), (ITEMS, "item", 1), (TRAITS, "trait", 0), (FORMATS, "format", 0),
         (PRESENTERS, "presenter", 0), (PARTIES, "party", 0),
      ];

      foreach ((string key, string kind, int first) in kinds)
      {
         indexes[key] = new NameIndex(kind, lists[key], $"{place_of(key)}: {key}", first);
      }
   }

   private void compile_basics()
   {
      JsonObject terms = BattleMessages.compile_terms(manifest.get("terms", new JsonObject()),
                                                      $"{structure_where}: terms");
      message_names = BattleMessages.declared_messages(manifest.get(MESSAGES, new JsonObject()));
      texts = new BattleTexts(options.page, terms, placeholders_of(options.scripts, options.page, where));
      battle.stats = StatCompiler.compile_stats(manifest.get("stats"), battle.ruleset, battle.ruleset_name,
                                                limits.max_stats, structure_where, texts);
      battle.passive_slots = SpeciesCompiler.compile_slots(manifest.get("passive_slots"), limits.max_passive_slots,
                                                           structure_where);
      string layout_where = $"{structure_where}: monster_layout";
      object? layout = manifest.get("monster_layout");
      LayoutCompiler.require_counts(layout, layout_where);
      battle.layout = LayoutCompiler.compile(layout, layout_where, limits, battle.stats.Count, lists[STATUSES].Count);
      battle.transfer = TransferTable.compile(battle.layout,
                                              battle.stats.Select(stat => (stat.name, stat.transfer)).ToList(),
                                              structure_where);
      battle.stages = StatCompiler.compile_stages(manifest.get("stages"), battle.stats, battle.ruleset,
                                                  battle.ruleset_name, limits.max_stats, structure_where, texts);
      stage_index = new NameIndex("stage", battle.stages.Select(stage => stage.name), $"{structure_where}: stages");
      battle.categories = StatCompiler.compile_categories(lists[CATEGORIES], battle.stats, structure_where);
      battle.growth_names = ProgressCompiler.growth_names(manifest.get("growth", new JsonObject()), structure_where);
   }

   /// <summary>The placeholders of a game's scripts manifest, for the battle's texts.</summary>
   /// <param name="scripts">The manifest, or null.</param>
   /// <param name="page">The game's code page.</param>
   /// <param name="where">The battle, for messages.</param>
   /// <returns>Them, or null when there are none.</returns>
   /// <exception cref="ManifestError">One breaks a rule, or is a placeholder of battles too.</exception>
   public static IReadOnlyDictionary<string, int>? placeholders_of(string? scripts, CodePage page, string where)
   {
      if (scripts is null)
      {
         return null;
      }

      string name = Path.GetFileName(scripts);
      IReadOnlyDictionary<string, int>? found;

      try
      {
         found = FieldTexts.codes_of(scripts, page);
      }
      catch (ScriptError error)
      {
         throw new ManifestError($"{where}: scripts {name}: {error.Message}");
      }

      List<string> clash = (found?.Keys ?? []).Where(TextCodes.BATTLE_PLACEHOLDERS.ContainsKey)
                                              .Order(PythonText.order).ToList();
      return clash.Count == 0 ? found : throw new ManifestError(
         $"{where}: the field placeholder(s) {string.Join(", ", clash)} of {name} are also battle placeholders; " +
         "rename them");
   }

   private void compile_turns()
   {
      battle.rules = RulesCompiler.compile(manifest.get("rules", new JsonObject()), lists[CATEGORIES],
                                           battle.categories,
                                           indexes[CATEGORIES], indexes[MOVES], structure_where);
      battle.turn = TurnCompiler.compile_turn(manifest.get("turn"), structure_where);
      battle.resources = new ResourceCompiler(battle.ruleset, battle.ruleset_name).compile(
         manifest.get("resources"), battle.stats, battle.layout, battle.turn, limits, structure_where, texts);
      battle.types = ChartCompiler.compile_types(lists[TYPES], where, texts);
      battle.chart = ChartCompiler.compile(manifest.get("chart"), indexes[TYPES], structure_where, message_names);
   }

   private void compile_conditions()
   {
      battle.move_flags = ConditionCompiler.compile_move_flags(manifest, structure_where);
      battle.statuses = ConditionCompiler.compile_statuses(lists[STATUSES], indexes[TYPES], structure_where, texts,
                                                           battle.move_flags);
      battle.weathers = ConditionCompiler.compile_weathers(lists[WEATHERS], indexes[TYPES], structure_where, texts);
      VolatileCompiler compiler = new(structure_where, texts, battle.move_flags, message_names);
      battle.volatiles = compiler.compile(manifest.get("volatiles", new JsonArray()));
      battle.side_conditions = compiler.compile_sides(manifest.get("side_conditions", new JsonArray()));
      battle.field_conditions = compiler.compile_fields(manifest.get("field_conditions", new JsonArray()));
   }

   private void compile_field()
   {
      List<string> tags = LogicCompiler.names_list(manifest, "tags", MAX_TAGS, structure_where);

      if (manifest.get("weather_suppress_tag") is object tag)
      {
         int number = position(tags, tag);
         battle.weather_suppress_tags = number >= 0
            ? 1 << number
            : throw new ManifestError($"{structure_where}: weather_suppress_tag: one of the structure's tags " +
                                      $"({listed(tags)}), got {quote(tag)}");
      }

      battle.delayed_hits = DelayedHits.compile(manifest.get("delayed_hits"), structure_where, message_names);
      battle.field_effects = FieldCompiler.compile_effects(manifest.get(FieldCompiler.EFFECTS), structure_where);
      battle.step_effects = FieldCompiler.compile_steps(manifest.get(FieldCompiler.STEPS), message_names,
                                                        structure_where);
      battle.combine_records = MethodRecords.read(manifest.get(CombineCompiler.KEY), limits.max_combine_inputs,
                                                  structure_where);
      battle.ai = AiProfiles.compile(manifest.get("ai_profiles"), where, pipelines, indexes[ITEMS].names);
      logic = LogicSources.load(manifest.get("effects"), folder, where, source);
   }

   private void compile_moves()
   {
      int crit = StatCompiler.stage_of_kind(battle.stages, "crit");
      type_categories = StatCompiler.compile_category_by_type(manifest.get(StatCompiler.CATEGORY_BY_TYPE_KEY),
                                                              lists[TYPES], lists[CATEGORIES], battle.categories,
                                                              structure_where);
      battle.hit_categories = StatCompiler.compile_hit_category_by_type(
         manifest.get(StatCompiler.HIT_CATEGORY_KEY), lists[TYPES], lists[CATEGORIES], battle.categories,
         type_categories, structure_where);
      MoveScope scope = new()
      {
         types = indexes[TYPES], category_names = indexes[CATEGORIES], categories = battle.categories,
         flags = battle.move_flags, crit_max = crit != NONE8 ? battle.stages[crit].scale.range.high : 0,
         resources = battle.resources, type_categories = type_categories,
      };
      battle.moves = MoveCompiler.compile(lists[MOVES], scope,
                                          new ResourceCompiler(battle.ruleset, battle.ruleset_name),
                                          logic.logic, where, texts);
      battle.species_fields = SpeciesCompiler.compile_fields(manifest.get("species_fields"), structure_where);
      List<ContextValue> contexts = GrowthCompiler.compile_contexts(
         (manifest.get("transformation") as JsonObject)?.get("context_values"),
         $"{structure_where}: transformation.context_values");
      IReadOnlyList<string> periods = contexts.Find(context => context.source != 0)?.values ?? [];
      battle.context = BattleContext.compile(manifest.get(BattleContext.KEY), periods, structure_where);
   }

   private void name_everything()
   {
      BattleNames names = new() { messages = message_names };

      foreach ((string key, List<string> own) in battle.context)
      {
         names[key] = own;
      }

      foreach ((string key, JsonArray entries) in lists)
      {
         names[key] = entries.Select(entry => (string)((JsonObject)entry!)["name"]!).ToList();
      }

      names["stats"] = battle.stats.Select(stat => stat.name).ToList();
      names["volatiles"] = battle.volatiles.Select(one => one.source_name).ToList();
      names["side_conditions"] = battle.side_conditions.Select(one => one.source_name).ToList();
      names["field_conditions"] = battle.field_conditions.Select(one => one.source_name).ToList();
      names["move_flags"] = battle.move_flags;
      names["tags"] = LogicCompiler.names_list(manifest, "tags", MAX_TAGS, structure_where);
      names["resources"] = battle.resources.Select(pool => pool.name).ToList();
      names["species_fields"] = battle.species_fields.Select(field => field.name).ToList();
      names["delayed_hits"] = battle.delayed_hits.Select(hit => hit.name).ToList();
      names["ai_profiles"] = battle.ai.names;
      names["forms"] = GrowthCompiler.form_names(lists[SPECIES]);
      names["field_effects"] = battle.field_effects.Select(one => one.name).ToList();
      names["step_effects"] = battle.step_effects.Select(one => one.name).ToList();
      names["combine_methods"] = battle.combine_records.Select(method => method.name).ToList();

      foreach (bool items in new[] { false, true })
      {
         names.set_slots(items ? "combine_items" : "combine_slots",
                         MethodRecords.slot_roles(battle.combine_records, items).Concat(
                            MethodRecords.qualified_roles(battle.combine_records, items)));
      }

      battle.names = names;
   }

   private void compile_logic()
   {
      PointHandlers points = new(battle.ruleset.points, battle.names.point_catalog(stage_index.names), logic.points);
      battle.points = points;
      battle.passives = points.compile_holders(lists[PASSIVES], PASSIVES, where, texts);
      battle.items = points.compile_holders(lists[ITEMS], ITEMS, where, texts);
      points.compile_conditions(lists[STATUSES], STATUSES, battle.statuses, structure_where);
      points.compile_conditions(lists[WEATHERS], WEATHERS, battle.weathers, structure_where);
      points.compile_sources(MOVES, battle.moves, where);
      points.compile_sources("volatiles", battle.volatiles, structure_where);
      points.compile_sources("side_conditions", battle.side_conditions, structure_where);

      if (points.handlers.Count > MAX_HANDLERS)
      {
         throw new ManifestError($"{where}: more than {MAX_HANDLERS} handlers");
      }

      (List<string> names, List<List<int>> codes) = LogicCompiler.texts_of(manifest, where, texts);
      Dictionary<(string, string), JsonObject> own = own_texts(names, codes);
      battle.texts = codes;

      if (codes.Count > MAX_TEXTS)
      {
         throw new ManifestError($"{where}: more than {MAX_TEXTS} owner texts (with the condition records' own)");
      }

      List<string> cues = LogicCompiler.names_list(manifest, "cues", MAX_CUES, where);
      battle.catalog = LogicCompiler.catalog_of(battle, stage_index.names, names, cues, own);
      battle.bank = new LogicCompiler(battle, logic, where).compile(battle.catalog, points.handlers);
      check_delayed_phase();
      battle.inventory = InventoryCompiler.compile(manifest, item => hooks_of(battle.items[item]), limits,
                                                   structure_where, where, texts);
      InventoryCompiler.check_held(lists[PARTIES], indexes[ITEMS].names, battle.inventory.items, where);
      battle.ai.check_items(battle.inventory.items, item => hooks_of(battle.items[item - 1]).Contains("ai_score"),
                            indexes[ITEMS].names, where);
   }

   private Dictionary<(string, string), JsonObject> own_texts(List<string> names, List<List<int>> codes)
   {
      Dictionary<(string, string), JsonObject> own = [];
      IEnumerable<(string kind, ConditionInfo one)> conditions =
         battle.volatiles.Select(one => ("volatile", (ConditionInfo)one)).Concat(
            battle.side_conditions.Select(one => ("side_condition", (ConditionInfo)one))).Concat(
            battle.field_conditions.Select(one => ("field_condition", (ConditionInfo)one)));

      foreach ((string kind, ConditionInfo one) in conditions)
      {
         foreach ((string slot, ConditionText text) in one.texts.Where(text => text.Value.codes is not null))
         {
            own.TryAdd((kind, one.source_name), []);
            own[(kind, one.source_name)][slot] = (long)names.Count;
            names.Add($"{kind} {one.source_name}: {slot}");
            codes.Add(text.codes!);
         }
      }

      return own;
   }

   private HashSet<string> hooks_of(HolderInfo item)
   {
      ulong hooks = battle.bank.owners[item.owner].hooks;
      return EffectHooks.HOOKS.Where((_, i) => (hooks >> i & 1) != 0).Select(hook => hook.name).ToHashSet();
   }

   private void check_delayed_phase()
   {
      if (!battle.turn.ends_with("delayed") &&
          EffectOps.instructions(battle.bank.code).Any(one => one.op.name is "Delay" or "DelayHit"))
      {
         throw new ManifestError($"{structure_where}: turn.end_of_turn: effect logic uses `delay` or `delay_hit`, so " +
                                 $"it " +
                                 "needs a {\"run\": \"delayed\"} phase (where the pending effects land)");
      }
   }

   private void compile_creatures()
   {
      battle.traits = StatCompiler.compile_traits(lists[TRAITS], battle.stats, battle.ruleset, battle.ruleset_name,
                                                  where,
                                                  texts);
      battle.growth = ProgressCompiler.compile_growth(manifest.child("growth") ?? [], battle.ruleset,
                                                      battle.rules.level_max, structure_where);
      SpeciesScope scope = new(indexes[TYPES], indexes[PASSIVES], indexes[MOVES], battle.growth_names,
                               battle.names["stats"], battle.passive_slots, battle.species_fields);
      battle.species = SpeciesCompiler.compile(lists[SPECIES], scope, battle.rules.level_max,
                                               battle.chart.types_per_species, where, texts);
      battle.unowned_items = UnownedItems.read(manifest, where, structure_where);
      battle.unowned_items?.check_items(battle.inventory.items, indexes[ITEMS].names, where);
      battle.formats = TurnCompiler.compile_formats(lists[FORMATS], structure_where, texts, battle.layout.party_size);
      battle.presenters = new PresenterCompiler(folder, options.page, source.files, texts).compile(lists[PRESENTERS],
                                                                                                        where);
      battle.parties = PartyCompiler.compile(lists[PARTIES], new PartyScope
      {
         species = battle.species, moves = indexes[MOVES], items = indexes[ITEMS], traits = indexes[TRAITS],
         presenters = indexes[PRESENTERS], rules = battle.rules, layout = battle.layout, slots = battle.passive_slots,
         profiles = battle.ai,
      }, where, texts);
   }

   private void check_numbers()
   {
      LayoutCompiler.check_fits(battle.layout,
      [
         (MOVES, battle.moves.Count), ("held_item", battle.items.Count), ("trait", battle.traits.Count - 1),
         ("level", battle.rules.level_max), ("passive_selector", battle.passive_slots.Count - 1),
         ("experience", battle.growth.Select(curve => curve.Max()).DefaultIfEmpty(0).Max()),
      ], $"{structure_where}: monster_layout");
      RulesCompiler.check_ranges(battle.ruleset, battle.ruleset_name, battle.rules, battle.species, battle.parties,
                                 battle.layout, battle.stats, battle.traits);
      ResourceChecks checks = new(battle.resources, battle.moves, battle.ruleset, battle.ruleset_name, battle.layout,
                                  battle.rules, battle.stats);
      checks.check_formulas();
      checks.check_kept(structure_where);
      checks.check_costs(lists[MOVES], where);
   }

   private void compile_progress()
   {
      battle.learn = ProgressCompiler.compile_learn(manifest.get("learn"), structure_where);
      battle.experience = ProgressCompiler.compile_experience(manifest.get("exp_policy"), battle.layout,
                                                              structure_where);
      battle.generation = GenerationCompiler.compile(
         manifest.get("generation"), battle.layout, battle.ruleset, battle.rules, battle.traits.Count, structure_where,
         battle.resources.Select(pool => pool.persist_name).OfType<string>(), battle.species_fields);
      battle.recruit = RecruitCompiler.compile(manifest.get(RecruitCompiler.KEY), indexes[STATUSES].names,
                                               battle.species_fields, battle.layout, battle.items.Count + 1,
                                                  message_names, pipelines, structure_where);
      battle.storage = StorageCompiler.compile(manifest.get("storage"), battle.layout, limits, structure_where, texts);
   }

   private void compile_growth()
   {
      battle.growth_rules = new GrowthCompiler(battle, manifest, indexes[TYPES], indexes[PASSIVES]).compile();
      object? lead = manifest.get(FieldCompiler.LEAD);
      int lead_rule = FieldCompiler.compile_lead(lead, battle.growth_rules, structure_where);
      int hook_rule = FieldCompiler.compile_hook_lead(lead, battle.growth_rules, structure_where);
      (List<FieldAction> actions, List<GameReference> references) = FieldCompiler.compile_actions(
         manifest.get(FieldCompiler.ACTIONS), battle.growth_rules, battle.names, structure_where,
         [
            .. MethodRecords.expression_texts(manifest.get(CombineCompiler.KEY)),
            .. NurseryCompiler.expression_texts(manifest), .. CallCompiler.expression_texts(manifest),
         ]);
      battle.references = references;
      battle.field = new FieldInfo
      {
         lead_rule = lead_rule, hook_lead_rule = hook_rule, effects = battle.field_effects, steps = battle.step_effects,
         actions = actions, references = references,
      };
   }

   private void compile_combinations()
   {
      NurseryCompiler nursery = new(battle, manifest);
      battle.combine = CombineCompiler.compile(battle, battle.combine_records, lists[SPECIES], texts);
      battle.combine.eggs = nursery.compile_eggs(texts);
      nursery.check_egg_key(battle.combine.eggs);

      if (battle.combine.eggs is EggInfo eggs)
      {
         battle.transfer.mark_egg_role(eggs.role_name);
      }

      battle.combine.transfer_flags = nursery.transfer_flags();
      battle.combine.nurseries = nursery.compile(limits);
      battle.combine.has_named_nurseries = manifest.ContainsKey(NurseryCompiler.NURSERIES);
      nursery.check_methods();
   }
}
