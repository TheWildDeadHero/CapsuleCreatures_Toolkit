// The form of a generation entry, and the preview of a derived one.
extension ProgressionPanel
{
   private static let INPUT_WIDTH = 180.0
   private static let INPUTS_HEIGHT = 180.0
   private static let BOUNDS = 2

   /// The values a preview's input may have.
   private static let INPUT_RANGE = Int(Int32.min)...Int(Int32.max)

   /// Runs a change of the picked entry.
   private func set(_ label: String, _ work: (BattleProject, Int) throws -> Void)
   {
      change(label) { try work(project, picked) }
   }

   func entry_form(_ row: ProgressionEdits.Row) -> Node
   {
      let way = row.way.flatMap(ProgressionEdits.Way.init)
      let order = row.order ?? ProgressionPanel.DEFAULT_ORDER
      let orders = BattleProgression.WIDE_ORDERS.keys
      let text = { (value: Json) in value.is_null ? "" : value.words }

      return .column(
         .choice(Label.ROLE, ProgressionEdits.role_choices(project), row.role)
         { [weak self] role in
            self?.set("Generation role") { try ProgressionEdits.set_role($0, $1, role) }
         },
         .choice(Label.WAY, ProgressionEdits.Way.allCases.map(\.rawValue), row.way)
         { [weak self] way in
            self?.expression.drop()
            self?.set("Generation way") { try ProgressionEdits.set_way($0, $1, way) }
         },
         .row(.text(Label.LOWEST, text(row.lo)) { [weak self] in self?.set_random($0, text(row.hi)) }
                 .with(enabled: way == .random),
              .text(Label.HIGHEST, text(row.hi)) { [weak self] in self?.set_random(text(row.lo), $0) }
                 .with(enabled: way == .random)),
         .choice(Label.ORDER, [ProgressionPanel.DEFAULT_ORDER] + orders, order)
         { [weak self] order in
            let given = order == ProgressionPanel.DEFAULT_ORDER ? nil : order
            self?.set("Generation draw order") { try ProgressionEdits.set_order($0, $1, given) }
         }.with(tip: "Which half of a wide range (two draws) is drawn first (default \(orders.first ?? ""))",
                enabled: row.wide),
         .text(Label.CONSTANT, text(row.value)) { [weak self] in self?.set_constant($0) }
            .with(enabled: way == .constant),
         derived(row, is_enabled: way == .derived))
   }

   private func set_random(_ lowest: String, _ highest: String)
   {
      set("Generation range")
      {
         try ProgressionEdits.set_random($0, $1, .string(lowest.trimmed), .string(highest.trimmed))
      }
   }

   private func set_constant(_ text: String)
   {
      guard let value = Int(text.trimmed), value >= 0 else
      {
         say("A constant is a whole number.")
         refresh()
         return
      }

      set("Generation constant") { try ProgressionEdits.set_constant($0, $1, .int(value)) }
   }

   // -- the derived expression ---------------------------------------------------------------------------------------

   private func derived(_ row: ProgressionEdits.Row, is_enabled: Bool) -> Node
   {
      let names = is_enabled ? ProgressionEdits.expression_names(project) : nil
      let range = row.range.map { $0.items.map(\.words).joined(separator: " ") } ?? ""
      let applied = row.expr ?? ""

      return .column(
         .label("Derived"),
         expression.field(Label.EXPRESSION, applied, names: names, is_enabled: is_enabled),
         .button(Label.APPLY) { [weak self] in self?.apply_typed() }.with(enabled: is_enabled),
         .text(Label.RANGE, range, placeholder: "the role's values")
         { [weak self] in
            self?.set_derived(self?.expression.text(over: applied) ?? applied, $0)
         }.with(enabled: is_enabled),
         names.map { names in
            .label("Reads: \(names.inputs.joined(separator: ", ")). Constants: " +
                   names.constants.joined(separator: ", "), .muted)
         })
   }

   /// Takes the expression that is being typed.
   func apply_typed()
   {
      let rows = ProgressionEdits.rows(project)

      guard rows.indices.contains(picked), rows[picked].way == ProgressionEdits.Way.derived.rawValue else
      {
         return
      }

      let row = rows[picked]
      let text = expression.text(over: row.expr ?? "")

      if text != row.expr ?? ""
      {
         set_derived(text, row.range.map { $0.items.map(\.words).joined(separator: " ") } ?? "")
      }
   }

   private func set_derived(_ text: String, _ range: String)
   {
      let parts = range.split(separator: " ")
      let bounds = parts.compactMap { Int($0) }

      guard parts.isEmpty || bounds.count == parts.count && parts.count == ProgressionPanel.BOUNDS else
      {
         say("The range is two whole numbers (or empty: the role's values).")
         refresh()
         return
      }

      set("Generation expression")
      {
         try ProgressionEdits.set_derived($0, $1, text, range: bounds.isEmpty ? nil : .integers(bounds))
      }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   func preview(_ row: ProgressionEdits.Row?) -> Node
   {
      let is_enabled = row?.way == ProgressionEdits.Way.derived.rawValue
      let names = ProgressionEdits.input_names(project)
      let values = input_values
      let all = project.names_of("species")
      species = all.contains(species) ? species : ProgressionPanel.NO_SPECIES

      let rows = names.map { [DataTable.Cell($0), DataTable.Cell(String(values[$0] ?? 0))] }
      let columns = [DataTable.Column("Input", width: ProgressionPanel.INPUT_WIDTH),
                     DataTable.Column("Value", is_enabled ? .text : .fixed)]
      let table = DataTable(columns, rows, commit: { [weak self] row, _, text in self?.set_input(names[row], text) })

      return .column(
         Node(.table(table)).with(key: Label.INPUTS, height: ProgressionPanel.INPUTS_HEIGHT),
         .choice(Label.SPECIES, [ProgressionPanel.NO_SPECIES] + all, species)
         { [weak self] in
            self?.pick_species($0)
         }.with(enabled: is_enabled),
         .row(.number(Label.ELEMENT, element, 0...ProgressionPanel.MAX_ELEMENT)
              { [weak self] in
                 self?.element = $0
                 self?.refresh()
              }.with(enabled: is_enabled),
              .button(Label.RUN) { [weak self] in self?.run_preview() }
                 .with(tip: "Evaluate the expression as the engine would", enabled: is_enabled),
              .label(result)))
   }

   /// What the inputs have: the typed values over those of the species.
   private var input_values: [String: Int]
   {
      let name = species == ProgressionPanel.NO_SPECIES ? nil : species
      return ProgressionEdits.species_values(project, name).merging(inputs) { $1 }
   }

   /// Takes a species, whose own values fill the inputs for them.
   private func pick_species(_ name: String)
   {
      species = name
      inputs = inputs.filter { !$0.key.hasPrefix(BattleProgression.SPECIES_PREFIX) }
      refresh()
   }

   private func set_input(_ name: String, _ text: String)
   {
      if let value = Int(text.trimmed), ProgressionPanel.INPUT_RANGE.contains(value)
      {
         inputs[name] = value
      }
      else
      {
         say("An input is a whole number.")
      }

      refresh()
   }

   private func run_preview()
   {
      apply_typed()
      let name = species == ProgressionPanel.NO_SPECIES ? nil : species

      do
      {
         result = "= \(try ProgressionEdits.preview(project, picked, input_values, element: element, species: name))"
      }
      catch
      {
         result = words(for: error)
      }

      refresh()
   }
}
