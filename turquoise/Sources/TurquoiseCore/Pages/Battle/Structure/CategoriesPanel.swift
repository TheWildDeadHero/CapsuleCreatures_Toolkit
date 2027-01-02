/// The move categories with the stats their damage uses, and where a damaging move's category comes from (Structure >
/// Categories).
final class CategoriesPanel: RowsPanel
{
   /// The keys of the page's other tables.
   enum TableKey
   {
      static let BY_TYPE = "category_by_type"
      static let HITS = "hit_category_by_type"
   }

   private enum Column: String, TableColumn
   {
      case index = "#", name = "Name", damaging = "Damaging", offense = "Offense", defense = "Defense"
      case moves = "Moves", self_hit = "Self-hit"

      var title: String { rawValue }

      var input: DataTable.Input
      {
         switch self
         {
            case .name: return .text
            case .damaging: return .check
            case .offense, .defense: return .choice([])
            default: return .fixed
         }
      }
   }

   private enum TypeColumn: String, TableColumn
   {
      case type = "Type", category = "Category", moves = "Damaging moves"

      var title: String { rawValue }
      var input: DataTable.Input { self == .category ? .choice([]) : .fixed }
   }

   private enum HitColumn: String, TableColumn
   {
      case type = "Hit type", category = "Category"

      var title: String { rawValue }
      var input: DataTable.Input { self == .category ? .choice([]) : .fixed }
   }

   private static let SELF_HIT = "yes"

   override var id: String { "categories" }
   override var title: String { (try? BattleWords.kind_label(project, "categories", many: true)) ?? "Categories" }

   override var note: String
   {
      return "A category's damage attacks with its offense stat against the target's defense stat (a category " +
             "without them deals no formula damage). A move names its category (default: the first), or its type " +
             "decides a damaging move's category."
   }

   override func make_rows() -> NamedRows
   {
      let project = project
      return NamedRows(self, word: "category", names: { project.names_of("categories") }, .init(
         remove: { try CategoryEdits.remove(project, $0) },
         rename: { _ = try CategoryEdits.rename(project, $0, to: $1) },
         move: { try CategoryEdits.move(project, $0, by: $1) }))
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func content() -> [Node]
   {
      let shown = CategoryEdits.rows(project)
      let stats = CategoryEdits.damage_stats(project)
      let most = BattleStats.MAX_CATEGORIES
      let list = Node.column(
         table(shown, { CategoriesPanel.cell($0, $1, stats) },
               commit: { [weak self] in self?.enter($0, $1, $2.trimmed) }),
         rows.buttons(.init(add: "Add a non-damaging category",
                            remove: "Remove the selected one (nothing may name it)",
                            rename: "Rename it; moves and logic follow",
                            up: "Lower index (the first is the moves' default)", down: "Higher index"),
                      add: { [weak self] in self?.add() }))

      return [
         StructurePanel.budget_line("\(shown.count)/\(most) categories", is_over: shown.count > most),
         .split(is_horizontal: false, list.with(fills: true), sources.with(fills: true)).with(fills: true),
      ]
   }

   private static func cell(_ row: CategoryEdits.Row, _ column: Column, _ stats: [String]) -> DataTable.Cell
   {
      switch column
      {
         case .index: return .init("\(row.index)")
         case .name: return .init(row.name ?? "")
         case .damaging: return .init(ticked: row.damaging)
         case .offense: return .init(row.offense ?? "", enabled: row.damaging, options: stats)
         case .defense: return .init(row.defense ?? "", enabled: row.damaging, options: stats)
         case .moves: return .init("\(row.moves)")
         case .self_hit: return .init(row.self_hit ? SELF_HIT : "")
      }
   }

   /// Where a damaging move's category comes from, with the table that goes with it.
   private var sources: Node
   {
      let source = CategoryEdits.source(project)
      let all = CategoryEdits.Source.allCases
      let choices = (try? CategoryEdits.damaging_categories(project)) ?? []
      let picker = Node(.choice(Choice(label: "A damaging move's category comes from", options: all.map(\.words),
                                       selected: all.firstIndex(of: source) ?? 0) { [weak self] in
         self?.set_source(all[$0])
      })).with(tip: "By type: each type takes its moves' most common damaging category (a damaging move of another " +
                    "one takes its type's); by move: every move keeps its category")

      return .column([picker] + (source == .type ? by_type(choices) : by_hit(choices)))
   }

   private func by_type(_ choices: [String]) -> [Node]
   {
      let shown = (try? CategoryEdits.type_rows(project)) ?? []
      let table = DataTable.keyed(shown, { (row, column: TypeColumn) in
         switch column
         {
            case .type: return .init(row.type)
            case .category: return .init(row.category ?? "", enabled: true, options: choices)
            case .moves: return .init("\(row.moves)")
         }
      }, commit: { [weak self] in self?.set_type($0.type, $2) })

      return [
         .label("Category by type: a damaging move takes its type's category (a status move still names its own)"),
         Node(.table(table)).with(key: TableKey.BY_TYPE, fills: true),
      ]
   }

   private func by_hit(_ choices: [String]) -> [Node]
   {
      let shown = CategoryEdits.hit_rows(project)
      let box = Node.check("A hit whose type is not its move's own (the move_type point changed it) takes that " +
                           "type's category", !shown.isEmpty) { [weak self] in
         self?.set_hit($0)
      }.with(tip: "A move whose type changes when it is used: the category follows the type it hits with (the " +
                  "structure's hit_category_by_type; each type starts with its moves' most common damaging category)")

      guard !shown.isEmpty else
      {
         return [box]
      }

      let table = DataTable.keyed(shown, { (row, column: HitColumn) in
         column == .type ? .init(row.type) : .init(row.category ?? "", enabled: true, options: choices)
      }, commit: { [weak self] in self?.set_hit_type($0.type, $2) })
      return [box, Node(.table(table)).with(key: TableKey.HITS, fills: true)]
   }

   // -- what its controls do -----------------------------------------------------------------------------------------

   private func enter(_ row: CategoryEdits.Row, _ column: Column, _ text: String)
   {
      guard let name = row.name else
      {
         return
      }

      switch column
      {
         case .name: rows.rename(name, to: text)
         case .offense: set_damage(name, text, row.defense)
         case .defense: set_damage(name, row.offense, text)
         case .index, .moves, .self_hit: break

         case .damaging:
            // A damaging category starts with the first two stats damage can use.
            let stats = text == DataTable.TICKED ? CategoryEdits.damage_stats(project) : []
            set_damage(name, stats.first, stats.dropFirst().first ?? stats.first)
      }
   }

   private func set_damage(_ name: String, _ offense: String?, _ defense: String?)
   {
      change("Category damage") { try CategoryEdits.set_damage(project, name, offense: offense, defense: defense) }
   }

   private func set_source(_ source: CategoryEdits.Source)
   {
      change("Category mode") { _ = try CategoryEdits.set_source(project, source) }
   }

   private func set_type(_ type: String, _ category: String)
   {
      change("Type category") { _ = try CategoryEdits.set_type_category(project, type, category) }
   }

   private func set_hit(_ is_on: Bool)
   {
      change("Hit categories") { _ = try CategoryEdits.set_hit(project, is_on) }
   }

   private func set_hit_type(_ type: String, _ category: String)
   {
      change("Hit type category") { try CategoryEdits.set_hit_category(project, type, category) }
   }

   private func add() { rows.ask_to_add { _ = try CategoryEdits.add(project, $0, at: $1) } }
}

private extension CategoryEdits.Source
{
   var words: String
   {
      return self == .move ? "the move (each move names its category)" : "its type (category_by_type)"
   }
}
