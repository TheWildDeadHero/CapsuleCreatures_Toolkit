@testable import TurquoiseCore

/// Species fields, changes of species, training, recruiting, pockets and storage.
extension BattleEditCalls
{
   static let SPECIES_RULES: [String: BattleEdit] = [
      "species_fields.is_stated": { project, _ in SpeciesFieldEdits.is_stated(project) },
      "species_fields.field_names": { project, _ in SpeciesFieldEdits.names(project) },
      "species_fields.users": { SpeciesFieldEdits.users($0, $1.text("name")) },
      "species_fields.readers": { try SpeciesFieldEdits.readers($0, $1.text("name")) },
      "species_fields.field_rows": { project, _ in try SpeciesFieldEdits.rows(project) },
      "species_fields.values_of": { try SpeciesFieldEdits.values($0, of: $1.text("species")) },
      "species_fields.compile_check": { project, _ in SpeciesFieldEdits.problem(project) },
      "species_fields.add_field": {
         try SpeciesFieldEdits.add($0, $1.text("name"), width: $1.number("width"), default: $1.maybe_number("default"),
                                   at: $1.maybe_number("index"))
      },
      "species_fields.remove_field": { try SpeciesFieldEdits.remove($0, $1.text("name")) },
      "species_fields.rename_field": { try SpeciesFieldEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "species_fields.move_field": { try SpeciesFieldEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "species_fields.set_field": { try SpeciesFieldEdits.set($0, $1.text("name"), $1.text("key"), $1["value"]) },
      "species_fields.set_value": {
         try SpeciesFieldEdits.set_value($0, $1.text("species"), $1.text("name"), $1["value"])
      },
      "species_fields.set_values": { try SpeciesFieldEdits.set_values($0, $1.text("name"), $1.texts("values") ?? []) },
      "species_fields.rename_value": {
         try SpeciesFieldEdits.rename_value($0, $1.text("name"), $1.text("old"), to: $1.text("new"))
      },
      "transformation.transformation": { project, _ in TransformationEdits.section(project) },
      "transformation.compile_check": { project, _ in TransformationEdits.problem(project) },
      "transformation.context_rows": { project, _ in TransformationEdits.contexts(project) },
      "transformation.context_names": { project, _ in TransformationEdits.context_names(project) },
      "transformation.form_role_choices": { project, _ in TransformationEdits.form_role_choices(project) },
      "transformation.rule_rows": { project, _ in TransformationEdits.rules(project) },
      "transformation.set_transformation": { try TransformationEdits.set($0, $1.text("field"), $1["value"]) },
      "transformation.add_context": {
         try TransformationEdits.add_context($0, $1.text("name"), values: $1.texts("values"), range: $1.numbers("rng"),
                                             default: $1["default"].present)
      },
      "transformation.remove_context": { try TransformationEdits.remove_context($0, $1.text("name")) },
      "transformation.set_context": {
         try TransformationEdits.set_context($0, $1.text("name"), $1.text("field"), $1["value"])
      },
      "transformation.context_order_warning": {
         TransformationEdits.order_warning($0, $1.text("name"), $1.texts("values") ?? [])
      },
      "transformation.training": { project, _ in TrainingEdits.section(project) },
      "transformation.stat_cap_max": { project, _ in TrainingEdits.stat_cap_max(project) },
      "transformation.gain_formulas": { project, _ in TrainingEdits.gain_formulas(project) },
      "transformation.training_points": { project, _ in TrainingEdits.points(project) },
      "transformation.enable_training": { try TrainingEdits.enable($0, gain: $1.text("gain")) },
      "transformation.disable_training": { project, _ in try TrainingEdits.disable(project) },
      "transformation.set_training": { try TrainingEdits.set($0, $1.text("field"), $1["value"]) },
      "transformation.set_yield_field": { try TrainingEdits.set_yield($0, $1.text("stat"), $1.maybe_text("field")) },
   ]

   static let RECRUITING: [String: BattleEdit] = [
      "recruit.is_stated": { project, _ in RecruitEdits.is_stated(project) },
      "recruit.given": { project, _ in RecruitEdits.given(project) },
      "recruit.status_names": { project, _ in RecruitEdits.status_names(project) },
      "recruit.rate_choices": { project, _ in RecruitEdits.rate_choices(project) },
      "recruit.role_choices": { project, _ in RecruitEdits.role_choices(project) },
      "recruit.message_choices": { project, _ in RecruitEdits.message_choices(project) },
      "recruit.section": { project, _ in RecruitEdits.section(project) },
      "recruit.has_pipeline": { project, _ in RecruitEdits.has_pipeline(project) },
      "recruit.enable": { try RecruitEdits.enable($0, checks: $1.maybe_number("checks") ?? RecruitEdits.NEW_CHECKS) },
      "recruit.disable": { project, _ in try RecruitEdits.disable(project) },
      "recruit.set_field": { try RecruitEdits.set($0, $1.text("field"), $1["value"]) },
      "recruit.set_status_bonus": {
         try RecruitEdits.set_status_bonus($0, $1.text("status"), $1.maybe_number("value"))
      },
      "recruit.set_keep": { try RecruitEdits.set_keep($0, $1.texts("kept") ?? []) },
      "recruit.set_refusal_consumes": { try RecruitEdits.set_refusal_consumes($0, $1.texts("refused") ?? []) },
      "recruit.set_message": { try RecruitEdits.set_message($0, $1.text("moment"), $1.maybe_text("key")) },
      "recruit.set_break_free": { try RecruitEdits.set_break_free($0, $1.texts("keys") ?? []) },
      "recruit.add_pipeline": { project, _ in try RecruitEdits.add_pipeline(project) },
      "recruit.odds": { project, given in
         let inputs = given["inputs"].object?.entries.compactMap { key, value in value.whole.map { (key, $0) } } ?? []
         return try RecruitEdits.odds(project, Dictionary(uniqueKeysWithValues: inputs))
      },
      "recruit.species_rate": { try RecruitEdits.species_rate($0, $1.text("species")) },
      "recruit.recruit_bonus": { RecruitEdits.call($0, $1.text("item"))?.bonus },
      "recruit.recruit_rate": { RecruitEdits.call($0, $1.text("item"))?.rate },
      "recruit.recruit_items": { project, _ in RecruitEdits.items(project) },
      "recruit.set_recruit_logic": {
         try RecruitEdits.set_logic($0, $1.text("item"), bonus: $1.number("bonus"), rate: $1.maybe_number("rate"))
      },
      "pockets.max_pockets": { try PocketEdits.max_pockets($1.texts("targets")) },
      "pockets.max_slots": { try PocketEdits.max_slots($1.texts("targets")) },
      "pockets.is_stated": { project, _ in PocketEdits.is_stated(project) },
      "pockets.pocket_names": { project, _ in PocketEdits.names(project) },
      "pockets.users": { try PocketEdits.users($0, $1.text("name")) },
      "pockets.rows": { project, _ in PocketEdits.rows(project) },
      "pockets.slot_count": { project, _ in PocketEdits.slot_count(project) },
      "pockets.compile_check": { PocketEdits.problem($0, targets: $1.texts("targets")) },
      "pockets.add_pocket": {
         try PocketEdits.add($0, $1.text("name"), label: $1.maybe_text("label"),
                             capacity: $1.maybe_number("capacity") ?? PocketEdits.NEW_CAPACITY,
                             at: $1.maybe_number("index"))
      },
      "pockets.remove_pocket": { try PocketEdits.remove($0, $1.text("name")) },
      "pockets.rename_pocket": { try PocketEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "pockets.move_pocket": { try PocketEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "pockets.set_field": { try PocketEdits.set($0, $1.text("name"), $1.text("field"), $1["value"]) },
      "pockets.move_items": { try PocketEdits.move_items($0, from: $1.text("old"), to: $1.maybe_text("new")) },
      "pockets.budget": {
         let budget = try PocketEdits.budget($0, targets: $1.texts("targets"))
         return [budget.text, budget.is_over] as [Any]
      },
      "storage.is_stated": { project, _ in StorageEdits.is_stated(project) },
      "storage.section": { project, _ in StorageEdits.section(project) },
      "storage.box_names": { project, _ in StorageEdits.box_names(project) },
      "storage.rows": { project, _ in StorageEdits.rows(project) },
      "storage.slot_count": { project, _ in StorageEdits.slot_count(project) },
      "storage.budget": {
         let budget = try StorageEdits.budget($0, targets: $1.texts("targets"))
         return [budget.text, budget.is_over] as [Any]
      },
      "storage.enable": {
         try StorageEdits.enable($0, count: $1.maybe_number("count") ?? StorageEdits.NEW_COUNT,
                                 size: $1.maybe_number("size") ?? StorageEdits.NEW_SIZE)
      },
      "storage.disable": { project, _ in try StorageEdits.disable(project) },
      "storage.set_field": { try StorageEdits.set($0, $1.text("field"), $1["value"]) },
      "storage.set_names": {
         try $1.maybe_text("names").map { [project = $0] in try StorageEdits.set_names(project, pattern: $0) } ??
            StorageEdits.set_names($0, $1.texts("names") ?? [])
      },
      "storage.rename_box": { try StorageEdits.rename($0, box: $1.number("index"), to: $1.text("name")) },
   ]
}
