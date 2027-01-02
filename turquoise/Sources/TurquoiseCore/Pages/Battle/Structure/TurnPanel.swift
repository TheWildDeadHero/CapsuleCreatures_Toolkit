/// The turn: who acts first, the order logic is run in, and what the end of each turn runs.
final class TurnPanel: BattlePanel
{
   /// The words of the page's controls, and the keys of those without a word of their own.
   enum Label
   {
      static let MOVE_PRIORITY = "each move's priority"
      static let EGGS = "Eggs may battle"
      static let DEFAULT_BRACKETS = "Default brackets"
      static let DEFAULT_ORDER = "Default order"
      static let DEFAULT_PHASES = "Default phases"
      static let EARLIER = "Earlier"
      static let LATER = "Later"
      static let KIND = "Phase to add"
      static let ADD = "Add"
      static let REMOVE = "Remove"
      static let UP = "Up"
      static let DOWN = "Down"
      static let USE_ORDER = "Sources: the effect order"
      static let SOURCES = "Runs"
      static let EACH = "Residual for"

      /// The lists.
      static let ORDER = "effect order"
      static let PHASES = "phases"
   }

   private static let LIST_HEIGHT = 220.0

   /// The words of `TurnEdits.CHOICES`.
   private static let CHOICE_LABELS = ["tie": "Speed tie", "switching.send_out": "Send out",
                                       "switching.switch_in": "Switch-in hooks"]
   private static let BATTLERS = "battlers"

   /// The picked source of the effect order, the picked phase's place, and the kind of phase to add.
   private var source: String?
   private var phase = 0
   private var new_phase = BattleTurn.END_PHASES[0]

   override var id: String { "turn" }
   override var title: String { "Turn" }
   override var group: BattleGroup { .structure }

   override func view() -> Node
   {
      let (turn, defaults) = TurnEdits.turn(project)
      let note = "The turn: who acts first (brackets, then speed, then the tie rule), the order hooks are " +
                 "dispatched in, and what the end of each turn runs. \"engine default\": the manifest leaves it out."

      return .column(
         .label(note, .muted),
         .split(is_horizontal: true,
                .scroll(.group("Action brackets (bigger acts first)", brackets(turn, defaults))),
                .scroll(.group("Order", order(turn, defaults))),
                .scroll(.group("End of turn, in order", end(defaults))).with(fills: true)).with(fills: true),
         compile_line)
   }

   private func default_button(_ label: String, _ key: String, _ tip: String) -> Node
   {
      return .button(label) { [weak self] in
         self?.change("Engine default") { _ = try self.map { try TurnEdits.reset($0.project, key) } }
      }.with(tip: tip)
   }

   // -- brackets -----------------------------------------------------------------------------------------------------

   private func brackets(_ turn: JsonObject, _ defaults: Set<String>) -> Node
   {
      let given = turn.child(TurnEdits.BRACKETS_KEY) ?? JsonObject()

      let fields = TurnEdits.BRACKETS.map { name -> Node in
         let is_priority = name == TurnEdits.MOVE_BRACKET && given.text(name) == BattleTurn.MOVE_PRIORITY
         let value = given.integer(name) ?? 0
         let field = Node.number(name, value, TurnEdits.BRACKET_RANGE) { [weak self] typed in
            if typed != value
            {
               self?.set_bracket(name, .int(typed))
            }
         }.with(enabled: !is_priority).marked(default: defaults.contains("\(TurnEdits.BRACKETS_KEY).\(name)"))

         guard name == TurnEdits.MOVE_BRACKET else
         {
            return field
         }

         return .row(field, .check(Label.MOVE_PRIORITY, is_priority) { [weak self] is_on in
            self?.set_bracket(name, is_on ? .string(BattleTurn.MOVE_PRIORITY) : .int(value))
         })
      }

      return .column(fields + [default_button(Label.DEFAULT_BRACKETS, TurnEdits.BRACKETS_KEY,
                                              "The engine's brackets")])
   }

   private func set_bracket(_ name: String, _ value: Json)
   {
      change("Turn bracket") { try TurnEdits.set_bracket(project, name, value) }
   }

   // -- order --------------------------------------------------------------------------------------------------------

   private func order(_ turn: JsonObject, _ defaults: Set<String>) -> Node
   {
      let order = TurnEdits.effect_order(project)
      source = BattlePanel.kept(source, in: order)
      let list = EntryList(order.map { ListEntry($0, $0) }, selected: source) { [weak self] in
         self?.source = $0
         self?.refresh()
      }

      return .column(
         .column(TurnEdits.CHOICES.entries.map { choice($0, $1, turn, defaults) }),
         .label("Effect order" + (defaults.contains(TurnEdits.ORDER_KEY) ? " (engine default)" : "")),
         Node(.list(list)).with(key: Label.ORDER, height: TurnPanel.LIST_HEIGHT),
         .row(.button(Label.EARLIER) { [weak self] in self?.move_source(by: -1) }
                 .with(tip: "Earlier in the dispatch order"),
              .button(Label.LATER) { [weak self] in self?.move_source(by: 1) }
                 .with(tip: "Later in the dispatch order"),
              default_button(Label.DEFAULT_ORDER, TurnEdits.ORDER_KEY, "The engine's order")),
         .check(Label.EGGS, (try? EggEdits.takes_eggs(project, .rules)) ?? false)
         { [weak self] is_on in
            self?.change(Label.EGGS) { try self.map { try EggEdits.set_takes_eggs($0.project, .rules, "", is_on) } }
         }.with(tip: "Battle setup sends no egg in unless this is on"))
   }

   private func choice(_ key: String, _ words: [String], _ turn: JsonObject, _ defaults: Set<String>) -> Node
   {
      let parts = key.split(separator: ".").map(String.init)
      let value = parts.count == 1 ? turn.text(key) : turn.child(parts[0])?.text(parts[1])
      let label = TurnPanel.CHOICE_LABELS[key] ?? key

      return Node.choice(label, words, value) { [weak self] picked in
         if picked != value
         {
            self?.change("Turn \(label.lowercased())")
            {
               try self.map { try TurnEdits.set_choice($0.project, key, picked) }
            }
         }
      }.marked(default: defaults.contains(key))
   }

   private func move_source(by delta: Int)
   {
      if let source
      {
         change("Effect order") { _ = try TurnEdits.move_source(project, source, by: delta) }
      }
   }

   // -- end of the turn ----------------------------------------------------------------------------------------------

   private func end(_ defaults: Set<String>) -> Node
   {
      let phases = TurnEdits.phases(project)
      phase = min(max(phase, 0), max(phases.count - 1, 0))
      let shown = phases.indices.contains(phase) ? phases[phase] : nil
      let has_phase = shown != nil

      let entries = phases.map { ListEntry(String($0.index), TurnPanel.text($0)) }
      let list = EntryList(entries, selected: String(phase)) { [weak self] in
         self?.phase = Int($0) ?? 0
         self?.refresh()
      }
      let add = Node.choice(Label.KIND, BattleTurn.END_PHASES, new_phase) { [weak self] in
         self?.new_phase = $0
         self?.refresh()
      }

      return .column(
         defaults.contains(TurnEdits.END_KEY) ? .label("engine default", .muted) : nil,
         Node(.list(list)).with(key: Label.PHASES, height: TurnPanel.LIST_HEIGHT),
         shown?.run.map { .label("\($0): \(TurnEdits.note(of: $0))", .muted) },
         .row(add.with(tip: TurnEdits.note(of: new_phase)),
              .button(Label.ADD) { [weak self] in self?.add_phase() }.with(tip: "Add after the selected"),
              .button(Label.REMOVE) { [weak self] in self?.remove_phase() }
                 .with(tip: "Remove the selected phase", enabled: has_phase),
              .button(Label.UP) { [weak self] in self?.move_phase(by: -1) }.with(enabled: has_phase),
              .button(Label.DOWN) { [weak self] in self?.move_phase(by: 1) }.with(enabled: has_phase)),
         shown.flatMap(sources),
         .choice(Label.EACH, BattleTurn.PHASE_EACH, shown?.each)
         { [weak self] each in
            self?.change("Phase each") { try self.map { try TurnEdits.set_each($0.project, $0.phase, each) } }
         }.with(enabled: shown?.each != nil),
         default_button(Label.DEFAULT_PHASES, TurnEdits.END_KEY, "The engine's phases"))
   }

   private static func text(_ phase: TurnEdits.Phase) -> String
   {
      let run = phase.run ?? "?"
      let extra = run == BATTLERS ? ": " + phase.runs.joined(separator: ", ")
                                  : phase.each.map { ": each \($0)" } ?? ""
      return "\(phase.index) \(run)\(extra)"
   }

   /// Which sources a phase of the battlers runs.
   private func sources(_ phase: TurnEdits.Phase) -> Node?
   {
      guard phase.run == TurnPanel.BATTLERS else
      {
         return nil
      }

      let order = TurnEdits.effect_order(project)
      let names = phase.runs + order.filter { !phase.runs.contains($0) }

      return .column(
         .check(Label.USE_ORDER, phase.sources == nil)
         { [weak self] is_on in
            self?.set_sources(is_on ? nil : phase.runs.isEmpty ? order : phase.runs)
         },
         .ticks(Label.SOURCES, names, phase.runs, enabled: phase.sources != nil)
         { [weak self] in
            self?.set_sources($0)
         })
   }

   private func set_sources(_ names: [String]?)
   {
      change("Phase sources") { try TurnEdits.set_sources(project, phase, names) }
   }

   private func add_phase()
   {
      let place = TurnEdits.phases(project).isEmpty ? nil : phase + 1
      change("Add phase") { phase = try TurnEdits.add_phase(project, new_phase, at: place) }
   }

   private func remove_phase() { change("Remove phase") { try TurnEdits.remove_phase(project, phase) } }

   private func move_phase(by delta: Int)
   {
      change("Move phase")
      {
         if try TurnEdits.move_phase(project, phase, to: phase + delta)
         {
            phase += delta
         }
      }
   }
}
