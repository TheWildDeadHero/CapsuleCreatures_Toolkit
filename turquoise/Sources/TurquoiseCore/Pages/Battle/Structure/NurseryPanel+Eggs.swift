// What makes a record an egg.
extension NurseryPanel
{
   /// The words of the eggs' controls.
   enum EggLabel
   {
      static let HAS_EGGS = "The game has eggs"
      static let NAME = "Egg name"
      static let SPRITE = "Egg sprite"

      /// The properties chosen from a list.
      static let CHOICES: OrderedMap<EggEdits.Key, String> = OrderedMap([
         (.role, "Egg role"), (.counter, "Hatch counter"), (.cycles_field, "Hatch cycles field"),
         (.step_effect, "Egg cycle (step effect)"), (.hatch_script, "Hatch script"),
         (.sprite_field, "Egg look field")])
   }

   var eggs: Node
   {
      let row = EggEdits.row(project)
      let has_eggs = row != nil
      let name = row?.name ?? ""
      let sprite = row?.sprite ?? ""

      return .column(
         .check(EggLabel.HAS_EGGS, has_eggs) { [weak self] in self?.switch_eggs($0) },
         .column(EggLabel.CHOICES.entries.map { egg_choice($0, $1, row) }),
         .text(EggLabel.NAME, name) { [weak self] in self?.set_egg(.name, $0, from: name) }
            .with(tip: "At most \(EggEdits.MAX_NAME_CHARS) characters", enabled: has_eggs),
         .text(EggLabel.SPRITE, sprite, placeholder: "sprite:NAME (none: the game draws eggs)")
         { [weak self] in
            self?.set_egg(.sprite, $0, from: sprite)
         }.with(enabled: has_eggs),
         .label(has_eggs ? egg_note : "No eggs: no method may deliver eggs.", .muted))
   }

   private var egg_note: String
   {
      let methods = EggEdits.methods(project).map { "\($0.name) (\($0.steps) steps a cycle)" }
      return "Methods delivering eggs: \(methods.isEmpty ? "none" : methods.joined(separator: ", ")). The counter " +
             "holds up to \(EggEdits.counter_max(project)) steps; the hatch script reads " +
             "\(EggEdits.MEMBER_VARIABLE) (the egg's party slot)."
   }

   private func egg_choice(_ key: EggEdits.Key, _ label: String, _ row: EggEdits.Row?) -> Node
   {
      let (names, value) = names(of: key, row)
      let given = key.is_needed ? names : [NurseryPanel.NONE] + names
      let shown = value.isEmpty ? (key.is_needed ? nil : NurseryPanel.NONE) : value
      let used = shown.map { given.contains($0) ? [] : [$0] } ?? []

      return .choice(label, given + used, row == nil ? nil : shown) { [weak self] picked in
         self?.set_egg(key, picked == NurseryPanel.NONE ? "" : picked, from: value)
      }.with(enabled: row != nil)
   }

   /// What a property may name, and what it names.
   private func names(of key: EggEdits.Key, _ row: EggEdits.Row?) -> ([String], String)
   {
      switch key
      {
         case .role:
            return (EggEdits.role_choices(project), row?.role ?? "")

         case .counter:
            return (EggEdits.role_choices(project), row?.counter ?? "")

         case .cycles_field:
            return (EggEdits.field_choices(project), row?.cycles_field ?? "")

         case .step_effect:
            return (EggEdits.step_choices(project), row?.step_effect ?? "")

         case .hatch_script:
            return (EggEdits.script_choices(project), row?.hatch_script ?? "")

         case .sprite_field:
            return (EggEdits.field_choices(project), row?.sprite_field ?? "")

         case .name, .sprite:
            return ([], "")
      }
   }

   private func switch_eggs(_ is_on: Bool)
   {
      change(is_on ? "Eggs" : "No eggs")
      {
         try is_on ? EggEdits.enable(project, EggEdits.defaults(project)) : EggEdits.disable(project)
      }
   }

   private func set_egg(_ key: EggEdits.Key, _ value: String, from old: String)
   {
      if value.trimmed != old
      {
         change("Set eggs") { try EggEdits.set(project, key, value.is_blank ? nil : value) }
      }
   }
}
