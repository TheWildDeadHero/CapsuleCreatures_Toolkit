/// A form as the rows below the table hold it. An empty field leaves the species' own value.
struct SpeciesFormDraft
{
   var name = ""
   var types = ""
   var base = ""
   var front = ""
   var when = ""
   var on: Set<String> = []

   private static let SEPARATOR = ","

   init() {}

   init(_ name: String, _ form: JsonObject)
   {
      let joined = { (key: String) in
         (form.array(key)?.items ?? []).map(\.words).joined(separator: SpeciesFormDraft.SEPARATOR)
      }
      self.name = name
      types = joined("types")
      base = joined("base")
      front = form.text("front") ?? ""
      when = form.text("when") ?? ""
      on = Set(form.texts("on"))
   }

   private static func parts(_ text: String) -> [String]
   {
      return text.split(separator: Character(SEPARATOR)).map { String($0).trimmed }.filter { !$0.isEmpty }
   }

   /// The events in the engine's order, or nil for the ones it works out.
   var triggers: [String]? { on.isEmpty ? nil : GrowthEdits.TRIGGERS.filter(on.contains) }

   /// What the form changes; null leaves the species' own value.
   func overrides() throws -> [(String, Json)]
   {
      let types = SpeciesFormDraft.parts(self.types)
      let base = try SpeciesFormDraft.parts(self.base).map { part in
         guard let value = Int(part), value >= 0 else
         {
            throw DocumentError("base: whole numbers, comma separated")
         }

         return value
      }

      return [("types", types.isEmpty ? .null : .strings(types)), ("base", base.isEmpty ? .null : .integers(base)),
              ("front", .optional(front.isEmpty ? nil : front))]
   }
}

/// The Forms tab: other looks and stats a creature of the species has while an expression holds.
extension SpeciesGrowthTabs
{
   private static let HEADINGS: [(String, Double?)] = [("Form", 50), ("Name", 120), ("Overrides", 130), ("When", nil),
                                                       ("On", 120)]
   private static let SEPARATOR = ","

   func forms(_ species: String) -> Node
   {
      let rows = (try? FormEdits.rows(project, species)) ?? []
      form_row = form_row.flatMap { rows.indices.contains($0) ? $0 : nil }

      let cells = rows.map { row in
         [String(row.form), row.name,
          row.overrides.isEmpty ? "-" : row.overrides.joined(separator: SpeciesGrowthTabs.SEPARATOR),
          row.when ?? "(effect logic)",
          row.on?.joined(separator: SpeciesGrowthTabs.SEPARATOR) ?? "(auto)"].map { DataTable.Cell($0) }
      }
      let table = DataTable(SpeciesGrowthTabs.HEADINGS.map { DataTable.Column($0.0, width: $0.1) }, cells,
                            selected: form_row, select: { [weak self] row in
         self?.show_form(species, rows[row].name, row)
      })
      let chosen = form_row.map { rows[$0].name }

      return .column(Node(.table(table)).with(key: Key.FORMS, height: SpeciesGrowthTabs.TABLE_HEIGHT),
                     form_fields, form_buttons(species, chosen), chosen.map { .label(users_text($0), .muted) })
   }

   private func show_form(_ species: String, _ name: String, _ row: Int)
   {
      keep
      {
         form_row = row

         if let found = try? FormEdits.form(project, species, name)
         {
            form = SpeciesFormDraft(name, found)
         }
      }
   }

   private func users_text(_ name: String) -> String
   {
      let users = (try? FormEdits.users(project, name)) ?? []
      return "Effect logic naming it: \(users.isEmpty ? "none" : users.joined(separator: ", "))"
   }

   private var form_fields: Node
   {
      let field = { [weak self] (label: String, key: String, value: String, hint: String,
                                 set: @escaping (String) -> Void) -> Node in
         .text(label, value, placeholder: hint) { text in self?.keep { set(text.trimmed) } }
            .with(key: Key.form(key), fills: true)
      }

      return .column(
         .row(field("Name", "name", form.name, "") { [weak self] in self?.form.name = $0 },
              field("Front", "front", form.front, "front sprite (empty: the species')") { [weak self] in
                 self?.form.front = $0
              }),
         .row(field("Types", "types", form.types, "types (empty: the species')") { [weak self] in
                 self?.form.types = $0
              },
              field("Base", "base", form.base, "base stats, one per stat (empty: the species')") { [weak self] in
                 self?.form.base = $0
              }),
         field("When", "when", form.when, "when (empty: only effect logic `form WHO NAME` chooses it)") {
            [weak self] in self?.form.when = $0
         },
         trigger_boxes(form.on, key: Key.form) { [weak self] in self?.form.on = $0 })
   }

   private func form_buttons(_ species: String, _ chosen: String?) -> Node
   {
      let is_picked = chosen != nil
      let run = { (work: @escaping (String) -> Void) -> () -> Void in { chosen.map(work) } }

      return .row(
         .button("Add") { [weak self] in self?.add_form(species) }
            .with(key: Key.form("add"),
                  tip: "Add the form above (name base: the rule back to the species' own form)"),
         .button("Apply", run { [weak self] in self?.apply_form(species, $0) })
            .with(key: Key.form("apply"), tip: "Change the selected form to the one above", enabled: is_picked),
         .button("Rename", run { [weak self] in self?.rename_form(species, $0) })
            .with(key: Key.form("rename"), tip: "Rename the selected form (its effect logic follows)",
                  enabled: is_picked),
         .button("Remove", run { [weak self] in self?.remove_form(species, $0) })
            .with(key: Key.form("remove"), tip: "Remove the selected form", enabled: is_picked))
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   private func add_form(_ species: String)
   {
      panel.change("Add form")
      {
         // The events count only together with an expression.
         let when = form.when.isEmpty ? nil : form.when
         _ = try FormEdits.add(project, species, form.name, when: when, on: when == nil ? nil : form.triggers,
                               overrides: try form.overrides().filter { !$0.1.is_null })
      }
   }

   private func apply_form(_ species: String, _ name: String)
   {
      panel.change("Set form")
      {
         if name.lowercased() != FormEdits.BASE_FORM
         {
            for (key, value) in try form.overrides()
            {
               try FormEdits.set(project, species, name, key, value)
            }
         }

         try FormEdits.set(project, species, name, "when", .optional(form.when.isEmpty ? nil : form.when))

         if !form.when.isEmpty
         {
            try FormEdits.set(project, species, name, "on", form.triggers.map { .strings($0) } ?? .null)
         }
      }
   }

   private func rename_form(_ species: String, _ name: String)
   {
      panel.change("Rename form") { _ = try FormEdits.rename(project, species, name, to: form.name) }
   }

   private func remove_form(_ species: String, _ name: String)
   {
      // Saved creatures keep the number of their form.
      if let warning = try? FormEdits.removal_warning(project, species, name),
         !panel.host.confirm("Remove form", "\(warning)\n\nRemove it anyway?", action: "Remove")
      {
         return
      }

      panel.change("Remove form") { try FormEdits.remove(project, species, name) }
   }
}
