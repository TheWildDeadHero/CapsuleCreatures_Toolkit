/// Content > Species: types, base stats, passives, fields, eggs, growth, sprites, the moves it learns and holds, a
/// preview of its stats, and the tabs of what it grows into.
///
/// Every row follows the compiled structure: a type box per type a species may have, a number per stat, a passive per
/// slot, and a preview number per input of the stat formulas a creature's record holds.
final class SpeciesPanel: EntryPanel
{
   /// The keys of the page's controls, besides the list's.
   enum Control
   {
      static let EXP_YIELD = "exp_yield"
      static let LEARNSET = "learnset"
      static let LEARN = "learn_move"
      static let FORGET = "remove_learnset_rows"
      static let UNOWNED_ITEM = "unowned_item"
      static let UNOWNED_SET = "set_unowned_item"
      static let UNOWNED_REMOVE = "remove_unowned_item"
      static let UNOWNED_UP = "unowned_item_up"
      static let UNOWNED_DOWN = "unowned_item_down"

      static func type(_ place: Int) -> String { "type_\(place)" }
      static func base(_ stat: String) -> String { "base_\(stat)" }
      static func passive(_ slot: String) -> String { "passive_\(slot)" }
      static func field(_ name: String) -> String { "field_\(name)" }
      static func input(_ name: String) -> String { "preview_\(name)" }
   }

   private static let TYPES_KEY = "types"
   private static let BASE_KEY = "base"
   private static let PASSIVES_KEY = "passives"

   /// The words of a creature's stat inputs.
   private static let INPUT_TERMS = ["gene": "genes", "training": "training", "awaken": "awaken"]

   /// What the row below the learnset adds.
   var learn_level = 1
   var learn_move: String?

   /// The picked rows of the learnset.
   var learnset_rows: Set<Int> = []

   /// The species the picked rows are of.
   private var shown: String?

   /// What the row of held items sets.
   var unowned_item: String?
   var unowned_chance = ""

   /// The stat preview: its level, the highest until one is entered, and its inputs.
   private var preview_level: Int?
   private var preview_inputs: [String: Int] = [:]

   private lazy var growth = SpeciesGrowthTabs(self)

   override var id: String { "species" }
   override var kind: String { "species" }

   override func form(_ entry: JsonObject) -> Node
   {
      if shown != picked
      {
         shown = picked
         learnset_rows = []
      }

      return .column(.column([type_row(entry), base_row(entry), passive_row(entry), field_row, egg_row]
                             + value_rows(entry)),
                     learnset_group(entry), teachable_row, unowned_rows, preview_row, growth.view(picked ?? ""))
   }

   private func titled(_ title: String, _ items: [Node]) -> Node { .row([.label(title)] + items) }

   // -- what its structure asks --------------------------------------------------------------------------------------

   /// A box for each type a species may have. One with more types than that still shows them, which the compiler
   /// reports.
   private func type_row(_ entry: JsonObject) -> Node
   {
      let given = entry.array(SpeciesPanel.TYPES_KEY)?.items ?? []
      let most = max(ChartEdits.types_per_species(project), given.count)
      let count = max(1, min(most, TypeChart.MAX_TYPES_PER))
      let types = project.names_of(SpeciesPanel.TYPES_KEY)
      let shown = (0..<count).map { given.indices.contains($0) ? given[$0] : .null }

      return titled(word("type", many: true), shown.enumerated().map { place, type in
         NameChoice.node("", types, type, is_optional: place > 0) { [weak self] picked in
            var chosen = shown
            chosen[place] = .optional(picked)
            self?.set_types(chosen)
         }.with(key: Control.type(place))
      })
   }

   private func set_types(_ types: [Json])
   {
      let kept = types.enumerated().filter { $0.offset == 0 || !$0.element.is_null }.map(\.element)
      set_field(SpeciesPanel.TYPES_KEY, .array(JsonArray(kept)), label: "Set types")
   }

   /// The stats as the page names them: each one's abbreviation, else its label.
   private var stat_labels: [String]
   {
      return StatEdits.rows(project).map { row in
         [row.short, row.label, row.name].compactMap { $0 }.first { !$0.isEmpty } ?? "?"
      }
   }

   /// A number for each stat; missing ones are 1 and surplus ones are dropped with the next change.
   private func base_row(_ entry: JsonObject) -> Node
   {
      let labels = stat_labels
      let given = entry.array(SpeciesPanel.BASE_KEY)?.items ?? []
      let shown = labels.indices.map { given.indices.contains($0) ? given[$0].integer ?? 1 : 1 }

      return titled("Base \(word("stat", many: true))", labels.enumerated().map { place, label in
         .number(label, shown[place], 1...BattleChecks.U16_MAX) { [weak self] value in
            var values = shown
            values[place] = value
            self?.set_field(SpeciesPanel.BASE_KEY, .integers(values), label: "Set base stats")
         }.with(key: Control.base(label))
      })
   }

   private func passive_row(_ entry: JsonObject) -> Node
   {
      let slots = PassiveSlotEdits.names(project)
      let given = entry.array(SpeciesPanel.PASSIVES_KEY)?.items ?? []
      let shown = slots.indices.map { given.indices.contains($0) ? given[$0] : .null }
      let passives = project.names_of(SpeciesPanel.PASSIVES_KEY)

      return titled("\(word("passive", many: true)) (per slot)", slots.enumerated().map { place, slot in
         NameChoice.node(slot, passives, shown[place], is_optional: true) { [weak self] picked in
            var chosen = shown
            chosen[place] = .optional(picked)
            self?.set_passives(chosen)
         }.with(key: Control.passive(slot), tip: "the passive of the slot '\(slot)' (Structure > Passive slots)")
      })
   }

   /// Empty slots at the end are left out; those before a passive stay as null.
   private func set_passives(_ passives: [Json])
   {
      let count = (passives.lastIndex { !$0.is_null } ?? -1) + 1
      set_field(SpeciesPanel.PASSIVES_KEY, .array(JsonArray(Array(passives.prefix(count)))),
                label: "Set \(word("passive", many: true))")
   }

   /// The structure's own fields of a species. One that follows its field's default says so.
   private var field_row: Node
   {
      let values = picked.flatMap { try? SpeciesFieldEdits.values(project, of: $0) } ?? []

      guard !values.isEmpty else
      {
         return titled("Species fields", [.label("none (Structure > Species fields)", .muted)])
      }

      return titled("Species fields", values.flatMap { value -> [Node] in
         let origin = value.own ? "" : " (the field's default \(value.default.words))"
         let tip = "species.\(value.name): 0-\(value.max)\(origin)"
         let set = { [weak self] (new: Json) -> Void in self?.set_species_field(value, new) }
         let control: Node

         if value.values.isEmpty
         {
            control = .number(value.name, value.value.integer ?? 0, 0...value.max) { set(.int($0)) }
         }
         else
         {
            // A number stored for a field with names is shown as its name.
            let number = value.value.integer.flatMap { value.values.indices.contains($0) ? value.values[$0] : nil }
            control = NameChoice.node(value.name, value.values, number.map(Json.string) ?? value.value) {
               set(.optional($0))
            }
         }

         return [control.with(key: Control.field(value.name), tip: tip)] +
                (value.own ? [] : [.label("default", .muted)])
      })
   }

   private func set_species_field(_ shown: SpeciesFieldEdits.Value, _ value: Json)
   {
      if let picked, shown.value != value
      {
         change("Set species field") { _ = try SpeciesFieldEdits.set_value(project, picked, shown.name, value) }
      }
   }

   /// How long an egg of the species takes, and how it looks.
   private var egg_row: Node
   {
      guard let picked, let eggs = try? EggEdits.species(project, picked) else
      {
         let reason = EggEdits.is_stated(project) ? "" : "no eggs (Structure > Nursery)"
         return titled("Eggs", [.label(reason, .muted)])
      }

      let methods = eggs.steps.map { "\($0.name): \($0.steps) steps" }.joined(separator: ", ")
      let drawn = eggs.sprite.isEmpty ? "the game's own egg drawing" : eggs.sprite
      let look = eggs.look_field.isEmpty ? "; every egg shows \(drawn)" : ""
      let info = "an egg hatches after \(methods.isEmpty ? "no method delivers eggs" : methods)\(look)"

      return titled("Eggs", [
         .number("hatch cycles", eggs.cycles, 0...max(0, eggs.max)) { [weak self] in
            self?.set_egg_field(eggs.cycles_field, .int(eggs.cycles), $0)
         },
         .number("egg look", eggs.look.integer ?? 0, 0...max(0, eggs.look_max)) { [weak self] in
            self?.set_egg_field(eggs.look_field, eggs.look, $0)
         }.with(enabled: !eggs.look_field.isEmpty),
         .label(info, .muted)])
   }

   private func set_egg_field(_ field: String, _ shown: Json, _ value: Int)
   {
      if let picked, !field.isEmpty, shown != .int(value)
      {
         change("Set species field") { _ = try SpeciesFieldEdits.set_value(project, picked, field, .int(value)) }
      }
   }

   // -- its own values ------------------------------------------------------------------------------------------------

   private func value_rows(_ entry: JsonObject) -> [Node]
   {
      let sprite = { (label: String, key: String) -> Node in
         .text(label, entry.text(key) ?? "") { [weak self] in
            self?.set_field(key, .optional($0.trimmed.isEmpty ? nil : $0.trimmed))
         }
      }

      let exp_yield = entry.get("exp_yield", missing: .int(BattleSpecies.DEFAULT_EXP_YIELD)).integer ?? 0

      return [.row(NameChoice.node(word("growth"), project.growth_names, entry["growth"]) { [weak self] in
                      self?.set_field("growth", .optional($0))
                   },
                   .number("\(word("exp")) yield", exp_yield, 0...BattleChecks.U16_MAX) { [weak self] in
                      self?.set_field("exp_yield", .int($0))
                   }.with(key: Control.EXP_YIELD)),
              .row(sprite("Front sprite", "front").with(fills: true), sprite("Back sprite", "back").with(fills: true))]
   }

   // -- the stat preview ----------------------------------------------------------------------------------------------

   private var preview_row: Node
   {
      let most = max(1, project.level_max)
      let level = min(preview_level ?? most, most)
      let inputs = RecordEdits.stat_inputs(project)
      let fields = inputs.keys.map { key -> Node in
         let highest = inputs[key] ?? 0
         let label = word(SpeciesPanel.INPUT_TERMS[key] ?? key)
         return .number(label, min(preview_inputs[key] ?? 0, highest), 0...highest) { [weak self] in
            self?.preview_inputs[key] = $0
            self?.refresh()
         }.with(key: Control.input(key))
      }

      return titled("\(word("stat", many: true)) at", [
         .number(word("level"), level, 1...most) { [weak self] in
            self?.preview_level = $0
            self?.refresh()
         }.with(key: Control.input("level"))] + fields + [.label(stat_text(level, inputs), .mono)])
   }

   /// The stats the engine's formulas give; each input has the same value for every stat.
   private func stat_text(_ level: Int, _ inputs: OrderedMap<String, Int>) -> String
   {
      let labels = stat_labels
      let values = { (key: String) -> [Int]? in
         inputs[key].map { most in labels.map { _ in min(self.preview_inputs[key] ?? 0, most) } }
      }

      do
      {
         let stats = try RulesetFormulas.stats(project, picked ?? "", level: level, genes: values("gene"),
                                               training: values("training"), awaken: values("awaken"))
         return zip(labels, stats).map { "\($0) \($1)" }.joined(separator: "  ")
      }
      catch
      {
         return "(\(words(for: error)))"
      }
   }
}
