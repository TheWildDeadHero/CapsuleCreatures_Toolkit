@testable import TurquoiseCore

/// What the pages only show, and older data brought up to date.
extension BattleEditCalls
{
   static let VIEWS: [String: BattleEdit] = [
      "battle.presenter_track": view_track,
      "battle.new_data": { project, given in
         let path = Files.join(Files.folder(of: project.battle.path), given.text("file"))
         try BattleProject.create(path, name: given.text("name"), page: project.page).save_all()
         return nil
      },
      "battle.split_file": { project, given in
         let path = Files.join(Files.folder(of: project.battle.path), given.text("file"))
         try Files.write(path, Array(given.text("text").utf8))
         let (written, keys) = try BattleSplit.split(path, only_check: given.flag("check"))
         return [Files.name(of: written), keys] as [Any]
      },
      "battle.sprite_sizes": { project, _ in
         OrderedMap(PresenterPreview.sprite_sizes(project).entries.map { ($0.0, [$0.1.width, $0.1.height]) })
      },
      "progression.row_texts": { project, _ in ProgressionEdits.rows(project).map(\.text) },
      "record_preview.value_text": { RecordPreview.text(of: $1["value"]) },
      "chart.tier_list": { project, _ in
         ChartEdits.tier_rows(project).map { row in
            OrderedMap<String, Any?>([("index", row.index), ("name", row.name), ("kind", row.kind), ("q8", row.q8),
                                      ("factor", row.factor), ("exponent", row.exponent), ("message", row.message),
                                      ("uses", row.uses), ("default", row.is_default), ("shade", row.shade)])
         }
      },
      "battle.used_type_removed": { project, given in
         let name = try BattleEntries.add(project, "types", given.text("name"), unique: true)
         try ChartEdits.set_matchup(project, name, given.text("other"), given["tier"])
         try ChartEdits.set_matchup(project, given.text("other"), name, given["tier"])
         try BattleEntries.remove(project, "types", name)
         return nil
      },
      "species_fields.known_value_renamed": {
         try SpeciesFieldEdits.rename_value($0, $1.text("field"), $1.text("old"), to: $1.text("new"))
         return nil
      },
      "record.role_users": {
         let change = $1.flag("removing") ? $1.flag("storing") ? RecordEdits.Change.store : .remove : .none
         return RecordEdits.script_users($0, $1.text("name"), changing: change)
      },
      "field_expressions.follow_game_rename": {
         try FieldReferences.follow_game_rename($0.battle.path, kind: $1.text("kind"), $1.text("old"),
                                                to: $1.text("new"))
      },
      "field_actions.world_target_users": {
         BattleTargets.users(world_path($0), $1.text("list"), $1.text("name"))
      },
      "field_actions.follow_world_rename": {
         try BattleTargets.follow(world_path($0), ($1.text("kind"), $1.text("old"), $1.text("new")))
      },
      "stages.needs_any_migration": { project, _ in OlderStructure.needs_migration(project) },
      "stages.migrate_all": { project, _ in OlderStructure.migrate(project) },
      "conditions.bench_uses": { ScenarioUses.of_condition($0, $1.text("kind"), $1.text("name")) },
      "resources.bench_users": { ScenarioUses.of_resource($0, $1.text("name")) },
      "categories.category_of": { project, _ in
         project.rows("moves").map { CategoryEdits.category(project, of: $0) as Any }
      },
      "categories.category_rows": { project, _ in CategoryEdits.rows(project) },
      "categories.type_rows": { project, _ in try CategoryEdits.type_rows(project) },
      "battle_context.renamed_pair": { _, given in
         BattleContextEdits.renamed_pair(given.texts("before") ?? [], given.texts("after") ?? [])
      },
      "progression.species_values": { ProgressionEdits.species_values($0, $1.maybe_text("species")) },
      "stats.stat_budget": { project, _ in try StatEdits.budget(project) },
      "expressions.view": view_expression,
      "pipelines.step_view": { [try PipelineEdits.kind(of: $1["step"]), try PipelineEdits.text(of: $1["step"])] },
      "pipelines.move_stage_ranges": { DamageTrace.stage_ranges($0, $1.text("move")) },
      "pipelines.point_users": { try PipelineEdits.point_users($0, $1.text("name")) },
      "logic.texts": view_logic,
      "logic.source_edit": {
         try LogicOwners.set_source_text($0, $1.text("file"), $1.text("text"))
         return try LogicCheck.source_problem($0, $1.text("file"))
      },
      "logic.expression_range": {
         try LogicCheck.range($0, $1.text("ref"), $1["path"].array?.items ?? [], $1.maybe_text("text"))
      },
      "logic.member_names": { project, _ in try LogicOwners.member_names(project) },
      "logic.function_text": {
         try LogicLanguage.call($1.text("name"), count: $1.number("count"), subjects: $1.texts("subjects"))
      },
      "logic.ref_catalog": { _, _ in
         OrderedMap(LogicLanguage.REFERENCES.entries.map { ($0.0, $0.1.keys) })
      },
   ]

   /// A world file of the same game; only its place counts.
   private static func world_path(_ project: BattleProject) -> String
   {
      return Files.join(Files.folder(of: project.battle.path), "world.json")
   }

   private static func view_track(_ project: BattleProject, _ given: BattleArguments) throws -> Any?
   {
      let size = (given.number("width"), given.number("height"))
      return try PresenterPreview.track(project.compiled(), given.text("presenter"), format: given.maybe_text("format"),
                                        side: given.number("side"), cue: given.text("cue"), size: size)
         .map { [$0.frame, $0.x, $0.y, $0.weight] }
   }

   private static func view_expression(_ project: BattleProject, _ given: BattleArguments) throws -> Any?
   {
      let names = try given.flag("formula") ? ExpressionNames.of_formula(project, given.text("slot"))
                  : ExpressionNames.of_pipeline(project, given.text("pipeline"), before: given.maybe_number("upto"))
      let shown = OrderedMap<String, Any>([("inputs", names.inputs), ("constants", names.constants),
                                           ("functions", names.functions), ("words", names.completion_words)])
      let spans = ExpressionNames.spans(given.text("text"), names).map {
         [$0.start, $0.end, $0.kind.rawValue] as [Any]
      }
      return [shown, spans, names.unknown_names(given.text("text"))] as [Any]
   }

   private static func view_logic(_ project: BattleProject, _ given: BattleArguments) throws -> Any?
   {
      let tree = try LogicOwners.tree(project, given.text("ref"))
      var statements: [String] = []

      func add(_ value: Json)
      {
         if let node = value.object
         {
            if node.has("stmt")
            {
               statements.append(LogicOwners.text(ofStatement: node))
            }

            node.entries.forEach { add($0.1) }
         }

         value.array?.items.forEach(add)
      }

      add(.object(tree))
      let handlers = tree.objects("handlers").filter { !$0.has("stmt") }
      return [handlers.map { LogicOwners.text(ofHandler: $0) }, statements]
   }
}
