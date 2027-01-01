/// The Frame tab: the stages, hooks and choices the overworld runs each frame, as a tree.
extension FieldFramePanel
{
   private static let THE_FRAME = "the frame"
   private static let PART_LABEL = "part "
   private static let PATH_SEPARATOR = "."
   private static let NAME_WIDTH = 160.0
   private static let CHOICE_WIDTH = 220.0
   private static let UP = -1
   private static let DOWN = 1

   private static func id(_ path: [Int]) -> String { path.map(String.init).joined(separator: PATH_SEPARATOR) }

   private static func path(_ id: String) -> [Int]
   {
      return id.split(separator: PATH_SEPARATOR[PATH_SEPARATOR.startIndex]).compactMap { Int($0) }
   }

   /// Runs a change of the tree; the item it answers becomes the selected one.
   private func change_tree(_ label: String, _ work: (JsonObject) throws -> [Int])
   {
      var next = picked

      if change(label, { next = try work($0) })
      {
         picked = next
         refresh()
      }
   }

   private func add(_ item: String)
   {
      change_tree("Add \(item)") { try FieldTree.insert($0, .string(item), at: picked, part: part) }
   }

   private func add_hook()
   {
      guard let name = FieldFramePanel.name(hook) else
      {
         return say("Add hook: name it first")
      }

      add(FieldFormat.HOOK + name)
   }

   private func run_part(_ parts: [String])
   {
      guard let name = part_to_run ?? parts.first else
      {
         return say("Run part: add a part first")
      }

      add(FieldFormat.PART + name)
   }

   private func add_choice()
   {
      change_tree("Add choice")
      {
         try FieldTree.insert($0, FieldTree.new_choice(condition.trimmed), at: picked, part: part)
      }
   }

   private func add_branch(is_else: Bool)
   {
      change_tree("Add branch")
      {
         try FieldTree.add_branch($0, is_else ? nil : condition.trimmed, at: picked, part: part)
      }
   }

   private func set_condition()
   {
      change_tree("Set condition")
      {
         try FieldTree.set_condition($0, condition.trimmed, at: picked, part: part)
         return picked
      }
   }

   private func move(_ step: Int)
   {
      change_tree("Move") { try FieldTree.move($0, by: step, at: picked, part: part) }
   }

   private func remove()
   {
      change_tree("Remove")
      {
         try FieldTree.remove($0, at: picked, part: part)
         return picked.dropLast()
      }
   }

   private func add_part()
   {
      let name = new_part.trimmed

      if change("New part", { try FieldTree.add_part($0, name) })
      {
         (part, picked, new_part) = (name, [], "")
         refresh()
      }
   }

   private func remove_part()
   {
      guard let name = part else
      {
         return say("Remove part: choose a part to edit first")
      }

      if change("Remove part \(name)", { try FieldTree.remove_part($0, name) })
      {
         (part, picked) = (nil, [])
         refresh()
      }
   }

   private func set_intent(_ typed: String)
   {
      let name = FieldFramePanel.name(typed)

      if data.flatMap({ FieldFormat.bare($0[FieldFormat.INTENT]) }) != name
      {
         change("Intent hook") { try FieldSections.set_intent($0, name) }
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   /// The rows under a depth as entries; takes them off the list.
   private static func entries(_ rows: inout ArraySlice<FieldTree.Row>, _ depth: Int) -> [ListEntry]
   {
      var entries: [ListEntry] = []

      while let row = rows.first, row.depth == depth
      {
         rows.removeFirst()
         entries.append(ListEntry(id(row.path), row.label, starts_open: true, entries: self.entries(&rows, depth + 1)))
      }

      return entries
   }

   private func tree(_ data: JsonObject) -> Node
   {
      var rows = FieldTree.rows(data, part: part)[...]
      let entries = FieldFramePanel.entries(&rows, 0)
      let selected = picked.isEmpty ? nil : FieldFramePanel.id(picked)
      return Node(.list(EntryList(entries, selected: selected) { [weak self] in
         self?.picked = FieldFramePanel.path($0)
         self?.refresh()
      })).with(key: Key.TREE, fills: true)
   }

   private func parts_row(_ parts: [String]) -> Node
   {
      let lists = [FieldFramePanel.THE_FRAME] + parts.map { FieldFramePanel.PART_LABEL + $0 }
      let chosen = part.map { FieldFramePanel.PART_LABEL + $0 } ?? FieldFramePanel.THE_FRAME

      return .row(
         .choice("Edit", lists, chosen)
         { [weak self] picked in
            self?.part = picked == FieldFramePanel.THE_FRAME
                         ? nil : String(picked.dropFirst(FieldFramePanel.PART_LABEL.count))
            self?.picked = []
            self?.refresh()
         }.with(key: Key.LIST, width: FieldFramePanel.CHOICE_WIDTH),
         .text("New part's name", new_part) { [weak self] in self?.new_part = $0 }
            .with(enabled: is_own, width: FieldFramePanel.CHOICE_WIDTH),
         .button("New part") { [weak self] in self?.add_part() }
            .with(tip: "A list of items the frame runs with a part item, and the game's host may run on its own",
                  enabled: is_own),
         .button("Remove part") { [weak self] in self?.remove_part() }
            .with(tip: "The part edited (the frame must not run it)", enabled: is_own))
   }

   private func add_row(_ parts: [String]) -> Node
   {
      return .row(
         .choice("Stage", FieldFormat.STAGES.sorted(), stage) { [weak self] in self?.stage = $0 }
            .with(enabled: is_own, width: FieldFramePanel.CHOICE_WIDTH),
         .button("Add stage") { [weak self] in self.map { $0.add($0.stage) } }
            .with(tip: "After the selected item, or at the end of the selected branch", enabled: is_own),
         .text("Hook name", hook) { [weak self] in self?.hook = $0 }
            .with(enabled: is_own, width: FieldFramePanel.NAME_WIDTH),
         .button("Add hook") { [weak self] in self?.add_hook() }
            .with(tip: "A function of the game's (a link error if it does not define it)", enabled: is_own),
         .button("Add end") { [weak self] in self?.add(FieldFormat.END) }
            .with(tip: "The frame ends here", enabled: is_own),
         parts.isEmpty ? nil : .choice("Part", parts, part_to_run ?? parts[0]) { [weak self] in self?.part_to_run = $0 }
            .with(enabled: is_own, width: FieldFramePanel.NAME_WIDTH),
         .button("Run part") { [weak self] in self?.run_part(parts) }
            .with(tip: "An item running the chosen part", enabled: is_own))
   }

   private func condition_row() -> Node
   {
      let conditions = FieldFormat.CONDITIONS.sorted()
      return .row(
         .text("Condition", condition, names: conditions + conditions.map { FieldFormat.NOT + $0 })
         { [weak self] in
            self?.condition = $0
            self?.refresh()
         }.with(key: Key.CONDITION, tip: "An engine condition, \"!\" before one to negate it, or hook_if:NAME (a " +
                                         "game function answering true or false)", enabled: is_own, fills: true),
         .button("Add choice") { [weak self] in self?.add_choice() }
            .with(tip: "A choice with one branch", enabled: is_own),
         .button("Add branch") { [weak self] in self?.add_branch(is_else: false) }
            .with(tip: "A when branch, before an else", enabled: is_own),
         .button("Add else") { [weak self] in self?.add_branch(is_else: true) }
            .with(tip: "The last branch", enabled: is_own),
         .button("Set condition") { [weak self] in self?.set_condition() }
            .with(tip: "The selected branch's", enabled: is_own))
   }

   func frame_view(_ data: JsonObject) -> Node
   {
      let parts = FieldTree.parts(data)

      // Undo may have taken the part away.
      if let part, !parts.contains(part)
      {
         (self.part, picked) = (nil, [])
      }

      return .column(
         parts_row(parts),
         tree(data),
         add_row(parts),
         condition_row(),
         .row(.button("Up") { [weak self] in self?.move(FieldFramePanel.UP) }.with(enabled: is_own),
              .button("Down") { [weak self] in self?.move(FieldFramePanel.DOWN) }.with(enabled: is_own),
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: is_own)),
         .text("Walker's input (intent hook)", FieldFormat.bare(data[FieldFormat.INTENT]) ?? "",
               placeholder: "none: update()'s input") { [weak self] in self?.set_intent($0) }.with(enabled: is_own))
   }
}
