/// A battle's statuses, volatile conditions, weathers, side and field conditions (the engine's
/// tools/battlec/conditions.py).
public enum BattleConditions
{
   public static let MAX_STATUSES = 63
   public static let MAX_VOLATILES = 32
   public static let MAX_COUNTERS = 8
   public static let MAX_WORDS = 4
   public static let MAX_BOUND = 4
   public static let MAX_SIDE_CONDS = 16
   public static let MAX_FIELD_CONDS = 16
   public static let MAX_MOVE_FLAGS = 16
   public static let MAX_TURNS = BattleChecks.U8_MAX

   /// The most an escalating status grows when a game does not say.
   public static let DEFAULT_ESCALATION_CAP = BattleChecks.U8_MAX

   public static let MAX_CHAIN_CAP = 8
   public static let MIN_CHAIN_DEN = 2
   public static let MAX_CHAIN_ODDS = Int(Int32.max)

   /// The texts of a status and of a weather, in the engine's order.
   public static let STATUS_TEXTS = ["inflicted", "residual", "skip", "cured", "already"]
   public static let WEATHER_TEXTS = ["started", "continues", "ended", "hurts"]

   /// The texts of a volatile condition its own fields show, and of a side or field condition.
   public static let VOLATILE_TEXT_SLOTS = ["start", "already", "end", "skip"]
   public static let CONDITION_TEXT_SLOTS = ["start", "already", "end"]

   public static let STATUS_TEXT_ARGS: Set = ["user", "status"]
   public static let WEATHER_TEXT_ARGS: Set = ["user"]
   public static let CONDITION_TEXT_ARGS: Set = ["user", "target"]

   /// Added to the number of a status's or weather's text.
   static let CONDITION_TEXT = 0x8000

   /// "No counter", "no word" or "no source".
   static let NO_SLOT = 0xFF

   // Flags of a volatile condition.
   static let VOLATILE_TURN = 1
   static let VOLATILE_SWITCH_OUT = 2
   static let VOLATILE_FAINT = 4
   static let VOLATILE_PASSES = 8
   static let VOLATILE_HUD = 16
   static let VOLATILE_BOUND = 32

   public static let BOUND_TO = ["source"]

   /// What may end a volatile condition.
   public static let CLEARS_ON = ["switch_out", "faint"]
   private static let CLEAR_FLAGS = ["switch_out": VOLATILE_SWITCH_OUT, "faint": VOLATILE_FAINT]

   public static let DURATIONS = ["turn", "until_switch"]
   public static let COUNTS = ["before_move", "end_of_turn"]

   private static let STATUS_KEYS: Set = ["name", "texts", "residual", "skip", "cure", "turns", "immune_types",
                                          "escalating", "thawed_by_move", "thawed_by_hit", "cured_on_switch", "color",
                                          "handlers", "tags"]
   private static let WEATHER_KEYS: Set = ["name", "texts", "residual", "immune_types", "turns", "handlers", "tags"]
   private static let VOLATILE_KEYS: Set = ["name", "duration", "counts", "counter", "word", "clears_on", "passes",
                                            "skip", "chain", "texts", "hud", "tags", "bound_to"]
   private static let CHAIN_KEYS: Set = ["den", "cap", "kept_by"]
   private static let SIDE_KEYS: Set = ["name", "turns", "layers", "texts", "tags"]
   private static let FIELD_KEYS: Set = ["name", "turns", "texts", "tags"]

   /// A status.
   public struct Status
   {
      /// What its fields make it do.
      public struct Template
      {
         public let immune: [String]
         public let turns: ValueRange

         /// The odds of losing a turn and of getting well.
         public let skip: BattleValues.Ratio
         public let cure: BattleValues.Ratio

         /// The move flag and the hit type that cure it.
         public let thaw_flag: String?
         public let thaw_type: String?

         /// The share of the hit points lost each turn, in 8-bit fixed point, and how far it grows.
         public let residual: Int
         public let escalation_cap: Int

         public let cured_on_switch: Bool
      }

      public let source_name: String
      public let name: [Int]
      public let texts: OrderedMap<String, [Int]?>
      public let color: Int
      public let tags: [String]
      public let template: Template
   }

   /// A weather.
   public struct Weather
   {
      /// What its fields make it do.
      public struct Template
      {
         public let residual: Int
         public let immune: [String]
      }

      public let source_name: String
      public let name: [Int]
      public let texts: OrderedMap<String, [Int]?>
      public let turns: Int
      public let tags: [String]
      public let template: Template
   }

   /// A condition's text: its own, or one of the battle's messages.
   public enum Text
   {
      case text([Int])
      case message(String)
   }

   /// A volatile condition.
   public struct Volatile
   {
      /// Odds that fall with every use in a row.
      public struct Chain
      {
         public let den: Int
         public let cap: Int
         public let kept_by: String?
      }

      /// What its fields make it do.
      public struct Template
      {
         /// The shortest and longest length, when one is drawn.
         public let rolled: ValueRange?

         public let counts: String
         public let skip: BattleValues.Ratio?
         public let chain: Chain?
      }

      public let name: [Int]
      public let source_name: String
      public let counter: Int
      public let word: Int
      public let source: Int
      public let flags: Int
      public let texts: OrderedMap<String, Text>
      public let tags: [String]
      public let template: Template
   }

   /// A condition of a side or of the whole field.
   public struct Condition
   {
      public let name: [Int]
      public let source_name: String
      public let turns: Int

      /// How often it stacks; nil for one of the whole field.
      public let layers: Int?

      public let texts: OrderedMap<String, Text>
      public let tags: [String]
   }

   // -- shared -------------------------------------------------------------------------------------------------------

   /// A list of names that differ; none when the key is missing.
   static func name_list(_ value: Json, _ where_: String) throws -> [String]
   {
      guard let list = value.array, list.texts.count == list.count, Set(list.texts).count == list.count else
      {
         throw ManifestError("\(where_) must be a list of distinct names")
      }

      return list.texts
   }

   /// The battle's move flags.
   static func move_flags(_ battle: JsonObject, _ where_: String) throws -> [String]
   {
      let flags = try name_list(battle.get("move_flags", missing: []), "\(where_): move_flags")

      guard flags.count <= MAX_MOVE_FLAGS else
      {
         throw ManifestError("\(where_): at most \(MAX_MOVE_FLAGS) move_flags (MoveData::flags is 16 bits)")
      }

      return flags
   }

   private static func byte(_ entry: JsonObject, _ key: String, _ where_: String, lowest: Int = 0) throws -> Int
   {
      return try BattleChecks.integer(entry.get(key, missing: .int(lowest)), lowest, BattleChecks.U8_MAX,
                                      "\(where_).\(key)")
   }

   private static func tags(_ entry: JsonObject, _ where_: String) throws -> [String]
   {
      return try name_list(entry.get("tags", missing: []), "\(where_).tags")
   }

   /// The texts of a status or weather by slot, nil for those it leaves out.
   private static func texts(_ given: JsonObject, _ slots: [String], _ arguments: Set<String>, _ where_: String,
                             _ texts: BattleTexts) throws -> OrderedMap<String, [Int]?>
   {
      return OrderedMap(try slots.map { slot in
         (slot, given.has(slot) ? try texts.term_text(given[slot], "\(where_).texts.\(slot)", arguments) : nil)
      })
   }

   private static func given_texts(_ entry: JsonObject, _ slots: [String], needed: [String],
                                   _ where_: String) throws -> JsonObject
   {
      let given = try BattleChecks.keys(entry.get("texts", missing: .object(JsonObject())), Set(slots),
                                        "\(where_).texts")

      if let missing = needed.first(where: { !given.has($0) })
      {
         throw ManifestError("\(where_).texts: needs \(missing)")
      }

      return given
   }

   // -- statuses -----------------------------------------------------------------------------------------------------

   /// Reads the statuses.
   static func statuses(_ entries: [Json], _ types: BattleNames, _ where_: String, _ texts: BattleTexts,
                        move_flags: [String]) throws -> [Status]
   {
      guard entries.count <= MAX_STATUSES else
      {
         throw ManifestError("\(where_): at most \(MAX_STATUSES) statuses")
      }

      return try entries.enumerated().map { index, value in
         try status(value, types, "\(where_): statuses[\(index)]", texts, move_flags)
      }
   }

   private static func turns(_ entry: JsonObject, _ where_: String) throws -> ValueRange
   {
      let given = entry.get("turns", missing: [0, 0]).array ?? JsonArray()
      let place = "\(where_).turns"
      let lowest = try BattleChecks.integer(given.count > 0 ? given[0] : .null, 0, MAX_TURNS, place)
      let highest = try BattleChecks.integer(given.count > 1 ? given[1] : .null, lowest, MAX_TURNS, place)

      guard (lowest == 0) == (highest == 0) else
      {
         throw ManifestError("\(place): [0, 0] (no length) or both at least 1")
      }

      return ValueRange(lowest, highest)
   }

   private static func escalation_cap(_ entry: JsonObject, _ where_: String) throws -> Int
   {
      guard entry.child("escalating") != nil else
      {
         return entry["escalating"].is_truthy ? DEFAULT_ESCALATION_CAP : 0
      }

      let given = try BattleChecks.keys(entry["escalating"], ["cap"], "\(where_).escalating")
      return try BattleChecks.integer(given.get("cap", missing: .int(DEFAULT_ESCALATION_CAP)), 1, BattleChecks.U8_MAX,
                                      "\(where_).escalating.cap")
   }

   private static func status(_ value: Json, _ types: BattleNames, _ where_: String, _ texts: BattleTexts,
                              _ move_flags: [String]) throws -> Status
   {
      let entry = try BattleChecks.keys(value, STATUS_KEYS, where_)
      let given = try given_texts(entry, STATUS_TEXTS, needed: ["inflicted", "cured", "already"], where_)
      let never = BattleValues.Ratio(0, 0)

      let odds = try ["skip", "cure"].map { key in
         entry[key].is_truthy ? try BattleChecks.odds(entry[key], "\(where_).\(key)", limit: BattleChecks.U8_MAX)
                              : never
      }

      let turns = try turns(entry, where_)

      guard turns.hi == 0 || !(entry["skip"].is_truthy || entry["cure"].is_truthy) else
      {
         throw ManifestError("\(where_): a status with turns skips every turn until it ends; it takes no skip or " +
                             "cure odds")
      }

      guard entry["thawed_by_move"].is_null || entry.text("thawed_by_move").map(move_flags.contains) == true else
      {
         throw ManifestError("\(where_).thawed_by_move: name the move flag that cures it (move_flags: " +
                             "\(move_flags.isEmpty ? "none" : BattleChecks.listed(move_flags)))")
      }

      let cap = try escalation_cap(entry, where_)
      let immune = try name_list(entry.get("immune_types", missing: []), "\(where_).immune_types")
      try TypeChart.types_mask(.strings(immune), types, "\(where_).immune_types")
      let residual = try BattleChecks.q8(entry.get("residual", missing: 0), "\(where_).residual", 0,
                                         BattleChecks.U8_MAX)

      if !entry["thawed_by_hit"].is_null
      {
         _ = try types.number(entry["thawed_by_hit"], "\(where_).thawed_by_hit")
      }

      let codes = try self.texts(given, STATUS_TEXTS, STATUS_TEXT_ARGS, where_, texts)

      guard residual == 0 || given.has("residual") else
      {
         throw ManifestError("\(where_).texts: residual damage needs a residual text")
      }

      guard (odds[0] == never && turns.hi == 0) || given.has("skip") else
      {
         throw ManifestError("\(where_).texts: lost turns need a skip text")
      }

      let name = try texts.text(entry["name"], "\(where_).name")
      let color = try byte(entry, "color", where_)
      let template = Status.Template(immune: immune, turns: turns, skip: odds[0], cure: odds[1],
                                     thaw_flag: entry.text("thawed_by_move"), thaw_type: entry.text("thawed_by_hit"),
                                     residual: residual, escalation_cap: residual == 0 ? 0 : cap,
                                     cured_on_switch: entry["cured_on_switch"].is_truthy)
      return Status(source_name: entry.text("name")!, name: name, texts: codes, color: color,
                    tags: try tags(entry, where_), template: template)
   }

   // -- weathers -----------------------------------------------------------------------------------------------------

   /// Reads the weathers.
   static func weathers(_ entries: [Json], _ types: BattleNames, _ where_: String,
                        _ texts: BattleTexts) throws -> [Weather]
   {
      return try entries.enumerated().map { index, value in
         let place = "\(where_): weathers[\(index)]"
         let entry = try BattleChecks.keys(value, WEATHER_KEYS, place)
         let given = try given_texts(entry, WEATHER_TEXTS, needed: ["started", "continues", "ended"], place)
         let residual = try BattleChecks.q8(entry.get("residual", missing: 0), "\(place).residual", 0,
                                            BattleChecks.U8_MAX)

         guard residual == 0 || given.has("hurts") else
         {
            throw ManifestError("\(place).texts: residual damage needs a hurts text")
         }

         let immune = try name_list(entry.get("immune_types", missing: []), "\(place).immune_types")
         try TypeChart.types_mask(.strings(immune), types, "\(place).immune_types")
         let name = try texts.text(entry["name"], "\(place).name")
         let codes = try self.texts(given, WEATHER_TEXTS, WEATHER_TEXT_ARGS, place, texts)
         let turns = try byte(entry, "turns", place)
         return Weather(source_name: entry.text("name")!, name: name, texts: codes, turns: turns,
                        tags: try tags(entry, place), template: Weather.Template(residual: residual, immune: immune))
      }
   }

   // -- volatile conditions ------------------------------------------------------------------------------------------

   private static func own_texts(_ entry: JsonObject, _ where_: String, _ texts: BattleTexts,
                                 _ messages: [String?]) throws -> OrderedMap<String, Text>
   {
      guard let given = entry.get("texts", missing: .object(JsonObject())).object else
      {
         throw ManifestError("\(where_).texts must map names to texts or {\"message\": name}")
      }

      return OrderedMap(try given.entries.map { slot, value in
         guard let named = value.object else
         {
            return (slot, .text(try texts.term_text(value, "\(where_).texts.\(slot)", CONDITION_TEXT_ARGS)))
         }

         guard named.keys == ["message"], let message = named.text("message"), messages.contains(message) else
         {
            throw ManifestError("\(where_).texts.\(slot): {\"message\": NAME} names an engine message the manifest " +
                                "gives (messages: \(BattleChecks.listed(messages.compactMap { $0 })))")
         }

         return (slot, .message(message))
      })
   }

   /// Slots given out so far to volatile conditions.
   private struct Slots
   {
      var counters = 0
      var words = 0
      var sources = 0

      static func take(_ next: inout Int) -> Int
      {
         next += 1
         return next - 1
      }
   }

   /// Reads the volatile conditions.
   static func volatiles(_ value: Json, _ where_: String, _ texts: BattleTexts, move_flags: [String],
                         _ messages: [String?]) throws -> [Volatile]
   {
      guard let entries = value.array, entries.count <= MAX_VOLATILES else
      {
         throw ManifestError("\(where_): volatiles must be a list of at most \(MAX_VOLATILES) records")
      }

      var slots = Slots()
      var found: [Volatile] = []

      for (index, value) in entries.items.enumerated()
      {
         let place = "\(where_): volatiles[\(index)]"
         let entry = try BattleChecks.keys(value, VOLATILE_KEYS, place)

         guard let name = entry.text("name"), !found.contains(where: { $0.source_name == name }) else
         {
            throw ManifestError("\(place): needs a name of its own")
         }

         found.append(try volatile(entry, name, place, texts, move_flags, messages, &slots))
      }

      return found
   }

   private static func rolled_duration(_ value: Json, _ where_: String) throws -> ValueRange?
   {
      guard let given = value.array else
      {
         guard let word = value.text, DURATIONS.contains(word) else
         {
            throw ManifestError("\(where_).duration: [min, max], \"turn\" or \"until_switch\"")
         }

         return nil
      }

      let place = "\(where_).duration"
      let lowest = try BattleChecks.integer(given.count > 0 ? given[0] : .null, 0, BattleChecks.U8_MAX, place)
      let highest = try BattleChecks.integer(given.count > 1 ? given[1] : .null, lowest, BattleChecks.U8_MAX, place)

      guard given.count == BattleChecks.PAIR else
      {
         throw ManifestError("\(place): [min, max]")
      }

      return ValueRange(lowest, highest)
   }

   private static func chain(_ entry: JsonObject, _ duration: Json, is_rolled: Bool, _ where_: String,
                             _ move_flags: [String]) throws -> Volatile.Chain?
   {
      guard !entry["chain"].is_null else
      {
         return nil
      }

      let given = try BattleChecks.keys(entry["chain"], CHAIN_KEYS, "\(where_).chain")
      let den = try BattleChecks.integer(given["den"], MIN_CHAIN_DEN, BattleChecks.U8_MAX, "\(where_).chain.den")
      let cap = try BattleChecks.integer(given["cap"], 1, MAX_CHAIN_CAP, "\(where_).chain.cap")

      // At most 255 to the eighth, which could pass 63 bits: stop at the first step that is too large.
      guard (0..<cap).reduce(1, { found, _ in found > MAX_CHAIN_ODDS ? found : found * den }) <= MAX_CHAIN_ODDS else
      {
         throw ManifestError("\(where_).chain: den^cap must stay below 2^31")
      }

      guard given["kept_by"].is_null || given.text("kept_by").map(move_flags.contains) == true else
      {
         throw ManifestError("\(where_).chain.kept_by: a move flag (move_flags: " +
                             "\(move_flags.isEmpty ? "none" : BattleChecks.listed(move_flags)))")
      }

      guard !is_rolled else
      {
         throw ManifestError("\(where_): a chain and a [min, max] duration would share its counter")
      }

      guard duration.text == DURATIONS[1] else
      {
         throw ManifestError("\(where_): a chain's volatile stays on (duration until_switch): its handlers count and " +
                             "reset the chain while it is on")
      }

      return Volatile.Chain(den: den, cap: cap, kept_by: given.text("kept_by"))
   }

   private static func volatile(_ entry: JsonObject, _ name: String, _ where_: String, _ texts: BattleTexts,
                                _ move_flags: [String], _ messages: [String?],
                                _ slots: inout Slots) throws -> Volatile
   {
      let duration = entry.get("duration", missing: .string(DURATIONS[1]))
      let rolled = try rolled_duration(duration, where_)
      var flags = duration.text == DURATIONS[0] ? VOLATILE_TURN : 0

      guard let counts = entry.get("counts", missing: .string(COUNTS[0])).text, COUNTS.contains(counts),
            !entry.has("counts") || rolled != nil else
      {
         throw ManifestError("\(where_).counts: \(COUNTS.joined(separator: " or ")), for a [min, max] duration")
      }

      let chain = try chain(entry, duration, is_rolled: rolled != nil, where_, move_flags)
      let has_counter = entry["counter"].is_truthy || rolled != nil || chain != nil
      let counter = has_counter ? Slots.take(&slots.counters) : NO_SLOT
      let word = entry["word"].is_truthy ? Slots.take(&slots.words) : NO_SLOT

      guard slots.counters <= MAX_COUNTERS, slots.words <= MAX_WORDS else
      {
         throw ManifestError("\(where_): at most \(MAX_COUNTERS) volatile counters and \(MAX_WORDS) words in all")
      }

      var source = NO_SLOT

      if !entry["bound_to"].is_null
      {
         guard let bound = entry.text("bound_to"), BOUND_TO.contains(bound) else
         {
            throw ManifestError("\(where_).bound_to: \(BOUND_TO.map(JsonText.repr).joined(separator: " or "))")
         }

         source = Slots.take(&slots.sources)
         flags |= VOLATILE_BOUND

         guard slots.sources <= MAX_BOUND else
         {
            throw ManifestError("\(where_): at most \(MAX_BOUND) bound volatiles (bound_to) in all")
         }
      }

      for event in try name_list(entry.get("clears_on", missing: .strings(CLEARS_ON)), "\(where_).clears_on")
      {
         guard let flag = CLEAR_FLAGS[event] else
         {
            throw ManifestError("\(where_).clears_on: \(BattleChecks.listed(CLEARS_ON))")
         }

         flags |= flag
      }

      flags |= (entry["passes"].is_truthy ? VOLATILE_PASSES : 0) | (entry["hud"].is_truthy ? VOLATILE_HUD : 0)

      let lost = entry["skip"]
      let skip: BattleValues.Ratio? = !lost.is_truthy ? nil :
         (lost.flag == true ? BattleValues.Ratio(1, 1)
                            : try BattleChecks.odds(lost, "\(where_).skip", limit: BattleChecks.U8_MAX))
      let own = try own_texts(entry, where_, texts, messages)

      guard skip == nil || own.contains("skip") else
      {
         throw ManifestError("\(where_).texts: a lost turn needs a skip text")
      }

      return Volatile(name: try texts.text(.string(name), "\(where_).name"), source_name: name, counter: counter,
                      word: word, source: source, flags: flags, texts: own, tags: try tags(entry, where_),
                      template: Volatile.Template(rolled: rolled, counts: counts, skip: skip, chain: chain))
   }

   // -- side and field conditions ------------------------------------------------------------------------------------

   /// Reads the side conditions (`is_side`) or the conditions of the whole field.
   static func conditions(_ value: Json, is_side: Bool, _ where_: String, _ texts: BattleTexts,
                          _ messages: [String?]) throws -> [Condition]
   {
      let section = is_side ? "side_conditions" : "field_conditions"
      let most = is_side ? MAX_SIDE_CONDS : MAX_FIELD_CONDS

      guard let entries = value.array, entries.count <= most else
      {
         throw ManifestError("\(where_): \(section) must be a list of at most \(most) records")
      }

      let found = try entries.items.enumerated().map { index, value in
         let place = "\(where_): \(section)[\(index)]"
         let entry = try BattleChecks.keys(value, is_side ? SIDE_KEYS : FIELD_KEYS, place)
         let name = try texts.text(entry["name"], "\(place).name")
         let turns = try byte(entry, "turns", place)
         let layers = is_side ? try byte(entry, "layers", place, lowest: 1) : nil
         let own = try own_texts(entry, place, texts, messages)
         return Condition(name: name, source_name: entry.text("name")!, turns: turns, layers: layers, texts: own,
                          tags: try tags(entry, place))
      }

      guard Set(found.map(\.source_name)).count == found.count else
      {
         throw ManifestError("\(where_): \(section): two records share a name")
      }

      return found
   }
}
