/// A transformation rule as the rows below the table hold it.
struct SpeciesRuleDraft
{
   var into: String?
   var when = ""

   /// The events it is looked at on; none: the engine works them out.
   var on: Set<String> = []
   var takes_item = false
   var also: String?

   init() {}

   init(_ row: GrowthEdits.Row)
   {
      into = row.into
      when = row.when
      on = Set(row.on ?? [])
      takes_item = row.takes_item
      also = row.also
   }

   /// The events in the engine's order, or nil for the ones it works out.
   var triggers: [String]? { on.isEmpty ? nil : GrowthEdits.TRIGGERS.filter(on.contains) }
}

/// The Transformations tab: the rules in the order the engine looks at them, and which one a creature would fulfill.
extension SpeciesGrowthTabs
{
   private static let HEADINGS = ["#", "Becomes", "When", "On (given)", "Looked at on", "Item used up", "Also"]
   private static let WIDTHS: [Double?] = [30, 110, nil, 110, 110, 90, 90]
   private static let SEPARATOR = ","

   func transformations(_ species: String) -> Node
   {
      let rows = (try? GrowthEdits.rows(project, species)) ?? []
      rule_row = rule_row.flatMap { rows.indices.contains($0) ? $0 : nil }

      let cells = rows.map { row in
         [String(row.index), row.into, row.when, row.on?.joined(separator: SpeciesGrowthTabs.SEPARATOR) ?? "(auto)",
          row.triggers.joined(separator: SpeciesGrowthTabs.SEPARATOR), row.takes_item ? DataTable.TICKED : "",
          row.also ?? ""].map { DataTable.Cell($0) }
      }
      let columns = zip(SpeciesGrowthTabs.HEADINGS, SpeciesGrowthTabs.WIDTHS).map { DataTable.Column($0, width: $1) }
      let table = DataTable(columns, cells, selected: rule_row, select: { [weak self] row in
         self?.keep
         {
            self?.rule_row = row
            self?.rule = SpeciesRuleDraft(rows[row])
         }
      })

      return .column(Node(.table(table)).with(key: Key.RULES, height: SpeciesGrowthTabs.TABLE_HEIGHT),
                     rule_fields, rule_buttons(species), rule_preview, .label(headline(species), .heading),
                     .label(details(species), .mono))
   }

   private var rule_fields: Node
   {
      let names = project.names_of("species")
      rule.into = rule.into ?? names.first
      let example = "e.g. level >= 16, item == fire_stone, time_of_day == night"

      return .column(
         .row(NameChoice.node("Becomes", names, rule.into) { [weak self] name in
                 self?.keep { self?.rule.into = name }
              }.with(key: Key.rule("into")),
              .text("when", rule.when, placeholder: example) { [weak self] text in
                 self?.keep { self?.rule.when = text.trimmed }
              }.with(key: Key.rule("when"), fills: true)),
         .row(.check("held item used up", rule.takes_item) { [weak self] is_on in
                 self?.keep { self?.rule.takes_item = is_on }
              }.with(key: Key.rule("takes_item")),
              NameChoice.node("also", names, rule.also, is_optional: true) { [weak self] name in
                 self?.keep { self?.rule.also = name }
              }.with(key: Key.rule("also"))),
         trigger_boxes(rule.on, key: Key.rule) { [weak self] in self?.rule.on = $0 })
   }

   private func rule_buttons(_ species: String) -> Node
   {
      let is_picked = rule_row != nil

      return .row(
         .button("Add") { [weak self] in self?.add_rule(species) }
            .with(key: Key.rule("add"), tip: "Add the rule above as the last one"),
         .button("Apply") { [weak self] in self?.apply_rule(species) }
            .with(key: Key.rule("apply"), tip: "Change the selected rule to the one above", enabled: is_picked),
         .button("Remove") { [weak self] in self?.remove_rule(species) }
            .with(key: Key.rule("remove"), tip: "Remove the selected rule", enabled: is_picked),
         .button("Up") { [weak self] in self?.move_rule(species, by: -1) }
            .with(key: Key.rule("up"), tip: "Looked at earlier", enabled: is_picked),
         .button("Down") { [weak self] in self?.move_rule(species, by: 1) }
            .with(key: Key.rule("down"), tip: "Looked at later", enabled: is_picked))
   }

   // -- changes -------------------------------------------------------------------------------------------------------

   private func add_rule(_ species: String)
   {
      panel.change("Add transformation")
      {
         _ = try GrowthEdits.add(project, species, into: rule.into ?? "", when: rule.when, on: rule.triggers,
                                 takes_item: rule.takes_item, also: rule.also)
      }
   }

   private func apply_rule(_ species: String)
   {
      guard let row = rule_row else
      {
         return
      }

      let values: [(String, Json)] = [("into", .optional(rule.into)), ("when", .string(rule.when)),
                                      ("on", rule.triggers.map { .strings($0) } ?? .null),
                                      ("takes_item", .bool(rule.takes_item)), ("also", .optional(rule.also))]

      panel.change("Set transformation")
      {
         for (field, value) in values
         {
            try GrowthEdits.set(project, species, row, field, value)
         }
      }
   }

   private func remove_rule(_ species: String)
   {
      if let row = rule_row
      {
         panel.change("Remove transformation") { try GrowthEdits.remove(project, species, row) }
      }
   }

   private func move_rule(_ species: String, by delta: Int)
   {
      guard let row = rule_row else
      {
         return
      }

      panel.change("Move transformation")
      {
         if try GrowthEdits.move(project, species, row, by: delta)
         {
            rule_row = row + delta
         }
      }
   }

   // -- preview -------------------------------------------------------------------------------------------------------

   private var rule_preview: Node
   {
      let most = max(1, project.level_max)
      preview_level = min(preview_level, most)

      let contexts = TransformationEdits.contexts(project).map { context -> Node in
         let shown = preview_context[context.name]
         let set = { [weak self] (value: Json) -> Void in self?.keep { self?.preview_context[context.name] = value } }

         guard context.values.isEmpty else
         {
            let first = context.values.indices.contains(context.default) ? context.values[context.default] : nil
            return .choice(context.name, context.values, shown?.text ?? first) { set(.string($0)) }
               .with(key: Key.context(context.name))
         }

         return .number(context.name, shown?.integer ?? context.default, context.range.lo...context.range.hi) {
            set(.int($0))
         }.with(key: Key.context(context.name))
      }

      return .column(
         .row([.choice("Preview: on", GrowthEdits.TRIGGERS, trigger) { [weak self] name in
                  self?.keep { self?.trigger = name }
               },
               NameChoice.node("item", project.names_of("items"), preview_item, is_optional: true) { [weak self] name in
                  self?.keep { self?.preview_item = name }
               }.with(key: Key.PREVIEW_ITEM),
               .number("level", preview_level, 1...most) { [weak self] level in
                  self?.keep { self?.preview_level = level }
               }.with(key: Key.PREVIEW_LEVEL)] + contexts),
         .text("Roles", preview_roles,
               placeholder: "other roles: friendship=220 stat_training.attack=4") { [weak self] text in
            self?.keep { self?.preview_roles = text }
         })
   }

   /// The values typed for other roles, such as `friendship=220 stat_training.attack=4`.
   static func roles(_ text: String) throws -> [(String, Json)]
   {
      let roles = JsonObject()

      for part in text.split(whereSeparator: \.isWhitespace).map(String.init)
      {
         let sides = part.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)

         guard sides.count == 2, !sides[0].isEmpty, let value = Int(sides[1]) else
         {
            throw DocumentError("roles: ROLE=NUMBER or ROLE.STAT=NUMBER (got \(JsonText.repr(part)))")
         }

         let names = sides[0].split(separator: ".", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)

         if names.count == 2
         {
            roles.child_or_new(names[0])[names[1]] = .int(value)
         }
         else
         {
            roles[names[0]] = .int(value)
         }
      }

      return Array(roles.entries)
   }

   private func preview(_ species: String) throws -> GrowthPreview.Result
   {
      let contexts = TransformationEdits.contexts(project).map { context -> (String, Json) in
         let named = context.values.indices.contains(context.default) ? Json.string(context.values[context.default])
                                                                      : .int(context.default)
         return (context.name, preview_context[context.name] ?? named)
      }

      return try GrowthPreview.result(project, species,
                                      [("level", .int(preview_level))] + SpeciesGrowthTabs.roles(preview_roles),
                                      trigger, item: preview_item, context: contexts)
   }

   private func headline(_ species: String) -> String
   {
      do
      {
         return "\(species) \(try preview(species).text)"
      }
      catch
      {
         return "(\(words(for: error)))"
      }
   }

   private func details(_ species: String) -> String
   {
      let rules = (try? preview(species))?.rules ?? []

      return rules.map { rule in
         let heard = rule.listens ? "" : " (not looked at on \(trigger))"
         return "\(rule.owner): \(rule.when) \(rule.holds ? "holds" : "does not hold")\(heard)"
      }.joined(separator: "\n")
   }
}
