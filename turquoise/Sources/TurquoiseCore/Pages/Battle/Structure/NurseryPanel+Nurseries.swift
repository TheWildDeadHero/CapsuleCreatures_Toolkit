// The nurseries, and the form of the picked one.
extension NurseryPanel
{
   /// The words of the nurseries' controls.
   enum NurseryLabel
   {
      static let HAS_NURSERY = "The game has a nursery"
      static let NURSERY = "Nursery"
      static let ADD = "Add"
      static let REMOVE = "Remove"
      static let UP = "Up"
      static let DOWN = "Down"
      static let NAME = "Name"
      static let METHOD = "Method (kind nursery)"
      static let CHECK = "Check (step effect)"
      static let SLOTS = "Slots"
      static let ODDS = "Odds out of"
      static let GAINS = "Held records gain experience per step"
      static let EXPERIENCE = "Experience"
      static let COSTS = "Taking a record back costs"
      static let FEE = "Fee"
   }

   /// The levels gained that the line of the fee tells.
   private static let FEE_LEVELS = [1, 5, 10]

   /// Largest number the odds may be out of.
   private static let MAX_SCALE = Int(UInt16.max)

   var nurseries: Node
   {
      let names = NurseryEdits.names(project)
      picked = BattlePanel.kept(picked, in: names)
      let row = picked.flatMap { NurseryEdits.row(project, $0) }
      let has_nursery = row != nil
      let most = (try? NurseryEdits.max_nurseries()) ?? names.count
      let order = "Scripts that name no nursery mean the first"

      return .column(
         .check(NurseryLabel.HAS_NURSERY, has_nursery) { [weak self] in self?.switch_nurseries($0) },
         .row(.choice(NurseryLabel.NURSERY, names, picked)
              { [weak self] in
                 self?.picked = $0
                 self?.refresh()
              }.with(enabled: has_nursery, fills: true),
              .button(NurseryLabel.ADD) { [weak self] in self?.add_nursery() }
                 .with(tip: "Add a nursery after the others", enabled: names.count < most),
              .button(NurseryLabel.REMOVE) { [weak self] in self?.remove_nursery() }
                 .with(tip: "Remove this nursery", enabled: has_nursery),
              .button(NurseryLabel.UP) { [weak self] in self?.move_nursery(by: -1) }
                 .with(tip: order, enabled: has_nursery && picked != names.first),
              .button(NurseryLabel.DOWN) { [weak self] in self?.move_nursery(by: 1) }
                 .with(tip: order, enabled: has_nursery && picked != names.last)),
         row.map(nursery_form))
   }

   private func nursery_form(_ row: NurseryEdits.Row) -> Node
   {
      let name = picked ?? ""
      let most = max((try? NurseryEdits.max_slots()) ?? row.slots, row.slots)

      return .column(
         .text(NurseryLabel.NAME, name) { [weak self] in self?.rename_nursery($0.trimmed) },
         choice(NurseryLabel.METHOD, NurseryEdits.method_choices(project), row.method)
         {
            try NurseryEdits.set_method($0, $1, $2)
         },
         choice(NurseryLabel.CHECK, NurseryEdits.step_choices(project), row.check)
         {
            try NurseryEdits.set_check($0, $1, $2)
         },
         .number(NurseryLabel.SLOTS, row.slots, 1...most)
         { [weak self] slots in
            self?.set(slots, from: row.slots) { try NurseryEdits.set_slots($0, $1, slots) }
         },
         .number(NurseryLabel.ODDS, row.odds_scale, 1...NurseryPanel.MAX_SCALE)
         { [weak self] scale in
            self?.set(scale, from: row.odds_scale) { try NurseryEdits.set_odds_scale($0, $1, scale) }
         },
         .check(NurseryLabel.GAINS, row.gain) { [weak self] in self?.set(.gain, $0 ? .pipeline : .off) },
         value(NurseryLabel.EXPERIENCE, .gain, row.gain_value, "nursery_gain", "held.level / 10 + 1")
            .with(enabled: row.gain),
         .check(NurseryLabel.COSTS, row.fee) { [weak self] in self?.set(.fee, $0 ? .pipeline : .off) },
         value(NurseryLabel.FEE, .fee, row.fee_value, "nursery_fee", "100 * levels_gained + 50")
            .with(enabled: row.fee),
         .label(fees(name, row), .muted))
   }

   private func choice(_ label: String, _ names: [String], _ value: String,
                       _ work: @escaping (BattleProject, String, String) throws -> Void) -> Node
   {
      let shown = names.contains(value) || value.isEmpty ? names : names + [value]

      return .choice(label, shown, value) { [weak self] picked in
         self?.set(picked, from: value) { try work($0, $1, picked) }
      }
   }

   /// The field for an own expression in place of the ruleset's pipeline.
   private func value(_ label: String, _ effect: NurseryEdits.Effect, _ value: String, _ pipeline: String,
                      _ example: String) -> Node
   {
      let parts = NurseryEdits.VALUE_WORDS.joined(separator: ", ")

      return .text(label, value, placeholder: "(the ruleset's \(pipeline)) or e.g. \(example)") { [weak self] text in
         if text.trimmed != value
         {
            self?.set(effect, text.is_blank ? .pipeline : .own(text.trimmed))
         }
      }.with(tip: "\(NurseryEdits.RECORD_WORD).ROLE, \(parts), flag.NAME, var.NAME")
   }

   private func fees(_ name: String, _ row: NurseryEdits.Row) -> String
   {
      guard row.fee else
      {
         return "Taking a record back is free."
      }

      let species = project.names_of("species").first
      let fees = NurseryPanel.FEE_LEVELS.map { levels -> String in
         let fee = try? NurseryEdits.fee(project, levels: levels, level: levels + 1, count: max(1, row.slots), name,
                                         species: species)
         return "\(levels) levels gained: \(fee.map(String.init) ?? "?")"
      }
      let of = row.fee_value.isEmpty ? "" : species.map { " (\($0))" } ?? ""
      return "Fee\(of): \(fees.joined(separator: ", "))"
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private func set<Value: Equatable>(_ value: Value, from old: Value, _ work: (BattleProject, String) throws -> Void)
   {
      if let picked, value != old
      {
         change("Set nursery") { try work(project, picked) }
      }
   }

   private func set(_ effect: NurseryEdits.Effect, _ rule: NurseryEdits.Rule)
   {
      if let picked
      {
         change("Set nursery") { try NurseryEdits.set(project, picked, effect, rule) }
      }
   }

   private func switch_nurseries(_ is_on: Bool)
   {
      change(is_on ? "Nursery" : "No nursery")
      {
         guard is_on else
         {
            return try NurseryEdits.disable(project)
         }

         let (method, check) = try NurseryEdits.defaults(project)
         try NurseryEdits.enable(project, method: method, check: check)
      }
   }

   private func add_nursery()
   {
      change("Add nursery")
      {
         let name = NurseryEdits.new_name(project)
         let (method, check) = try NurseryEdits.defaults(project)
         try NurseryEdits.add(project, name, method: method, check: check)
         picked = name
      }
   }

   private func remove_nursery()
   {
      if let picked
      {
         change("Remove nursery") { try NurseryEdits.remove(project, picked) }
      }
   }

   private func rename_nursery(_ name: String)
   {
      if let old = picked, name != old
      {
         change("Rename nursery")
         {
            _ = try NurseryEdits.rename(project, old, to: name)
            picked = name
         }
      }
   }

   private func move_nursery(by delta: Int)
   {
      if let picked
      {
         change("Move nursery") { try NurseryEdits.move(project, picked, by: delta) }
      }
   }
}
