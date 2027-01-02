/// The items: where they are kept, what they cost, and what using one does.
final class ItemsTab: HolderTab
{
   /// The keys of the page's controls.
   enum Control
   {
      static let RECRUIT = "recruit"
      static let START_EFFECT = "start_field_effect"
      static let EFFECT_AMOUNT = "field_effect_amount"
      static let USE_LOGIC = "use_logic"

      static func add(_ hook: String) -> String { "add_\(hook)" }
   }

   private static let USE_TEXT_HEIGHT = 140.0

   /// The bonus the recruit row starts at: it multiplies by 1 in the neutral rules.
   private static let NEW_RECRUIT_BONUS = 10

   /// The item the rows below are for, and what was entered in them but not written yet.
   private var shown_item: String?
   private var recruit_bonus: Int?
   private var field_effect: String?
   private var effect_amount: Int?

   override var id: String { "items" }
   override var kind: String { "items" }

   override func form(_ entry: JsonObject) -> Node
   {
      let name = picked ?? ""

      if name != shown_item
      {
         shown_item = name
         (recruit_bonus, field_effect, effect_amount) = (nil, nil, nil)
      }

      guard let fields = try? InventoryEdits.fields(project, of: name) else
      {
         return .column(holder_rows(entry))
      }

      return .column(holder_rows(entry) + [bag_group(name, fields), use_group(name, fields)])
   }

   private func set_item(_ name: String, _ field: String, _ value: Json)
   {
      change("Item \(field)") { try InventoryEdits.set(project, name, field, value) }
   }

   private func bag_group(_ name: String, _ fields: InventoryEdits.Fields) -> Node
   {
      let choice = { [weak self] (title: String, field: String, names: [String], current: String) -> Node in
         NameChoice.node(title, names, current) { self?.set_item(name, field, .optional($0)) }
      }
      let flag = { [weak self] (title: String, field: String, value: Bool, tip: String) -> Node in
         .check(title, value) { self?.set_item(name, field, .bool($0)) }.with(tip: tip)
      }

      return .group("Bag and use", .column(
         .row(NameChoice.node("Pocket", PocketEdits.names(project), fields.pocket, is_optional: true) { [weak self] in
                 self?.set_item(name, "pocket", .optional($0))
              },
              .number("Price", fields.price, 0...InventoryEdits.MAX_PRICE) { [weak self] in
                 self?.set_item(name, "price", .int($0))
              }),
         .row(choice("Use", "use", InventoryEdits.USES, fields.use),
              choice("Target", "target", InventoryEdits.TARGETS, fields.target)),
         .row(flag("Key item", "key", fields.key, "Never consumed or sold"),
              flag("Consumed", "consumed", fields.consumed, "A use with an effect takes one from the bag"),
              flag("Holdable", "holdable", fields.holdable, "A party member may hold it"),
              flag("Usable on eggs", "allow_eggs", fields.allow_eggs,
                   "it may be used on an egg (refused by default)"))))
   }

   // -- using it ------------------------------------------------------------------------------------------------------

   private func use_group(_ name: String, _ fields: InventoryEdits.Fields) -> Node
   {
      let logic = InventoryEdits.use_logic(project, name)
      let needed = InventoryEdits.hooks(for: fields.use).map { "on \($0)" }
      let head = "# use \(fields.use): \(needed.isEmpty ? "no use logic" : needed.joined(separator: ", "))"
      let shown = logic.entries.map { hook, text in text ?? "# no `on \(hook)` handler" }

      var code = CodeField(text: ([head] + shown).joined(separator: "\n\n"), color: { _ in [] }, commit: { _ in })
      code.is_read_only = true

      let buttons = InventoryEdits.USE_HOOKS.map { hook -> Node in
         let is_missing = logic[hook] == .some(nil)
         return .button("Add \(hook)") { [weak self] in self?.add_hook(name, hook) }
            .with(key: Control.add(hook),
                  tip: "Write `on \(hook) { fail; }` into the item's logic (its use grows to cover it)",
                  enabled: is_missing)
      }

      return .group("Use logic", .column(
         Node(.code(code)).with(key: Control.USE_LOGIC, height: ItemsTab.USE_TEXT_HEIGHT),
         .row(buttons), recruit_row(name), effect_row(name)))
   }

   private func add_hook(_ name: String, _ hook: String)
   {
      change("Add use logic") { try InventoryEdits.add_use_handler(project, name, hook) }
   }

   /// Makes the item recruit the battler it is used on.
   private func recruit_row(_ name: String) -> Node
   {
      let given = RecruitEdits.call(project, name)?.bonus
      let has_rules = RecruitEdits.is_stated(project)
      let info = given.map {
         "recruits with bonus \($0)\(has_rules ? "" : " (no recruit rules yet: Structure > Recruit)")" }
                 ?? "does not recruit\(has_rules ? "" : " (no recruit rules: Structure > Recruit)")"
      let bonus = recruit_bonus ?? given.flatMap { Int($0) } ?? ItemsTab.NEW_RECRUIT_BONUS

      return .row(
         .number("Recruit bonus", bonus, 0...RecruitEdits.MAX_BONUS) { [weak self] in
            self?.recruit_bonus = $0
            self?.refresh()
         }.with(tip: "The bonus the item passes the ruleset's recruit_odds pipeline"),
         .button("Recruit") { [weak self] in self?.recruit(name, bonus) }
            .with(key: Control.RECRUIT,
                  tip: "The item recruits the battler it is used on (battle use, target battler)"),
         .label(info, .muted))
   }

   private func recruit(_ name: String, _ bonus: Int)
   {
      change("Recruit logic") { try RecruitEdits.set_logic(project, name, bonus: bonus) }
   }

   /// Makes the item start one of the structure's field effects.
   private func effect_row(_ name: String) -> Node
   {
      let effects = FieldEffectEdits.names(project)
      let started = (try? FieldEffectEdits.of_item(project, name)) ?? nil
      let units = (try? FieldEffectEdits.rows(project)) ?? []
      let chosen = BattlePanel.kept(field_effect ?? started?.effect, in: effects)
      let amount = effect_amount ?? started.flatMap { Int($0.amount) } ?? FieldEffectEdits.DEFAULT_AMOUNT

      let info = started.map { start in
         let unit = units.first { $0.name == start.effect }?.unit ?? ""
         return "starts \(start.effect) for \(start.amount) \(unit)".trimmed
      } ?? (effects.isEmpty ? "no field effects (Structure > Field effects)" : "starts none")

      return .row(
         .choice("Field effect", effects, chosen) { [weak self] in
            self?.field_effect = $0
            self?.refresh()
         }.with(enabled: !effects.isEmpty),
         .number("for", amount, 1...FieldEffectEdits.MAX_AMOUNT) { [weak self] in
            self?.effect_amount = $0
            self?.refresh()
         }.with(key: Control.EFFECT_AMOUNT, tip: "Its steps or minutes", enabled: !effects.isEmpty),
         .button("Start") { [weak self] in self?.start(name, chosen, amount) }
            .with(key: Control.START_EFFECT, tip: "The item's use_field logic starts the field effect (field use)",
                  enabled: chosen != nil),
         .label(info, .muted))
   }

   private func start(_ name: String, _ effect: String?, _ amount: Int)
   {
      if let effect
      {
         change("Item field effect") { try FieldEffectEdits.set_for_item(project, name, effect, amount: amount) }
      }
   }
}
