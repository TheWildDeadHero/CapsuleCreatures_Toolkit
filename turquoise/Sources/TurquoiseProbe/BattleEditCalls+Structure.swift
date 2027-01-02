@testable import TurquoiseCore

/// The effect logic, the record, the resources and the turn.
extension BattleEditCalls
{
   /// Effect code, by owner and as trees.
   static let CODE: [String: BattleEdit] = [
      "logic.owners": { try LogicOwners.rows($0, kind: $1.maybe_text("kind")) },
      "logic.owner_text": { try LogicOwners.text($0, $1.text("ref")) },
      "logic.owner_ast": { try LogicOwners.tree($0, $1.text("ref")) },
      "logic.set_owner_text": { try LogicOwners.set_text($0, $1.text("ref"), $1.text("text")) },
      "logic.add_owner": {
         try LogicOwners.add($0, $1.text("kind"), $1.text("name"), file: $1.maybe_text("file"))
      },
      "logic.remove_owner": { try LogicOwners.remove($0, $1.text("ref")) },
      "logic.rename_owner": { try LogicOwners.rename($0, $1.text("ref"), to: $1.text("new")) },
      "logic.format_sources": { try LogicOwners.format($0, write: $1.flag("write")) },
      "logic.handlers": { try LogicOwners.handlers($0, $1.text("ref")) },
      "logic.name_lists": { project, _ in LogicNames.lists(project) },
      "logic.name_uses": { project, _ in try LogicReferences.names(project) },
      "logic.references": { try LogicReferences.follow($0, $1.texts("lists") ?? [], $1.text("name"), to: nil) },
      "logic.diagnostics": { project, _ in LogicCheck.of(project).problems },
      "logic.budgets": { try LogicCheck.budgets($0, $1.text("ref")) },
      "logic.statement_templates": { project, _ in LogicPalette.entries(project) },
      "logic.hook_catalog": { try LogicLanguage.hooks(of: $1.maybe_text("kind")) },
      "logic.point_catalog": { project, _ in try LogicLanguage.points(project) },
      "logic.function_catalog": { _, _ in LogicLanguage.FUNCTIONS },
      "logic.words": { _, _ in LogicLanguage.WORDS },
      "logic.tree_edit": { try edit_tree($0, $1) },
      "battle_context.names": { BattleContextEdits.names($0, $1.text("key")) },
      "battle_context.is_given": { BattleContextEdits.is_given($0, $1.text("key")) },
      "battle_context.uses": { try BattleContextEdits.uses($0, $1.text("key"), $1.text("name")) },
      "battle_context.set_names": { try BattleContextEdits.set($0, $1.text("key"), $1.texts("values")) },
      "battle_context.rename": {
         try BattleContextEdits.rename($0, $1.text("key"), $1.text("old"), to: $1.text("new"))
      },
      "battle_context.from_world": {
         try BattleContextEdits.take($0, from: $1["world"].object ?? JsonObject())
      },
      "battle_context.check_world": {
         BattleContextEdits.differences($0, from: $1["world"].object ?? JsonObject())
      },
   ]

   /// One change of an owner's tree at a statement chosen by its number.
   private static func edit_tree(_ project: BattleProject, _ given: BattleArguments) throws -> Any?
   {
      let tree = try LogicOwners.tree(project, given.text("ref"))
      let path = given["path"].array?.items ?? []
      let target = given["block"].array?.items ?? []
      var result: Any?

      switch given.text("what")
      {
         case "insert":
            let statement = try LogicTree.statement(given.text("text"))
            result = try LogicTree.insert(tree, statement, into: target, at: given.maybe_number("index"))

         case "delete":
            result = try LogicTree.delete(tree, path)

         case "move":
            result = try LogicTree.move(tree, path, by: given.number("delta"))

         case "move_to":
            result = try LogicTree.move(tree, path, to: target, at: given.maybe_number("index"))

         default:
            guard let node = try LogicTree.node(tree, path).object else
            {
               return nil
            }

            let fields = LogicTree.fields(of: node)

            guard !fields.isEmpty else
            {
               return nil
            }

            let field = fields[given.number("field") % fields.count]
            let before = try LogicTree.text(of: field, in: node)
            try LogicTree.set(tree, path, field, given.maybe_text("text") ?? before)
            result = [field.name, before]
      }

      try LogicOwners.set_tree(project, given.text("ref"), tree)
      return result
   }

   /// The record, how it is filled, and what the pools are.
   static let RECORD: [String: BattleEdit] = [
      "record.role_rows": { project, _ in RecordEdits.rows(project) },
      "record.role_texts": { project, _ in RecordEdits.rows(project).map { RecordEdits.transfer_text($0) } },
      "record.layout_report": { try RecordEdits.report($0, targets: $1.texts("targets")) },
      "record.stat_inputs": { project, _ in RecordEdits.stat_inputs(project) },
      "record.role_max": { RecordEdits.role_max($0, $1.text("name")) },
      "record.free_engine_roles": { project, _ in RecordEdits.free_engine_roles(project) },
      "record.stored_problem": { RecordEdits.computing_problem($0, $1.text("name")) },
      "record.set_move_slots": { try RecordEdits.set_move_slots($0, $1.number("value")) },
      "record.set_party_size": { try RecordEdits.set_party_size($0, $1.number("value")) },
      "record.add_engine_role": {
         try RecordEdits.add_engine_role($0, $1.text("name"), at: $1.maybe_number("index"),
                                         width: $1.maybe_number("width"), count: $1.maybe_number("count"))
      },
      "record.add_custom_role": {
         try RecordEdits.add_custom_role($0, $1.text("name"), width: $1.number("width"),
                                         count: $1.maybe_number("count"), default: $1.maybe_number("default"),
                                         at: $1.maybe_number("index"))
      },
      "record.remove_role": { try RecordEdits.remove($0, $1.text("name")) },
      "record.move_role_to": { try RecordEdits.move($0, $1.text("name"), to: $1.number("index")) },
      "record.move_role": { try RecordEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "record.rename_role": { try RecordEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "record.set_role": { try RecordEdits.set($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "record.set_stored": { try RecordEdits.set_stored($0, $1.text("name"), $1.flag("stored")) },
      "record.transfer_defaults": { project, _ in RecordEdits.transfer_defaults(project) },
      "record.set_transfer_default": {
         try RecordEdits.set_transfer_default($0, $1.text("stat"), $1.maybe_number("value"),
                                              role: $1.maybe_text("role"))
      },
      "progression.policy": { ProgressionEdits.policy($0, $1.text("part")) },
      "progression.set_policy": { try ProgressionEdits.set_policy($0, $1.text("key"), $1.maybe_text("value")) },
      "progression.compile_progress": { project, _ in ProgressionEdits.problems(project) },
      "progression.generation_rows": { project, _ in ProgressionEdits.rows(project) },
      "progression.role_choices": { project, _ in ProgressionEdits.role_choices(project) },
      "progression.derived_names": { project, _ in ProgressionEdits.expression_names(project) },
      "progression.add_entry": {
         try ProgressionEdits.add($0, $1.text("role"), $1.text("way"), at: $1.maybe_number("index"))
      },
      "progression.remove_entry": { try ProgressionEdits.remove($0, $1.number("index")) },
      "progression.move_entry_to": { try ProgressionEdits.move($0, $1.number("index"), to: $1.number("to")) },
      "progression.set_role": { try ProgressionEdits.set_role($0, $1.number("index"), $1.text("role")) },
      "progression.set_way": { try ProgressionEdits.set_way($0, $1.number("index"), $1.text("way")) },
      "progression.set_random": { try ProgressionEdits.set_random($0, $1.number("index"), $1["lo"], $1["hi"]) },
      "progression.set_order": { try ProgressionEdits.set_order($0, $1.number("index"), $1.maybe_text("order")) },
      "progression.set_constant": { try ProgressionEdits.set_constant($0, $1.number("index"), $1["value"]) },
      "progression.set_derived": {
         try ProgressionEdits.set_derived($0, $1.number("index"), $1.text("expr"), range: $1["rng"].present)
      },
      "progression.reset_generation": { project, _ in ProgressionEdits.reset(project) },
      "progression.preview": {
         try ProgressionEdits.preview($0, $1.number("index"), element: $1.maybe_number("element") ?? 0,
                                      species: $1.maybe_text("species"))
      },
      "resources.resource_rows": { project, _ in ResourceEdits.rows(project) },
      "resources.budget": { try ResourceEdits.budget($0, targets: $1.texts("targets")) },
      "resources.formula_count": { project, _ in ResourceEdits.formula_count(project) },
      "resources.pool_caps": { project, _ in ResourceEdits.pool_caps(project) },
      "resources.formula_choices": { project, _ in ResourceEdits.formula_choices(project) },
      "resources.role_choices": {
         ResourceEdits.role_choices($0, $1.text("scope"), current: $1.maybe_text("current"))
      },
      "resources.add_resource": {
         try ResourceEdits.add($0, $1.text("name"), $1.text("scope"), label: $1.maybe_text("label"),
                               stat: $1.maybe_text("stat"), base: $1.maybe_text("base"), at: $1.maybe_number("index"))
      },
      "resources.remove_resource": { try ResourceEdits.remove($0, $1.text("name")) },
      "resources.move_resource": { try ResourceEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "resources.rename_resource": { try ResourceEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "resources.set_scope": { try ResourceEdits.set_scope($0, $1.text("name"), $1.text("scope")) },
      "resources.set_resource": { try ResourceEdits.set($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "resources.cost_of": { MoveCosts.cost($0, $1.text("move")) },
      "resources.cost_rows": { try MoveCosts.rows($0, $1.text("move")) },
      "resources.base_rows": { try MoveCosts.bases($0, $1.text("move")) },
      "resources.set_cost": { try MoveCosts.set($0, $1.text("move"), $1.text("resource"), $1["amount"]) },
      "resources.reset_cost": { try MoveCosts.reset($0, $1.text("move")) },
   ]

   /// The turn and the formats.
   static let TURN: [String: BattleEdit] = [
      "turn.turn_value": { project, _ in
         let (value, defaults) = TurnEdits.turn(project)
         return [value, defaults.sorted()] as [Any]
      },
      "turn.phase_note": { TurnEdits.note(of: $1.text("run")) },
      "turn.set_bracket": { try TurnEdits.set_bracket($0, $1.text("name"), $1["value"]) },
      "turn.set_choice": { try TurnEdits.set_choice($0, $1.text("key"), $1.maybe_text("value")) },
      "turn.set_effect_order": { try TurnEdits.set_effect_order($0, $1.texts("order")) },
      "turn.move_source": { try TurnEdits.move_source($0, $1.text("name"), by: $1.number("delta")) },
      "turn.phase_rows": { project, _ in TurnEdits.phases(project) },
      "turn.add_phase": { try TurnEdits.add_phase($0, $1.text("run"), at: $1.maybe_number("index")) },
      "turn.remove_phase": { try TurnEdits.remove_phase($0, $1.number("index")) },
      "turn.move_phase_to": { try TurnEdits.move_phase($0, $1.number("index"), to: $1.number("to")) },
      "turn.set_phase_sources": { try TurnEdits.set_sources($0, $1.number("index"), $1.texts("names")) },
      "turn.set_phase_each": { try TurnEdits.set_each($0, $1.number("index"), $1.maybe_text("each")) },
      "turn.reset": { try TurnEdits.reset($0, $1.text("key")) },
      "turn.format_rows": { project, _ in FormatEdits.rows(project) },
      "turn.add_format": {
         try FormatEdits.add($0, $1.text("name"), copy_of: $1.maybe_text("copy_of"), at: $1.maybe_number("index"))
      },
      "turn.remove_format": { try FormatEdits.remove($0, $1.text("name")) },
      "turn.set_sides": { try FormatEdits.set_sides($0, $1.text("name"), $1.numbers("counts") ?? []) },
      "turn.set_place": {
         try FormatEdits.set_place($0, $1.text("name"), FormatEdits.PlaceKind(rawValue: $1.text("what")) ?? .position,
                                   $1.number("index"), x: $1.number("x"), y: $1.number("y"))
      },
      "turn.clear_stands": { try FormatEdits.clear_stands($0, $1.text("name")) },
      "turn.set_format_field": { try FormatEdits.set($0, $1.text("name"), $1.text("key"), $1["value"]) },
   ]
}
