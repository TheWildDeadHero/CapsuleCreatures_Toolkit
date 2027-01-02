/// The boxes that store creatures outside the party (Structure > Storage). Changes run inside `BattleProject.edit`.
public enum StorageEdits
{
   private static let SECTION_KEY = BattleStorage.STORAGE_KEY
   static let COUNT_KEY = "box_count"
   static let SIZE_KEY = "box_size"
   private static let NAMES_KEY = "names"
   private static let FIELDS = [COUNT_KEY, SIZE_KEY]

   /// The boxes a new section has, and their slots.
   public static let NEW_COUNT = 8
   public static let NEW_SIZE = 30

   /// What stands for a box's number in a pattern of names, and the engine's own pattern.
   public static let NUMBER_PLACEHOLDER = BattleStorage.NUMBER_PLACEHOLDER
   public static let DEFAULT_NAMES = BattleStorage.DEFAULT_NAMES

   public static let MAX_NAME_CHARS = BattleStorage.MAX_NAME_CHARS

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The smallest storage limits of some platforms.
   private static func limits(_ targets: [String]?) throws -> (boxes: Int, slots: Int, bytes: Int)
   {
      let platforms = try StatEdits.chosen(targets).map(RecordEdits.limits)
      return (platforms.map(\.max_boxes).min() ?? 0, platforms.map(\.max_box_slots).min() ?? 0,
              platforms.map(\.max_storage_bytes).min() ?? 0)
   }

   /// Whether the structure states boxes; else nothing goes beyond a full party.
   public static func is_stated(_ project: BattleProject) -> Bool { project.section(SECTION_KEY) != nil }

   /// The section with the engine's values for what it leaves out.
   public static func section(_ project: BattleProject) -> JsonObject
   {
      let given = project.section(SECTION_KEY) ?? JsonObject()
      return JsonObject([(COUNT_KEY, given.get(COUNT_KEY, missing: 0)), (SIZE_KEY, given.get(SIZE_KEY, missing: 0)),
                         (NAMES_KEY, given.get(NAMES_KEY, missing: .string(DEFAULT_NAMES)).copy())])
   }

   static func count(_ project: BattleProject) -> Int { section(project).integer(COUNT_KEY) ?? 0 }
   static func size(_ project: BattleProject) -> Int { section(project).integer(SIZE_KEY) ?? 0 }

   private static func name(_ pattern: String, _ number: Int) -> String
   {
      return pattern.replacing(NUMBER_PLACEHOLDER, with: "\(number)")
   }

   /// Every box's name.
   public static func box_names(_ project: BattleProject) -> [String]
   {
      let names = section(project)[NAMES_KEY]

      return names.text.map { pattern in (0..<max(0, count(project))).map { name(pattern, $0 + 1) } } ??
             (names.array?.items ?? []).map(\.words)
   }

   /// A box as the page shows it.
   public struct Row
   {
      public let index: Int
      public let name: String

      /// Its first slot of all, and how many it has.
      public let first: Int
      public let size: Int
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      let size = size(project)
      return box_names(project).enumerated().map { Row(index: $0, name: $1, first: $0 * size, size: size) }
   }

   /// The slots of all boxes.
   public static func slot_count(_ project: BattleProject) -> Int { count(project) * size(project) }

   /// The boxes, slots and record bytes beside what the engine holds, in words.
   public static func budget(_ project: BattleProject, targets: [String]? = nil) throws -> (text: String, is_over: Bool)
   {
      let chosen = StatEdits.chosen(targets)
      let most = try limits(chosen)
      let record = (try? project.compiled(for: chosen[0]))?.layout.bytes ?? 0
      let (count, slots) = (count(project), slot_count(project))
      let text = "\(count)/\(most.boxes) boxes, \(slots)/\(most.slots) slots, \(slots * record)/\(most.bytes) B of " +
                 "records (\(BattleChecks.listed(chosen)))"
      return (text, count > most.boxes || slots > most.slots || slots * record > most.bytes)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func enabled(_ project: BattleProject) throws -> JsonObject
   {
      guard let section = project.section(SECTION_KEY) else
      {
         throw DocumentError("the structure states no storage boxes: enable them first")
      }

      return section
   }

   private static func whole(_ value: Json, _ field: String) throws -> Json
   {
      guard let number = value.integer else
      {
         throw DocumentError("\(field): a whole number (got \(JsonText.repr(value)))")
      }

      guard number >= 1 else
      {
         throw DocumentError("\(field): 1 or more (got \(number))")
      }

      return value
   }

   /// Gives the game boxes with the engine's names.
   public static func enable(_ project: BattleProject, count: Int = NEW_COUNT, size: Int = NEW_SIZE) throws
   {
      guard !is_stated(project) else
      {
         throw DocumentError("the structure states storage boxes already")
      }

      let entry = JsonObject([(COUNT_KEY, try whole(.int(count), COUNT_KEY)),
                              (SIZE_KEY, try whole(.int(size), SIZE_KEY))])
      try project.guarded { project.data_of(SECTION_KEY)[SECTION_KEY] = .object(entry) }
   }

   public static func disable(_ project: BattleProject) throws
   {
      _ = try enabled(project)
      try project.guarded { project.data_of(SECTION_KEY).remove(SECTION_KEY) }
   }

   /// Sets the number of boxes or their slots. A list of names follows the number: names past it go, new boxes get the
   /// engine's.
   public static func set(_ project: BattleProject, _ field: String, _ given: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("a storage field is one of \(BattleChecks.listed(FIELDS)) (got \(JsonText.repr(field)))")
      }

      let value = try whole(given, field)
      let section = try enabled(project)

      try project.guarded {
         section[field] = value

         if field == COUNT_KEY, let names = section.array(NAMES_KEY), let count = value.integer
         {
            let added = (names.count..<max(names.count, count)).map { Json.string(name(DEFAULT_NAMES, $0 + 1)) }
            section[NAMES_KEY] = .array(JsonArray(Array((names.items + added).prefix(count))))
         }
      }
   }

   /// Names all boxes after a pattern with a number.
   public static func set_names(_ project: BattleProject, pattern: String) throws
   {
      let section = try enabled(project)
      try project.guarded { section.set(NAMES_KEY, pattern == DEFAULT_NAMES ? .none : .some(.string(pattern))) }
   }

   /// Names every box on its own.
   public static func set_names(_ project: BattleProject, _ names: [String]) throws
   {
      let section = try enabled(project)
      try project.guarded { section[NAMES_KEY] = .strings(names) }
   }

   /// Names one box; a pattern becomes a list of names first.
   public static func rename(_ project: BattleProject, box index: Int, to name: String) throws
   {
      var names = box_names(project)

      guard names.indices.contains(index) else
      {
         throw DocumentError("no box \(index) (\(names.count) boxes)")
      }

      names[index] = name.trimmed
      try set_names(project, names)
   }
}
