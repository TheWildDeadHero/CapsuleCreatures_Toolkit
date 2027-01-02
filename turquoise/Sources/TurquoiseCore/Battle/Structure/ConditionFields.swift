/// The fields of the conditions, and how the manifests keep their values.
public enum ConditionFields
{
   /// What a field holds.
   public enum Field: String
   {
      case bool
      case byte
      case layers

      /// A part of something: "1/8", "12.5%".
      case share

      /// How often something happens; `skip` may also be true for always.
      case odds
      case skip

      /// The fewest and the most turns.
      case pair

      case types
      case type
      case flag
      case tags
      case escalating
      case duration
      case counts
      case clears
      case chain
      case bound
   }

   /// The fields of each kind of condition, in the editor's order.
   public static let FIELDS: [String: OrderedMap<String, Field>] = [
      "status": OrderedMap([
         ("residual", .share), ("escalating", .escalating), ("skip", .odds), ("cure", .odds), ("turns", .pair),
         ("immune_types", .types), ("thawed_by_move", .flag), ("thawed_by_hit", .type), ("cured_on_switch", .bool),
         ("color", .byte), ("tags", .tags)]),
      "volatile": OrderedMap([
         ("duration", .duration), ("counts", .counts), ("counter", .bool), ("word", .bool), ("clears_on", .clears),
         ("passes", .bool), ("skip", .skip), ("chain", .chain), ("hud", .bool), ("tags", .tags), ("bound_to", .bound)]),
      "weather": OrderedMap([
         ("residual", .share), ("immune_types", .types), ("turns", .byte), ("tags", .tags)]),
      "side_condition": OrderedMap([("turns", .byte), ("layers", .layers), ("tags", .tags)]),
      "field_condition": OrderedMap([("turns", .byte), ("tags", .tags)]),
   ]

   /// The word for a duration of some turns, and the engine's own duration and place to count.
   public static let RANGE_DURATION = "range"
   public static let DEFAULT_DURATION = "until_switch"
   private static let DEFAULT_COUNTS = "before_move"

   public static let DURATIONS = BattleConditions.DURATIONS + [RANGE_DURATION]
   public static let COUNT_MODES = BattleConditions.COUNTS
   public static let CLEAR_EVENTS = BattleConditions.CLEARS_ON
   public static let BOUND_CHOICES = BattleConditions.BOUND_TO
   public static let BYTE_MAX = BattleChecks.U8_MAX
   public static let TURNS_MAX = BattleConditions.MAX_TURNS
   public static let DEFAULT_ESCALATION_CAP = BattleConditions.DEFAULT_ESCALATION_CAP

   private static let CAP_KEY = "cap"
   private static let CHAIN_KEYS: Set = ["den", CAP_KEY, "kept_by"]

   // -- checks -------------------------------------------------------------------------------------------------------

   private static func check(_ value: Json, _ range: ClosedRange<Int>, _ what: String) throws -> Int
   {
      guard let number = value.integer, range.contains(number) else
      {
         throw DocumentError("\(what) is a whole number from \(range.lowerBound) to \(range.upperBound) " +
                             "(got \(JsonText.repr(value)))")
      }

      return number
   }

   private static func names(_ value: Json, _ known: [String], _ what: String, _ kind: String) throws -> [String]
   {
      guard let list = value.array, list.texts.count == list.count, Set(list.texts).count == list.count else
      {
         throw DocumentError("\(what) is a list of distinct names")
      }

      let unknown = list.texts.filter { !known.contains($0) }

      guard unknown.isEmpty else
      {
         throw DocumentError("\(what): \(BattleChecks.listed(unknown)) not among the \(kind) " +
                             "(\(BattleEditing.listed(known)))")
      }

      return list.texts
   }

   private static func name(_ value: Json, _ known: [String], _ what: String, _ kind: String) throws -> Json
   {
      _ = try names(.array(JsonArray([value])), known, what, kind)
      return value
   }

   private static func choice(_ value: Json, _ choices: [String], _ refusal: String) throws
   {
      guard choices.contains(value.text ?? "") else
      {
         throw DocumentError(refusal)
      }
   }

   private static func pair(_ value: Json, _ most: Int, _ what: String) throws -> ValueRange
   {
      guard let list = value.array, list.count == BattleChecks.PAIR else
      {
         throw DocumentError("\(what) is [min, max]")
      }

      let (lowest, highest) = (try check(list[0], 0...most, what), try check(list[1], 0...most, what))

      guard lowest <= highest else
      {
         throw DocumentError("\(what): min \(lowest) is above max \(highest)")
      }

      return ValueRange(lowest, highest)
   }

   private static func parsed<Value>(_ work: () throws -> Value) throws -> Value
   {
      do
      {
         return try work()
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   // -- values -------------------------------------------------------------------------------------------------------

   /// A value as the manifest keeps it, or nil to leave the field out. The compile checks what a field alone cannot
   /// tell.
   static func value(_ value: Json, _ field: Field, _ what: String, _ record: JsonObject,
                     _ project: BattleProject) throws -> Json?
   {
      guard !value.is_null else
      {
         return nil
      }

      // Text values are kept without the spaces around them.
      let given = value.text.map { Json.string($0.trimmed) } ?? value
      let is_blank = given == ""

      switch field
      {
         case .bool:
            guard let flag = value.flag else
            {
               throw DocumentError("\(what) is true or false")
            }

            return flag ? .some(true) : .none

         case .byte, .layers:
            return .int(try check(value, (field == .byte ? 0 : 1)...BYTE_MAX, what))

         case .share:
            return try is_blank || parsed { try BattleChecks.q8(given, what, 0, BYTE_MAX) } == 0 ? .none : .some(given)

         case .odds, .skip:
            if field == .skip, value.flag == true
            {
               return .some(true)
            }

            guard !is_blank, value.flag != false else
            {
               return nil
            }

            return try parsed { try BattleChecks.odds(given, what, limit: BYTE_MAX) }.n == 0 ? .none : .some(given)

         case .pair:
            let turns = try pair(value, TURNS_MAX, what)
            return turns.hi == 0 ? .none : .some(.integers([turns.lo, turns.hi]))

         case .types:
            return try names(value, project.names_of("types"), what, "types").isEmpty ? .none : .some(value)

         case .type:
            return try name(value, project.names_of("types"), what, "types")

         case .flag:
            return try name(value, FlagEdits.names(project, .move_flags), what, "move flags")

         case .tags:
            return try names(value, FlagEdits.names(project, .tags), what, "tags").isEmpty ? .none : .some(value)

         case .escalating:
            return try escalating(value, what)

         case .duration:
            return try duration(value, what)

         case .counts:
            try choice(value, COUNT_MODES, "\(what) is one of \(BattleChecks.listed(COUNT_MODES))")

            guard record.array("duration") != nil else
            {
               throw DocumentError("\(what) goes with a [min, max] duration")
            }

            return value.text == DEFAULT_COUNTS ? .none : .some(value)

         case .clears:
            let events = try names(value, CLEAR_EVENTS, what, "events")
            return Set(events) == Set(CLEAR_EVENTS) ? .none : .some(value)

         case .bound:
            guard !is_blank else
            {
               return nil
            }

            try choice(value, BOUND_CHOICES, "\(what) is one of \(BattleChecks.listed(BOUND_CHOICES)) (or left out)")
            return value

         case .chain:
            return try chain(value, what, project)
      }
   }

   private static func escalating(_ value: Json, _ what: String) throws -> Json?
   {
      if let flag = value.flag
      {
         return flag ? .some(true) : .none
      }

      let cap = try check(value.object?[CAP_KEY] ?? value, 1...BYTE_MAX, "\(what).cap")
      return cap == DEFAULT_ESCALATION_CAP ? .some(true) : .some([CAP_KEY: .int(cap)])
   }

   private static func duration(_ value: Json, _ what: String) throws -> Json?
   {
      guard value.array == nil else
      {
         let turns = try pair(value, BYTE_MAX, what)
         return .integers([turns.lo, turns.hi])
      }

      let known = BattleConditions.DURATIONS
      try choice(value, known, "\(what) is one of \(BattleChecks.listed(known)) or [min, max]")
      return value.text == DEFAULT_DURATION ? .none : .some(value)
   }

   private static func chain(_ value: Json, _ what: String, _ project: BattleProject) throws -> Json
   {
      guard let given = value.object, given.keys.allSatisfy(CHAIN_KEYS.contains) else
      {
         throw DocumentError("\(what) is {den, cap, kept_by}")
      }

      let den = try check(given["den"], BattleConditions.MIN_CHAIN_DEN...BYTE_MAX, "\(what).den")
      let cap = try check(given[CAP_KEY], 1...BattleConditions.MAX_CHAIN_CAP, "\(what).cap")
      let odds = (0..<cap).reduce(1) { product, _ in min(product * den, BattleConditions.MAX_CHAIN_ODDS + 1) }

      guard odds <= BattleConditions.MAX_CHAIN_ODDS else
      {
         throw DocumentError("\(what): den^cap must stay below 2^31")
      }

      let made = JsonObject([("den", .int(den)), (CAP_KEY, .int(cap))])

      if !given["kept_by"].is_null
      {
         made["kept_by"] = try name(given["kept_by"], FlagEdits.names(project, .move_flags), "\(what).kept_by",
                                    "move flags")
      }

      return .object(made)
   }
}
