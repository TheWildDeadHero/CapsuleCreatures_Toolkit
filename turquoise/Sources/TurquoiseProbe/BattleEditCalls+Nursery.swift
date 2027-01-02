@testable import TurquoiseCore

/// Eggs, nurseries and calls.
extension BattleEditCalls
{
   private static func parts(_ value: Json) -> [(String, Json)] { value.object.map { Array($0.entries) } ?? [] }

   private static func rule(_ value: Json) -> NurseryEdits.Rule
   {
      return value.text.map(NurseryEdits.Rule.own) ?? (value.flag == true ? .pipeline : .off)
   }

   private static func set_nursery(_ project: BattleProject, _ given: BattleArguments) throws
   {
      let name = given.maybe_text("name")

      switch given.text("key")
      {
         case "slots": try NurseryEdits.set_slots(project, name, given.number("value"))
         case "method": try NurseryEdits.set_method(project, name, given.text("value"))
         case "check": try NurseryEdits.set_check(project, name, given.text("value"))
         case "odds_scale": try NurseryEdits.set_odds_scale(project, name, given.number("value"))
         case "gain": try NurseryEdits.set(project, name, .gain, rule(given["value"]))
         default: try NurseryEdits.set(project, name, .fee, rule(given["value"]))
      }
   }

   private static func system(_ given: BattleArguments) -> EggEdits.System
   {
      return EggEdits.System(rawValue: given.text("system"))!
   }

   static let NURSERY: [String: BattleEdit] = [
      "nursery.egg_row": { project, _ in EggEdits.row(project) },
      "nursery.egg_methods": { project, _ in EggEdits.methods(project).map { [Json.string($0.name), .int($0.steps)] } },
      "nursery.egg_defaults": { project, _ in
         let found = try EggEdits.defaults(project)
         return [found.role, found.counter, found.cycles_field, found.step_effect]
      },
      "nursery.role_choices": { project, _ in EggEdits.role_choices(project) },
      "nursery.field_choices": { project, _ in EggEdits.field_choices(project) },
      "nursery.step_choices": { project, _ in EggEdits.step_choices(project) },
      "nursery.script_choices": { project, _ in EggEdits.script_choices(project) },
      "nursery.method_choices": { project, _ in NurseryEdits.method_choices(project) },
      "nursery.species_eggs": { project, given in
         try EggEdits.species(project, given.text("species")).map { eggs in
            let made = ValueDump.json(eggs)
            made.object?["steps"] = .array(JsonArray(eggs.steps.map { [.string($0.name), .int($0.steps)] }))
            return made
         }
      },
      "nursery.enable_eggs": {
         try EggEdits.enable($0, EggEdits.Defaults(role: $1.text("role"), counter: $1.text("counter"),
                                                   cycles_field: $1.text("cycles_field"),
                                                   step_effect: $1.text("step_effect")))
      },
      "nursery.disable_eggs": { project, _ in try EggEdits.disable(project) },
      "nursery.set_egg": { try EggEdits.set($0, EggEdits.Key(rawValue: $1.text("key"))!, $1.maybe_text("value")) },
      "nursery.refusal_rows": { project, _ in
         EggEdits.refusals(project).map { [Json.string($0.label), .string($0.name), .bool($0.takes_eggs)] }
      },
      "nursery.allowed": { try EggEdits.takes_eggs($0, system($1), $1.text("name")) },
      "nursery.set_refusal": { try EggEdits.set_takes_eggs($0, system($1), $1.text("name"), $1.flag("on")) },
      "nursery.transfer_eggs": { project, _ in EggEdits.transfer_rule(project) },
      "nursery.set_transfer_eggs": { try EggEdits.set_transfer_rule($0, $1.text("rule")) },
      "nursery.max_slots": { try NurseryEdits.max_slots($1.texts("targets")) },
      "nursery.max_nurseries": { try NurseryEdits.max_nurseries($1.texts("targets")) },
      "nursery.is_named": { project, _ in NurseryEdits.is_named(project) },
      "nursery.nursery_names": { project, _ in NurseryEdits.names(project) },
      "nursery.nursery_row": { NurseryEdits.row($0, $1.maybe_text("name")) },
      "nursery.nursery_defaults": { project, _ in
         let found = try NurseryEdits.defaults(project)
         return [found.method, found.check]
      },
      "nursery.enable_nursery": { try NurseryEdits.enable($0, method: $1.text("method"), check: $1.text("check")) },
      "nursery.disable_nursery": { project, _ in try NurseryEdits.disable(project) },
      "nursery.new_name": { project, _ in NurseryEdits.new_name(project) },
      "nursery.add_nursery": {
         try NurseryEdits.add($0, $1.text("name"), method: $1.text("method"), check: $1.text("check"))
      },
      "nursery.remove_nursery": { try NurseryEdits.remove($0, $1.text("name")) },
      "nursery.rename_nursery": { try NurseryEdits.rename($0, $1.text("old"), to: $1.text("new")) },
      "nursery.move_nursery": { try NurseryEdits.move($0, $1.text("name"), by: $1.number("delta")) },
      "nursery.script_users": { try NurseryEdits.script_users($0, $1.text("name")) },
      "nursery.set_nursery": set_nursery,
      "nursery.fee_table": {
         try NurseryEdits.fee($0, levels: $1.number("levels"), level: $1.number("level"), count: $1.number("count"),
                              $1.maybe_text("name"), species: $1.maybe_text("species"))
      },
      "nursery.gain_of": {
         try NurseryEdits.gain($0, level: $1.number("level"), slot: $1.number("slot"), $1.maybe_text("name"),
                               species: $1.maybe_text("species"), count: $1.number("count"))
      },
   ]

   private static func kind(_ given: BattleArguments) -> CallEdits.Kind
   {
      return CallEdits.Kind(rawValue: given.text("kind"))!
   }

   private static func numbers(_ value: Json) -> [String: Int]
   {
      return Dictionary(uniqueKeysWithValues: parts(value).map { ($0, $1.integer ?? 0) })
   }

   private static func preview(_ project: BattleProject, _ given: BattleArguments) throws -> Json?
   {
      let state = try CombineText.state(from: given.text("state"))
      let made = try CallValues.preview(project, given.text("name"), callee: given.given.child("callee")!,
                                        caller: given.given.child("caller"), parts: numbers(given["parts"]), state)

      return made.map { call in
         let shown = ValueDump.json(call)
         shown.object?["text"] = .string(call.text)
         shown.object?["changes"] = .object(JsonObject(call.changes.entries.map { moment, made in
            (moment, .object(JsonObject(made.map { ($0.role, .int($0.value)) })))
         }))
         return shown
      }
   }

   static let CALLS: [String: BattleEdit] = [
      "calls.max_entries": { try CallEdits.most(kind($1), targets: $1.texts("targets")) },
      "calls.names": { CallEdits.names($0, kind($1)) },
      "calls.list_row": { try CallValues.list($0, $1.text("name")) },
      "calls.method_row": { try CallValues.method($0, $1.text("name")) },
      "calls.changes": { try CallValues.changes($0, $1.text("name")).map { [$0.moment, $0.role, $0.value] } },
      "calls.script_of": { CallEdits.script($0, of: $1.text("event")) },
      "calls.role_choices": { project, _ in CallEdits.role_choices(project) },
      "calls.new_name": { CallEdits.new_name($0, kind($1)) },
      "calls.script_users": { try CallEdits.script_users($0, kind($1), $1.text("name")) },
      "calls.add_list": { try CallEdits.add_list($0, $1.text("name"), capacity: $1.number("capacity")) },
      "calls.add_method": { try CallEdits.add_method($0, $1.text("name"), list: $1.maybe_text("list_name")) },
      "calls.remove": { try CallEdits.remove($0, kind($1), $1.text("name")) },
      "calls.rename": { try CallEdits.rename($0, kind($1), $1.text("old"), to: $1.text("new")) },
      "calls.move": { try CallEdits.move($0, kind($1), $1.text("name"), by: $1.number("delta")) },
      "calls.set_list": {
         try CallValues.set_list($0, $1.text("name"), CallValues.ListKey(rawValue: $1.text("key"))!, $1["value"])
      },
      "calls.set_method": {
         try CallValues.set_method($0, $1.text("name"), CallValues.MethodKey(rawValue: $1.text("key"))!, $1["value"])
      },
      "calls.add_change": {
         try CallValues.add_change($0, $1.text("name"), $1.text("moment"), $1.text("role"), $1["value"])
      },
      "calls.set_change": { try CallValues.set_change($0, $1.text("name"), $1.number("index"), $1["value"]) },
      "calls.remove_change": { try CallValues.remove_change($0, $1.text("name"), $1.number("index")) },
      "calls.set_script": { try CallEdits.set_script($0, of: $1.text("event"), $1.maybe_text("script")) },
      "calls.test_record": {
         CallValues.test_record($0, $1.text("species"), level: $1.number("level"), parts($1["roles"]))
      },
      "calls.preview": preview,
   ]
}
