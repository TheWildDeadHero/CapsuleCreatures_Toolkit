/// The values of the picked stage with their entries and what the engine makes of them.
final class StageEntriesBox
{
   /// The keys of the box's controls.
   enum Key
   {
      static let ENTRIES = "entries"
   }

   private enum Column: String, TableColumn
   {
      case stage = "Stage", entry = "Entry", means = "Means", result = "Result"

      var title: String { rawValue }
      var input: DataTable.Input { self == .entry ? .text : .fixed }
   }

   /// What an entry of a stage without a table says.
   private static let NO_TABLE = "x1"

   private unowned let page: BattlePanel

   init(_ page: BattlePanel) { self.page = page }

   private var project: BattleProject { page.project }

   func view(_ row: StageEdits.Row?) -> Node
   {
      guard let row, let name = row.name, let range = row.range, range.count == BattleChecks.PAIR else
      {
         return .column(.label(row.map { "\($0.name ?? "The stage") has no range." } ?? "No stage selected."))
      }

      let what = row.kind == StageEdits.CRIT_KIND ? "odds" : "a value of \(StageEdits.PREVIEW_VALUE)"
      var steps: [StageEdits.Step] = []
      var note = ""

      do
      {
         steps = try StageEdits.preview(project, name)
      }
      catch
      {
         note = " (no results while the data does not compile: \(words(for: error)))"
      }

      let values = range[0] <= range[1] ? Array(range[0]...range[1]) : []
      let table = DataTable.keyed(values, { (value, column: Column) in
         let step = steps.first { $0.value == value }

         switch column
         {
            case .stage: return .init(value > 0 ? "+\(value)" : "\(value)")
            case .means: return .init(step?.how ?? "")
            case .result: return .init(step?.result ?? "")

            case .entry:
               return .init(StageEntriesBox.text(row.table, value - range[0]), enabled: row.mode != .formula,
                            tip: row.mode == .table ? nil : "Typing an entry gives the stage a table (x1 elsewhere)")
         }
      }, commit: { [weak self] in self?.enter(name, $0, $2.trimmed) })

      return .column(.label("\(name): entries per stage value, and what the engine makes of \(what)\(note)"),
                     Node(.table(table)).with(key: Key.ENTRIES, fills: true))
   }

   /// An entry of a stage's table: "num/den", or odds as they are.
   private static func text(_ table: Json, _ place: Int) -> String
   {
      guard let entries = table.array?.items, entries.indices.contains(place) else
      {
         return NO_TABLE
      }

      let pair = entries[place].array?.items.map(\.words)
      return pair?.count == BattleChecks.PAIR ? pair!.joined(separator: "/") : entries[place].words
   }

   private func enter(_ name: String, _ value: Int, _ text: String)
   {
      page.change("Stage table") { try StageEdits.set_entry(project, name, value, .string(text)) }
   }
}
