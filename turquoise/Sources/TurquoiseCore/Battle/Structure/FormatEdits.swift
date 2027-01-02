/// The battle's formats: how many sides, who stands where and who reaches whom. Changes run inside
/// `BattleProject.edit`.
public enum FormatEdits
{
   private static let FORMATS_KEY = "formats"
   private static let SIDES_KEY = "sides"
   private static let LAYOUT_KEY = "layout"
   private static let STANDS_KEY = "stands"
   static let RANGE_KEY = "range"
   static let PARTY_MAX_KEY = "party_max"
   static let FAINTED_KEY = "on_target_fainted"

   /// The words a property of a format may be.
   public static let CHOICES = [RANGE_KEY: BattleTurn.FORMAT_RANGES, FAINTED_KEY: BattleTurn.ON_TARGET_FAINTED]

   /// The highest screen coordinate.
   public static let SCREEN_MAX = BattleChecks.U8_MAX

   /// A place on the screen.
   public typealias Place = [Int]

   /// A format with its places.
   public struct Row
   {
      public let index: Int
      public let name: String?

      /// The positions of each side.
      public let sides: [[Int]]
      public let positions: Int
      public let range: String?

      /// Where each position is, and where the presenters of each side stand, as [x, y].
      public let layout: [Place]
      public let stands: [Place]

      /// Whether the format states the stands; else they are each side's first position.
      public let own_stands: Bool
      public let party_max: Int?
      public let on_target_fainted: String?
      public let error: String?
   }

   /// What a place that shows on the screen belongs to.
   public enum PlaceKind: String
   {
      case position = "layout"
      case stand = "stands"
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func places(_ value: Json) -> [Place]
   {
      return (value.array?.items ?? []).map { item in
         let pair = item.array?.integers ?? []
         return pair.count == BattleChecks.PAIR && item.array?.count == BattleChecks.PAIR ? pair : [0, 0]
      }
   }

   private static func check(_ project: BattleProject, _ format: JsonObject) throws
   {
      _ = try BattleTurn.formats([.object(format)], "battle", BattleTexts(page: project.page),
                                 party_size: RecordEdits.party_size(project))
   }

   private static func problem(_ project: BattleProject, _ format: JsonObject) -> String?
   {
      do
      {
         try check(project, format)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      return project.rows(FORMATS_KEY).enumerated().map { index, format in
         let sides = format.array(SIDES_KEY)?.arrays.map(\.integers) ?? []
         let layout = places(format[LAYOUT_KEY])
         let first = sides.map { side in
            side.first.flatMap { layout.indices.contains($0) ? layout[$0] : nil } ?? [0, 0]
         }
         let has_stands = format.array(STANDS_KEY) != nil
         let word = { (key: String) in format.has(key) ? format.text(key) : CHOICES[key]?.first }

         return Row(index: index, name: format.text("name"), sides: sides, positions: sides.joined().count,
                    range: word(RANGE_KEY), layout: layout, stands: has_stands ? places(format[STANDS_KEY]) : first,
                    own_stands: has_stands, party_max: format.integer(PARTY_MAX_KEY),
                    on_target_fainted: word(FAINTED_KEY), error: problem(project, format))
      }
   }

   private static func format(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      return try BattleEntries.entry(project, FORMATS_KEY, name)
   }

   private static func change(_ project: BattleProject, _ name: String, _ change: (JsonObject) -> Void) throws
   {
      let format = try format(project, name)
      try project.keeping({ try check(project, format) }) { change(format) }
   }

   // -- the list -----------------------------------------------------------------------------------------------------

   /// Adds a format, a copy of another or two sides of one position, and gives its name.
   @discardableResult
   public static func add(_ project: BattleProject, _ name: String, copy_of: String? = nil,
                          at index: Int? = nil) throws -> String
   {
      let made = try BattleEntries.add(project, FORMATS_KEY, name, copy_of: copy_of)

      if let index, let list = project.data_of(FORMATS_KEY).array(FORMATS_KEY)
      {
         let format = list.items.removeLast()
         list.items.insert(format, at: BattleEditing.place(index, in: list.count))
      }

      return made
   }

   /// Removes a format nothing names; battles need one.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      guard project.rows(FORMATS_KEY).count > 1 else
      {
         throw DocumentError("battles need a format")
      }

      try BattleEntries.remove(project, FORMATS_KEY, name)
   }

   // -- one format ---------------------------------------------------------------------------------------------------

   /// Gives a format sides of these many positions, numbered side by side. A position keeps its place by its number.
   public static func set_sides(_ project: BattleProject, _ name: String, _ counts: [Int]) throws
   {
      let (fewest, most, positions) = (BattleTurn.MIN_SIDES, BattleTurn.MAX_SIDES, BattleTurn.MAX_POSITIONS)

      guard (fewest...most).contains(counts.count), counts.allSatisfy({ $0 >= 1 }),
            counts.allSatisfy({ $0 <= positions }), counts.reduce(0, +) <= positions else
      {
         throw DocumentError("\(fewest)-\(most) sides of one position or more, at most \(positions) positions in all")
      }

      try change(project, name) { format in
         let known = places(format[LAYOUT_KEY])
         let layout = known.isEmpty ? [[0, 0]] : known
         var next = 0

         let sides = counts.map { count in
            defer { next += count }
            return Array(next..<next + count)
         }
         let placed = (0..<counts.reduce(0, +)).map { layout[min($0, layout.count - 1)] }
         format[SIDES_KEY] = json(sides)
         format[LAYOUT_KEY] = json(placed)

         if format.array(STANDS_KEY) != nil
         {
            let stands = places(format[STANDS_KEY])
            format[STANDS_KEY] = json(sides.enumerated().map { $0 < stands.count ? stands[$0] : placed[$1[0]] })
         }
      }
   }

   private static func json(_ lists: [[Int]]) -> Json
   {
      return .array(JsonArray(lists.map { .array(JsonArray($0.map(Json.int))) }))
   }

   /// Moves a position, or the stand of a side's presenters.
   public static func set_place(_ project: BattleProject, _ name: String, _ kind: PlaceKind, _ index: Int, x: Int,
                                y: Int) throws
   {
      if let wrong = [x, y].first(where: { !(0...SCREEN_MAX).contains($0) })
      {
         throw DocumentError("screen coordinates are 0-\(SCREEN_MAX), got \(wrong)")
      }

      guard let row = rows(project).first(where: { $0.name == name }) else
      {
         throw DocumentError("no format \(JsonText.repr(name))")
      }

      var places = kind == .position ? row.layout : row.stands

      guard places.indices.contains(index) else
      {
         throw DocumentError("no \(kind == .position ? "position" : "side") \(index) (0-\(places.count - 1))")
      }

      places[index] = [x, y]
      try change(project, name) { $0[kind.rawValue] = json(places) }
   }

   /// Drops the stands a format states; says whether it did.
   @discardableResult
   public static func clear_stands(_ project: BattleProject, _ name: String) throws -> Bool
   {
      let format = try format(project, name)
      let had = !format[STANDS_KEY].is_null
      format.remove(STANDS_KEY)
      return had
   }

   /// Sets a format's range, its most creatures of a party or what happens when a target fainted; null gives it back to
   /// the engine.
   public static func set(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws
   {
      guard [RANGE_KEY, PARTY_MAX_KEY, FAINTED_KEY].contains(key) else
      {
         throw DocumentError("format field: \(RANGE_KEY), \(PARTY_MAX_KEY) or \(FAINTED_KEY), got " +
                             "\(JsonText.repr(key))")
      }

      if let choices = CHOICES[key], !value.is_null, value.text.map(choices.contains) != true
      {
         throw DocumentError("\(key): one of \(BattleChecks.listed(choices)), got \(JsonText.repr(value))")
      }

      let size = RecordEdits.party_size(project)

      guard key != PARTY_MAX_KEY || value.is_null || value.integer.map({ $0 >= 1 && $0 <= size }) == true else
      {
         throw DocumentError("\(PARTY_MAX_KEY): 1 to the party size \(size), got \(JsonText.repr(value))")
      }

      try change(project, name) { $0.set(key, value.present) }
   }
}
