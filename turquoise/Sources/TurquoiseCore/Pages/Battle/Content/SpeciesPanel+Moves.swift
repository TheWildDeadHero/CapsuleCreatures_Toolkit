/// The moves a species learns and can be taught, and the items it holds when met without an owner.
extension SpeciesPanel
{
   private static let LEARNSET_KEY = "learnset"
   private static let LEARNSET_HEIGHT = 180.0
   private static let LEVEL_WIDTH = 80.0
   private static let EXAMPLE_CHANCE = "5%"

   // -- the learnset --------------------------------------------------------------------------------------------------

   func learnset_group(_ entry: JsonObject) -> Node
   {
      let rows = (entry.array(SpeciesPanel.LEARNSET_KEY)?.items ?? []).map { row in
         let parts = row.array?.items ?? []
         return [0, 1].map { DataTable.Cell(parts.indices.contains($0) ? parts[$0].words : "?") }
      }
      learnset_rows = learnset_rows.filter(rows.indices.contains)

      var table = DataTable([DataTable.Column("Level", width: SpeciesPanel.LEVEL_WIDTH), DataTable.Column("Move")],
                            rows)
      table.picked = learnset_rows
      table.pick = { [weak self] in
         self?.learnset_rows = $0
         self?.refresh()
      }

      let moves = project.names_of("moves")
      let most = max(1, project.level_max)
      learn_move = BattlePanel.kept(learn_move, in: moves)
      learn_level = min(learn_level, most)

      return .group("Learnset", .column(
         Node(.table(table)).with(key: Control.LEARNSET, height: SpeciesPanel.LEARNSET_HEIGHT),
         .row(.number(word("level"), learn_level, 1...most) { [weak self] in
                 self?.learn_level = $0
                 self?.refresh()
              },
              .choice(word("move"), moves, learn_move) { [weak self] in
                 self?.learn_move = $0
                 self?.refresh()
              },
              .button("Add") { [weak self] in self?.learn() }
                 .with(key: Control.LEARN, enabled: learn_move != nil),
              .button("Remove selected") { [weak self] in self?.forget() }
                 .with(key: Control.FORGET, enabled: !learnset_rows.isEmpty))))
   }

   private func learn()
   {
      if let picked, let learn_move
      {
         change("Learn move") { try LearnsetEdits.learn(project, picked, learn_level, learn_move) }
      }
   }

   private func forget()
   {
      guard let entry else
      {
         return
      }

      let rows = entry.array(SpeciesPanel.LEARNSET_KEY)?.items ?? []
      let kept = rows.enumerated().filter { !learnset_rows.contains($0.offset) }.map(\.element)
      learnset_rows = []
      set_field(SpeciesPanel.LEARNSET_KEY, .array(JsonArray(kept)), label: "Remove learnset rows")
   }

   // -- what it can be taught -----------------------------------------------------------------------------------------

   var teachable_row: Node
   {
      let taught = picked.flatMap { try? LearnsetEdits.teachable(project, $0) } ?? []
      let none = "(none listed: any move while no species lists any)"
      let can_change = learn_move != nil

      return .row(.label("Teachable"), .label(taught.isEmpty ? none : taught.joined(separator: ", ")),
                  .button("Add move") { [weak self] in self?.set_teachable(true) }
                     .with(tip: "The learn row's move can be taught", enabled: can_change),
                  .button("Remove move") { [weak self] in self?.set_teachable(false) }
                     .with(tip: "The learn row's move cannot", enabled: can_change))
   }

   private func set_teachable(_ on: Bool)
   {
      if let picked, let learn_move
      {
         change("Teachable") { _ = try LearnsetEdits.set_teachable(project, picked, learn_move, on) }
      }
   }

   // -- what it holds ------------------------------------------------------------------------------------------------

   /// The items a creature of the species met without an owner holds, in the draw's order.
   var unowned_rows: Node
   {
      let items = project.names_of("items")
      unowned_item = BattlePanel.kept(unowned_item, in: items)

      let draw = UnownedItemEdits.draw_text(project)
      let tip = draw.isEmpty ? "no species lists items: a battle draws nothing" : "\(draw) at the start of a battle"
      let has_item = unowned_item != nil
      let chance_tip = "the chance an unowned creature holds the item: a percentage or a fraction"

      return .column(
         .row(.label("Held items (unowned)"), .label(held_text).with(tip: tip)),
         .row(.choice(word("item"), items, unowned_item) { [weak self] in
                 self?.unowned_item = $0
                 self?.refresh()
              }.with(key: Control.UNOWNED_ITEM),
              .text("Chance", unowned_chance, placeholder: SpeciesPanel.EXAMPLE_CHANCE) { [weak self] in
                 self?.unowned_chance = $0.trimmed
                 self?.refresh()
              }.with(tip: chance_tip),
              .button("Set") { [weak self] in self?.set_held() }
                 .with(key: Control.UNOWNED_SET, tip: "List the item with this chance, or change its chance",
                       enabled: has_item),
              .button("Remove") { [weak self] in self?.remove_held() }
                 .with(key: Control.UNOWNED_REMOVE, tip: "Take the item out of the list", enabled: has_item),
              .button("Up") { [weak self] in self?.move_held(by: -1) }
                 .with(key: Control.UNOWNED_UP, tip: "Earlier in the draw", enabled: has_item),
              .button("Down") { [weak self] in self?.move_held(by: 1) }
                 .with(key: Control.UNOWNED_DOWN, tip: "Later in the draw", enabled: has_item)))
   }

   private var held_text: String
   {
      do
      {
         let shown = try UnownedItemEdits.describe(project, picked ?? "")
         return shown.isEmpty ? "(none: an unowned creature holds nothing)" : shown
      }
      catch
      {
         return "(\(words(for: error)))"
      }
   }

   private func set_held()
   {
      guard let picked, let unowned_item, !unowned_chance.isEmpty else
      {
         return say("Enter the chance first, such as \(SpeciesPanel.EXAMPLE_CHANCE).")
      }

      change("Unowned held item")
      {
         _ = try UnownedItemEdits.set_item(project, picked, unowned_item, chance: .string(unowned_chance))
      }
   }

   private func remove_held()
   {
      if let picked, let unowned_item
      {
         change("Remove unowned held item") { _ = try UnownedItemEdits.remove_item(project, picked, unowned_item) }
      }
   }

   private func move_held(by offset: Int)
   {
      if let picked, let unowned_item
      {
         change("Move unowned held item")
         {
            _ = try UnownedItemEdits.move_item(project, picked, unowned_item, by: offset)
         }
      }
   }
}
