import XCTest
@testable import TurquoiseCore

/// Uses whatever control a page shows, one after another, as a user who tries everything.
final class StructureSweepTests: StructurePageCase
{
   /// Texts typed into every field: empty, a number and nonsense.
   private static let TEXTS = ["", "3", "]] \u{1F980} =="]

   func test_every_control_of_every_page() throws
   {
      for type in BattlePage.STRUCTURE_PAGES
      {
         let id = type.init(project).id

         XCTAssertTrue(page.show_page(id), id)
         try sweep_tabs(id, [])
      }
   }

   /// The tabs that are shown, by their outermost view.
   private func tabs(below path: [String]) -> Tabs?
   {
      for case .tabs(let tabs) in view.all.map(\.kind) where !tabs.tabs.contains(where: { path.contains($0.id) })
      {
         return tabs
      }

      return nil
   }

   private func sweep_tabs(_ page_id: String, _ path: [String]) throws
   {
      guard let tabs = tabs(below: path) else
      {
         return sweep(page_id, path)
      }

      for tab in tabs.tabs
      {
         try view.show_tab(tab.id)
         try sweep_tabs(page_id, path + [tab.id])
      }
   }

   /// Uses each control with each input and takes the change back.
   private func sweep(_ page_id: String, _ path: [String])
   {
      let before = structure.copy()

      for index in view.all.indices
      {
         for round in 0..<StructureSweepTests.TEXTS.count
         {
            // A control may have led to another page.
            page.show_page(page_id)
            path.forEach { try? view.show_tab($0) }
            let all = view.all

            guard all.indices.contains(index), use(all[index], round) else
            {
               break
            }

            page.show_page(page_id)
            _ = view

            // Two changes at most come from one use.
            var steps = 0

            while structure != before, steps < StructureSweepTests.TEXTS.count
            {
               page.undo()
               steps += 1
            }

            XCTAssertEqual(structure, before, "\(page_id) \(path): control \(index) \(all[index].label ?? "")")
         }
      }
   }

   /// Uses a control; says whether there is more to try on it.
   private func use(_ node: Node, _ round: Int) -> Bool
   {
      guard node.is_enabled else
      {
         return false
      }

      let text = StructureSweepTests.TEXTS[round]

      switch node.kind
      {
         case .button(let button):
            host.answer(.text("added_\(round)"))
            host.answer(.form { _ in })
            button.click()
            return round == 0

         case .text_field(let field):
            field.commit(text)

         case .number_field(let field):
            field.commit([field.range.lowerBound, field.range.upperBound, field.value][round])

         case .choice(let choice):
            guard choice.options.indices.contains(round) else
            {
               return false
            }

            choice.select(round)

         case .check(let check):
            check.set(round == 0)

         case .list(let list):
            guard let entry = list.entries.last else
            {
               return false
            }

            list.select(entry.id)
            list.activate?(entry.id)
            list.tick?(entry.id, round == 0)

         case .table(let table):
            return !table.rows.isEmpty && use(table, round)

         case .code(let code):
            code.commit(text)

         default:
            return false
      }

      return true
   }

   /// Uses the cells of a table's last row.
   private func use(_ table: DataTable, _ round: Int) -> Bool
   {
      let before = structure.copy()
      let row = table.rows.count - 1
      table.select(row)
      table.activate(row)

      for (column, cell) in table.rows[row].enumerated() where cell.is_enabled
      {
         switch cell.input ?? table.columns[column].input
         {
            case .fixed:
               break

            case .text:
               table.commit(row, column, StructureSweepTests.TEXTS[round])

            case .choice(let choices):
               choices.last.map { table.commit(row, column, $0) }

            case .check:
               table.commit(row, column, round == 0 ? DataTable.TICKED : DataTable.CLEARED)
         }

         if structure != before
         {
            page.undo()
         }
      }

      return true
   }
}
