/// A list of named entries that a page shows in a table: which one is picked, and the steps that add, remove, rename
/// and move entries. The page gives the changes.
final class NamedRows
{
   /// What is about to happen to an entry.
   enum Step
   {
      case remove(String)
      case rename(String)
      case move(String, by: Int)
   }

   /// The changes of the list. They run inside one undo step and throw what they refuse.
   struct Changes
   {
      let remove: (String) throws -> Void
      let rename: (String, String) throws -> Void
      let move: (String, Int) throws -> Bool
   }

   private unowned let panel: BattlePanel
   private let changes: Changes

   /// The names in the list's order.
   let names: () -> [String]

   /// What an entry is called, such as "stage".
   let word: () -> String

   /// Asks before a step that needs it; false leaves everything as it is.
   var allow: (Step) -> Bool = { _ in true }

   private var wished: String?

   init(_ panel: BattlePanel, word: @escaping @autoclosure () -> String, names: @escaping () -> [String],
        _ changes: Changes)
   {
      self.panel = panel
      self.word = word
      self.names = names
      self.changes = changes
   }

   // -- the picked entry ---------------------------------------------------------------------------------------------

   /// The picked entry's name, the first one's when the picked one is gone; nil for an empty list.
   var picked: String? { BattlePanel.kept(wished, in: names()) }

   /// The picked entry's row, or nil.
   var row: Int? { picked.flatMap(names().firstIndex) }

   /// The place after the picked entry, where a new one goes; nil for the end.
   var next_place: Int? { row.map { $0 + 1 } }

   /// Picks an entry, or the first one without a name; says whether there is one of the name.
   @discardableResult
   func pick(_ name: String?) -> Bool
   {
      guard name.map(names().contains) != false else
      {
         return false
      }

      wished = name
      panel.refresh()
      return true
   }

   /// Picks the entry of a row.
   func pick(row: Int)
   {
      let names = names()

      if names.indices.contains(row)
      {
         pick(names[row])
      }
   }

   // -- the steps ----------------------------------------------------------------------------------------------------

   /// Runs the change that adds an entry after the picked one, and picks it.
   @discardableResult
   func add(_ name: String, label: String? = nil, _ change: (String, Int?) throws -> Void) -> Bool
   {
      let place = next_place
      return panel.change(label ?? "Add \(word())") { try change(name, place) } && pick(name.trimmed)
   }

   /// Asks for the name of a new entry and adds it.
   func ask_to_add(_ label: String = "Name:", _ change: (String, Int?) throws -> Void)
   {
      if let name = panel.ask("Add \(word())", label)
      {
         add(name, change)
      }
   }

   func remove()
   {
      if let name = picked, allow(.remove(name)),
         panel.change("Remove \(word())", { try changes.remove(name) })
      {
         pick(nil)
      }
   }

   /// Renames an entry. A new name that is empty or the old one changes nothing.
   @discardableResult
   func rename(_ old: String, to given: String) -> Bool
   {
      let new = given.trimmed

      guard !new.isEmpty, new != old, allow(.rename(old)) else
      {
         // The table shows the old name again.
         panel.refresh()
         return false
      }

      return panel.change("Rename \(word())") { try changes.rename(old, new) } && pick(new)
   }

   /// Asks for the picked entry's new name.
   func ask_to_rename()
   {
      if let old = picked, let new = panel.ask("Rename \(word())", "New name:", start: old)
      {
         rename(old, to: new)
      }
   }

   func move(by delta: Int)
   {
      if let name = picked, allow(.move(name, by: delta))
      {
         panel.change("Move \(word())") { _ = try changes.move(name, delta) }
      }
   }

   // -- the buttons --------------------------------------------------------------------------------------------------

   /// What the pointer shows over the buttons.
   struct Tips
   {
      var add = ""
      var remove = ""

      /// Nil: names are changed in the table only.
      var rename: String?
      let up: String
      let down: String
   }

   /// The buttons below the table.
   /// - Parameters:
   ///   - add: asks for a new entry; nil leaves its button out.
   ///   - others: what else stands in the row.
   func buttons(_ tips: Tips, add: (() -> Void)? = nil, _ others: [Node] = []) -> Node
   {
      let row = row
      let last = names().count - 1

      return .row([
         add.map { Node.button("Add…", $0).with(tip: tips.add) },
         .button("Remove") { [weak self] in self?.remove() }.with(tip: tips.remove, enabled: row != nil),
         tips.rename.map { tip in
            Node.button("Rename…") { [weak self] in self?.ask_to_rename() }.with(tip: tip, enabled: row != nil)
         },
         .button("Up") { [weak self] in self?.move(by: -1) }.with(tip: tips.up, enabled: (row ?? 0) > 0),
         .button("Down") { [weak self] in self?.move(by: 1) }.with(tip: tips.down, enabled: (row ?? last) < last),
      ].compactMap { $0 } + others)
   }
}
