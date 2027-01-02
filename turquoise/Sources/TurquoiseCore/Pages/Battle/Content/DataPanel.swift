/// Content > Other data: traits, and the settings of the structure that have pages of their own only in part, as the
/// JSON their files hold.
final class DataPanel: BattlePanel
{
   /// The keys of the page's controls.
   enum Control
   {
      static let SECTION = "section"
      static let ENTRIES = "entries"
      static let JSON = "json"
   }

   private static let TRAITS = "traits"
   private static let SECTIONS = [TRAITS, "rules", "stats", "growth", "monster_layout"]
   private static let NAME_KEY = "name"
   private static let LIST_WIDTH = 240.0

   private var section = TRAITS
   private var picked: String?

   /// What is typed and not applied yet, the value it started from, and what was wrong with it.
   private var typed: String?
   private var typed_from: Json?
   private var problem: String?

   override var id: String { "data" }
   override var title: String { "Other data" }
   override var own_document: Document { project.part_of(section) }

   private var is_list: Bool { section == DataPanel.TRAITS }
   private var entry_word: String { (try? BattleWords.kind_label(project, section)) ?? section }

   /// The shown entry or section, or nil when there is none.
   private var value: Json?
   {
      if is_list
      {
         return picked.flatMap { try? .object(BattleEntries.entry(project, section, $0)) }
      }

      let data = project.data_of(section)
      return data.has(section) ? data[section] : nil
   }

   /// Takes a section, "section:entry", or a trait's name.
   override func pick(_ entry: String) -> Bool
   {
      let parts = entry.split(separator: ":", maxSplits: 1).map(String.init)

      if let wanted = parts.first, DataPanel.SECTIONS.contains(wanted)
      {
         show(wanted, parts.count > 1 ? parts[1] : nil)
         return true
      }

      guard project.names_of(DataPanel.TRAITS).contains(entry) else
      {
         return false
      }

      show(DataPanel.TRAITS, entry)
      return true
   }

   /// Shows another section or entry; what was typed for the one before is gone.
   private func show(_ wanted: String, _ entry: String?)
   {
      (section, picked) = (wanted, entry)
      forget_typed()
      refresh()
   }

   private func forget_typed() { (typed, typed_from, problem) = (nil, nil, nil) }

   override func view() -> Node
   {
      let names = is_list ? project.names_of(section) : []
      let kept = BattlePanel.kept(picked, in: names)

      if kept != picked
      {
         picked = kept
         forget_typed()
      }

      // Typing outlasts other changes, but not one of the value itself.
      if typed != nil, typed_from != value
      {
         forget_typed()
      }

      let list = EntryList(names.map { ListEntry($0, $0) }, selected: picked) { [weak self] in
         if let self
         {
            self.show(self.section, $0)
         }
      }
      var code = CodeField(text: typed ?? shown_text, color: { _ in [] }, commit: { [weak self] in self?.type($0) })
      code.is_read_only = is_list && picked == nil
      let status = problem ?? (typed == nil ? "" : "Not applied yet.")

      return .split(is_horizontal: true,
         .column(.choice("Section", DataPanel.SECTIONS, section) { [weak self] in self?.show($0, nil) }
                    .with(key: Control.SECTION),
                 .label("In \(Files.name(of: own_document.path))", .muted),
                 Node(.list(list)).with(key: Control.ENTRIES, fills: true),
                 .row(.button("New…") { [weak self] in self?.add() }.with(enabled: is_list),
                      .button("Delete") { [weak self] in self?.remove() }.with(enabled: picked != nil)))
            .with(width: DataPanel.LIST_WIDTH),
         .column(Node(.code(code)).with(key: Control.JSON, fills: true),
                 .row(.label(status, problem == nil ? .muted : .error).with(fills: true),
                      .button("Apply") { [weak self] in self?.apply() }.with(enabled: !code.is_read_only)),
                 compile_line).with(fills: true))
   }

   private var shown_text: String { value.map { JsonLayout.python(indent: 1, is_ascii: false).text($0) } ?? "" }

   private func type(_ text: String)
   {
      // The line under the text appears with the first change; the text itself stays as it is being typed.
      let was_shown = typed != nil && problem == nil
      (typed, typed_from, problem) = (text, value, nil)

      if !was_shown
      {
         refresh()
      }
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   private func apply()
   {
      let given: Json

      do
      {
         given = try JsonText.parse(typed ?? shown_text)
      }
      catch
      {
         // The reader's words name the line.
         problem = words(for: error)
         refresh()
         return
      }

      if is_list
      {
         apply_entry(given)
         return
      }

      change("Edit \(section)")
      {
         project.data_of(section)[section] = given
         forget_typed()
      }
   }

   private func apply_entry(_ given: Json)
   {
      guard let old = picked, let entry = given.object, let name = entry.text(DataPanel.NAME_KEY)?.trimmed,
            !name.isEmpty else
      {
         problem = "An entry is an object with a \"name\"."
         refresh()
         return
      }

      entry.set(DataPanel.NAME_KEY, .string(name))
      BattleEntries.complete_trait(entry)

      let is_done = change("Edit \(entry_word)")
      {
         if name != old
         {
            try BattleEntries.rename(project, section, old, to: name)
         }

         let list = try BattleEntries.list(project, section)
         list.items = list.items.map { $0.object?.text(DataPanel.NAME_KEY) == name ? .object(entry) : $0 }
      }

      if is_done
      {
         picked = name
         forget_typed()
         refresh()
      }
   }

   private func add()
   {
      if let name = ask("New \(entry_word)")
      {
         change("New \(entry_word)") { picked = try BattleEntries.add(project, section, name) }
         forget_typed()
         refresh()
      }
   }

   private func remove()
   {
      if let picked
      {
         change("Delete \(entry_word)") { try BattleEntries.remove(project, section, picked) }
      }
   }
}
