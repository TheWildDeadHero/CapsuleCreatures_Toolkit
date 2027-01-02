@testable import TurquoiseCore

/// The ways to combine creatures.
extension BattleEditCalls
{
   /// A text or a list of texts.
   private static func texts(_ value: Json) -> [String]? { value.text.map { [$0] } ?? value.array?.texts }

   private static func parts(_ value: Json) -> [(String, Json)] { value.object.map { Array($0.entries) } ?? [] }

   private static func all_texts(_ project: BattleProject, _ name: String) throws -> [String: Any]
   {
      let method = try CombineEdits.method(project, name)
      let slots = CombineEdits.slots(of: method)
      let count = CombineEdits.count(of: method)

      return ["rules": CombineRuleEdits.rules(of: method).map(CombineText.line(of:)),
              "lists": CombineListEdits.lists(of: method).map(CombineText.line(ofList:)),
              "items": slots.map(CombineText.items(of:)),
              "names": CombineListEdits.lists(of: method).map { CombineText.names($0["names"]) },
              "choices": slots.filter(CombineSlotEdits.is_item).map { CombineSlotEdits.item_choices(project, $0) },
              "kinds": CombineRuleEdits.rules(of: method).map(CombineRuleEdits.kind(of:)),
              "roles": CombineEdits.record_roles(of: method), "offers": CombineEdits.offers_results(method),
              "from_boxes": CombineEdits.takes_from_boxes(method), "count": [count.min, count.max]]
   }

   private static func preview(_ project: BattleProject, _ given: BattleArguments) throws -> Json
   {
      let inputs = given.given.objects("records")
      let state = try CombineText.state(from: given.text("state"))
      let outcome = try CombineOutcome.of(project, given.text("name"), inputs, state)
      let made = ValueDump.json(outcome)
      made.object?["text"] = .string(outcome.text(inputs))
      made.object?.child("result")?["status"] = .string(outcome.result.status.rawValue)
      return made
   }

   private static func set_moves(_ project: BattleProject, _ given: BattleArguments) throws
   {
      let name = given.text("name")

      switch given.text("part")
      {
         case "limit": try CombineMoveEdits.set_limit(project, name, given.number("value"))
         case "chooser": try CombineMoveEdits.set_chooser(project, name, given.text("value"))
         case "fill": try CombineMoveEdits.set_fill(project, name, given.flag("value"))
         default: try CombineMoveEdits.set_push(project, name, given.flag("value"))
      }
   }

   private static func set_table(_ project: BattleProject, _ given: BattleArguments) throws
   {
      let (name, table) = (given.text("name"), given.text("table"))

      switch given.text("part")
      {
         case "key": try CombineTableEdits.set_key(project, name, table, given.text("value"))
         case "symmetric": try CombineTableEdits.set_symmetric(project, name, table, given.flag("value"))
         default: try CombineTableEdits.set_inputs(project, name, table, given.numbers("value") ?? [])
      }
   }

   static let COMBINE: [String: BattleEdit] = [
      "combination.limits": { _, _ in try CombineEdits.limits() },
      "combination.method_names": { project, _ in CombineEdits.names(project) },
      "combination.method_rows": { project, _ in try CombineEdits.rows(project) },
      "combination.texts": { try all_texts($0, $1.text("name")) },
      "combination.expression_words": { _, _ in CombineText.WORDS },
      "combination.list_roles": { project, _ in CombineListEdits.role_counts(project) },
      "combination.amount_roles": { CombineListEdits.amount_roles($0, $1.text("role")) },
      "combination.key_values": { CombineTableEdits.key_values($0, $1.text("key")) },
      "combination.cells": {
         try CombineTableEdits.cells($0, $1.text("name"), $1.text("table")).map { [$0.a, $0.b, $0.group] }
      },
      "combination.script_users": { try CombineEdits.script_users($0, $1.text("name")) },
      "combination.parse_items": { _, given in CombineText.items(from: given.text("text")) },
      "combination.parse_names": { _, given in CombineText.names(from: given.text("text")) },
      "combination.parse_matchers": { _, given in CombineText.recipe(from: given.text("text")) },
      "combination.add_method": {
         try CombineEdits.add($0, $1.text("name"), count: $1.number("count"), at: $1.maybe_number("at"))
      },
      "combination.remove_method": { try CombineEdits.remove($0, $1.text("name")) },
      "combination.rename_method": { try CombineEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "combination.move_method": { try CombineEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "combination.set_label": { try CombineEdits.set_label($0, $1.text("name"), $1.text("label")) },
      "combination.set_kind": { try CombineEdits.set_kind($0, $1.text("name"), $1.text("kind")) },
      "combination.set_delivery": { try CombineEdits.set_delivery($0, $1.text("name"), $1.text("delivery")) },
      "combination.set_afterwards": { try CombineEdits.set_afterwards($0, $1.text("name"), $1.text("after")) },
      "combination.set_held_items": { try CombineEdits.set_held_items($0, $1.text("name"), $1.text("where")) },
      "combination.set_result_chooser": { try CombineEdits.set_result_chooser($0, $1.text("name"), $1.text("who")) },
      "combination.set_allow_eggs": { try CombineEdits.set_allow_eggs($0, $1.text("name"), $1.flag("on")) },
      "combination.set_from_boxes": { try CombineEdits.set_from_boxes($0, $1.text("name"), $1.flag("on")) },
      "combination.set_level": { try CombineEdits.set_level($0, $1.text("name"), $1.text("expr")) },
      "combination.set_value": {
         try CombineEdits.set_value($0, $1.text("name"), $1.text("key") == "fee" ? .fee : .odds, $1.maybe_text("expr"))
      },
      "combination.set_message": {
         try CombineEdits.set_message($0, $1.text("name"), $1.text("moment"), $1.maybe_text("key"))
      },
      "combination.set_count": {
         try CombineSlotEdits.set_count($0, $1.text("name"), $1.number("lo"), $1.number("hi"))
      },
      "combination.set_slot_item": {
         try CombineSlotEdits.set_items($0, $1.text("name"), $1.number("slot"), texts($1["items"]))
      },
      "combination.set_slot_quantity": {
         try CombineSlotEdits.set_quantity($0, $1.text("name"), $1.number("slot"), $1.maybe_text("quantity"))
      },
      "combination.set_slot_afterwards": {
         try CombineSlotEdits.set_afterwards($0, $1.text("name"), $1.number("slot"), $1.maybe_text("after"))
      },
      "combination.set_slot_role": {
         try CombineSlotEdits.rename($0, $1.text("name"), $1.number("slot"), to: $1.text("role"))
      },
      "combination.set_slot_requires": {
         try CombineSlotEdits.set_requires($0, $1.text("name"), $1.number("slot"), $1.text("requires"))
      },
      "combination.add_table": {
         try CombineTableEdits.add($0, $1.text("name"), $1.text("table"), key: $1.text("key"))
      },
      "combination.remove_table": { try CombineTableEdits.remove($0, $1.text("name"), $1.text("table")) },
      "combination.rename_table": {
         try CombineTableEdits.rename($0, $1.text("name"), $1.text("old"), to: $1.text("new"))
      },
      "combination.set_table": set_table,
      "combination.set_cell": {
         try CombineTableEdits.set_cell($0, $1.text("name"), $1.text("table"), $1["a"], $1["b"], $1["value"])
      },
      "combination.add_rule": {
         try CombineRuleEdits.add($0, $1.text("name"), $1.given.child("rule") ?? JsonObject(),
                                  at: $1.maybe_number("at"))
      },
      "combination.remove_rule": { try CombineRuleEdits.remove($0, $1.text("name"), $1.number("k")) },
      "combination.move_rule": {
         try CombineRuleEdits.move($0, $1.text("name"), $1.number("k"), by: $1.number("delta"))
      },
      "combination.set_rule": { try CombineRuleEdits.set($0, $1.text("name"), $1.number("k"), parts($1["parts"])) },
      "combination.set_chance": {
         try CombineRuleEdits.set_chance($0, $1.text("name"), $1.number("k"), $1.maybe_text("value"),
                                         out_of: $1.maybe_number("out_of"))
      },
      "combination.set_weight": {
         try CombineRuleEdits.set_weight($0, $1.text("name"), $1.number("k"), $1.maybe_text("value"))
      },
      "combination.set_moves": set_moves,
      "combination.set_source": {
         try CombineMoveEdits.set_source($0, $1.text("name"), $1.text("kind"), is_on: $1.flag("on"),
                                         limit: $1.number("limit"), takes_all: $1.flag("every"),
                                         role: $1.maybe_text("role"))
      },
      "combination.remove_source": { try CombineMoveEdits.remove_source($0, $1.text("name"), $1.text("kind")) },
      "combination.add_list": {
         try CombineListEdits.add($0, $1.text("name"), $1.text("role"), at: $1.maybe_number("at"))
      },
      "combination.remove_list": { try CombineListEdits.remove($0, $1.text("name"), $1.text("role")) },
      "combination.move_list": {
         try CombineListEdits.move($0, $1.text("name"), $1.text("role"), by: $1.number("delta"))
      },
      "combination.set_list": { try CombineListEdits.set($0, $1.text("name"), $1.text("role"), parts($1["parts"])) },
      "combination.preview": preview,
   ]
}
