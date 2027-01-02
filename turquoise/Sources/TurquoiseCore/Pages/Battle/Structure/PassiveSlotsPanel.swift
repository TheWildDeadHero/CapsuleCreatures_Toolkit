/// The slots a species fills with its passives (Structure > Passive slots).
final class PassiveSlotsPanel: RowsPanel
{
   private enum Column: String, TableColumn
   {
      case index = "#", name = "Name", rolled = "Rolled", species = "Species", members = "Members"

      var title: String { rawValue }

      var input: DataTable.Input
      {
         switch self
         {
            case .name: return .text
            case .rolled: return .check
            default: return .fixed
         }
      }
   }

   override var id: String { "passive_slots" }
   override var title: String { "Passive slots" }

   override var note: String
   {
      return "A species names one passive per slot (Content > Species); a party member names the slot its creature " +
             "has (Content > Parties). The generation list's passive_selector entry rolls one of the rolled slots; " +
             "an unrolled slot is one only data or logic gives (a hidden passive). Type a name to rename it."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      let rows = NamedRows(self, word: "passive slot", names: { PassiveSlotEdits.names(project) }, .init(
         remove: { _ = try PassiveSlotEdits.remove(project, $0) },
         rename: { _ = try PassiveSlotEdits.rename(project, $0, to: $1) },
         move: { try PassiveSlotEdits.move(project, $0, by: $1) }))
      rows.allow = { [weak self] in self?.confirm($0) ?? false }
      return rows
   }

   /// Asks before a step that changes the passives of saved creatures, which keep the number of their slot.
   private func confirm(_ step: NamedRows.Step) -> Bool
   {
      let (name, delta, what): (String, Int?, String)

      switch step
      {
         case .remove(let removed):
            (name, delta, what) = (removed, nil, "Remove")

         case .move(let moved, let by):
            (name, delta, what) = (moved, by, "Move")

         case .rename:
            return true
      }

      guard let warning = try? PassiveSlotEdits.saved_records_warning(project, name, moving: delta) else
      {
         return true
      }

      return host.confirm("\(what) passive slot", "\(warning)\n\n\(what) it anyway?", action: what)
   }

   private func budget() throws -> (text: String, is_over: Bool)
   {
      let count = PassiveSlotEdits.names(project).count
      let highest = PassiveSlotEdits.selector_max(project)
      let targets = try project.targets()
      return (try PassiveSlotEdits.budget(project, targets),
              try count > PassiveSlotEdits.most(targets) || highest.map { count - 1 > $0 } == true)
   }

   private var used_by: String
   {
      guard let name = rows.picked else
      {
         return ""
      }

      let users = (try? PassiveSlotEdits.users(project, name)) ?? []
      return "\(name) is used by: \(BattleEditing.listed(users, none: "nothing"))"
   }

   override func content() -> [Node]
   {
      return [
         StructurePanel.budget_line(budget),
         table(PassiveSlotEdits.rows(project), { (row, column: Column) in
            switch column
            {
               case .index: return .init("\(row.index)")
               case .name: return .init(row.name)
               case .rolled: return .init(ticked: row.rolled, tip: "The generation list may roll this slot")
               case .species: return .init("\(row.species)")
               case .members: return .init("\(row.members)")
            }
         }, commit: { [weak self] in self?.enter($0, $1, $2) }),
         rows.buttons(.init(add: "Add a slot after the selected one",
                            remove: "Remove the selected slot (species' passives in it go; members fall back to the " +
                                    "first)",
                            rename: "Rename it; members naming it follow",
                            up: "Lower number (species' passives follow)",
                            down: "Higher number (species' passives follow)"), add: { [weak self] in self?.add() }),
         .label(used_by),
      ]
   }

   private func enter(_ row: PassiveSlotEdits.Row, _ column: Column, _ text: String)
   {
      if column == .name
      {
         rows.rename(row.name, to: text)
      }
      else if column == .rolled
      {
         change("Passive slot rolled")
         {
            try PassiveSlotEdits.set_rolled(project, row.name, text == DataTable.TICKED)
         }
      }
   }

   private func add()
   {
      rows.ask_to_add("Name (a lower-case identifier):") {
         _ = try PassiveSlotEdits.add(project, $0, at: $1)
      }
   }
}
