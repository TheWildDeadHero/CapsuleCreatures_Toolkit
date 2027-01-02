@testable import TurquoiseCore

/// The arguments of a battle edit.
struct BattleArguments
{
   let given: JsonObject

   subscript(_ key: String) -> Json { given[key] }

   func text(_ key: String) -> String { given.text(key) ?? "" }
   func maybe_text(_ key: String) -> String? { given.text(key) }
   func number(_ key: String) -> Int { given.integer(key) ?? 0 }
   func maybe_number(_ key: String) -> Int? { given.integer(key) }
   func flag(_ key: String) -> Bool { given[key].flag == true }
   func maybe_flag(_ key: String) -> Bool? { given[key].flag }
   func texts(_ key: String) -> [String]? { given.array(key)?.texts }
   func numbers(_ key: String) -> [Int]? { given.array(key)?.integers }
}

/// A battle edit by the name the Python editor's core has for it.
typealias BattleEdit = (BattleProject, BattleArguments) throws -> Any?

/// Changes of battle data, for the comparison with the Python editor.
enum BattleEditCalls
{
   private static let EDITS: [String: BattleEdit] = [CONTENT, RULES, LOGIC, CODE, RECORD, TURN, SPECIES_RULES,
                                                     RECRUITING, ITEMS,
                                                      CONDITIONS, FIELD, FIELD_RULES, GROWTH, AI,
                                                      BENCH, COMBINE, NURSERY, CALLS, SAVES, VIEWS].reduce(into: [:]) {
      $0.merge($1) { $1 }
   }

   /// Makes edits one after the other and saves; answers each edit's result or refusal, and the problem found last.
   static func edit(_ request: JsonObject) throws -> Json
   {
      let project = try BattleProject.open(request.text("path") ?? "",
                                           page: BattleCompilerCalls.code_page(request.text("page") ?? ""))
      var answers = request.objects("edits").map { edit in answer(project, edit) }
      answers.append(["problem": .optional(project.problem())])
      try project.save_all()
      return .array(JsonArray(answers))
   }

   private static func answer(_ project: BattleProject, _ edit: JsonObject) -> Json
   {
      let name = edit.text("name") ?? ""

      guard let change = EDITS[name] else
      {
         return ["error": .string("the port has no \(name)")]
      }

      let arguments = BattleArguments(given: edit.child("arguments") ?? JsonObject())
      let is_ruleset = name.hasPrefix("pipelines.") || name == "recruit.add_pipeline" || name.contains("_formula")

      do
      {
         let work = { try change(project, arguments) }
         let result = try is_ruleset ? project.edit_ruleset("change", work) : project.edit("change", work)
         return ["ok": result.map { ValueDump.json($0).copy() } ?? .null]
      }
      catch
      {
         return ["error": .string(words(for: error))]
      }
   }

   /// Entries of the lists, words, learnsets and parties.
   static let CONTENT: [String: BattleEdit] = [
      "battle.names": { BattleEntries.names($0, $1.text("kind")) },
      "battle.unique_name": { try BattleEntries.unique_name($0, $1.text("kind"), $1.text("base")) },
      "battle.add_entry": {
         try BattleEntries.add($0, $1.text("kind"), $1.text("name"), copy_of: $1.maybe_text("copy_of"),
                               unique: $1.flag("unique"))
      },
      "battle.references": { try BattleReferences.users($0, $1.text("kind"), $1.text("name")).sorted() },
      "battle.rename_entry": { try BattleEntries.rename($0, $1.text("kind"), $1.text("old"), to: $1.text("new")) },
      "battle.remove_entry": { try BattleEntries.remove($0, $1.text("kind"), $1.text("name")) },
      "battle.move_entry": {
         try BattleEntries.move($0, $1.text("kind"), $1.text("name"), by: $1.number("delta"))
      },
      "battle.set_field": {
         try BattleEntries.set_field($0, $1.text("kind"), $1.text("name"), $1.text("key"), $1["value"],
                                     keep_null: $1.flag("keep_null"))
      },
      "battle.learn": { try LearnsetEdits.learn($0, $1.text("species"), $1.number("level"), $1.text("move")) },
      "battle.teachable": { try LearnsetEdits.teachable($0, $1.text("species")) },
      "battle.set_teachable": {
         try LearnsetEdits.set_teachable($0, $1.text("species"), $1.text("move"), $1.flag("on"))
      },
      "battle.forget": {
         try LearnsetEdits.forget($0, $1.text("species"), $1.text("move"), level: $1.maybe_number("level"))
      },
      "battle.party_add": {
         try PartyEdits.add_member($0, $1.text("party"), $1.text("species"), $1.number("level"))
      },
      "battle.party_remove": { try PartyEdits.remove_member($0, $1.text("party"), $1.number("index")) },
      "battle.presenter_attach": { try PartyEdits.attach_presenter($0, $1.text("party"), $1.text("presenter")) },
      "battle.presenter_detach": { try PartyEdits.detach_presenter($0, $1.text("party"), $1.text("presenter")) },
      "battle.plural_rule": { project, _ in BattleWords.plural_rule(project) },
      "battle.set_plural_rule": { try BattleWords.set_plural_rule($0, $1.maybe_text("rule")) },
      "battle.set_term": {
         try BattleWords.set_term($0, $1.text("concept"), $1.maybe_text("one"), many: $1.maybe_text("many"))
      },
      "battle.term": { try BattleWords.term($0, $1.text("concept"), many: $1.flag("many")) },
      "battle.kind_label": { try BattleWords.kind_label($0, $1.text("kind"), many: $1.flag("many")) },
      "battle.intro": {
         try PresenterPreview.intro($0, party: $1.text("party"), format: $1.maybe_text("format_name"),
                                    side: $1.maybe_number("side") ?? PresenterPreview.FOE_SIDE)
      },
      "battle.stand": {
         try PresenterPreview.stand($0, format: $1.maybe_text("format_name"),
                                    side: $1.maybe_number("side") ?? PresenterPreview.FOE_SIDE)
      },
   ]

   /// Types, categories, stats and stages.
   private static let RULES: [String: BattleEdit] = [
      "chart.message_keys": { project, _ in ChartEdits.message_keys(project) },
      "chart.tier_names": { project, _ in ChartEdits.tier_names(project) },
      "chart.default_tier": { project, _ in ChartEdits.default_tier(project) },
      "chart.types_per_species": { project, _ in ChartEdits.types_per_species(project) },
      "chart.tier_uses": { ChartEdits.uses($0, of: $1.text("name")) },
      "chart.grid": { project, _ in ChartEdits.grid(project) },
      "chart.matchup": { ChartEdits.matchup($0, $1.text("attacker"), $1.text("defender")) },
      "chart.add_tier": {
         try ChartEdits.add_tier($0, $1.text("name"), q8: $1.maybe_number("q8"), decisive: $1.maybe_text("decisive"),
                                 message: $1.maybe_text("message"), at: $1.maybe_number("index"))
      },
      "chart.remove_tier": {
         try ChartEdits.remove_tier($0, $1.text("name"), replacement: $1.maybe_text("replace"))
      },
      "chart.rename_tier": { try ChartEdits.rename_tier($0, $1.text("old"), to: $1.text("new")) },
      "chart.move_tier": { try ChartEdits.move_tier($0, $1.text("name"), by: $1.number("delta")) },
      "chart.set_tier": { try ChartEdits.set_tier($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "chart.set_option": { try ChartEdits.set_option($0, $1.text("key"), $1["value"]) },
      "chart.set_matchup": {
         try ChartEdits.set_matchup($0, $1.text("attacker"), $1.text("defender"), $1["tier"])
      },
      "chart.step_tier": {
         try ChartEdits.step_tier($0, $1.text("attacker"), $1.text("defender"), by: $1.number("delta"))
      },
      "chart.migrate": { project, _ in ChartEdits.migrate(project) },
      "categories.damage_stats": { project, _ in CategoryEdits.damage_stats(project) },
      "categories.mode": { project, _ in CategoryEdits.source(project).rawValue },
      "categories.damaging_categories": { project, _ in try CategoryEdits.damaging_categories(project) },
      "categories.check_by_type": { project, _ in try CategoryEdits.check_types(project) },
      "categories.check_hit": { project, _ in try CategoryEdits.check_hit(project) },
      "categories.set_mode": { project, given in
         let source = CategoryEdits.Source(rawValue: given.text("wanted")) ?? .move
         return try CategoryEdits.set_source(project, source, default: given.maybe_text("default"))
      },
      "categories.set_type_category": {
         try CategoryEdits.set_type_category($0, $1.text("type_name"), $1.text("category"))
      },
      "categories.set_hit": { try CategoryEdits.set_hit($0, $1.flag("on"), default: $1.maybe_text("default")) },
      "categories.set_hit_category": {
         try CategoryEdits.set_hit_category($0, $1.text("type_name"), $1.text("category"))
      },
      "categories.add_category": {
         try CategoryEdits.add($0, $1.text("name"), offense: $1.maybe_text("offense"),
                               defense: $1.maybe_text("defense"), at: $1.maybe_number("index"))
      },
      "categories.set_damage": {
         try CategoryEdits.set_damage($0, $1.text("name"), offense: $1.maybe_text("offense"),
                                      defense: $1.maybe_text("defense"))
      },
      "categories.rename_category": { try CategoryEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "categories.remove_category": { try CategoryEdits.remove($0, $1.text("name")) },
      "categories.move_category": { try CategoryEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "stats.stat_list": { project, _ in StatEdits.rows(project) },
      "stats.limit_problems": { try StatEdits.limit_problems($0, targets: $1.texts("targets")) },
      "stats.stat_references": { try StatEdits.references($0, $1.text("name")).sorted() },
      "stats.add_stat": { project, given in
         let named = given.given.keys.filter(StatEdits.FLAGS.contains)
         let flags = named.compactMap { name in given.maybe_flag(name).map { (name, $0) } }
         return try StatEdits.add(project, given.text("name"), label: given.maybe_text("label"),
                                  formula: given.maybe_text("formula"), at: given.maybe_number("index"),
                                  base: given.maybe_number("base") ?? StatEdits.NEW_BASE_STAT, flags: flags)
      },
      "stats.remove_stat": { try StatEdits.remove($0, $1.text("name")) },
      "stats.move_stat": { try StatEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "stats.rename_stat": { try StatEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "stats.set_stat": { try StatEdits.set($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "stages.stage_names": { project, _ in StageEdits.names(project) },
      "stages.crit_max": { project, _ in StageEdits.crit_max(project) },
      "stages.formula_choices": { project, _ in StageEdits.formula_choices(project) },
      "stages.stage_list": { project, _ in StageEdits.rows(project) },
      "stages.add_stage": {
         try StageEdits.add($0, $1.text("kind"), name: $1.maybe_text("name"), stat: $1.maybe_text("stat"),
                            range: $1.numbers("rng"), at: $1.maybe_number("index"), label: $1.maybe_text("label"))
      },
      "stages.remove_stage": { try StageEdits.remove($0, $1.text("name")) },
      "stages.move_stage": { try StageEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "stages.rename_stage": { try StageEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "stages.set_stage": { try StageEdits.set($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "stages.set_mode": {
         try StageEdits.set_mode($0, $1.text("name"), StageEdits.Mode(rawValue: $1.text("mode")) ?? .none,
                                 formula: $1.maybe_text("formula"))
      },
      "stages.set_entry": { try StageEdits.set_entry($0, $1.text("name"), $1.number("stage"), $1["value"]) },
      "stages.stat_stage_users": { try StageEdits.users($0, of: $1.text("stat")) },
      "stages.preview": { project, given in
         try StageEdits.preview(project, given.text("name"),
                                value: given.maybe_number("value") ?? StageEdits.PREVIEW_VALUE)
      },
   ]

   /// Formulas, pipelines and the damage calculator.
   private static let LOGIC: [String: BattleEdit] = [
      "battle.stats": {
         try RulesetFormulas.stats($0, $1.text("species"), level: $1.number("level"), trait: $1.maybe_text("trait"))
      },
      "battle.formula_slots": { project, _ in RulesetFormulas.slots(project) },
      "battle.ruleset_report": { project, _ in RulesetFormulas.report(project) },
      "battle.formula_inputs": { RulesetFormulas.inputs($0, $1.text("slot")) },
      "battle.set_formula": {
         try RulesetFormulas.set($0, $1.text("slot"), expr: $1.maybe_text("expr"), lowest: $1.maybe_number("lo"),
                                 highest: $1.maybe_number("hi"), args: $1.texts("args"))
      },
      "battle.formula_users": { RulesetFormulas.users($0, $1.text("name")) },
      "battle.remove_formula": { try RulesetFormulas.remove($0, $1.text("name")) },
      "pipelines.is_engine_default": { try PipelineEdits.is_engine_default($0, $1.text("name")) },
      "pipelines.shown_steps": { try PipelineEdits.shown_steps($0, $1.text("name")) },
      "pipelines.reset_pipeline": { try PipelineEdits.reset($0, $1.text("name")) },
      "pipelines.add_step": {
         try PipelineEdits.add_step($0, $1.text("pipeline"), $1["step"], at: $1.maybe_number("index"))
      },
      "pipelines.remove_step": { try PipelineEdits.remove_step($0, $1.text("pipeline"), $1.number("index")) },
      "pipelines.move_step": {
         try PipelineEdits.move_step($0, $1.text("pipeline"), $1.number("index"), by: $1.number("delta"))
      },
      "pipelines.set_step": {
         try PipelineEdits.set_step($0, $1.text("pipeline"), $1.number("index"), $1.text("key"), $1["value"])
      },
      "pipelines.point_names": { project, _ in PipelineEdits.point_names(project) },
      "pipelines.add_point": {
         try PipelineEdits.add_point($0, $1.text("name"),
                                     holder: $1.maybe_text("holder") ?? PipelineEdits.DEFAULT_HOLDER,
                                     sources: $1.texts("sources") ?? [], limits: $1["rng"])
      },
      "pipelines.remove_point": { try PipelineEdits.remove_point($0, $1.text("name")) },
      "pipelines.set_point": { try PipelineEdits.set_point($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "pipelines.add_source": {
         try PipelineEdits.add_source($0, $1.text("name"), $1.text("source"), at: $1.maybe_number("index"))
      },
      "pipelines.remove_source": { try PipelineEdits.remove_source($0, $1.text("name"), $1.text("source")) },
      "pipelines.move_source": {
         try PipelineEdits.move_source($0, $1.text("name"), $1.text("source"), by: $1.number("delta"))
      },
      "pipelines.pipeline_report": { try PipelineTrace.report($0, $1.text("name")) },
      "pipelines.pipeline_trace": { project, given in
         let inputs = given["inputs"].object?.entries.map { ($0, $1.integer ?? 0) } ?? []
         return try PipelineTrace.run(project, given.text("name"), Dictionary(uniqueKeysWithValues: inputs),
                                      roll: given.number("roll"))
      },
      "pipelines.damage_trace": { project, given in
         var user = DamageTrace.Fighter(given.text("attacker"),
                                        level: given.maybe_number("level") ?? DamageTrace.DEFAULT_LEVEL)
         user.trait = given.maybe_text("attacker_trait")
         user.passive = given.maybe_text("passive")
         user.status = given.maybe_text("status")
         user.item = given.maybe_text("item")
         user.genes = given.number("genes")
         user.training = given.number("training")
         user.hp_pct = given.maybe_number("hp_pct") ?? DamageTrace.WHOLE_POOL
         user.stage = given.number("offense_stage")
         user.volatiles = given.texts("attacker_volatiles") ?? []

         var target = DamageTrace.Fighter(given.text("defender"),
                                          level: given.maybe_number("defender_level") ?? user.level)
         target.genes = user.genes
         target.training = user.training
         target.stage = given.number("defense_stage")
         target.side_conditions = given.texts("defender_side") ?? []
         target.active = given.maybe_number("defender_active")
         return try DamageTrace.hit(project, user, target, given.text("move"), roll: given.number("roll"),
                                    crit: given.flag("crit"), weather: given.maybe_text("weather"),
                                    spread: given.flag("spread"))
      },
   ]
}
