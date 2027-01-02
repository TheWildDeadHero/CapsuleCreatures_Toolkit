/// The type chart's tiers, how they combine, and the grid of matchups (Structure > Tiers & Chart).
final class TiersChartPanel: RowsPanel
{
   /// The choice that leaves the default tier to the engine.
   static let FIRST_X1 = "(first x1 tier)"

   private lazy var tiers = TierTable(self, rows)
   private lazy var grid = MatchupGrid(self)

   override var id: String { "chart" }
   override var title: String { "Tiers & Chart" }

   override var note: String
   {
      return "A tier scales (Q8 factor, 256 = x1) or is decisive (zero: no effect; ko). The first decisive tier of a " +
             "defender's types ends the matchup; the scaling ones combine as the combine mode says (exponent needs " +
             "powers of two)."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      let rows = NamedRows(self, word: "tier", names: { ChartEdits.tier_names(project) }, .init(
         remove: { [weak self] in try self?.remove($0) },
         rename: { _ = try ChartEdits.rename_tier(project, $0, to: $1) },
         move: { try ChartEdits.move_tier(project, $0, by: $1) }))
      rows.allow = { [weak self] in self?.allow($0) ?? false }
      return rows
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func content() -> [Node]
   {
      let shown = ChartEdits.tier_rows(project)
      let list = Node.column(
         tiers.view(shown),
         rows.buttons(.init(add: "Add a scaling tier at x1 after the selected one",
                            remove: "Remove the selected tier (its cells take another)",
                            rename: "Rename the selected tier; the cells follow", up: "Earlier in the list",
                            down: "Later in the list"), add: { [weak self] in self?.add() }))

      return [
         .split(is_horizontal: false, list.with(fills: true),
                .column(settings, grid.view(shown)).with(fills: true)).with(fills: true),
      ]
   }

   private var settings: Node
   {
      let options = ChartEdits.options(project)
      let messages = ChartEdits.message_keys(project)
      let most = TypeChart.MAX_TYPES_PER
      let types = word("type", many: true)

      let left = Node.column(
         .choice("Combine", TypeChart.COMBINE_MODES, options.combine) { [weak self] in
            self?.set("combine", .string($0))
         },
         .choice("Default tier", ChartEdits.tier_names(project),
                 options.is_default_given ? options.default_tier : nil, none: TiersChartPanel.FIRST_X1) { [weak self] in
            self?.set("default", .optional($0))
         },
         .choice("Above x1 says", messages, options.above, none: Node.NO_CHOICE) { [weak self] in
            self?.set("above", .optional($0))
         })
      let right = Node.column(
         .number("\(types) per species", options.types_per_species.integer ?? 1, 1...most) { [weak self] in
            self?.set("types_per_species", .int($0))
         },
         .number("Added \(types)", options.added_types.integer ?? 0, 0...most) { [weak self] in
            self?.set("added_types", .int($0))
         },
         .choice("Below x1 says", messages, options.below, none: Node.NO_CHOICE) { [weak self] in
            self?.set("below", .optional($0))
         })
      return .row(left.with(fills: true), right.with(fills: true))
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func set(_ key: String, _ value: Json)
   {
      change("Chart setting") { try ChartEdits.set_option(project, key, value) }
   }

   private func add() { rows.ask_to_add { _ = try ChartEdits.add_tier(project, $0, at: $1) } }

   /// The tier the cells of a removed one take, as the user answered.
   private var replacement: String?

   /// Asks which tier the cells of a removed one take, when there are any.
   private func allow(_ step: NamedRows.Step) -> Bool
   {
      guard case .remove(let name) = step else
      {
         return true
      }

      let is_default = ChartEdits.options(project).default_tier == name
      replacement = nil

      guard is_default || ChartEdits.uses(project, of: name) > 0 else
      {
         return true
      }

      let others = ChartEdits.tier_names(project).filter { $0 != name }
      replacement = ask("Remove tier", "Cells naming \(name) take:", among: others)

      // Without another tier the change says why it can't be.
      return replacement != nil || others.isEmpty
   }

   private func remove(_ name: String) throws
   {
      _ = try ChartEdits.remove_tier(project, name, replacement: replacement)
   }
}
