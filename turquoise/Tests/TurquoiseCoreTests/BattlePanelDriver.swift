import XCTest
@testable import TurquoiseCore

/// A page of the battle data in a window that isn't there, used by its controls as a user does.
final class BattlePanelDriver<Page: BattlePanel>
{
   let page: Page
   let host = SilentHost()

   /// What the page said in the status line, and the pages it asked for.
   private(set) var said: [String] = []
   private(set) var shown: [String] = []

   /// Whether another page can show what it is asked for.
   var can_show = true

   init(_ project: BattleProject)
   {
      page = Page(project)
      page.host = host
      page.on_status = { [weak self] in self?.said.append($0) }
      page.on_show = { [weak self] id, entry in
         self?.shown.append("\(id) \(entry ?? "")")
         return self?.can_show == true
      }

      // The window shows the page again after each change; a page that changes while it is shown would never end.
      page.on_change = { [weak self] in _ = self?.page.view() }
   }

   var view: Node { page.view() }

   /// Every text the page shows in labels.
   var labels: [String]
   {
      return view.all.compactMap { node in
         guard case .label(let text, _) = node.kind else
         {
            return nil
         }

         return text
      }
   }

   func shows(_ part: String) -> Bool { labels.contains { $0.contains(part) } }

   /// The text of the label with a key.
   func text(_ key: String) -> String? { view.all.first { $0.key == key }?.label }

   /// The text in a text field.
   func value(_ label: String) -> String?
   {
      for case .text_field(let field) in view.all.map(\.kind) where field.label == label
      {
         return field.value
      }

      return nil
   }

   /// The chosen name of a drop-down list.
   func chosen(_ label: String) -> String?
   {
      for case .choice(let choice) in view.all.map(\.kind) where choice.label == label
      {
         return choice.selected.map { choice.options[$0] }
      }

      return nil
   }

   /// Whether a button can be pressed; nil when it isn't shown.
   func is_enabled(_ name: String) -> Bool?
   {
      return view.all.first { $0.label == name || $0.key == name }?.is_enabled
   }

   /// Picks an entry of a list by its id.
   func select(_ list: String, _ id: String) throws { try view.list(list).select(id) }

   /// Types a text into a code field and leaves it.
   func type(_ key: String, _ text: String) throws
   {
      try view.code(key).focus()
      try view.code(key).commit(text)
      try view.code(key).finish()
   }

   /// The entries of a list with those below them.
   func entries(_ list: String) throws -> [ListEntry]
   {
      func all(_ entry: ListEntry) -> [ListEntry] { [entry] + entry.entries.flatMap(all) }
      return try view.list(list).entries.flatMap(all)
   }

   /// The texts of a table's rows.
   func rows(_ table: String) throws -> [[String]] { try view.table(table).rows.map { $0.map(\.text) } }
}
