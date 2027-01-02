/// A page with the entries of one list of the battle data beside a form for the picked one.
class EntryPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let ENTRIES = "entries"
   }

   private static let LIST_WIDTH = 240.0

   /// The picked entry's name, or nil when there is none.
   private(set) var picked: String?

   /// Which list of the battle data, one of `BattleEntries.KINDS`.
   var kind: String { "types" }

   override var title: String { (try? BattleWords.kind_label(project, kind, many: true)) ?? kind }

   /// The game's word for one entry.
   var entry_word: String { (try? BattleWords.kind_label(project, kind)) ?? kind }

   var names: [String] { BattleEntries.names(project, kind) }

   /// The picked entry's data, or nil when there is none.
   var entry: JsonObject?
   {
      picked = BattlePanel.kept(picked, in: names)
      return picked.flatMap { try? BattleEntries.entry(project, kind, $0) }
   }

   /// The form for an entry.
   func form(_ entry: JsonObject) -> Node { .column() }

   /// Removes an entry, inside a change.
   func remove_entry(_ name: String) throws { try BattleEntries.remove(project, kind, name) }

   override func pick(_ entry: String) -> Bool
   {
      guard names.contains(entry) else
      {
         return false
      }

      leave()
      picked = entry
      refresh()
      return true
   }

   override func view() -> Node
   {
      let shown = entry.map(form) ?? .label("No \(entry_word) yet: New adds one.", .muted)
      return .split(is_horizontal: true, entry_list.with(width: EntryPanel.LIST_WIDTH),
                    .column(.scroll(shown).with(key: picked, fills: true), compile_line).with(fills: true))
   }

   private var entry_list: Node
   {
      let is_picked = entry != nil
      let list = EntryList(names.map { ListEntry($0, $0) }, selected: picked) { [weak self] in _ = self?.pick($0) }
      let hint = kind == "species" ? "List order only: the compiler sorts species by key"
                                   : "A lower place in the engine"

      return .column(
         Node(.list(list)).with(key: Key.ENTRIES, fills: true),
         .row(.button("New…") { [weak self] in self?.add() },
              .button("Copy") { [weak self] in self?.copy() }.with(enabled: is_picked),
              .button("Rename…") { [weak self] in self?.rename() }.with(enabled: is_picked)),
         .row(.button("Delete") { [weak self] in self?.remove() }.with(enabled: is_picked),
              .button("Up") { [weak self] in self?.move(by: -1) }.with(tip: hint, enabled: is_picked),
              .button("Down") { [weak self] in self?.move(by: 1) }.with(tip: hint, enabled: is_picked)))
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   /// Sets a field of the picked entry; null removes it, unless null is one of its values.
   func set_field(_ key: String, _ value: Json, label: String? = nil, keep_null: Bool = false)
   {
      guard let entry, let picked else
      {
         return
      }

      let is_removed = value.is_null && !keep_null

      // Setting what is there already is no step of its own.
      if is_removed ? !entry.has(key) : entry.has(key) && entry[key] == value
      {
         return
      }

      change(label ?? "Set \(key)")
      {
         try BattleEntries.set_field(project, kind, picked, key, value, keep_null: keep_null)
      }
   }

   private func add()
   {
      guard let name = ask("New \(entry_word)") else
      {
         return
      }

      change("New \(entry_word)") { picked = try BattleEntries.add(project, kind, name) }
      refresh()
   }

   private func copy()
   {
      guard let name = picked else
      {
         return
      }

      change("Copy \(entry_word)") { picked = try BattleEntries.add(project, kind, name, copy_of: name, unique: true) }
      refresh()
   }

   private func rename()
   {
      guard let old = picked, let new = ask("Rename", "New name:", start: old), new != old else
      {
         return
      }

      let question = "Renaming a species changes its key (species:NAME), so saved creatures of the old name no " +
                     "longer match it. Rename anyway?"

      guard kind != "species" || host.confirm("Rename", question, action: "Rename") else
      {
         return
      }

      change("Rename")
      {
         try BattleEntries.rename(project, kind, old, to: new)
         picked = new
      }
      refresh()
   }

   private func remove()
   {
      if let picked
      {
         change("Delete \(entry_word)") { try remove_entry(picked) }
      }
   }

   private func move(by delta: Int)
   {
      if let picked
      {
         change("Move") { _ = try BattleEntries.move(project, kind, picked, by: delta) }
      }
   }
}
