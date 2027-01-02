/// The step effects: what runs every few steps of the walker, and the logic that runs with it.
final class StepEffectsPanel: RecordListPanel
{
   /// The words of the page's controls.
   enum Label
   {
      static let LABEL = "Label"
      static let EVERY = "Runs every (steps)"
      static let DAMAGE = "At 0 hit points"
      static let SCRIPT = "Script after a run"
      static let LOGIC = "Logic…"

      static func message(_ moment: String) -> String { "Message: \(moment)" }
   }

   /// The key of the table of the logic.
   static let HANDLERS = "handlers"

   private static let NONE = "(none)"
   private static let TABLE_HEIGHT = 160.0

   /// The picked row of the logic's table.
   private var handler: Int?

   override var id: String { "step_effects" }
   override var title: String { "Step effects" }
   override var record_word: String { "step effect" }
   override var name_question: String { "Name (lower case):" }
   override var names: [String] { StepEffectEdits.names(project) }

   override var note: String
   {
      return "Every N steps of the walker a step effect runs the `on steps` handlers on each party member: the " +
             "game's global rules, then the member's status, passive and held item (`field.step_effect == NAME` " +
             "tells the effects apart). The logic is the rule: hit points through the member's resource " +
             "(holder.resource(hp) -= 1), a role growing, a counter running down. The damage rule decides a member " +
             "the run took to 0. The counter is a permanent script variable, so the save image holds it (record the " +
             "save shapes when the list changes: script save-shapes)."
   }

   override func form(_ name: String) throws -> Node
   {
      guard let row = try StepEffectEdits.rows(project).first(where: { $0.name == name }) else
      {
         return .column()
      }

      let variables = StepEffectEdits.SCRIPT_VARIABLES.joined(separator: " and ")

      return .column(settings(row) + [
         .label("Counter: variable \(row.var) (0 to \(max(row.every, 1) - 1)); the script reads \(variables)"),
         .label(used_by(name, row.users), .muted),
         .label("Logic running on steps, in the engine's order"),
         handler_table])
   }

   private func settings(_ row: StepEffectEdits.Row) -> [Node]
   {
      let (project, none) = (project, StepEffectsPanel.NONE)
      let messages = [none] + StepEffectEdits.message_choices(project)
      let scripts = [none] + StepEffectEdits.script_choices(project)
      let script = row.script.isEmpty ? none : row.script

      let moments = StepEffectEdits.MOMENTS.map { moment in
         Node.choice(Label.message(moment), messages, row.messages[moment] ?? none)
         { [weak self] message in
            self?.set { try StepEffectEdits.set_message(project, $0, moment, message == none ? nil : message) }
         }
      }

      return [
         .text(Label.LABEL, row.label)
         { [weak self] text in
            self?.set { try StepEffectEdits.set_label(project, $0, text) }
         },
         .number(Label.EVERY, row.every, 1...StepEffectEdits.MAX_EVERY)
         { [weak self] steps in
            self?.set { try StepEffectEdits.set_every(project, $0, steps) }
         },
         .choice(Label.DAMAGE, StepEffectEdits.DAMAGE_RULES, row.damage)
         { [weak self] rule in
            self?.set { try StepEffectEdits.set_damage(project, $0, rule) }
         }] + moments + [
         .choice(Label.SCRIPT, scripts.contains(script) ? scripts : scripts + [script], script)
         { [weak self] script in
            self?.set { try StepEffectEdits.set_script(project, $0, script == none ? nil : script) }
         }]
   }

   // -- logic --------------------------------------------------------------------------------------------------------

   /// The logic that runs with the steps; none while a source does not parse.
   private var handlers: [StepEffectEdits.Handler] { (try? StepEffectEdits.handlers(project)) ?? [] }

   private var handler_table: Node
   {
      let rows = handlers.map { [DataTable.Cell("\($0.kind) \($0.name)"), DataTable.Cell($0.file)] }
      let table = DataTable([DataTable.Column("Owner"), DataTable.Column("Source")], rows, selected: handler,
                            select: { [weak self] in
                               self?.handler = $0
                               self?.refresh()
                            },
                            activate: { [weak self] in self?.show_logic($0) })
      return Node(.table(table)).with(key: StepEffectsPanel.HANDLERS, height: StepEffectsPanel.TABLE_HEIGHT)
   }

   override var more_buttons: [Node]
   {
      return [.button(Label.LOGIC) { [weak self] in self?.handler.map { self?.show_logic($0) } }
                 .with(tip: "Show the picked owner on Logic > Effects",
                       enabled: handler.map(handlers.indices.contains) == true)]
   }

   private func show_logic(_ row: Int)
   {
      let handlers = handlers

      if handlers.indices.contains(row)
      {
         open_logic("\(handlers[row].kind):\(handlers[row].name)")
      }
   }

   // -- the list -----------------------------------------------------------------------------------------------------

   override func insert(_ name: String, at place: Int?) throws
   {
      try StepEffectEdits.add(project, name, at: place)
   }

   override func remove(_ name: String) throws { try StepEffectEdits.remove(project, name) }

   override func rename(_ name: String, to new: String) throws
   {
      try StepEffectEdits.rename(project, name, to: new)
   }

   override func move(_ name: String, by delta: Int) throws
   {
      try StepEffectEdits.move(project, name, by: delta)
   }
}
