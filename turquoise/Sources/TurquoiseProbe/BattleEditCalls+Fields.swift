@testable import TurquoiseCore

/// Items, shops, messages, holders, conditions and flags; the rules of the field; previews.
extension BattleEditCalls
{
   static let ITEMS: [String: BattleEdit] = [
      "inventory.fields_of": { try InventoryEdits.fields($0, of: $1.text("name")) },
      "inventory.set_item_field": { try InventoryEdits.set($0, $1.text("name"), $1.text("field"), $1["value"]) },
      "inventory.use_logic": { InventoryEdits.use_logic($0, $1.text("name")) },
      "inventory.add_use_handler": { try InventoryEdits.add_use_handler($0, $1.text("name"), $1.text("hook")) },
      "inventory.shops": { project, _ in ShopEdits.shops(project) },
      "inventory.shop_names": { project, _ in ShopEdits.names(project) },
      "inventory.add_shop": { try ShopEdits.add($0, $1.text("name")) },
      "inventory.remove_shop": { try ShopEdits.remove($0, $1.text("name")) },
      "inventory.rename_shop": { try ShopEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "inventory.add_shop_item": {
         try ShopEdits.add_item($0, $1.text("shop"), $1.text("item"), at: $1.maybe_number("index"))
      },
      "inventory.remove_shop_item": { try ShopEdits.remove_item($0, $1.text("shop"), $1.text("item")) },
      "messages.given": { project, _ in MessageEdits.given(project) },
      "messages.game_keys": { project, _ in MessageEdits.game_keys(project) },
      "messages.kind_of": { MessageEdits.kind(of: $1.text("key")).rawValue },
      "messages.args_of": { MessageEdits.arguments($0, of: $1.text("key")) },
      "messages.rows": { project, _ in MessageEdits.rows(project) },
      "messages.absent_optional": { project, _ in MessageEdits.absent_optional(project) },
      "messages.text_problem": { MessageEdits.text_problem($0, $1.text("key"), $1.text("text")) },
      "messages.key_problem": { MessageEdits.key_problem($0, $1.text("key")) },
      "messages.uses": { try MessageEdits.uses($0, $1.text("key")) },
      "messages.set_text": { try MessageEdits.set_text($0, $1.text("key"), $1.text("text")) },
      "messages.add": { try MessageEdits.add($0, $1.text("key"), text: $1.maybe_text("text")) },
      "messages.remove": { try MessageEdits.remove($0, $1.text("key")) },
      "messages.rename": { try MessageEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "holders.holder_rows": { try HolderEdits.rows($0, $1.text("key")) },
      "holders.set_announce": { try HolderEdits.set_announce($0, $1.text("key"), $1.text("name"), $1.flag("on")) },
      "holders.point_choices": { try HolderEdits.point_choices($0, $1.text("key")) },
      "holders.handlers": { try HolderEdits.handlers($0, $1.text("key"), $1.text("name")) },
      "holders.code_problem": {
         try HolderEdits.code_problem($1.text("key"), $1.text("name"), $1.text("point"), $1.text("code"))
      },
      "holders.add_handler": {
         try HolderEdits.add_handler($0, $1.text("key"), $1.text("name"), $1.text("point"),
                                  code: $1.maybe_text("code") ?? HolderEdits.NEW_CODE,
                                  choices: $1["choices"].array?.texts, at: $1.maybe_number("index"))
      },
      "holders.set_handler": {
         try HolderEdits.set_handler($0, $1.text("key"), $1.text("name"), $1.number("index"),
                                  point: $1.maybe_text("point"), code: $1.maybe_text("code"),
                                  choices: $1["choices"].array?.texts)
      },
      "holders.remove_handler": {
         try HolderEdits.remove_handler($0, $1.text("key"), $1.text("name"), $1.number("index"))
      },
      "holders.move_handler": {
         try HolderEdits.move_handler($0, $1.text("key"), $1.text("name"), $1.number("index"), by: $1.number("delta"))
      },
      "unowned_items.describe": { try UnownedItemEdits.describe($0, $1.text("species")) },
      "unowned_items.table": { project, _ in UnownedItemEdits.table(project) },
      "unowned_items.draw_text": { project, _ in UnownedItemEdits.draw_text(project) },
      "unowned_items.draw_lines": { project, _ in UnownedItemEdits.draw_lines(project) },
      "unowned_items.set_item": {
         try UnownedItemEdits.set_item($0, $1.text("species"), $1.text("item"), chance: $1["chance"])
      },
      "unowned_items.remove_item": { try UnownedItemEdits.remove_item($0, $1.text("species"), $1.text("item")) },
      "unowned_items.move_item": {
         try UnownedItemEdits.move_item($0, $1.text("species"), $1.text("item"), by: $1.number("offset"))
      },
      "unowned_items.roll": { project, _ in
         let roll = UnownedItemEdits.roll(project)
         return JsonObject([("out_of", roll.out_of), ("empty", roll.empty)])
      },
      "unowned_items.set_roll": {
         try UnownedItemEdits.set_roll($0, out_of: $1.maybe_number("out_of"), empty: $1.maybe_text("empty"))
      },
   ]

   private static func list(_ given: BattleArguments) -> FlagEdits.List
   {
      return FlagEdits.List(rawValue: given.text("which"))!
   }

   static let CONDITIONS: [String: BattleEdit] = [
      "conditions.template_slots": { ConditionEdits.template_slots($1.text("kind")) },
      "conditions.fixed_slots": { ConditionEdits.fixed_slots($1.text("kind")) },
      "conditions.messages": { project, _ in ConditionEdits.messages(project) },
      "conditions.names": { try ConditionEdits.names($0, $1.text("kind")) },
      "conditions.record": { try ConditionEdits.record($0, $1.text("kind"), $1.text("name")) },
      "conditions.texts_of": {
         try ConditionEdits.texts($0, $1.text("kind"), $1.text("name")).map { [$0.slot, $0.value] as [Any] }
      },
      "conditions.budget": { project, _ in ConditionEdits.budget(project) },
      "conditions.text_problem": { ConditionEdits.text_problem($0, $1.text("kind"), $1.text("text")) },
      "conditions.add_record": {
         try ConditionEdits.add($0, $1.text("kind"), $1.text("name"), at: $1.maybe_number("index"))
      },
      "conditions.uses": { try ConditionEdits.uses($0, $1.text("kind"), $1.text("name")).sorted(by: before) },
      "conditions.remove_record": { try ConditionEdits.remove($0, $1.text("kind"), $1.text("name")) },
      "conditions.rename_record": {
         try ConditionEdits.rename($0, $1.text("kind"), $1.text("old"), to: $1.text("new"))
      },
      "conditions.move_record": {
         try ConditionEdits.move($0, $1.text("kind"), $1.text("name"), by: $1.number("delta"))
      },
      "conditions.set_field": {
         try ConditionEdits.set($0, $1.text("kind"), $1.text("name"), $1.text("key"), $1["value"])
      },
      "conditions.set_text": {
         try ConditionEdits.set_text($0, $1.text("kind"), $1.text("name"), $1.text("slot"), $1["value"])
      },
      "flags.names": { FlagEdits.names($0, list($1)) },
      "flags.uses": { try FlagEdits.uses($0, list($1), $1.text("name")) },
      "flags.use_counts": { try FlagEdits.use_counts($0, list($1)) },
      "flags.add_name": { try FlagEdits.add($0, list($1), $1.text("name"), at: $1.maybe_number("index")) },
      "flags.remove_name": { try FlagEdits.remove($0, list($1), $1.text("name")) },
      "flags.rename_name": { try FlagEdits.rename($0, list($1), $1.text("old"), to: $1.text("new")) },
      "flags.move_name": { try FlagEdits.move($0, list($1), $1.text("name"), by: $1.number("delta")) },
      "flags.weather_suppress_tag": { project, _ in FlagEdits.weather_suppress_tag(project) },
      "flags.set_weather_suppress_tag": { try FlagEdits.set_weather_suppress_tag($0, $1.maybe_text("name")) },
   ]

   /// Whether a text comes first by its characters' numbers.
   private static func before(_ a: String, _ b: String) -> Bool
   {
      return a.unicodeScalars.lexicographicallyPrecedes(b.unicodeScalars)
   }

   static let FIELD: [String: BattleEdit] = [
      "delayed_hits.hit_names": { project, _ in DelayedHitEdits.names(project) },
      "delayed_hits.users": { try DelayedHitEdits.RECORDS.users($0, $1.text("name")) },
      "delayed_hits.hit_rows": { project, _ in try DelayedHitEdits.rows(project) },
      "delayed_hits.compile_check": { project, _ in DelayedHitEdits.problem(project) },
      "delayed_hits.add_hit": { try DelayedHitEdits.add($0, $1.text("name"), at: $1.maybe_number("at")) },
      "delayed_hits.remove_hit": { try DelayedHitEdits.remove($0, $1.text("name")) },
      "delayed_hits.rename_hit": { try DelayedHitEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "delayed_hits.move_hit": { try DelayedHitEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "delayed_hits.set_at_use": { try DelayedHitEdits.set_at_use($0, $1.text("name"), $1.texts("values") ?? []) },
      "delayed_hits.set_flag": {
         try DelayedHitEdits.set_flag($0, $1.text("name"), $1.text("flag"), $1.flag("value"))
      },
      "delayed_hits.set_accuracy": { try DelayedHitEdits.set_accuracy($0, $1.text("name"), $1.number("accuracy")) },
      "delayed_hits.set_miss_message": {
         try DelayedHitEdits.set_miss_message($0, $1.text("name"), $1.text("message"))
      },
      "step_effects.effect_names": { project, _ in StepEffectEdits.names(project) },
      "step_effects.users": { try StepEffectEdits.RECORDS.users($0, $1.text("name")) },
      "step_effects.message_choices": { project, _ in StepEffectEdits.message_choices(project) },
      "step_effects.script_choices": { project, _ in StepEffectEdits.script_choices(project) },
      "step_effects.effect_rows": { project, _ in try StepEffectEdits.rows(project) },
      "step_effects.compile_check": { project, _ in StepEffectEdits.problem(project) },
      "step_effects.add_effect": {
         try StepEffectEdits.add($0, $1.text("name"), every: $1.maybe_number("every") ?? StepEffectEdits.DEFAULT_EVERY,
                                 at: $1.maybe_number("at"))
      },
      "step_effects.remove_effect": { try StepEffectEdits.remove($0, $1.text("name")) },
      "step_effects.rename_effect": { try StepEffectEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "step_effects.move_effect": { try StepEffectEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "step_effects.set_label": { try StepEffectEdits.set_label($0, $1.text("name"), $1.text("label")) },
      "step_effects.set_every": { try StepEffectEdits.set_every($0, $1.text("name"), $1.number("every")) },
      "step_effects.set_damage": { try StepEffectEdits.set_damage($0, $1.text("name"), $1.text("damage")) },
      "step_effects.set_message": {
         try StepEffectEdits.set_message($0, $1.text("name"), $1.text("moment"), $1.maybe_text("message"))
      },
      "step_effects.set_script": { try StepEffectEdits.set_script($0, $1.text("name"), $1.maybe_text("script")) },
      "step_effects.step_handlers": { project, _ in try StepEffectEdits.handlers(project) },
      "field_effects.effect_names": { project, _ in FieldEffectEdits.names(project) },
      "field_effects.users": { try FieldEffectEdits.RECORDS.users($0, $1.text("name")) },
      "field_effects.effect_rows": { project, _ in try FieldEffectEdits.rows(project) },
      "field_effects.compile_check": { project, _ in FieldEffectEdits.problem(project) },
      "field_effects.add_effect": {
         try FieldEffectEdits.add($0, $1.text("name"), unit: $1.maybe_text("unit") ?? FieldEffectEdits.UNITS[0],
                                  at: $1.maybe_number("at"))
      },
      "field_effects.remove_effect": { try FieldEffectEdits.remove($0, $1.text("name")) },
      "field_effects.rename_effect": { try FieldEffectEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "field_effects.move_effect": { try FieldEffectEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "field_effects.set_label": { try FieldEffectEdits.set_label($0, $1.text("name"), $1.text("label")) },
      "field_effects.set_unit": { try FieldEffectEdits.set_unit($0, $1.text("name"), $1.text("unit")) },
      "field_effects.set_stack": { try FieldEffectEdits.set_stack($0, $1.text("name"), $1.text("stack")) },
      "field_effects.set_expiry": { try FieldEffectEdits.set_expiry($0, $1.text("name"), $1.text("message")) },
      "field_effects.set_persists": { try FieldEffectEdits.set_persists($0, $1.text("name"), $1.flag("persists")) },
      "field_effects.item_field_effect": {
         try FieldEffectEdits.of_item($0, $1.text("item")).map { [$0.effect, $0.amount] }
      },
      "field_effects.set_item_field_effect": {
         try FieldEffectEdits.set_for_item($0, $1.text("item"), $1.text("effect"), amount: $1.number("amount"))
      },
   ]

   static let FIELD_RULES: [String: BattleEdit] = [
      "field_actions.action_names": { project, _ in FieldActionEdits.names(project) },
      "field_actions.action_rows": { project, _ in FieldActionEdits.rows(project) },
      "field_actions.compile_check": { project, _ in FieldActionEdits.problem(project) },
      "field_actions.target_choices": { FieldActionEdits.target_choices($0, $1.text("kind")) },
      "field_actions.script_names": { project, _ in FieldActionEdits.script_names(project) },
      "field_actions.requirement_words": { project, _ in FieldActionEdits.requirement_words(project) },
      "field_actions.check_requirement": {
         FieldActionEdits.requirement_problem($0, $1.text("name"), $1.text("text"))
      },
      "field_actions.preview": {
         try FieldActionEdits.preview($0, FieldActionEdits.party_records($0, $1.text("party")))
      },
      "field_actions.party_records": { try FieldActionEdits.party_records($0, $1.text("party_name")) },
      "field_actions.add_action": {
         try FieldActionEdits.add($0, $1.text("name"), script: $1.text("script"),
                                  target: $1.maybe_text("target") ?? FieldActionEdits.MENU_TARGET,
                                  target_name: $1.maybe_text("target_name"), at: $1.maybe_number("at"))
      },
      "field_actions.remove_action": { try FieldActionEdits.remove($0, $1.text("name")) },
      "field_actions.rename_action": { try FieldActionEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "field_actions.move_action": { try FieldActionEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "field_actions.set_label": { try FieldActionEdits.set_label($0, $1.text("name"), $1.text("label")) },
      "field_actions.set_requires": { try FieldActionEdits.set_requires($0, $1.text("name"), $1.text("text")) },
      "field_actions.set_target": {
         try FieldActionEdits.set_target($0, $1.text("name"), $1.text("kind"), $1.maybe_text("target_name"))
      },
      "field_actions.set_ask": { try FieldActionEdits.set_ask($0, $1.text("name"), $1.flag("ask")) },
      "field_actions.set_prompt": { try FieldActionEdits.set_prompt($0, $1.text("name"), $1.text("prompt")) },
      "field_actions.set_script": { try FieldActionEdits.set_script($0, $1.text("name"), $1.text("script")) },
      "encounter_rules.lead_when": { project, _ in EncounterRuleEdits.rule(project, .lead) },
      "encounter_rules.hook_lead_when": { project, _ in EncounterRuleEdits.rule(project, .hook_member) },
      "encounter_rules.describe": { project, _ in EncounterRuleEdits.describe(project, .lead) },
      "encounter_rules.describe_hooks": { project, _ in EncounterRuleEdits.describe(project, .hook_member) },
      "encounter_rules.set_lead": { try EncounterRuleEdits.set_rule($0, .lead, $1.text("when")) },
      "encounter_rules.clear_lead": { project, _ in try EncounterRuleEdits.set_rule(project, .lead, nil) },
      "encounter_rules.set_hook_lead": { try EncounterRuleEdits.set_rule($0, .hook_member, $1.text("when")) },
      "encounter_rules.clear_hook_lead": { project, _ in try EncounterRuleEdits.set_rule(project, .hook_member, nil) },
      "encounter_rules.encounter_handlers": { project, _ in try EncounterRuleEdits.handlers(project) },
      "encounter_rules.encounter_pipelines": { project, _ in try EncounterRuleEdits.pipelines(project) },
      "encounter_rules.add_global_rule": { try EncounterRuleEdits.add_global_rule($0, $1.text("name")) },
      "encounter_rules.lead_preview": {
         try EncounterRuleEdits.preview($0, $1.text("party_name"), $1.flag("hooks") ? .hook_member : .lead)
      },
      "record_preview.input_roles": { project, _ in RecordPreview.input_roles(project) },
      "record_preview.role_max": { try RecordPreview.role_max($0, $1.text("role")) },
      "record_preview.derived_rows": {
         try RecordPreview.derived_rows($0, $1.maybe_text("species"),
                                        $1["values"].object.map { Array($0.entries) } ?? [])
      },
      "record_preview.transfer_preview": {
         try TransferPreview($0, $1.maybe_text("species"), $1["values"].object.map { Array($0.entries) } ?? [],
                             from: $1.maybe_text("sender"))
      },
   ]
}
