/// The timed effects of the field: what each counts, what starting it again does and what it says when it ends.
final class FieldEffectsPanel: RecordListPanel
{
   /// The words of the page's controls.
   enum Label
   {
      static let LABEL = "Label"
      static let UNIT = "Counts"
      static let STACK = "Started again"
      static let EXPIRY = "When it ends"
      static let PERSISTS = "Survives a save (off: a loaded save starts without it)"
   }

   override var id: String { "field_effects" }
   override var title: String { "Field effects" }
   override var record_word: String { "field effect" }
   override var name_question: String { "Name (lower case):" }
   override var names: [String] { FieldEffectEdits.names(project) }

   override var note: String
   {
      return "A field effect runs for a number of steps or minutes after an item's use_field logic or a script says " +
             "`field_effect start NAME N;`. Effect logic reads it (field.effect_active(NAME), e.g. in an encounter " +
             "hook); its message shows when it ends. The script compiler keeps what it has left in a permanent " +
             "script variable, so the save image holds it (record the save shapes when the list changes: script " +
             "save-shapes)."
   }

   override func form(_ name: String) throws -> Node
   {
      guard let row = try FieldEffectEdits.rows(project).first(where: { $0.name == name }) else
      {
         return .column()
      }

      let project = project
      let expiry_script = row.end_script.isEmpty ? "" : ", expiry script \(row.end_script)"

      return .column(
         .text(Label.LABEL, row.label)
         { [weak self] text in
            self?.set { try FieldEffectEdits.set_label(project, $0, text) }
         },
         .choice(Label.UNIT, FieldEffectEdits.UNITS, row.unit)
         { [weak self] unit in
            self?.set { try FieldEffectEdits.set_unit(project, $0, unit) }
         },
         .choice(Label.STACK, FieldEffectEdits.STACKS, row.stack)
         { [weak self] stack in
            self?.set { try FieldEffectEdits.set_stack(project, $0, stack) }
         },
         .text(Label.EXPIRY, row.expiry, placeholder: "(no message)")
         { [weak self] text in
            self?.set { try FieldEffectEdits.set_expiry(project, $0, text) }
         },
         .check(Label.PERSISTS, row.persists)
         { [weak self] is_on in
            self?.set { try FieldEffectEdits.set_persists(project, $0, is_on) }
         },
         .label("Script names: variable \(row.var)\(expiry_script)"),
         .label(used_by(name, row.users), .muted))
   }

   override func insert(_ name: String, at place: Int?) throws
   {
      try FieldEffectEdits.add(project, name, at: place)
   }

   override func remove(_ name: String) throws { try FieldEffectEdits.remove(project, name) }

   override func rename(_ name: String, to new: String) throws
   {
      try FieldEffectEdits.rename(project, name, to: new)
   }

   override func move(_ name: String, by delta: Int) throws
   {
      try FieldEffectEdits.move(project, name, by: delta)
   }
}
