/// The moves a combination's result gets.
public struct CombineMoves
{
   public static let CHOOSERS = ["ordered", "random", "player"]
   public static let MOVE_SOURCES = ["known", "combine_moves", "shared_level_up", "teachable_known"]
   public static let MAX_SOURCES = 4
   public static let MAX_CANDIDATES = 16
   public static let MAX_COMBINE_MOVES = 32

   /// Stands for every input.
   public static let ANY_INPUT = BattleChecks.NONE8
   private static let KEYS: Set = ["sources", "limit", "chooser", "fill", "push"]
   private static let SOURCE_KEYS: Set = ["kind", "limit", "on", "all", "from"]

   /// Where moves come from.
   public struct Source
   {
      public let kind: String
      public let limit: Int
      public let on: Bool
      public let all: Bool
      public let from: String?
      public let from_slot: Int
   }

   public let sources: [Source]
   public let limit: Int
   public let chooser: String
   public let fill: Bool
   public let push: Bool

   init(_ value: Json, _ record: CombineRecord, move_slots: Int, _ where_: String) throws
   {
      let given = try BattleChecks.keys(value.is_null ? .object(JsonObject()) : value, CombineMoves.KEYS, where_)

      guard let entries = given.get("sources", missing: []).array, entries.count <= CombineMoves.MAX_SOURCES else
      {
         throw ManifestError("\(where_).sources: a list of at most \(CombineMoves.MAX_SOURCES) sources")
      }

      var found: [Source] = []

      for (index, value) in entries.items.enumerated()
      {
         found.append(try CombineMoves.source(value, found.map(\.kind), record.places, "\(where_).sources[\(index)]"))
      }

      sources = found
      limit = try BattleChecks.integer(given.get("limit", missing: .int(move_slots)), 1, move_slots, "\(where_).limit")

      guard let chooser = given.get("chooser", missing: .string(CombineMoves.CHOOSERS[0])).text,
            CombineMoves.CHOOSERS.contains(chooser) else
      {
         throw ManifestError("\(where_).chooser: one of \(BattleChecks.listed(CombineMoves.CHOOSERS))")
      }

      guard let fill = given.get("fill", missing: true).flag, let push = given.get("push", missing: false).flag else
      {
         throw ManifestError("\(where_): fill / push are true or false")
      }

      (self.chooser, self.fill, self.push) = (chooser, fill, push)
   }

   private static func source(_ value: Json, _ before: [String], _ places: OrderedMap<String, Int>,
                              _ where_: String) throws -> Source
   {
      let entry = try BattleChecks.keys(value, SOURCE_KEYS, where_)

      guard let kind = entry.text("kind"), MOVE_SOURCES.contains(kind), !before.contains(kind) else
      {
         throw ManifestError("\(where_).kind: one of \(BattleChecks.listed(MOVE_SOURCES)) (each once)")
      }

      let limit = try BattleChecks.integer(entry.get("limit", missing: 0), 0, MAX_CANDIDATES, "\(where_).limit")

      guard let on = entry.get("on", missing: true).flag, let all = entry.get("all", missing: false).flag else
      {
         throw ManifestError("\(where_): on / all are true or false")
      }

      guard !all || kind == "combine_moves" else
      {
         throw ManifestError("\(where_).all: only combine_moves takes the whole list")
      }

      let from = entry.text("from")

      guard entry["from"].is_null || from.map(places.contains) ?? false else
      {
         let known = places.is_empty ? "none" : BattleChecks.listed(places.keys)
         throw ManifestError("\(where_).from: a slot role of the method (\(known))")
      }

      guard from == nil || !all else
      {
         throw ManifestError("\(where_): all takes the whole list; from reads one input's moves (not both)")
      }

      return Source(kind: kind, limit: limit, on: on, all: all, from: from,
                    from_slot: from.flatMap { places[$0] } ?? ANY_INPUT)
   }

   /// The moves each species may get by a combination, in the compiled species' order.
   static func combine_moves(_ entries: [Json], _ content: CombineScope.Content, _ where_: String) throws -> [[Int]]
   {
      return try content.species.map { species in
         let index = entries.lastIndex { $0.object?.text("name") == species.name }!
         let place = "\(where_): species[\(index)] (\(species.name)).combine_moves"

         guard let given = entries[index].object!.get("combine_moves", missing: []).array,
               given.count <= MAX_COMBINE_MOVES, Set(given.items.map(\.words)).count == given.count else
         {
            throw ManifestError("\(place): a list of move names (each once), at most \(MAX_COMBINE_MOVES)")
         }

         return try given.items.map { value in
            guard let move = value.text.flatMap(content.moves.firstIndex) else
            {
               throw ManifestError("\(place): \(JsonText.repr(value)) is not a move")
            }

            return move
         }
      }
   }
}
