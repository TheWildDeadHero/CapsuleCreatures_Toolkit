/// The boxes and the nursery of a test save.
extension TestSavePanel
{
   /// What an empty slot of a nursery shows.
   private static let EMPTY = "(empty)"

   private var species: [String] { project.names_of("species") }

   /// The most steps an egg has left, or nil when the game has no eggs.
   private var most_steps: Int? { EggEdits.is_stated(project) ? EggEdits.counter_max(project) : nil }

   // -- the boxes -----------------------------------------------------------------------------------------------------

   var boxes_group: Node
   {
      let names = StorageEdits.box_names(project)
      let size = StorageEdits.size(project)
      let boxed = save?.boxed ?? []
      let highest = max(1, save?.max_level() ?? TestSave.NEW_LEVEL)
      let is_on = save != nil && !names.isEmpty
      boxed_form.species = BattlePanel.kept(boxed_form.species, in: species)
      boxed_form.level = min(boxed_form.level, highest)
      boxed_form.hatch = min(boxed_form.hatch, most_steps ?? 0)
      boxed_form.row = boxed_form.row.flatMap { boxed.indices.contains($0) ? $0 : nil }

      let rows = boxed.map { creature -> [DataTable.Cell] in
         let box = size > 0 ? creature.slot / size : 0
         return [String(creature.slot), names.indices.contains(box) ? names[box] : String(box), creature.species,
                 String(creature.level), creature.hatch.map { String($0) } ?? ""].map { DataTable.Cell($0) }
      }
      let table = DataTable(["Slot", "Box", word("species"), word("level"),
                             "Egg (steps left)"].map { DataTable.Column($0) },
                            rows, selected: boxed_form.row, select: { [weak self] in
                               self?.boxed_form.row = $0
                               self?.refresh()
                            })
      let current = save?.current_box ?? 0
      let picked = boxed_form.row.map { boxed[$0] }
      let may_hatch = picked != nil && most_steps != nil

      return .group("Boxes", .column(
         .row(Node(.choice(Choice(label: "Current box", options: names,
                                  selected: names.indices.contains(current) ? current : nil) { [weak self] box in
                 self?.change_save("Current box") { try $0.set_current_box(box) }
              })).with(enabled: is_on)),
         Node(.table(table)).with(key: Control.BOXED, height: TestSavePanel.TABLE_HEIGHT),
         .row(.choice(word("species"), species, boxed_form.species) { [weak self] in
                 self?.boxed_form.species = $0
                 self?.refresh()
              }.with(key: Control.BOXED_SPECIES, enabled: is_on),
              .number(word("level"), boxed_form.level, 1...highest) { [weak self] in
                 self?.boxed_form.level = $0
                 self?.refresh()
              }.with(key: Control.BOXED_LEVEL, enabled: is_on),
              .button("Box") { [weak self] in self?.box() }
                 .with(tip: "Put a creature into the current box (else the first free slot)",
                       enabled: is_on && boxed_form.species != nil),
              .button("Unbox") { [weak self] in
                 if let picked
                 {
                    self?.change_save("Unbox creature") { try $0.remove_creature(slot: picked.slot) }
                 }
              }.with(tip: "Take the selected creature out", enabled: picked != nil)),
         .row(.number("Steps left", boxed_form.hatch, 0...(most_steps ?? 0)) { [weak self] in
                 self?.boxed_form.hatch = $0
                 self?.refresh()
              }.with(key: Control.BOXED_STEPS, enabled: is_on && most_steps != nil),
              .button("Egg") { [weak self] in self?.set_egg(picked, self?.boxed_form.hatch) }
                 .with(tip: "Make the selected creature an egg with these steps left", enabled: may_hatch),
              .button("Not egg") { [weak self] in self?.set_egg(picked, nil) }
                 .with(tip: "The selected egg is a creature again", enabled: may_hatch && picked?.hatch != nil))))
   }

   private func box()
   {
      if let species = boxed_form.species
      {
         change_save("Box creature") { try $0.put_creature(species, level: boxed_form.level) }
      }
   }

   private func set_egg(_ creature: TestSave.Creature?, _ hatch: Int?)
   {
      if let creature
      {
         change_save("Boxed egg") { try $0.set_boxed_egg(slot: creature.slot, hatch: hatch) }
      }
   }

   // -- the nursery ---------------------------------------------------------------------------------------------------

   var nursery_group: Node
   {
      let names = NurseryEdits.names(project)
      nursery = BattlePanel.kept(nursery, in: names)
      let home = nursery
      let count = names.isEmpty ? 0 : save?.slot_count(of: home) ?? 0
      let held = Dictionary((save?.held(in: home) ?? []).map { ($0.creature.slot, $0) }, uniquingKeysWith: { $1 })
      held_form.species = BattlePanel.kept(held_form.species, in: species)
      held_form.row = held_form.row.flatMap { $0 < count ? $0 : nil }

      let rows = (0..<count).map { slot -> [DataTable.Cell] in
         guard let stay = held[slot] else
         {
            return [String(slot), TestSavePanel.EMPTY, "", ""].map { DataTable.Cell($0) }
         }

         return [String(slot), stay.creature.species, String(stay.creature.level), String(stay.gained)]
                .map { DataTable.Cell($0) }
      }
      let columns = ["Slot", word("species"), "\(word("level")) when left", "Experience gained"]
      let table = DataTable(columns.map { DataTable.Column($0) }, rows,
                            selected: held_form.row, select: { [weak self] in
         self?.held_form.row = $0
         self?.refresh()
      })
      let is_picked = held_form.row != nil

      return .group("Nursery (Structure > Nursery)", .column(
         names.count < 2 ? nil : .choice("Nursery", names, home) { [weak self] in
            self?.nursery = $0
            self?.held_form.row = nil
            self?.refresh()
         }.with(key: Control.NURSERY),
         Node(.table(table)).with(key: Control.HELD, height: TestSavePanel.TABLE_HEIGHT),
         .row(.choice(word("species"), species, held_form.species) { [weak self] in
                 self?.held_form.species = $0
                 self?.refresh()
              }.with(key: Control.HELD_SPECIES, enabled: count > 0),
              .number(word("level"), held_form.level, 1...TestSave.MAX_STAY_LEVEL) { [weak self] in
                 self?.held_form.level = $0
                 self?.refresh()
              }.with(key: Control.HELD_LEVEL, enabled: count > 0),
              .number("Gained", held_form.gained, 0...TestSave.MAX_GAINED) { [weak self] in
                 self?.held_form.gained = $0
                 self?.refresh()
              }.with(key: Control.HELD_GAINED, enabled: count > 0)),
         .row(.button("Leave") { [weak self] in self?.leave_creature() }
                 .with(tip: "Leave a creature in the selected slot", enabled: is_picked && held_form.species != nil),
              .button("Take back") { [weak self] in self?.take_back() }
                 .with(tip: "Empty the selected slot", enabled: held_form.row.map { held[$0] != nil } ?? false)),
         result_row(home, is_on: count > 0)))
   }

   private func leave_creature()
   {
      let form = held_form

      if let slot = form.row, let species = form.species
      {
         change_save("Nursery slot")
         {
            try $0.put_held(slot: slot, species, level: form.level, gained: form.gained, in: nursery)
         }
      }
   }

   private func take_back()
   {
      if let slot = held_form.row
      {
         change_save("Nursery slot") { try $0.take_held(slot: slot, in: nursery) }
      }
   }

   /// What waits in the nursery to be taken: nothing, a creature or an egg.
   private func result_row(_ home: String?, is_on: Bool) -> Node
   {
      let result = is_on ? save?.result(in: home) : nil
      let may_hatch = result != nil && most_steps != nil
      let set = { [weak self] (species: String?, hatch: Int?) in
         self?.change_save("Nursery result")
         {
            if let species
            {
               try $0.set_result(species, hatch: hatch, in: home)
            }
            else
            {
               $0.clear_result(in: home)
            }
         }
      }

      return .row(
         NameChoice.node("Waiting result", species, result?.species, is_optional: true) { set($0, result?.hatch) }
            .with(key: Control.RESULT, enabled: is_on),
         .check("Egg, steps left", result?.hatch != nil) { set(result?.species, $0 ? 0 : nil) }
            .with(key: Control.RESULT_IS_EGG, enabled: may_hatch),
         .number("", result?.hatch ?? 0, 0...(most_steps ?? 0)) { set(result?.species, $0) }
            .with(key: Control.RESULT_STEPS, enabled: may_hatch && result?.hatch != nil))
   }
}
