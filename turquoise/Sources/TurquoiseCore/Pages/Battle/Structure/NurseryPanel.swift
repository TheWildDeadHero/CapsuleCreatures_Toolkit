/// Eggs and the nurseries that make them, and which systems take eggs at all.
final class NurseryPanel: BattlePanel
{
   static let NONE = "(none)"

   private static let REFUSALS_HEIGHT = 420.0

   /// The key of the table of the refusals, and the word of the rule below it.
   static let REFUSALS = "refusals"
   static let TRANSFER = "Transferred eggs (no egg role)"

   /// The picked nursery's name.
   var picked: String?

   override var id: String { "nursery" }
   override var title: String { "Nursery" }
   override var group: BattleGroup { .structure }

   override func pick(_ entry: String) -> Bool
   {
      guard NurseryEdits.names(project).contains(entry) else
      {
         return false
      }

      picked = entry
      return true
   }

   override func view() -> Node
   {
      let note = "An egg is an ordinary record with its egg role set and a hatch counter role holding the steps " +
                 "left; a method delivering eggs seeds the counter with the species' hatch cycles times its steps " +
                 "a cycle. Each run of the egg step effect takes its steps off every egg in the party (the `hatch`" +
                 " hook may change that) and an egg at 0 hatches, running the hatch script. A nursery holds " +
                 "records its method (kind nursery) checks on each run of the check step effect; scripts name one " +
                 "with `in NAME`, and mean the first one without it. Every system that uses records refuses eggs " +
                 "unless its flag below allows them."

      return .column(
         .label(note, .muted),
         .split(is_horizontal: true,
                .scroll(.column(.group("Eggs", eggs), .group("Nurseries", nurseries))).with(fills: true),
                .scroll(.column(.label("Egg refusals: a system takes eggs only when its flag says so"), refusals,
                                transfer)).with(fills: true)).with(fills: true),
         compile_line)
   }

   // -- refusals -----------------------------------------------------------------------------------------------------

   private var refusals: Node
   {
      let rows = EggEdits.refusals(project)
      let cells = rows.map { row in
         [DataTable.Cell(row.label), DataTable.Cell(row.name), DataTable.Cell(ticked: row.takes_eggs)]
      }
      let columns = [DataTable.Column("System"), DataTable.Column("Entry"), DataTable.Column("Takes eggs", .check)]

      let table = DataTable(columns, cells, commit: { [weak self] index, _, text in
         self?.change("Egg refusal")
         {
            try self.map
            {
               try EggEdits.set_takes_eggs($0.project, rows[index].system, rows[index].name, text == DataTable.TICKED)
            }
         }
      })
      return Node(.table(table)).with(key: NurseryPanel.REFUSALS, height: NurseryPanel.REFUSALS_HEIGHT)
   }

   private var transfer: Node
   {
      let rule = EggEdits.transfer_rule(project)

      return .choice(NurseryPanel.TRANSFER, EggEdits.TRANSFER_RULES, rule) { [weak self] picked in
         if picked != rule
         {
            self?.change("Egg transfer rule")
            {
               try self.map { try EggEdits.set_transfer_rule($0.project, picked) }
            }
         }
      }
   }
}
