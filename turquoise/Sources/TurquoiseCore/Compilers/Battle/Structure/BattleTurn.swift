/// A battle's formats and the order of a turn (the engine's tools/battlec/turn.py).
public enum BattleTurn
{
   public static let MAX_PARTIES = 6
   public static let MAX_POSITIONS = 6
   public static let MIN_SIDES = 2
   public static let MAX_SIDES = 4
   public static let MAX_BATTLERS = 24
   public static let ESCAPE_ATTEMPTS_MAX = 255

   /// Which positions a move reaches: every other, or only the neighbours.
   public static let FORMAT_RANGES = ["all", "adjacent"]

   /// What a move does when its target fainted first.
   public static let ON_TARGET_FAINTED = ["redirect", "fail"]

   /// Where hooks may come from, in the engine's order.
   public static let SOURCES = ["status", "volatile", "side", "field", "weather", "passive", "item"]

   /// Parts of the end of a turn, in the engine's order.
   public static let END_PHASES = ["weather", "battlers", "sides", "field", "regen", "delayed"]

   public static let AT_MOST_ONCE_PHASES = ["delayed"]
   public static let ONCE_PHASES = ["weather", "sides", "field"]
   public static let PHASE_EACH = ["battler", "once"]
   public static let EACH_PHASES = ["sides", "field"]
   public static let TIE_RULES = ["random_byte", "position"]
   public static let SEND_ORDERS = ["foes_first", "position"]
   public static let SWITCH_IN_ORDERS = ["speed", "send_out"]
   public static let MAX_END_PHASES = 8
   public static let BRACKET_MIN = -64
   public static let BRACKET_MAX = 63

   /// The move bracket that leaves each move its own priority.
   public static let MOVE_PRIORITY = "priority"

   /// The turn of a game that does not describe one.
   public static func default_turn() -> JsonObject
   {
      return JsonObject([
         ("brackets", ["run": 30, "switch": 20, "item": 25, "move": .string(MOVE_PRIORITY)]),
         ("tie", .string(TIE_RULES[0])),
         ("end_of_turn", [["run": "weather"], ["run": "battlers"], ["run": "sides"], ["run": "field"]]),
         ("effect_order", .strings(SOURCES)),
         ("switching", ["send_out": .string(SEND_ORDERS[0]), "switch_in": .string(SWITCH_IN_ORDERS[0])]),
      ])
   }

   private static let FORMAT_KEYS: Set = ["name", "sides", "range", "layout", "stands", "party_max",
                                          "on_target_fainted"]
   private static let TURN_KEYS: Set = ["brackets", "tie", "end_of_turn", "effect_order", "switching"]
   private static let BRACKET_KEYS: Set = ["run", "switch", "item", "move"]
   private static let PHASE_KEYS: Set = ["run", "sources", "each"]
   private static let SWITCHING_KEYS: Set = ["send_out", "switch_in"]

   /// A format: who stands where, and who reaches whom.
   public struct Format
   {
      public let name: [Int]
      public let positions: Int
      public let sides: Int
      public let side_of: [Int]

      /// A bit per position each position reaches.
      public let reach: [Int]

      public let x: [Int]
      public let y: [Int]
      public let stand_x: [Int]
      public let stand_y: [Int]
      public let party_max: Int
      public let otf: Int
   }

   /// A part of the end of a turn.
   public struct Phase
   {
      public let phase: Int
      public let each: Int
      public let sources: [Int]
   }

   /// Which actions go first.
   public struct Brackets
   {
      public let run: Int
      public let `switch`: Int
      public let item: Int
      public let move: Int

      /// 1 when each move keeps its own priority.
      public let move_priority: Int
   }

   /// The order of a turn.
   public struct Turn
   {
      public let brackets: Brackets
      public let tie: Int
      public let send_order: Int
      public let start_hooks: Int
      public let effect_order: [Int]
      public let end: [Phase]
   }

   // -- formats ------------------------------------------------------------------------------------------------------

   /// Reads the formats.
   static func formats(_ entries: [Json], _ where_: String, _ texts: BattleTexts, party_size: Int) throws -> [Format]
   {
      return try entries.enumerated().map { index, value in
         let shown = value.object.map { $0["name"].words } ?? ""
         return try format(value, "\(where_): formats[\(index)] (\(shown))", texts, party_size)
      }
   }

   private static func sides(_ entry: JsonObject, _ where_: String) throws -> [[Int]]
   {
      guard let given = entry.array("sides"), (MIN_SIDES...MAX_SIDES).contains(given.count) else
      {
         throw ManifestError("\(where_).sides: 2-4 lists of positions")
      }

      var taken: Set<Int> = []

      let sides = try given.items.enumerated().map { index, value in
         guard let positions = value.array, positions.count > 0 else
         {
            throw ManifestError("\(where_).sides[\(index)]: a non-empty list of positions")
         }

         return try positions.items.map { value in
            let position = try BattleChecks.integer(value, 0, MAX_POSITIONS - 1, "\(where_).sides[\(index)]")

            guard taken.insert(position).inserted else
            {
               throw ManifestError("\(where_): position \(position) is on two sides")
            }

            return position
         }
      }

      guard taken.max()! == taken.count - 1 else
      {
         throw ManifestError("\(where_): positions must be 0..\(taken.count - 1)")
      }

      return sides
   }

   /// Whether two positions stand next to each other; facing rows run in opposite directions.
   private static func are_neighbours(_ p: Int, _ q: Int, _ sides: [[Int]]) -> Bool
   {
      let place = { (position: Int) in
         sides.enumerated().compactMap { side, row in row.firstIndex(of: position).map { (side, $0) } }[0]
      }

      let ((side, at), (other_side, other_at)) = (place(p), place(q))
      return side == other_side ? abs(at - other_at) == 1 : abs(sides[side].count - 1 - at - other_at) <= 1
   }

   private static func reach(_ entry: JsonObject, _ sides: [[Int]], _ count: Int, _ where_: String) throws -> [Int]
   {
      guard let range = entry.get("range", missing: .string(FORMAT_RANGES[0])).text,
            FORMAT_RANGES.contains(range) else
      {
         throw ManifestError("\(where_).range: \(FORMAT_RANGES.joined(separator: " or "))")
      }

      let is_adjacent = range == FORMAT_RANGES[1]

      guard !is_adjacent || (sides.count == MIN_SIDES && sides[0].count == sides[1].count) else
      {
         throw ManifestError("\(where_): adjacent range needs two sides of equal size")
      }

      return (0..<MAX_POSITIONS).map { p in
         (0..<count).filter { p < count && $0 != p && (!is_adjacent || are_neighbours(p, $0, sides)) }
                    .reduce(0) { $0 | 1 << $1 }
      }
   }

   /// A list of [x, y] pairs as their first and second numbers, filled up with zeros.
   private static func places(_ pairs: [Json], _ size: Int, _ where_: String) throws -> (x: [Int], y: [Int])
   {
      let read = { (index: Int) in
         try pairs.map { value in
            let pair = value.sequence ?? []
            return try BattleChecks.integer(index < pair.count ? pair[index] : .null, 0, BattleChecks.U8_MAX, where_)
         } + Array(repeating: 0, count: size - pairs.count)
      }

      return (try read(0), try read(1))
   }

   private static func format(_ value: Json, _ where_: String, _ texts: BattleTexts,
                              _ party_size: Int) throws -> Format
   {
      let entry = try BattleChecks.keys(value, FORMAT_KEYS, where_)
      let sides = try sides(entry, where_)
      let count = sides.joined().count
      let reach = try reach(entry, sides, count, where_)

      guard let layout = entry.get("layout", missing: []).array, layout.count == count else
      {
         throw ManifestError("\(where_).layout: one [x, y] per position")
      }

      let places = try places(layout.items, MAX_POSITIONS, "\(where_).layout")

      // Presenters stand where the format says, or at their side's first position.
      let first = JsonArray(sides.map { layout[$0[0]] })

      guard let stands = entry.get("stands", missing: .array(first)).array, stands.count == sides.count,
            stands.arrays.filter({ $0.count == BattleChecks.PAIR }).count == sides.count else
      {
         throw ManifestError("\(where_).stands: one [x, y] per side")
      }

      let stand = try self.places(stands.items, MAX_SIDES, "\(where_).stands")

      guard let fainted = entry.get("on_target_fainted", missing: .string(ON_TARGET_FAINTED[0])).text,
            let otf = ON_TARGET_FAINTED.firstIndex(of: fainted) else
      {
         throw ManifestError("\(where_).on_target_fainted: \(ON_TARGET_FAINTED.joined(separator: " or "))")
      }

      let side_of = (0..<MAX_POSITIONS).map { p in sides.firstIndex { $0.contains(p) } ?? 0 }
      let name = try texts.text(entry["name"], "\(where_).name")
      let party_max = try BattleChecks.integer(entry.get("party_max", missing: .int(party_size)), 1, party_size,
                                               "\(where_).party_max")
      return Format(name: name, positions: count, sides: sides.count, side_of: side_of, reach: reach, x: places.x,
                    y: places.y, stand_x: stand.x, stand_y: stand.y, party_max: party_max, otf: otf)
   }

   // -- the turn -----------------------------------------------------------------------------------------------------

   /// A name's place in a list.
   static func choice(_ value: Json, _ names: [String], _ where_: String) throws -> Int
   {
      guard let index = value.text.flatMap(names.firstIndex) else
      {
         throw ManifestError("\(where_): one of \(BattleChecks.listed(names)), got \(JsonText.repr(value))")
      }

      return index
   }

   private static func sources(_ value: Json, _ where_: String, is_complete: Bool) throws -> [Int]
   {
      guard let names = value.array, names.count > 0 else
      {
         throw ManifestError("\(where_): a non-empty list of \(BattleChecks.listed(SOURCES))")
      }

      let found = try names.items.map { try choice($0, SOURCES, where_) }

      guard Set(found).count == found.count else
      {
         throw ManifestError("\(where_): a source is listed twice")
      }

      let missing = SOURCES.indices.filter { !found.contains($0) }.map { SOURCES[$0] }

      guard !is_complete || missing.isEmpty else
      {
         throw ManifestError("\(where_): must list every source (missing \(BattleChecks.listed(missing))): a source " +
                             "left out would never run its handlers")
      }

      return found
   }

   /// A section over the default's keys.
   private static func section(_ turn: JsonObject, _ key: String, _ allowed: Set<String>, _ defaults: JsonObject,
                               _ where_: String) throws -> JsonObject
   {
      let given = try BattleChecks.keys(turn.get(key, missing: .object(JsonObject())), allowed, "\(where_).\(key)")
      return JsonObject(Array(defaults.child(key)!.entries) + Array(given.entries))
   }

   /// Reads the turn's order; what it leaves out is the default's.
   static func turn(_ value: Json, _ where_: String) throws -> Turn
   {
      let place = "\(where_): turn"
      let given = try BattleChecks.keys(value.is_null ? .object(JsonObject()) : value, TURN_KEYS, place)
      let defaults = default_turn()
      let brackets = try section(given, "brackets", BRACKET_KEYS, defaults, place)

      let bracket = { (key: String, shown: String) in
         try BattleChecks.integer(brackets[key], BRACKET_MIN, BRACKET_MAX, "\(place).brackets.\(shown)")
      }

      let has_priority = brackets.text("move") == MOVE_PRIORITY
      let run = try bracket("run", "run")
      let change = try bracket("switch", "switch")
      let item = try bracket("item", "item")
      let move = has_priority ? 0 : try bracket("move", "move (\(JsonText.repr(MOVE_PRIORITY)) or a bracket)")
      let order = try sources(given.get("effect_order", missing: defaults["effect_order"]), "\(place).effect_order",
                              is_complete: true)
      let end = try phases(given.get("end_of_turn", missing: defaults["end_of_turn"]), order,
                           "\(place).end_of_turn")
      let switching = try section(given, "switching", SWITCHING_KEYS, defaults, place)
      let tie = try choice(given.get("tie", missing: defaults["tie"]), TIE_RULES, "\(place).tie")
      let send_order = try choice(switching["send_out"], SEND_ORDERS, "\(place).switching.send_out")
      let start_hooks = try choice(switching["switch_in"], SWITCH_IN_ORDERS, "\(place).switching.switch_in")
      return Turn(brackets: Brackets(run: run, switch: change, item: item, move: move,
                                     move_priority: has_priority ? 1 : 0),
                  tie: tie, send_order: send_order, start_hooks: start_hooks, effect_order: order, end: end)
   }

   private static func phases(_ value: Json, _ order: [Int], _ where_: String) throws -> [Phase]
   {
      guard let entries = value.array, (1...MAX_END_PHASES).contains(entries.count) else
      {
         throw ManifestError("\(where_): a list of 1-\(MAX_END_PHASES) phases")
      }

      let found = try entries.items.enumerated().map { try phase($1, order, "\(where_)[\($0)]") }
      let count = { (name: String) in found.count { END_PHASES[$0.phase] == name } }

      if let name = ONCE_PHASES.first(where: { count($0) != 1 })
      {
         throw ManifestError("\(where_): the \(name) phase must appear exactly once (the \(name) countdowns run in it)")
      }

      guard count("battlers") > 0 else
      {
         throw ManifestError("\(where_): needs a battlers phase (the residual hooks)")
      }

      if let name = AT_MOST_ONCE_PHASES.first(where: { count($0) > 1 })
      {
         throw ManifestError("\(where_): the \(name) phase may appear only once")
      }

      return found
   }

   private static func phase(_ value: Json, _ order: [Int], _ where_: String) throws -> Phase
   {
      let entry = try BattleChecks.keys(value, PHASE_KEYS, where_)
      let index = try choice(entry["run"], END_PHASES, "\(where_).run")
      let is_battlers = END_PHASES[index] == "battlers"

      guard !entry.has("sources") || is_battlers else
      {
         throw ManifestError("\(where_).sources: only a battlers phase lists sources")
      }

      guard !entry.has("each") || EACH_PHASES.contains(END_PHASES[index]) else
      {
         throw ManifestError("\(where_).each: only a sides or field phase says for whom its residual runs")
      }

      let own = entry.has("sources") ? try sources(entry["sources"], "\(where_).sources", is_complete: false) : order
      return Phase(phase: index, each: try choice(entry.get("each", missing: .string(PHASE_EACH[0])), PHASE_EACH,
                                                  "\(where_).each"),
                   sources: is_battlers ? own : [])
   }
}
