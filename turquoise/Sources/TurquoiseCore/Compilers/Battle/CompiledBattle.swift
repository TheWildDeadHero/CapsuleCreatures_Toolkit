/// A battle manifest with its structure and ruleset, checked and compiled as the engine's tools/battle_compiler.py
/// does it: the same checks in the same order with the same words, and the values the editor shows.
public struct CompiledBattle
{
   static let RULESET_KEY = "ruleset"

   /// Most entries of each list, in the order they are checked.
   private static let LIMITS = [
      ("types", 32), ("categories", BattleStats.MAX_CATEGORIES), ("statuses", BattleConditions.MAX_STATUSES),
      ("weathers", BattleChecks.NONE8), ("moves", BattleChecks.NONE16 - 1), ("passives", BattleChecks.NONE8),
      ("items", BattleChecks.NONE16 - 1), ("traits", 32), ("species", BattleChecks.NONE16 - 1),
      ("formats", BattleChecks.NONE8), ("presenters", 254), ("parties", BattleChecks.NONE16 - 1),
   ]

   /// The most entries of a list, or 0 for one without a limit here.
   static func limit(_ key: String) -> Int { LIMITS.first { $0.0 == key }?.1 ?? 0 }

   /// Most texts; higher numbers are the conditions' own.
   private static let MAX_TEXT_IDS = BattleConditions.CONDITION_TEXT - 1

   /// What the compiler reads besides the manifest.
   public struct Inputs
   {
      public var sources = ManifestSources()
      public var page: CodePage

      /// The console the game is built for.
      public var platform = BattlePlatform.DEFAULT_PLATFORM

      /// The placeholders of the game's own texts, by name.
      public var field: () throws -> [String: Int]? = { nil }

      /// What an error calls the scripts manifest they come from.
      public var scripts_name = ""

      public init(page: CodePage) { self.page = page }
   }

   /// The manifest and its structure as one object.
   public let battle: JsonObject

   public let ruleset: Ruleset

   /// What errors call the manifests.
   public let name: String
   public let structure_name: String
   public let ruleset_name: String

   public let platform: BattlePlatform
   public let terms: JsonObject
   public let stats: [BattleStats.Stat]
   public let passive_slots: [SpeciesFields.PassiveSlot]
   public let layout: RecordLayout
   public let stages: [BattleStats.Stage]
   public let categories: [BattleStats.Category]
   public let hit_categories: [Int]?
   public let growth_names: [String]
   public let rules: BattleRules
   public let turn: BattleTurn.Turn
   public let resources: [BattleResources.Resource]
   public let types: [TypeChart.ElementType]
   public let chart: TypeChart
   public let statuses: [BattleConditions.Status]
   public let weathers: [BattleConditions.Weather]
   public let volatiles: [BattleConditions.Volatile]
   public let side_conditions: [BattleConditions.Condition]
   public let field_conditions: [BattleConditions.Condition]

   /// The tags whose holders keep the weather from doing anything, one bit each.
   public let weather_suppress_tags: Int

   public let delayed_hits: [BattleDelayedHits.Hit]
   public let field_effects: [FieldRules.FieldEffect]
   public let step_effects: [FieldRules.StepEffect]
   public let ai: BattleAi.Profiles
   public let moves: [BattleMoves.Move]
   public let species_fields: [SpeciesFields.Field]
   public let battle_context: BattleContext
   public let names: BattleNamesTable

   /// The handlers of the points, and those of each owner.
   public let handlers: PointHandlers
   public let spans: [OwnerKey: PointHandlers.Span]

   /// Each passive and item: its name's codes and whether it is announced.
   public let passives: [Holder]
   public let items: [Holder]

   /// The battle's own texts with those of its conditions, at their numbers.
   public let texts: [(name: String, codes: [Int])]

   /// The names the effect code may use, and the code.
   public let effect_catalog: EffectCatalog
   public let logic: BattleLogic

   public let inventory: BattleInventory
   public let traits: [BattleStats.Trait]
   public let growth: [[Int]]
   public let species: [BattleSpecies.Species]
   public let unowned_items: UnownedItems?
   public let formats: [BattleTurn.Format]
   public let presenters: [BattlePresenters.Presenter]
   public let parties: [BattleParties.Party]
   public let resource_formulas: [String]
   public let learn: BattleProgression.Learn
   public let exp_policy: BattleProgression.ExperiencePolicy
   public let generation: [BattleProgression.GenerationEntry]
   public let recruit: BattleRecruit?
   public let storage: BattleStorage?

   /// What changes a creature: transformations, forms and training.
   public let transform: BattleGrowth

   /// The rules that choose the leading member, and the one the encounter hooks run for.
   public let lead_rule: Int
   public let hook_lead_rule: Int
   public let field_actions: FieldActions
   public let combine: BattleCombine

   /// What a build does with an egg sent to it.
   public let transfer_flags: Int
   public let calls: BattleCalls?
   public let pipelines: BoundRuleset
   public let messages: [[Int]?]

   /// A passive or an item as an owner of code.
   public struct Holder
   {
      public let source: String
      public let name: [Int]
      public let announce: Bool
   }

   private static func lists(_ battle: JsonObject, _ where_: String,
                             _ structure_where: String) throws -> [String: [Json]]
   {
      var found: [String: [Json]] = [:]

      for (key, most) in LIMITS
      {
         let place = BattleManifest.STRUCTURE_KEYS.contains(key) ? structure_where : where_

         guard let given = battle.get(key, missing: []).array else
         {
            throw ManifestError("\(place): \(key) must be a list")
         }

         guard given.count <= most else
         {
            throw ManifestError("\(place): at most \(most) \(key)")
         }

         found[key] = given.items
      }

      let needed = [("types", "type", where_), ("formats", "format", structure_where),
                    ("categories", "move category", structure_where)]

      for (key, word, place) in needed where found[key]!.isEmpty
      {
         throw ManifestError("\(place): needs at least one \(word)")
      }

      return found
   }

   /// Reads a battle manifest, its structure and its ruleset.
   static func load(_ path: String, _ sources: ManifestSources) throws -> (JsonObject, Json, ruleset_path: String)
   {
      let battle = try BattleManifest.read(path, sources)

      guard let name = battle.text(RULESET_KEY) else
      {
         throw ManifestError("\(Files.name(of: path)): ruleset must name a \(RulesetLanguage.SCHEMA) file")
      }

      let ruleset_path = Files.full_path(Files.join(Files.folder(of: path), name))
      return (battle, try BattleManifest.load(ruleset_path, sources), ruleset_path)
   }

   /// The game's own placeholders, which must differ from the battles'.
   private static func field_placeholders(_ inputs: Inputs, _ where_: String) throws -> [String: Int]
   {
      guard let field = try inputs.field() else
      {
         return [:]
      }

      let clash = Set(field.keys).intersection(TextFormat.PLACEHOLDERS.keys).sorted()

      guard clash.isEmpty else
      {
         throw ManifestError("\(where_): the field placeholder(s) \(BattleChecks.listed(clash)) of " +
                             "\(inputs.scripts_name) are also battle placeholders; rename them")
      }

      return field
   }

   private static func holders(_ entries: [Json], _ key: String, _ keys: Set<String>, _ handlers: inout PointHandlers,
                               _ spans: inout [OwnerKey: PointHandlers.Span], _ points: [OwnerKey: [JsonObject]],
                               _ texts: BattleTexts, _ where_: String) throws -> [Holder]
   {
      let kind = PointHandlers.OWNER_KINDS[key]!

      return try entries.enumerated().map { index, value in
         let name = value.object?.text("name") ?? ""
         let place = "\(where_): \(key)[\(index)] (\(name))"
         let entry = try BattleChecks.keys(value, keys, place)
         let owner = OwnerKey(kind, name)
         spans[owner] = try handlers.add(key, name, manifest: entry, own: points[owner] ?? [], place)
         return Holder(source: name, name: try texts.text(entry["name"], "\(place).name"),
                       announce: entry.get("announce", missing: true).is_truthy)
      }
   }

   private static let HOLDER_KEYS: Set = ["name", "handlers", "announce"]

   /// Compiles a battle manifest.
   /// - Throws: `ManifestError` with the first problem, worded as the engine's compiler does it.
   public init(_ path: String, _ inputs: Inputs) throws
   {
      let full_path = Files.full_path(path)
      let (battle, ruleset_source, ruleset_path) = try CompiledBattle.load(full_path, inputs.sources)
      let where_ = Files.name(of: full_path)
      let structure_where = Files.name(of: battle.text(BattleManifest.STRUCTURE_KEY) ?? "")
      let ruleset_name = Files.name(of: ruleset_path)
      let ruleset = try BattleProgression.refusing_ruleset_errors { try Ruleset(ruleset_source, ruleset_name) }
      let platform = try BattlePlatform.limits(inputs.platform)
      let lists = try CompiledBattle.lists(battle, where_, structure_where)

      self.battle = battle
      self.ruleset = ruleset
      self.platform = platform
      self.ruleset_name = ruleset_name
      name = where_
      structure_name = structure_where

      // The names of each list, which other entries use.
      let index = { (key: String, kind: String, place: String, first: Int) in
         try BattleNames(kind, lists[key]!, "\(place): \(key)", first: first)
      }
      let type_names = try index("types", "type", where_, 0)
      let category_names = try index("categories", "category", structure_where, 0)
      let status_names = try index("statuses", "status", structure_where, 1)
      let weather_names = try index("weathers", "weather", structure_where, 0)
      let move_names = try index("moves", "move", where_, 0)
      let passive_names = try index("passives", "passive", where_, 0)
      let item_names = try index("items", "item", where_, 1)
      let trait_names = try index("traits", "trait", where_, 0)
      let format_names = try index("formats", "format", structure_where, 0)
      let presenter_names = try index("presenters", "presenter", where_, 0)
      let party_names = try index("parties", "party", where_, 0)

      terms = try BattleTerms.compile(battle.get("terms", missing: .object(JsonObject())), "\(structure_where): terms")
      let message_names = BattleMessages.declared_messages(battle.child("messages") ?? JsonObject())
      let texts = BattleTexts(page: inputs.page, terms: terms,
                              field: try CompiledBattle.field_placeholders(inputs, where_))

      // The sections, in the order their checks run: an error names the first problem.
      var stats = try BattleStats.stats(battle["stats"], ruleset, ruleset_name, platform.max_stats, structure_where,
                                        texts)
      passive_slots = try SpeciesFields.passive_slots(battle["passive_slots"], limit: platform.max_passive_slots,
                                                      structure_where)
      let layout_where = "\(structure_where): monster_layout"
      try RecordLayout.require_counts(battle["monster_layout"], layout_where)
      let limits = RecordLayout.Limits(record_bytes: platform.max_record_bytes, party_size: platform.max_party_size,
                                       stat_count: stats.count, status_count: lists["statuses"]!.count)
      var layout = try RecordLayout(battle["monster_layout"], layout_where, limits)
      try BattleTransfer.check(layout, stats, structure_where)
      stages = try BattleStats.stages(battle["stages"], &stats, ruleset, ruleset_name, platform.max_stats,
                                      structure_where, texts)
      _ = try BattleNames("stage", stages.map { .object(JsonObject([("name", .string($0.name))])) },
                          "\(structure_where): stages")
      categories = try BattleStats.categories(lists["categories"]!, stats, structure_where)
      let growth_source = battle.get("growth", missing: .object(JsonObject()))
      growth_names = try BattleProgression.growth_names(growth_source, structure_where)
      rules = try BattleRules(battle.get("rules", missing: .object(JsonObject())), categories, names: category_names,
                              moves: move_names, structure_where)
      turn = try BattleTurn.turn(battle["turn"], structure_where)
      let resource_context = BattleResources.Context(ruleset: ruleset, ruleset_name: ruleset_name, layout: layout)
      resources = try BattleResources.resources(battle["resources"], stats, resource_context, turn, platform,
                                                structure_where, texts)
      types = try TypeChart.types(lists["types"]!, where_, texts)
      chart = try TypeChart(battle["chart"], type_names, structure_where, message_names)
      let move_flags = try BattleConditions.move_flags(battle, structure_where)
      statuses = try BattleConditions.statuses(lists["statuses"]!, type_names, structure_where, texts,
                                               move_flags: move_flags)
      weathers = try BattleConditions.weathers(lists["weathers"]!, type_names, structure_where, texts)
      volatiles = try BattleConditions.volatiles(battle.get("volatiles", missing: []), structure_where, texts,
                                                 move_flags: move_flags, message_names)
      side_conditions = try BattleConditions.conditions(battle.get("side_conditions", missing: []), is_side: true,
                                                        structure_where, texts, message_names)
      field_conditions = try BattleConditions.conditions(battle.get("field_conditions", missing: []), is_side: false,
                                                         structure_where, texts, message_names)
      let tags = try BattleLogic.names(battle, "tags", BattleLogic.MAX_TAGS, structure_where)
      weather_suppress_tags = try CompiledBattle.suppress_tags(battle["weather_suppress_tag"], tags, structure_where)

      delayed_hits = try BattleDelayedHits.hits(battle["delayed_hits"], message_names, structure_where)
      field_effects = try FieldRules.field_effects(battle["field_effects"], structure_where)
      step_effects = try FieldRules.step_effects(battle["step_effects"], message_names, structure_where)
      let methods = try CombineRecord.records(battle["combine_methods"], max_inputs: platform.max_combine_inputs,
                                              structure_where)
      let pipeline_names = ruleset_source.object?.child("pipelines")?.keys ?? []
      ai = try BattleAi.profiles(battle["ai_profiles"], where_, pipelines: pipeline_names, items: item_names.names)

      let sources = try LogicSources(battle["effects"], folder: Files.folder(of: full_path), inputs.sources, where_)
      let type_categories = try BattleStats.category_by_type(battle["category_by_type"], type_names.names,
                                                             category_names.names, categories, structure_where)
      hit_categories = try BattleStats.hit_category_by_type(battle["hit_category_by_type"], type_names.names,
                                                            category_names.names, categories,
                                                            by_type: type_categories, structure_where)
      let crit_stage = BattleStats.stage(of_kind: "crit", stages).map { [stages] in stages[$0].range.hi }
      let move_context = BattleMoves.Context(
         types: type_names, category_names: category_names, categories: categories, type_categories: type_categories,
         move_flags: move_flags, crit_max: crit_stage ?? 0, resources: resources,
         resource_context: resource_context, logic: sources.by_owner, texts: texts)
      moves = try BattleMoves.moves(lists["moves"]!, move_context, where_)
      species_fields = try SpeciesFields.fields(battle["species_fields"], structure_where)
      let contexts = try GrowthContext.contexts(battle.child("transformation")?["context_values"] ?? .null,
                                                "\(structure_where): transformation.context_values")
      let clock = contexts.first { $0.name == GrowthContext.TIME_OF_DAY }?.values
      battle_context = try BattleContext(battle[BattleContext.CONTEXT_KEY], clock: clock, structure_where)

      var names = BattleNamesTable()
      let plain: [(String, [String])] = [
         ("types", type_names.names), ("categories", category_names.names), ("statuses", status_names.names),
         ("weathers", weather_names.names), ("moves", move_names.names), ("passives", passive_names.names),
         ("items", item_names.names), ("traits", trait_names.names),
         ("species", lists["species"]!.map { $0.object?.text("name") ?? "" }), ("formats", format_names.names),
         ("presenters", presenter_names.names), ("parties", party_names.names), ("stats", stats.map(\.name)),
         ("stages", stages.map(\.name)), ("volatiles", volatiles.map(\.source_name)),
         ("side_conditions", side_conditions.map(\.source_name)),
         ("field_conditions", field_conditions.map(\.source_name)), ("move_flags", move_flags), ("tags", tags),
         ("resources", resources.map(\.name)), ("species_fields", species_fields.map(\.name)),
         ("delayed_hits", delayed_hits.map(\.name)), ("ai_profiles", ai.names),
         ("forms", GrowthSpecies.form_names(lists["species"]!)), ("field_effects", field_effects.map(\.name)),
         ("step_effects", step_effects.map(\.name)), ("combine_methods", methods.map(\.name)),
         ("encounter_methods", battle_context.encounter_methods), ("map_kinds", battle_context.map_kinds),
         ("battle_kinds", battle_context.battle_kinds), ("times_of_day", battle_context.times_of_day),
      ]
      names.lists = OrderedMap(plain)
      names.messages = message_names
      names.combine_slots = CombineRecord.slot_roles(methods).entries.map { ($0, $1) } +
                            CombineRecord.qualified_roles(methods).entries.map { ($0, $1) }
      names.combine_items = CombineRecord.item_roles(methods).entries.map { ($0, $1) }

      // The other lists' names are checked where they are registered.
      guard lists["species"]!.allSatisfy({ $0.object?.has("name") != true || $0.object?.text("name") != nil }) else
      {
         throw ScriptError("structure: every species entry is a name or an object with \"name\"")
      }

      // The points' handlers: those of passives, items and conditions first.
      var handlers = PointHandlers(ruleset.points, try BattleCatalog.of_points(names))
      var spans: [OwnerKey: PointHandlers.Span] = [:]
      passives = try CompiledBattle.holders(lists["passives"]!, "passives", CompiledBattle.HOLDER_KEYS, &handlers,
                                            &spans,
                                            sources.points, texts, where_)
      items = try CompiledBattle.holders(lists["items"]!, "items",
                                         CompiledBattle.HOLDER_KEYS.union(BattleInventory.ITEM_FIELDS), &handlers,
                                         &spans, sources.points, texts, where_)

      for key in ["statuses", "weathers"]
      {
         for (number, value) in lists[key]!.enumerated()
         {
            let owner = OwnerKey(PointHandlers.OWNER_KINDS[key]!, names[key][number])
            spans[owner] = try handlers.add(key, owner.name, manifest: value.object, own: sources.points[owner] ?? [],
                                            "\(structure_where): \(key)[\(number)] (\(owner.name))")
         }
      }

      for (key, place) in [("moves", where_), ("volatiles", structure_where), ("side_conditions", structure_where)]
      {
         for name in names[key]
         {
            let owner = OwnerKey(PointHandlers.OWNER_KINDS[key]!, name)
            spans[owner] = try handlers.add(key, name, manifest: nil, own: sources.points[owner] ?? [],
                                            "\(place): \(owner.kind) \(name)")
         }
      }

      guard handlers.table.count <= PointHandlers.MAX_HANDLERS else
      {
         throw ManifestError("\(where_): more than \(PointHandlers.MAX_HANDLERS) handlers")
      }

      self.handlers = handlers
      self.spans = spans

      // The effect code.
      let own_texts = try BattleLogic.texts(battle, where_, texts)
      var conditions = BattleCatalog.ConditionLists(
         statuses: statuses, weathers: weathers, volatiles: volatiles, side_conditions: side_conditions,
         field_conditions: field_conditions)
      conditions.number_texts(from: own_texts.count)
      self.texts = own_texts + conditions.texts

      guard self.texts.count <= CompiledBattle.MAX_TEXT_IDS else
      {
         throw ManifestError("\(where_): more than \(CompiledBattle.MAX_TEXT_IDS) owner texts (with the condition " +
                             "records' own)")
      }

      let cues = try BattleLogic.names(battle, "cues", BattleLogic.MAX_CUES, where_)
      effect_catalog = try BattleCatalog.of_logic(names, conditions, layout, ruleset.points,
                                                  texts: self.texts.map(\.name), cues: cues)
      let logic_content = BattleLogic.Content(
         names: names, moves: moves, categories: categories, conditions: conditions,
         announced: ["passives": passives.map(\.announce), "items": items.map(\.announce)], spans: spans)
      logic = try BattleLogic(sources, logic_content, effect_catalog, handlers, where_)
      try CompiledBattle.check_delayed_phase(logic, turn, structure_where)

      // The bag and the rest of the content.
      let item_hooks = logic.hooks(of: "item")
      inventory = try BattleInventory(battle, items: lists["items"]!.compactMap(\.object), hooks: item_hooks, platform,
                                      structure_where: structure_where, where_, texts)
      try BattleInventory.check_held_items(lists["parties"]!, item_names.names, inventory.items, where_)
      try BattleAi.check_items(ai, inventory.items, hooks: item_hooks, names: item_names.names, where_)
      traits = try BattleStats.traits(lists["traits"]!, stats, ruleset, ruleset_name, where_, texts)
      growth = try BattleProgression.growth(growth_source.object ?? JsonObject(), ruleset, level_max: rules.level_max,
                                            structure_where)
      let species_context = BattleSpecies.Context(
         types: type_names, moves: move_names, passives: passive_names, growth_names: growth_names,
         level_max: rules.level_max, stat_names: stats.map(\.name), types_per_species: chart.types_per_species,
         passive_slots: passive_slots, fields: species_fields, texts: texts)
      species = try BattleSpecies.species(lists["species"]!, species_context, where_)
      unowned_items = try UnownedItems.table(battle, where_, structure_where: structure_where)
      try unowned_items?.check_holdable(item_names.names, inventory.items, where_)
      formats = try BattleTurn.formats(lists["formats"]!, structure_where, texts, party_size: layout.party_size)
      let presenter_context = BattlePresenters.Context(folder: Files.folder(of: full_path), page: inputs.page,
                                                       texts: texts)
      presenters = try BattlePresenters.presenters(lists["presenters"]!, presenter_context, where_)
      let party_context = BattleParties.Context(
         species: species, moves: move_names, items: item_names, traits: trait_names, presenters: presenter_names,
         rules: rules, gene_max: layout.role_max_value("stat_genes"), layout: layout, passive_slots: passive_slots,
         profiles: ai, texts: texts)
      parties = try BattleParties.parties(lists["parties"]!, party_context, where_)

      // What the data stores must fit the record and the formulas.
      let experience = growth.flatMap { $0 }.max() ?? 0
      try layout.check_fits([("moves", moves.count), ("held_item", items.count), ("trait", traits.count - 1),
                             ("level", rules.level_max), ("passive_selector", passive_slots.count - 1),
                             ("experience", experience)], layout_where)
      let content = BattleRules.Content(species: species, parties: parties, layout: layout, traits: traits)
      try rules.check_formula_ranges(ruleset, ruleset_name, content, &stats)
      let checks = ResourceChecks(resources: resources, moves: moves, context: resource_context, stats: stats,
                                  stat_cap: rules.stat_cap)
      try checks.check_formulas()
      try checks.check_persist_roles(structure_where)
      try checks.check_costs(fallback: rules.fallback_move, lists["moves"]!, where_)

      learn = try BattleProgression.learn(battle["learn"], structure_where)
      exp_policy = try BattleProgression.experience_policy(battle["exp_policy"], layout, structure_where)
      generation = try BattleProgression.generation(
         battle["generation"], layout, constants: ruleset.constant_values, stat_cap: rules.stat_cap,
         level_max: rules.level_max, traits: traits.count, structure_where,
         filled: resources.compactMap(\.persist_name), fields: species_fields)
      let recruit_context = BattleRecruit.Context(statuses: status_names.names, fields: species_fields, layout: layout,
                                                  item_count: items.count + 1, messages: message_names,
                                                  pipelines: pipeline_names)
      recruit = battle[BattleRecruit.RECRUIT_KEY].is_null
         ? nil : try BattleRecruit(battle[BattleRecruit.RECRUIT_KEY], recruit_context, structure_where)
      storage = battle[BattleStorage.STORAGE_KEY].is_null
         ? nil : try BattleStorage(battle[BattleStorage.STORAGE_KEY], layout, platform, structure_where, texts)

      // The conditions over a creature's record: growth, the lead, field actions, combinations and calls.
      let growth_context = BattleGrowth.Context(
         layout: layout, stats: stats, species: species, fields: species_fields, types: type_names,
         passives: passive_names, items: item_names.names, ruleset: ruleset, ruleset_name: ruleset_name, rules: rules,
         passive_slots: passive_slots.count, types_per_species: chart.types_per_species, generation: generation)
      var transform = try BattleGrowth(battle, growth_context, structure_where: structure_where, where_)
      lead_rule = try FieldRules.lead(battle[FieldRules.LEAD_KEY], &transform, structure_where)
      hook_lead_rule = try FieldRules.hook_lead(battle[FieldRules.LEAD_KEY], &transform, structure_where)
      let expression_texts = CombineRecord.expression_texts(battle["combine_methods"]) +
                             BattleNursery.texts(battle) + CallNames.expression_texts(battle)
      field_actions = try FieldActions(battle["field_actions"], &transform, moves: move_names.names,
                                       passives: passive_names.names, texts: expression_texts, structure_where)

      let shared = CombineScope.Content(
         species: species, fields: species_fields, types: type_names.names, moves: move_names.names,
         passives: passive_names.names, items: item_names.names, contexts: transform.transformation.contexts,
         level_max: rules.level_max)
      let combine_context = BattleCombine.Context(
         content: shared, layout: layout, stats: stats, messages: message_names,
         max_inputs: platform.max_combine_inputs, refs: field_actions.refs, texts: texts)
      var combine = try BattleCombine(battle, &transform, combine_context, structure_where: structure_where, where_)
      let egg_context = BattleEggs.Context(layout: layout, species: species, fields: species_fields,
                                           steps: step_effects, methods: combine.methods, texts: texts)
      combine.eggs = try BattleEggs(battle, egg_context, structure_where)
      try combine.eggs?.share_role(&layout, structure_where)
      transfer_flags = try BattleEggs.transfer_flag(battle, structure_where)
      let nursery_context = BattleNursery.Context(content: shared, steps: step_effects, growth: transform,
                                                  platform: platform)
      combine.nurseries = try BattleNursery.nurseries(battle, &combine, nursery_context, structure_where)
      try BattleNursery.check_methods(combine, combine.nurseries, structure_where)
      let call_context = BattleCalls.Context(content: shared, layout: layout, steps: step_effects, platform: platform,
                                             refs: field_actions.refs, texts: texts)
      calls = try BattleCalls(battle, &combine, transform, call_context, structure_where)

      guard transform.rules.count <= GrowthRules.MAX_RULES else
      {
         throw ManifestError("\(where_): more than \(GrowthRules.MAX_RULES) growth rules (with the lead rule)")
      }

      let pipeline_content = BattlePipelines.Content(
         rules: rules, categories: categories, stats: stats, moves: moves, stages: stages, chart: chart,
         recruit: recruit, fewest_records: CombineRecord.fewest_records(methods))
      pipelines = try BattlePipelines.bind(ruleset, ruleset_name, pipeline_content)
      let message_args = CombineRecord.message_args(methods).merging(recruit?.message_args ?? [:]) { $0.union($1) }
      messages = try BattleMessages.compile(battle.get("messages", missing: .object(JsonObject())), where_, texts,
                                            extra: message_args)
      resource_formulas = try checks.formula_ids()

      self.stats = stats
      self.layout = layout
      self.names = names
      self.transform = transform
      self.combine = combine
   }

   private static func suppress_tags(_ value: Json, _ tags: [String], _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return 0
      }

      guard let index = value.text.flatMap(tags.firstIndex) else
      {
         let known = tags.isEmpty ? "none" : BattleChecks.listed(tags)
         throw ManifestError("\(where_): weather_suppress_tag: one of the structure's tags (\(known)), got " +
                             JsonText.repr(value))
      }

      return 1 << index
   }

   /// Refuses code that waits when no moment of a turn's end lands it.
   private static func check_delayed_phase(_ logic: BattleLogic, _ turn: BattleTurn.Turn, _ where_: String) throws
   {
      let delayed = BattleTurn.END_PHASES.firstIndex(of: "delayed")

      guard logic.has_delays, !turn.end.contains(where: { $0.phase == delayed }) else
      {
         return
      }

      throw ManifestError("\(where_): turn.end_of_turn: effect logic uses `delay` or `delay_hit`, so it needs a " +
                          "{\"run\": \"delayed\"} phase (where the pending effects land)")
   }
}
