// The owners of the battle's code, and the changes of a whole owner.
extension EffectsPanel
{
   private static let KIND_TITLES = [
      "move": "Moves", "passive": "Passives", "item": "Items", "status": "Statuses", "weather": "Weathers",
      "volatile": "Volatiles", "side_condition": "Side conditions", "field_condition": "Field conditions",
      "global": "Global rules",
   ]
   private static let GROUPINGS = ["By kind", "By source file"]
   private static let ANY_HOOK = "(any hook)"
   private static let NO_LOGIC = "(no logic)"

   private typealias Entry = (key: OwnerKey, file: String?, handlers: Int)

   private static func id(_ key: OwnerKey) -> String { "\(key.kind):\(key.name)" }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// The entries the filters leave.
   private var entries: [Entry]
   {
      let all = rows.map { row -> Entry in (OwnerKey(row.kind, row.name), row.file, row.handlers) }

      if let used_hook
      {
         let members = try? LogicOwners.member_names(project)
         return all.filter { members?[$0.key]?.contains(used_hook) == true }
      }

      guard !only_with_logic else
      {
         return all
      }

      let known = Set(all.map(\.key))
      return all + LogicOwners.KIND_LISTS.entries.flatMap { kind, list in
         project.names_of(list).map { OwnerKey(kind, $0) }.filter { !known.contains($0) }.map { ($0, nil, 0) }
      }
   }

   private var groups: [ListEntry]
   {
      let entries = self.entries
      let names = by_file ? project.effect_paths + [EffectsPanel.NO_LOGIC] : LogicOwners.KINDS

      return names.compactMap { name in
         let own = entries.filter { (by_file ? $0.file ?? EffectsPanel.NO_LOGIC : $0.key.kind) == name }

         guard !own.isEmpty || name != EffectsPanel.NO_LOGIC else
         {
            return nil
         }

         let items = own.map { key, file, handlers in
            ListEntry(EffectsPanel.id(key), by_file ? "\(key.kind) \(key.name)" : key.name,
                      detail: file == nil ? "" : String(handlers), style: file == nil ? .muted : .normal,
                      tip: file ?? "no logic yet (Add logic)")
         }
         return ListEntry("group \(name)", by_file ? name : EffectsPanel.KIND_TITLES[name] ?? name,
                          detail: String(own.count), style: .heading, entries: items)
      }
   }

   var owners_view: Node
   {
      let hooks = (try? LogicLanguage.hooks().map(\.name)) ?? []
      var seen: Set<String> = []
      let used = (hooks + PipelineEdits.point_names(project)).filter { seen.insert($0).inserted }
      let groupings = EffectsPanel.GROUPINGS
      let list = EntryList(groups, selected: owner.map(EffectsPanel.id)) { [weak self] in self?.pick_row($0) }

      return .column(
         .choice(Key.GROUPING, groupings, groupings[by_file ? 1 : 0]) { [weak self] in
            self?.by_file = $0 == groupings[1]
            self?.refresh()
         },
         .check(Key.HAS_LOGIC, only_with_logic) { [weak self] in
            self?.only_with_logic = $0
            self?.refresh()
         }.with(tip: "Off: every entry of the battle data; the ones without logic are grey"),
         .choice(Key.USES, [EffectsPanel.ANY_HOOK] + used, used_hook ?? EffectsPanel.ANY_HOOK) { [weak self] in
            self?.used_hook = $0 == EffectsPanel.ANY_HOOK ? nil : $0
            self?.refresh()
         }.with(tip: "Only owners with a handler on this hook, phase or point"),
         Node(.list(list)).with(key: Key.OWNERS, fills: true),
         .button("Add logic") { [weak self] in self?.add_logic() }
            .with(tip: "Give the selected entry an empty logic block",
                  enabled: owner != nil && row == nil && !is_broken),
         .button("Remove logic") { [weak self] in self?.remove_logic() }
            .with(tip: "Remove the selected owner's logic", enabled: is_editable),
         .button("Give to…") { [weak self] in self?.give_logic() }
            .with(tip: "Give this logic to another entry of the same kind", enabled: is_editable))
   }

   private func pick_row(_ id: String)
   {
      if let entry = entries.first(where: { EffectsPanel.id($0.key) == id }), entry.key != owner
      {
         show(entry.key)
      }
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func add_logic()
   {
      guard let owner else
      {
         return
      }

      leave()
      change("Add logic") { _ = try LogicOwners.add(project, owner.kind, owner.name) }
   }

   private func remove_logic()
   {
      guard let reference else
      {
         return
      }

      leave()
      change("Remove logic") { try LogicOwners.remove(project, reference) }
   }

   private func give_logic()
   {
      guard let owner, let reference, let new = new_owner(of: owner) else
      {
         return
      }

      leave()

      if change("Rename logic", { try LogicOwners.rename(project, reference, to: new) })
      {
         self.owner = OwnerKey(owner.kind, new)
         refresh()
      }
   }

   /// Asks for the entry that gets an owner's code; nil when cancelled or there is none.
   private func new_owner(of owner: OwnerKey) -> String?
   {
      guard let list = LogicOwners.KIND_LISTS[owner.kind] else
      {
         // The game's own rules name no entry: any new name is right.
         return ask("Rename global rule", "New name:", start: owner.name)
      }

      let taken = Set(rows.filter { $0.kind == owner.kind }.map(\.name))
      let names = project.names_of(list).filter { !taken.contains($0) }

      guard !names.isEmpty else
      {
         host.tell("Give to", "every \(owner.kind) has logic already")
         return nil
      }

      var chosen = names[0]
      let form = FormPanel { form in
         .choice("The \(owner.kind) that gets \(owner.name)'s logic:", names, chosen) {
            chosen = $0
            form.refresh()
         }
      }
      return host.show_form("Give logic to", form, action: "Give") ? chosen : nil
   }
}
