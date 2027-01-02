// The fields of a condition's record.
extension ConditionsPanel
{
   /// The words behind the label of a field that has several controls.
   enum Part
   {
      static let MOST = "most"
      static let CAP = "cap"
      static let ODDS = "one in"
      static let KEPT_BY = "kept by"
   }

   private static let NONE = "(none)"

   /// What a volatile's odds of losing a turn say when it always does.
   private static let ALWAYS = "always"

   /// The turns of a new duration.
   private static let NEW_RANGE = ValueRange(1, 1)

   private static let HELP = [
      "residual": "Share of max HP lost at the end of each turn (e.g. 1/8); empty: none",
      "escalating": "The residual grows by one share each turn, up to the cap",
      "skip": "Odds of losing the turn before a move (n/m); a volatile also takes 'always'",
      "cure": "Odds of being cured before a move (n/m)",
      "turns": "Status: the fewest and most turns it lasts (0 0: until cured). Others: the default duration (0: none)",
      "immune_types": "Types it never affects",
      "thawed_by_move": "A move with this flag cures it",
      "thawed_by_hit": "A damaging hit of this type cures it",
      "cured_on_switch": "Switching out cures it",
      "color": "The number of its color on the screen",
      "tags": "Tags it gives its holder (Flags & Tags)",
      "duration": "Until a switch, one turn, or a number of turns (counted down; it ends at 0)",
      "counts": "Where a duration in turns counts down",
      "counter": "A counter for its logic (holder.counter(X))",
      "word": "A word for its logic (holder.word(X))",
      "clears_on": "Events that end it",
      "passes": "Passed on when the holder switches out to pass its changes on",
      "chain": "Consecutive uses succeed with odds of one in this number, multiplied by itself for each use up to " +
               "the cap",
      "hud": "Its start and end reach the screen",
      "layers": "Most layers it stacks to",
      "bound_to": "Bound to the battler that started it: it ends when that one leaves the field or faints (a hold, a " +
                  "bind, a link); a passing switch hands it on"]

   /// A field's label.
   static func label(_ key: String) -> String
   {
      let words = key.replacingOccurrences(of: "_", with: " ")
      return words.prefix(1).uppercased() + words.dropFirst()
   }

   /// The name of a control behind the first one of a field.
   static func label(_ key: String, _ part: String) -> String { "\(label(key)): \(part)" }

   /// Changes a field of the picked record.
   private func set(_ key: String, _ value: Json, from old: Json)
   {
      if let name, value != old
      {
         change(ConditionsPanel.label(key)) { try ConditionEdits.set(project, kind, name, key, value) }
      }
   }

   func fields(_ record: JsonObject) -> [Node]
   {
      return ConditionFields.FIELDS[kind]?.entries.map { key, field in
         self.field(key, field, record).with(tip: ConditionsPanel.HELP[key])
      } ?? []
   }

   private func field(_ key: String, _ field: ConditionFields.Field, _ record: JsonObject) -> Node
   {
      let value = record[key]
      let most = ConditionFields.BYTE_MAX

      switch field
      {
         case .bool:
            return .check(ConditionsPanel.label(key), value.is_truthy) { [weak self] in
               self?.set(key, .bool($0), from: value)
            }

         case .byte:
            return number(key, value.integer ?? 0, 0...most, value) { .int($0) }

         case .layers:
            return number(key, value.integer ?? 1, 1...most, value) { .int($0) }

         case .share, .odds, .skip:
            return share(key, value, may_be_certain: field == .skip)

         case .pair:
            return pair(key, value)

         case .types:
            return names(key, project.names_of("types"), value.array?.texts ?? [], value)

         case .tags:
            return names(key, FlagEdits.names(project, .tags), value.array?.texts ?? [], value)

         case .clears:
            return names(key, ConditionFields.CLEAR_EVENTS, value.array?.texts ?? ConditionFields.CLEAR_EVENTS, value)

         case .type:
            return choice(key, project.names_of("types"), value)

         case .flag:
            return choice(key, FlagEdits.names(project, .move_flags), value)

         case .bound:
            return choice(key, ConditionFields.BOUND_CHOICES, value)

         case .escalating:
            return escalating(key, value)

         case .duration:
            return duration(key, record)

         case .counts:
            return .choice(ConditionsPanel.label(key), ConditionFields.COUNT_MODES,
                           value.text ?? ConditionFields.COUNT_MODES[0])
            { [weak self] in
               self?.set(key, .string($0), from: value)
            }.with(enabled: record["duration"].array != nil)

         case .chain:
            return chain(key, value)
      }
   }

   // -- the kinds of fields ------------------------------------------------------------------------------------------

   private func number(_ key: String, part: String? = nil, _ shown: Int, _ range: ClosedRange<Int>, _ old: Json,
                       enabled: Bool = true, _ made: @escaping (Int) -> Json) -> Node
   {
      let label = part.map { ConditionsPanel.label(key, $0) } ?? ConditionsPanel.label(key)

      return .number(label, shown, range) { [weak self] typed in
         if typed != shown
         {
            self?.set(key, made(typed), from: old)
         }
      }.with(enabled: enabled)
   }

   private func share(_ key: String, _ value: Json, may_be_certain: Bool) -> Node
   {
      let always = ConditionsPanel.ALWAYS
      let shown = value.flag == true ? always : value.is_null ? "" : value.words

      return .text(ConditionsPanel.label(key), shown, placeholder: may_be_certain ? "\(always) or n/m" : "n/m")
      { [weak self] text in
         let typed = text.trimmed
         let made: Json = typed.isEmpty ? .null : typed == always && may_be_certain ? true : .string(typed)

         if typed != shown
         {
            self?.set(key, made, from: value)
         }
      }
   }

   private func pair(_ key: String, _ value: Json) -> Node
   {
      let given = value.array?.items.compactMap(\.integer) ?? []
      let (low, high) = given.count == 2 ? (given[0], given[1]) : (0, 0)
      let range = 0...ConditionFields.TURNS_MAX

      // Both are 0 or neither is: a length has one turn at least.
      return .row(number(key, low, range, value) { .integers($0 == 0 ? [0, 0] : [$0, max($0, high)]) },
                  number(key, part: Part.MOST, high, range, value)
                  {
                     .integers($0 == 0 ? [0, 0] : [min(max(low, 1), $0), $0])
                  })
   }

   private func names(_ key: String, _ known: [String], _ ticked: [String], _ value: Json) -> Node
   {
      return .ticks(ConditionsPanel.label(key), known, ticked, tip: ConditionsPanel.HELP[key]) { [weak self] in
         self?.set(key, .strings($0), from: value)
      }
   }

   private func choice(_ key: String, _ names: [String], _ value: Json) -> Node
   {
      let shown = value.is_null ? ConditionsPanel.NONE : value.words
      let used = shown == ConditionsPanel.NONE || names.contains(shown) ? [] : [shown]

      return .choice(ConditionsPanel.label(key), [ConditionsPanel.NONE] + names + used, shown) { [weak self] in
         self?.set(key, $0 == ConditionsPanel.NONE ? .null : .string($0), from: value)
      }
   }

   private func escalating(_ key: String, _ value: Json) -> Node
   {
      let cap = value.object?.integer(Part.CAP) ?? ConditionFields.DEFAULT_ESCALATION_CAP

      return .row(.check(ConditionsPanel.label(key), value.is_truthy)
                  { [weak self] in
                     self?.set(key, .bool($0), from: value)
                  },
                  number(key, part: Part.CAP, cap, 1...ConditionFields.BYTE_MAX, value, enabled: value.is_truthy)
                  {
                     [Part.CAP: .int($0)]
                  })
   }

   private func duration(_ key: String, _ record: JsonObject) -> Node
   {
      let (word, turns) = ConditionEdits.duration(of: record)
      let shown = turns ?? ConditionsPanel.NEW_RANGE
      let value = record[key]
      let range = 0...ConditionFields.BYTE_MAX
      let has_turns = turns != nil

      return .row(.choice(ConditionsPanel.label(key), ConditionFields.DURATIONS, word)
                  { [weak self] picked in
                     let is_range = picked == ConditionFields.RANGE_DURATION
                     self?.set(key, is_range ? .integers([shown.lo, shown.hi]) : .string(picked), from: value)
                  },
                  number(key, part: "fewest", shown.lo, range, value, enabled: has_turns)
                  {
                     .integers([$0, max($0, shown.hi)])
                  },
                  number(key, part: Part.MOST, shown.hi, range, value, enabled: has_turns)
                  {
                     .integers([min(shown.lo, $0), $0])
                  })
   }

   private func chain(_ key: String, _ value: Json) -> Node
   {
      let given = value.object
      let least = BattleConditions.MIN_CHAIN_DEN
      let (odds, cap) = (given?.integer("den") ?? least, given?.integer(Part.CAP) ?? 1)
      let kept = given?.text("kept_by") ?? ConditionsPanel.NONE
      let is_on = given != nil

      let made = { (odds: Int, cap: Int, kept: String) -> Json in
         let owner: [(String, Json)] = kept == ConditionsPanel.NONE ? [] : [("kept_by", .string(kept))]
         return .object(JsonObject([("den", .int(odds)), (Part.CAP, .int(cap))] + owner))
      }

      return .row(.check(ConditionsPanel.label(key), is_on)
                  { [weak self] in
                     self?.set(key, $0 ? made(odds, cap, kept) : .null, from: value)
                  },
                  number(key, part: Part.ODDS, odds, least...ConditionFields.BYTE_MAX, value, enabled: is_on)
                  {
                     made($0, cap, kept)
                  },
                  number(key, part: Part.CAP, cap, 1...BattleConditions.MAX_CHAIN_CAP, value, enabled: is_on)
                  {
                     made(odds, $0, kept)
                  },
                  .choice(ConditionsPanel.label(key, Part.KEPT_BY),
                          [ConditionsPanel.NONE] + FlagEdits.names(project, .move_flags), kept)
                  { [weak self] in
                     self?.set(key, made(odds, cap, $0), from: value)
                  }.with(enabled: is_on))
   }
}
