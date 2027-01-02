/// The pockets of the bag (Structure > Pockets).
final class PocketsPanel: RowsPanel
{
   private enum Column: String, TableColumn
   {
      case index, name, label, capacity, quantity_max, sort, first, items

      var title: String
      {
         switch self
         {
            case .index: return "#"
            case .name: return "Name"
            case .label: return "Label"
            case .capacity: return "Slots"
            case .quantity_max: return "Most of one"
            case .sort: return "Sort"
            case .first: return "First slot"
            case .items: return "Items"
         }
      }

      var input: DataTable.Input
      {
         switch self
         {
            case .name, .label, .capacity, .quantity_max: return .text
            case .sort: return .choice(PocketEdits.SORT_RULES)
            default: return .fixed
         }
      }
   }

   override var id: String { "pockets" }
   override var title: String { "Pockets" }

   override var note: String
   {
      return "The bag is the pockets one after another: each holds as many distinct items as its slots, up to its " +
             "most of one item each. An item names its pocket on Content > Items (an item without one cannot go into " +
             "the bag). Saved games keep their bag by slot: changing the pockets makes older saves another game's."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      return NamedRows(self, word: "pocket", names: { PocketEdits.names(project) }, .init(
         remove: { try PocketEdits.remove(project, $0) },
         rename: { _ = try PocketEdits.rename(project, $0, to: $1) },
         move: { try PocketEdits.move(project, $0, by: $1) }))
   }

   private var used_by: String
   {
      guard let name = rows.picked else
      {
         return ""
      }

      let items = (try? PocketEdits.users(project, name)) ?? []
      return "\(name) holds: \(BattleEditing.listed(items, none: "no item"))"
   }

   override func content() -> [Node]
   {
      let shown = PocketEdits.rows(project)
      let picked = shown.first { $0.name == rows.picked }
      let sort = Node.choice("Sort", PocketEdits.SORT_RULES, picked?.sort) { [weak self] rule in
         self?.rows.picked.map { self?.set($0, .sort, .string(rule)) }
      }

      return [
         StructurePanel.budget_line { try PocketEdits.budget(project, targets: project.targets()) },
         table(shown, { (row, column: Column) in
            switch column
            {
               case .index: return .init("\(row.index)")
               case .name: return .init(row.name)
               case .label: return .init(row.label)
               case .capacity: return .init("\(row.capacity)")
               case .quantity_max: return .init("\(row.quantity_max)")
               case .sort: return .init(row.sort)
               case .first: return .init("\(row.first)")
               case .items: return .init("\(row.items)")
            }
         }, commit: { [weak self] in self?.enter($0.name, $1, $2.trimmed) }),
         rows.buttons(.init(add: "Add a pocket after the selected one",
                            remove: "Remove the selected pocket (no item names it)",
                            up: "Earlier in the bag", down: "Later in the bag"), add: { [weak self] in self?.add() },
                      [sort.with(enabled: picked != nil)]),
         .label(used_by),
      ]
   }

   private func enter(_ name: String, _ column: Column, _ text: String)
   {
      switch column
      {
         case .name:
            rows.rename(name, to: text)

         case .capacity, .quantity_max:
            // A text that is no number is refused by name.
            set(name, column, Int(text).map(Json.int) ?? .string(text))

         default:
            set(name, column, .string(text))
      }
   }

   private func set(_ name: String, _ column: Column, _ value: Json)
   {
      rows.pick(name)
      change("Pocket \(column.rawValue)") { try PocketEdits.set(project, name, column.rawValue, value) }
   }

   private func add()
   {
      rows.ask_to_add("Name (a lower-case identifier):") { _ = try PocketEdits.add(project, $0, at: $1) }
   }
}
