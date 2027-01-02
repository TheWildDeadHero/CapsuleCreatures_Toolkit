/// A page of the structure with a list of named records beside a form for the picked one, and the buttons that change
/// the list below.
class RecordListPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Key
   {
      static let RECORDS = "records"
   }

   private static let LIST_WIDTH = 220.0

   /// The picked record's name, or nil when there is none.
   private(set) var picked: String?

   override var group: BattleGroup { .structure }

   // -- what a page gives ---------------------------------------------------------------------------------------------

   /// What the page is about, above the list.
   var note: String { "" }

   /// What one record is called in questions and undo steps.
   var record_word: String { "" }

   /// What the question for a name says.
   var name_question: String { "Name:" }

   /// What the buttons for removing and renaming tell.
   var remove_tip: String { "Remove it (refused while logic names it)" }
   var rename_tip: String { "Rename it; effect logic follows" }

   /// The records' names, in order.
   var names: [String] { [] }

   /// The form for a record.
   func form(_ name: String) throws -> Node { .column() }

   /// Buttons behind those of the list.
   var more_buttons: [Node] { [] }

   /// Adds a record at a place. Runs inside the change.
   func insert(_ name: String, at place: Int?) throws {}
   func remove(_ name: String) throws {}
   func rename(_ name: String, to new: String) throws {}
   func move(_ name: String, by delta: Int) throws {}

   /// Forgets what was picked inside the record before.
   func clear_picks() {}

   // -- showing ------------------------------------------------------------------------------------------------------

   /// The picked record, the first one when there is no such one any more.
   func shown() -> String?
   {
      let kept = BattlePanel.kept(picked, in: names)

      if kept != picked
      {
         picked = kept
         clear_picks()
      }

      return kept
   }

   override func pick(_ entry: String) -> Bool
   {
      guard names.contains(entry) else
      {
         return false
      }

      leave()

      if entry != picked
      {
         picked = entry
         clear_picks()
      }

      refresh()
      return true
   }

   override func view() -> Node
   {
      let name = shown()
      let list = EntryList(names.map { ListEntry($0, $0) }, selected: name) { [weak self] in _ = self?.pick($0) }

      return .column(
         .label(note, .muted),
         .split(is_horizontal: true,
                Node(.list(list)).with(key: Key.RECORDS, width: RecordListPanel.LIST_WIDTH),
                .scroll(name.map(shown_form) ?? .label("No \(record_word) yet: Add makes one.", .muted))
                   .with(key: name, fills: true)).with(fills: true),
         .row(list_buttons(name != nil) + more_buttons),
         compile_line)
   }

   private func shown_form(_ name: String) -> Node
   {
      do
      {
         return try form(name)
      }
      catch
      {
         // An effect source that is being typed does not parse: the page shows again when it does.
         return .label(words(for: error), .error)
      }
   }

   private func list_buttons(_ has_record: Bool) -> [Node]
   {
      return [
         .button("Add…") { [weak self] in self?.add_record() }.with(tip: "Add a \(record_word) after the picked one"),
         .button("Remove") { [weak self] in self?.remove_record() }.with(tip: remove_tip, enabled: has_record),
         .button("Rename…") { [weak self] in self?.rename_record() }.with(tip: rename_tip, enabled: has_record),
         .button("Up") { [weak self] in self?.move_record(by: -1) }.with(enabled: has_record),
         .button("Down") { [weak self] in self?.move_record(by: 1) }.with(enabled: has_record)]
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   /// The place of a new record, after the picked one; nil for the end.
   var place_after: Int? { picked.flatMap(names.firstIndex).map { $0 + 1 } }

   /// Changes the picked record.
   func set(_ label: String? = nil, _ work: (String) throws -> Void)
   {
      if let picked
      {
         change(label ?? "Set \(record_word)") { try work(picked) }
      }
   }

   /// Adds a record and picks it.
   func add(_ name: String, _ work: (Int?) throws -> Void)
   {
      change("Add \(record_word)")
      {
         try work(place_after)
         picked = name.trimmed
         clear_picks()
      }
   }

   func add_record()
   {
      if let name = ask("Add \(record_word)", name_question)
      {
         add(name) { try insert(name, at: $0) }
      }
   }

   private func remove_record()
   {
      if let picked
      {
         change("Remove \(record_word)") { try remove(picked) }
      }
   }

   private func rename_record()
   {
      guard let old = picked, let new = ask("Rename \(record_word)", "New name:", start: old), new != old else
      {
         return
      }

      change("Rename \(record_word)")
      {
         try rename(old, to: new)
         picked = new
      }
   }

   private func move_record(by delta: Int)
   {
      if let picked
      {
         change("Move \(record_word)") { try move(picked, by: delta) }
      }
   }
}
