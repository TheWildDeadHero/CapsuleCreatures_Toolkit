/// The world's cell interaction rules, and a form that adds and changes them.
final class InteractionsPanel: WorldPanel
{
   static let RULES = "rules"

   private static let FORM_WIDTH = 380.0
   private static let ANY = "(any)"
   private static let NO_FLAG = "(none)"

   private let scripts: WorldScripts
   private var selected: Int?

   /// The form's rule.
   private var form = JsonObject()

   init(_ world: World, _ scripts: WorldScripts)
   {
      self.scripts = scripts
      super.init(world)
   }

   private var data: JsonObject { world.file.data }

   override func view() -> Node
   {
      let rules = InteractionEdits.rules(data).map { $0.object ?? JsonObject() }
      selected = selected.flatMap { rules.indices.contains($0) ? $0 : nil }

      return Node.split(is_horizontal: true, rules_view(rules).with(fills: true),
                        .scroll(form_view(rules.count)).with(width: InteractionsPanel.FORM_WIDTH)).with(fills: true)
   }

   private func rules_view(_ rules: [JsonObject]) -> Node
   {
      let rows = rules.map { rule -> [DataTable.Cell] in
         let named = { (key: String, none: String) in rule[key].is_truthy ? rule[key].words : none }
         let switched = { (key: String) in rule[key].is_truthy ? "yes" : "" }

         return [rule[InteractionEdits.BEHAVIOR].words, named(InteractionEdits.FACING, InteractionsPanel.ANY),
                 named(InteractionEdits.VEHICLE, InteractionsPanel.ANY),
                 named(InteractionEdits.FLAG, InteractionsPanel.NO_FLAG), switched(InteractionEdits.SAME_LEVEL),
                 switched(InteractionEdits.AFTER_ACTIONS), rule[InteractionEdits.SCRIPT].words].map { DataTable.Cell($0) }
      }

      let columns = ["Behavior", "Facing", "Mode", "Flag", "Same level", "After actions", "Script"]
      let table = DataTable(columns.map { .init($0) }, rows, selected: selected, select: { [weak self] in
         self?.pick($0)
      })
      let has_one = selected != nil

      return .column(
         .label("Facing a cell when no object or sign answers: the first rule that holds runs its script. Rules are " +
                "tried top to bottom.", .muted),
         Node(.table(table)).with(key: InteractionsPanel.RULES, fills: true),
         .row(.button("Up") { [weak self] in self?.move(by: -1) }
                 .with(tip: "Try the chosen rule earlier", enabled: has_one),
              .button("Down") { [weak self] in self?.move(by: 1) }
                 .with(tip: "Try the chosen rule later", enabled: has_one),
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: has_one)))
   }

   private func form_view(_ count: Int) -> Node
   {
      let names = scripts.names
      let problems = InteractionEdits.problems(data, names)

      /// A choice of the form; `none` stands for a condition left out.
      func choice(_ label: String, _ key: String, _ options: [String], none: String? = nil, tip: String? = nil) -> Node
      {
         let now = form.text(key)

         // A name that is gone, or not written yet, stays pickable.
         let extra = now.map { options.contains($0) ? [] : [$0] } ?? []
         return Node.choice(label, [none].compactMap { $0 } + options + extra, now ?? none) { [weak self] picked in
            self?.form[key] = picked == none ? .null : .string(picked)
            self?.refresh()
         }.with(tip: tip)
      }

      func check(_ label: String, _ key: String) -> Node
      {
         return .check(label, form[key].is_truthy) { [weak self] in
            self?.form[key] = .bool($0)
            self?.refresh()
         }
      }

      return .column(
         choice("Behavior", InteractionEdits.BEHAVIOR, InteractionEdits.behaviors(data),
                tip: "The behavior of the cell the player faces (the Behaviors tab)"),
         .text("Script", form.text(InteractionEdits.SCRIPT) ?? "", names: names.scripts,
               placeholder: "a script, also one to be written later") { [weak self] in
            self?.form[InteractionEdits.SCRIPT] = .string($0.trimmed)
            self?.refresh()
         },
         choice("Facing", InteractionEdits.FACING, Direction.allCases.map(\.rawValue), none: InteractionsPanel.ANY),
         choice("Movement mode", InteractionEdits.VEHICLE, ModeEdits.names(data), none: InteractionsPanel.ANY),
         .text("Flag set", form.text(InteractionEdits.FLAG) ?? "", names: names.flags, placeholder: "none") { [weak self] in
            self?.form[InteractionEdits.FLAG] = .string($0.trimmed)
            self?.refresh()
         },
         check("The faced cell is on the player's level", InteractionEdits.SAME_LEVEL),
         check("Only after the field actions had nothing to do", InteractionEdits.AFTER_ACTIONS),
         .row(.button("Add") { [weak self] in self?.add() }
                 .with(tip: "Add the form's rule after the chosen one (or last)"),
              .button("Apply") { [weak self] in self?.apply() }
                 .with(tip: "Change the chosen rule to the form's", enabled: selected != nil)),
         problems.isEmpty ? .label("\(count) rule(s); the map compiler takes them.", .muted)
                          : .column(problems.map { .label($0, $0.hasPrefix("error") ? .error : .warning) }))
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private func pick(_ index: Int)
   {
      selected = index
      let rules = InteractionEdits.rules(data)
      form = (rules.indices.contains(index) ? rules[index].object?.copy() : nil) ?? JsonObject()
      refresh()
   }

   private func add()
   {
      let (rule, place) = (form.copy(), selected.map { $0 + 1 } ?? InteractionEdits.rules(data).count)

      if rule.text(InteractionEdits.BEHAVIOR) == nil
      {
         rule[InteractionEdits.BEHAVIOR] = .optional(InteractionEdits.behaviors(data).first)
      }

      if change("Add interaction", { try InteractionEdits.add($0, rule, at: place) })
      {
         pick(place)
      }
   }

   private func apply()
   {
      if let selected
      {
         let rule = form
         change("Interaction") { try InteractionEdits.set($0, selected, rule) }
      }
   }

   private func remove()
   {
      if let selected
      {
         change("Remove interaction") { try InteractionEdits.remove($0, selected) }
      }
   }

   private func move(by delta: Int)
   {
      if let selected
      {
         var place = selected
         change("Move interaction") { place = try InteractionEdits.move($0, selected, by: delta) }
         self.selected = place
         refresh()
      }
   }
}
