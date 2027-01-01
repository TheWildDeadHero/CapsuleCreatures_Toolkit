/// A tab of the Bestiary page.
class BestiaryPanel: Panel
{
   /// Width of the list on the left of most tabs, in points.
   static let LIST_WIDTH = 300.0

   let bestiary: Bestiary

   init(_ bestiary: Bestiary)
   {
      self.bestiary = bestiary
      super.init()
   }

   /// Called when the tab comes to the front.
   func appear() {}

   /// Asks for a name; nil when cancelled or left empty.
   func ask(_ title: String, _ label: String, start: String = "") -> String?
   {
      let text = host.ask_text(title, label, start: start)?.trimmed
      return text?.isEmpty == false ? text : nil
   }

   /// A name that is still there, or the first one.
   static func settled(_ chosen: String?, in names: [String]) -> String?
   {
      return chosen.flatMap { names.contains($0) ? $0 : nil } ?? names.first
   }

   /// The place after a chosen name, or nil for the end.
   static func place(after chosen: String?, in names: [String]) -> Int?
   {
      return chosen.flatMap { names.firstIndex(of: $0) }.map { $0 + 1 }
   }

   /// A button; its tip says what it does.
   func button(_ label: String, _ tip: String? = nil, enabled: Bool = true, _ click: @escaping () -> Void) -> Node
   {
      return Node.button(label, click).with(tip: tip, enabled: enabled)
   }

   /// A list with its title and the buttons that change it.
   func listing(_ title: String, _ key: String, _ list: EntryList, _ buttons: [Node] = []) -> Node
   {
      return .column(.label(title), Node(.list(list)).with(key: key, fills: true),
                     buttons.isEmpty ? nil : .row(buttons))
         .with(width: BestiaryPanel.LIST_WIDTH)
   }

   /// The entries as a list shows them, each with its species.
   var entry_list: [ListEntry]
   {
      return bestiary.entries.compactMap { entry in
         entry.text("key").map { ListEntry($0, $0, detail: entry.text("species") ?? "") }
      }
   }

   /// The counters of a preview ("met=2, defeated=3").
   static func counters(_ text: String) throws -> [String: Int]
   {
      var found: [String: Int] = [:]

      for part in BestiaryText.names(text)
      {
         let sides = part.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)

         guard sides.count > 1, let number = WholeNumber.read(sides[1]) else
         {
            throw DocumentError("\(JsonText.repr(part)): COUNTER=N with a whole number")
         }

         found[sides[0].trimmed] = number
      }

      return found
   }
}

/// A list of names, each with settings of its own: the dexes, the parameters, the areas.
class BestiaryNamesPanel: BestiaryPanel
{
   /// What the names are, in the words of the buttons.
   struct Words
   {
      let title: String
      let one: String
      let add_tip: String
      var rename_tip: String?
      var remove_tip: String?
   }

   static let NAMES = "names"

   private let words: Words

   /// The chosen name.
   private(set) var chosen: String?

   init(_ bestiary: Bestiary, _ words: Words)
   {
      self.words = words
      super.init(bestiary)
   }

   /// The names in the manifest's order.
   var names: [String] { [] }

   /// The list's text of a name.
   func text(of name: String) -> String { name }

   func add() throws -> String? { nil }

   func rename(_ name: String, to new: String) throws {}

   func remove(_ name: String) throws {}

   func move(_ name: String, by delta: Int) throws {}

   /// Called when another name is chosen.
   func forget_form() {}

   /// What is right of the list: the chosen name's settings.
   func settings_view() -> Node { .column() }

   func choose(_ name: String?)
   {
      chosen = name
      forget_form()
      refresh()
   }

   override func view() -> Node
   {
      let settled = BestiaryPanel.settled(chosen, in: names)

      if settled != chosen
      {
         chosen = settled
         forget_form()
      }

      let list = EntryList(names.map { ListEntry($0, text(of: $0)) }, selected: chosen) { [self] in choose($0) }
      let has_one = chosen != nil
      let buttons = [
         button("Add...", words.add_tip) { [self] in add_one() },
         button("Rename...", words.rename_tip, enabled: has_one) { [self] in rename_chosen() },
         button("Remove", words.remove_tip, enabled: has_one) { [self] in
            chosen.map { name in _ = attempt("Remove \(words.one)") { try remove(name) } }
         },
         button("Up", enabled: has_one) { [self] in move_chosen(by: -1) },
         button("Down", enabled: has_one) { [self] in move_chosen(by: 1) }]
      return Node.split(is_horizontal: true, listing(words.title, BestiaryNamesPanel.NAMES, list, buttons),
                        settings_view().with(fills: true)).with(fills: true)
   }

   private func add_one()
   {
      var made: String?
      attempt("Add \(words.one)") { made = try add() }
      made.map { choose($0) }
   }

   private func rename_chosen()
   {
      if let chosen, let new = ask("Rename \(words.one)", "New name:", start: chosen), new != chosen,
         attempt("Rename \(words.one)", { try rename(chosen, to: new) })
      {
         choose(new)
      }
   }

   private func move_chosen(by delta: Int)
   {
      if let chosen
      {
         attempt("Move \(words.one)") { try move(chosen, by: delta) }
      }
   }
}
