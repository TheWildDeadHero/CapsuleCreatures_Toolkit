// The rules that name a method's result.
extension CombinationPanel
{
   /// The words of the rules' controls, and the key of their list.
   enum RuleLabel
   {
      static let RESULTS = "Results"
      static let RECIPE = "Recipe…"
      static let TABLE = "Table…"
      static let EXPRESSION = "Expression…"
      static let REMOVE = "Remove rule"
      static let UP = "Rule up"
      static let DOWN = "Rule down"
      static let WHEN = "When"
      static let CHANCE = "Chance"
      static let OUT_OF = "Out of"
      static let WEIGHT = "Weight"
      static let WHERE = "Pick where"
      static let ORDER = "Pick order"
      static let PICK = "Pick"
      static let ELSE = "Else"
      static let RULES = "rules"
   }

   private static let RULE = "Combination rule"

   func rules(_ method: JsonObject) -> Node
   {
      let rules = CombineRuleEdits.rules(of: method)
      rule = min(max(rule, 0), max(rules.count - 1, 0))
      let shown = rules.indices.contains(rule) ? rules[rule] : nil
      let offers = CombineEdits.offers_results(method)

      let entries = rules.enumerated().map { ListEntry(String($0), "\($0): \(CombineText.line(of: $1))") }
      let list = EntryList(entries, selected: String(rule)) { [weak self] in
         self?.rule = Int($0) ?? 0
         self?.refresh()
      }
      let has_rule = shown != nil

      return .column(
         .choice(RuleLabel.RESULTS, CombineEdits.RESULT_CHOOSERS, CombineEdits.result_chooser(of: method))
         { [weak self] chooser in
            self?.edit("Set combination method") { try CombineEdits.set_result_chooser($0, $1, chooser) }
         }.with(tip: "first: the first rule that matches gives the result; player: a menu of every match; random: a " +
                     "draw by weight; best: the highest weight"),
         Node(.list(list)).with(key: RuleLabel.RULES, height: CombinationPanel.GRID_HEIGHT),
         .row(.button(RuleLabel.RECIPE) { [weak self] in self?.add_recipe() }
                 .with(tip: "Inputs (species, any, FIELD=VALUE, type=TYPE, item=ITEM, when=CONDITION) give a species"),
              .button(RuleLabel.TABLE) { [weak self] in self?.add_table_rule(method) }
                 .with(tip: "A table's group, a member picked"),
              .button(RuleLabel.EXPRESSION) { [weak self] in self?.add_expression() }
                 .with(tip: "A species index expression"),
              .button(RuleLabel.REMOVE) { [weak self] in self?.remove_rule() }.with(enabled: has_rule),
              .button(RuleLabel.UP) { [weak self] in self?.move_rule(by: -1) }.with(enabled: has_rule),
              .button(RuleLabel.DOWN) { [weak self] in self?.move_rule(by: 1) }.with(enabled: has_rule)),
         shown.map { .column([condition($0, offers), pick($0, offers)]) })
   }

   private static func words(_ data: JsonObject?, _ key: String) -> String
   {
      return data.map { $0[key].is_null ? "" : $0[key].words } ?? ""
   }

   private func set_rule(_ work: (BattleProject, String, Int) throws -> Void)
   {
      edit(CombinationPanel.RULE) { try work($0, $1, rule) }
   }

   private func condition(_ shown: JsonObject, _ offers: Bool) -> Node
   {
      let chance = shown.child("chance")
      let value = CombinationPanel.words(chance, "value")
      let out_of = chance?.integer("out_of") ?? CombineRuleEdits.DEFAULT_OUT_OF

      return .column(
         .text(RuleLabel.WHEN, CombinationPanel.words(shown, "when"), placeholder: "(always)")
         { [weak self] text in
            let when: Json = text.is_blank ? .null : .string(text)
            self?.set_rule { try CombineRuleEdits.set($0, $1, $2, [("when", when)]) }
         },
         .row(.text(RuleLabel.CHANCE, value, placeholder: "(always)")
              { [weak self] text in
                 self?.set_rule { try CombineRuleEdits.set_chance($0, $1, $2, text.trimmed, out_of: out_of) }
              },
              .number(RuleLabel.OUT_OF, out_of, 1...CombineRuleEdits.MAX_OUT_OF)
              { [weak self] most in
                 self?.set_rule { try CombineRuleEdits.set_chance($0, $1, $2, value, out_of: most) }
              }.with(enabled: chance != nil)),
         .text(RuleLabel.WEIGHT, CombinationPanel.words(shown, "weight"),
               placeholder: "(1) e.g. 3, result.level")
         { [weak self] text in
            self?.set_rule { try CombineRuleEdits.set_weight($0, $1, $2, text) }
         }.with(tip: "How much the rule counts when a draw or the highest weight picks (0: it is left out)",
                enabled: offers))
   }

   /// Which member of a table's group a rule takes.
   private func pick(_ shown: JsonObject, _ offers: Bool) -> Node
   {
      let is_table = CombineRuleEdits.kind(of: shown) == "table"
      let where_ = shown.text("pick").map { JsonObject([("where", .string($0))]) }
      let given = where_ ?? shown.child("pick") ?? JsonObject()
      let choices = CombineRuleEdits.pick_choices(offers: offers)
      let usual = ["choose": CombineRuleEdits.pick_choices()[0], "else": CombineRuleEdits.PICK_ELSE[0]]

      let set = { [weak self] (key: String, text: String) in
         let parts = ["where", "order", "choose", "else"].compactMap { part -> (String, Json)? in
            let value = part == key ? text.trimmed : CombinationPanel.words(given, part)
            return value.isEmpty || value == usual[part] ? nil : (part, .string(value))
         }
         let pick: Json = parts.isEmpty ? .null : .object(JsonObject(parts))
         self?.set_rule { try CombineRuleEdits.set($0, $1, $2, [("pick", pick)]) }
      }

      return .column(
         .text(RuleLabel.WHERE, CombinationPanel.words(given, "where"), placeholder: "(any member)")
         {
            set("where", $0)
         }.with(enabled: is_table),
         .text(RuleLabel.ORDER, CombinationPanel.words(given, "order"),
               placeholder: "(the \(CombineRuleEdits.ORDER_INDEX) order)") { set("order", $0) }.with(enabled: is_table),
         .choice(RuleLabel.PICK, choices, given.text("choose") ?? usual["choose"]) { set("choose", $0) }
            .with(enabled: is_table),
         .choice(RuleLabel.ELSE, CombineRuleEdits.PICK_ELSE, given.text("else") ?? usual["else"]) { set("else", $0) }
            .with(enabled: is_table))
   }

   // -- adding, moving and removing ----------------------------------------------------------------------------------

   private func add_rule(_ added: JsonObject)
   {
      edit("Add combination rule")
      {
         let count = CombineRuleEdits.rules(of: try CombineEdits.method($0, $1)).count
         let place = count == 0 ? 0 : rule + 1
         try CombineRuleEdits.add($0, $1, added, at: place)
         rule = place
      }
   }

   private func add_recipe()
   {
      let title = "Add recipe"
      let question = "Inputs (comma separated: species, any, FIELD=VALUE, type=TYPE, item=ITEM or when=CONDITION):"

      if let text = ask(title, question), let result = ask_pick(title, "Gives:", project.names_of("species"))
      {
         let inputs = Json.array(JsonArray(CombineText.recipe(from: text)))
         add_rule(JsonObject([("recipe", inputs), ("result", .string(result))]))
      }
   }

   private func add_table_rule(_ method: JsonObject)
   {
      let names = CombineTableEdits.tables(of: method).map(\.name)

      guard !names.isEmpty else
      {
         say("The method has no table yet: add one on the Tables tab")
         return
      }

      if let table = ask_pick("Add table rule", "Table:", names)
      {
         add_rule(JsonObject([("table", .string(table))]))
      }
   }

   private func add_expression()
   {
      if let text = ask("Add expression rule", "Species (e.g. first.species):")
      {
         add_rule(JsonObject([("expression", .string(text))]))
      }
   }

   private func remove_rule()
   {
      edit("Remove combination rule") { try CombineRuleEdits.remove($0, $1, rule) }
   }

   private func move_rule(by delta: Int)
   {
      edit("Move combination rule")
      {
         try CombineRuleEdits.move($0, $1, rule, by: delta)
         rule += delta
      }
   }
}
