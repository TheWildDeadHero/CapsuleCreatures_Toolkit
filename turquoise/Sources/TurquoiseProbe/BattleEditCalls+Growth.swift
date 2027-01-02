@testable import TurquoiseCore

/// Transformations, forms, passive slots and AI profiles.
extension BattleEditCalls
{
   private static func pairs(_ value: Json) -> [(String, Json)] { value.object.map { Array($0.entries) } ?? [] }

   static let GROWTH: [String: BattleEdit] = [
      "species_growth.triggers": { _, _ in GrowthEdits.TRIGGERS },
      "species_growth.base_form": { _, _ in FormEdits.BASE_FORM },
      "species_growth.form_names": { project, _ in FormEdits.names(project) },
      "species_growth.transforms": { try GrowthEdits.rows($0, $1.text("species")) },
      "species_growth.forms": { try FormEdits.rows($0, $1.text("species")) },
      "species_growth.form": { try FormEdits.form($0, $1.text("species"), $1.text("name")) },
      "species_growth.yields": { try GrowthEdits.yields($0, $1.text("species")) },
      "species_growth.form_users": { try FormEdits.users($0, $1.text("name")) },
      "species_growth.form_removal_warning": {
         try FormEdits.removal_warning($0, $1.text("species"), $1.text("name"))
      },
      "species_growth.preview": {
         try GrowthPreview.result($0, $1.text("species"), pairs($1["roles"]), $1.text("trigger"),
                                  item: $1.maybe_text("item"), context: pairs($1["context"]))
      },
      "species_growth.training_preview": {
         try GrowthPreview.training($0, foe: $1.text("foe"), level: $1.number("level"), $1.numbers("training"))
      },
      "species_growth.add_transform": {
         try GrowthEdits.add($0, $1.text("species"), into: $1.text("into"), when: $1.text("when"), on: $1.texts("on"),
                             takes_item: $1.flag("takes_item"), also: $1.maybe_text("also"),
                             at: $1.maybe_number("index"))
      },
      "species_growth.remove_transform": { try GrowthEdits.remove($0, $1.text("species"), $1.number("index")) },
      "species_growth.move_transform": {
         try GrowthEdits.move($0, $1.text("species"), $1.number("index"), by: $1.number("delta"))
      },
      "species_growth.set_transform": {
         try GrowthEdits.set($0, $1.text("species"), $1.number("index"), $1.text("field"), $1["value"])
      },
      "species_growth.add_form": {
         try FormEdits.add($0, $1.text("species"), $1.text("name"), when: $1.maybe_text("when"), on: $1.texts("on"),
                           overrides: pairs($1["overrides"]))
      },
      "species_growth.remove_form": { try FormEdits.remove($0, $1.text("species"), $1.text("name")) },
      "species_growth.rename_form": {
         try FormEdits.rename($0, $1.text("species"), $1.text("old"), to: $1.text("new"))
      },
      "species_growth.set_form": {
         try FormEdits.set($0, $1.text("species"), $1.text("name"), $1.text("field"), $1["value"])
      },
      "species_growth.set_yield": {
         try GrowthEdits.set_yield($0, $1.text("species"), $1.text("stat"), $1.maybe_number("value"))
      },
      "passive_slots.slot_names": { project, _ in PassiveSlotEdits.names(project) },
      "passive_slots.slot_count": { project, _ in PassiveSlotEdits.names(project).count },
      "passive_slots.max_slots": { try PassiveSlotEdits.most($1.texts("targets")) },
      "passive_slots.selector_max": { project, _ in PassiveSlotEdits.selector_max(project) },
      "passive_slots.slot_rows": { project, _ in PassiveSlotEdits.rows(project) },
      "passive_slots.users": { try PassiveSlotEdits.users($0, $1.text("name")) },
      "passive_slots.budget_text": { project, _ in try PassiveSlotEdits.budget(project) },
      "passive_slots.saved_records_warning": {
         try PassiveSlotEdits.saved_records_warning($0, $1.text("name"), moving: $1.maybe_number("delta"))
      },
      "passive_slots.add_slot": {
         try PassiveSlotEdits.add($0, $1.text("name"), rolled: $1.flag("rolled"), at: $1.maybe_number("index"))
      },
      "passive_slots.remove_slot": { try PassiveSlotEdits.remove($0, $1.text("name")) },
      "passive_slots.rename_slot": { try PassiveSlotEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "passive_slots.move_slot": { try PassiveSlotEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "passive_slots.set_rolled": { try PassiveSlotEdits.set_rolled($0, $1.text("name"), $1.flag("rolled")) },
   ]

   private static func list(_ given: BattleArguments) -> AiEdits.List { AiEdits.List(rawValue: given.text("which"))! }

   static let AI: [String: BattleEdit] = [
      "ai.profile_names": { project, _ in AiEdits.names(project) },
      "ai.default_name": { project, _ in AiEdits.default_name(project) },
      "ai.flag_parties": { project, _ in AiEdits.flag_parties(project) },
      "ai.users": { AiEdits.users($0, $1.text("name")) },
      "ai.item_choices": { project, _ in AiEdits.item_choices(project) },
      "ai.hook_entry": { _, _ in
         let hook = AiEdits.hook
         return JsonObject([("name", .string(hook.name)), ("binds", .string(hook.binds)),
                            ("results", .int(hook.results.count))])
      },
      "ai.rule_kinds": { _, given in list(given).rules },
      "ai.rule_args": { _, given in
         try AiEdits.arguments(list(given), given.text("rule")).map { argument -> [Json] in
            [.string(argument.name), .int(argument.range.lo), .int(argument.range.hi), .optional(argument.missing)]
         }
      },
      "ai.rule_rows": { try AiEdits.rules($0, $1.text("name"), list($1)) },
      "ai.add_profile": {
         try AiEdits.add($0, $1.text("name"), like: $1.maybe_text("like"), at: $1.maybe_number("at"))
      },
      "ai.remove_profile": { try AiEdits.remove($0, $1.text("name")) },
      "ai.rename_profile": { try AiEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "ai.move_profile": { try AiEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "ai.set_default": { try AiEdits.set_default($0, $1.text("name")) },
      "ai.add_rule": {
         try AiEdits.add_rule($0, $1.text("name"), $1.text("rule"), list($1), at: $1.maybe_number("at"),
                              numbers: pairs($1["args"]).map { ($0, $1.integer ?? 0) }, item: $1.maybe_text("item"))
      },
      "ai.remove_rule": { try AiEdits.remove_rule($0, $1.text("name"), $1.number("index"), list($1)) },
      "ai.move_rule": {
         try AiEdits.move_rule($0, $1.text("name"), $1.number("index"), by: $1.number("delta"), list($1))
      },
      "ai.set_rule_arg": {
         try AiEdits.set_number($0, $1.text("name"), $1.number("index"), $1.text("arg"), $1.maybe_number("value"),
                                list($1))
      },
      "ai.set_rule_item": { try AiEdits.set_item($0, $1.text("name"), $1.number("index"), $1.text("item")) },
      "ai.migrate_flags": { project, _ in try AiEdits.migrate_flags(project) },
   ]
}
