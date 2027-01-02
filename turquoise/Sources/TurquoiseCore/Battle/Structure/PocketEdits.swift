/// The pockets of the bag (Structure > Pockets). Changes run inside `BattleProject.edit`.
public enum PocketEdits
{
   static let POCKETS_KEY = "pockets"
   private static let NAME_KEY = "name"
   private static let LABEL_KEY = "label"
   private static let CAPACITY_KEY = "capacity"
   private static let QUANTITY_KEY = "quantity_max"
   private static let SORT_KEY = "sort"
   private static let ITEM_POCKET_KEY = "pocket"
   private static let FIELDS = [LABEL_KEY, CAPACITY_KEY, QUANTITY_KEY, SORT_KEY]

   /// The slots of a new pocket.
   public static let NEW_CAPACITY = 20

   public static let SORT_RULES = BattleInventory.SORT_RULES
   public static let MAX_QUANTITY = BattleInventory.MAX_QUANTITY

   // -- limits -------------------------------------------------------------------------------------------------------

   /// The most pockets and bag slots every platform takes.
   private static func limits(_ targets: [String]?) throws -> BattlePlatform
   {
      let platforms = try StatEdits.chosen(targets).map(RecordEdits.limits)
      var limits = BattlePlatform()
      limits.max_pockets = platforms.map(\.max_pockets).min() ?? 0
      limits.max_bag_slots = platforms.map(\.max_bag_slots).min() ?? 0
      return limits
   }

   public static func max_pockets(_ targets: [String]? = nil) throws -> Int { try limits(targets).max_pockets }
   public static func max_slots(_ targets: [String]? = nil) throws -> Int { try limits(targets).max_bag_slots }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Whether the structure states pockets; else the game has no bag.
   public static func is_stated(_ project: BattleProject) -> Bool { project.data_of(POCKETS_KEY).has(POCKETS_KEY) }

   public static func names(_ project: BattleProject) -> [String] { project.names_of(POCKETS_KEY) }

   private static func pocket(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let pocket = project.rows(POCKETS_KEY).first(where: { $0.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no pocket \(JsonText.repr(name)) (pockets: \(BattleEditing.listed(names(project))))")
      }

      return pocket
   }

   private static func items(_ project: BattleProject, in pocket: String) -> [JsonObject]
   {
      return project.rows("items").filter { $0.text(ITEM_POCKET_KEY) == pocket }
   }

   /// The items that go into a pocket.
   public static func users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      _ = try pocket(project, name)
      return items(project, in: name).map { $0[NAME_KEY].words }
   }

   /// A pocket as the page shows it.
   public struct Row
   {
      public let index: Int
      public let name: String
      public let label: String
      public let capacity: Int

      /// The most of one item a slot holds.
      public let quantity_max: Int
      public let sort: String

      /// Its first slot in the bag, and how many items go into it.
      public let first: Int
      public let items: Int
   }

   /// The pockets with their parts of the bag.
   public static func rows(_ project: BattleProject) -> [Row]
   {
      var first = 0

      return project.rows(POCKETS_KEY).filter { $0.text(NAME_KEY) != nil }.enumerated().map { index, pocket in
         let name = pocket.text(NAME_KEY)!
         let capacity = pocket.integer(CAPACITY_KEY) ?? 0
         defer { first += capacity }
         return Row(index: index, name: name, label: pocket.get(LABEL_KEY, missing: .string(name)).words,
                    capacity: capacity,
                    quantity_max: pocket.has(QUANTITY_KEY) ? pocket.integer(QUANTITY_KEY) ?? 0
                                                           : BattleInventory.DEFAULT_QUANTITY_MAX,
                    sort: pocket.get(SORT_KEY, missing: .string(SORT_RULES[0])).words, first: first,
                    items: items(project, in: name).count)
      }
   }

   public static func slot_count(_ project: BattleProject) -> Int { rows(project).reduce(0) { $0 + $1.capacity } }

   private static func compiled(_ project: BattleProject, _ targets: [String]?) throws -> [BattleInventory.Pocket]
   {
      return try BattleInventory.pockets(Manifests.strip(project.data_of(POCKETS_KEY)[POCKETS_KEY]),
                                         try limits(targets),
                                         BattleProject.STRUCTURE_PLACE, BattleTexts(page: project.page))
   }

   /// What is wrong with the pockets, or nil.
   public static func problem(_ project: BattleProject, targets: [String]? = nil) -> String?
   {
      do
      {
         _ = try compiled(project, targets)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// The pockets and slots beside what the engine holds, in words.
   public static func budget(_ project: BattleProject, targets: [String]? = nil) throws -> (text: String, is_over: Bool)
   {
      let chosen = StatEdits.chosen(targets)
      let (count, slots, most) = (names(project).count, slot_count(project), try limits(chosen))
      return ("\(count)/\(most.max_pockets) pockets, \(slots)/\(most.max_bag_slots) bag slots " +
              "(\(BattleChecks.listed(chosen)))", count > most.max_pockets || slots > most.max_bag_slots)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func keeping<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      let targets = try project.targets()
      return try project.guarded(by: { try compiled(project, targets) }, change)
   }

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a pocket's name is a lower-case identifier (got \(JsonText.repr(given)))")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a pocket \(JsonText.repr(name))")
      }

      return name
   }

   /// Adds a pocket and answers its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ given: String, label: String? = nil,
                          capacity: Int = NEW_CAPACITY, at index: Int? = nil) throws -> Int
   {
      let name = try check_name(project, given)
      let (most, count) = (try max_pockets(project.targets()), names(project).count)

      guard count < most else
      {
         throw DocumentError("at most \(most) pockets (the engine's limit on every target)")
      }

      let entry = JsonObject([(NAME_KEY, .string(name))])
      entry.set(LABEL_KEY, label == name ? .none : label.map(Json.string))
      entry[CAPACITY_KEY] = .int(capacity)
      let place = BattleEditing.place(index, in: count)

      try keeping(project) {
         project.data_of(POCKETS_KEY).array_or_new(POCKETS_KEY).items.insert(.object(entry), at: place)
      }

      return place
   }

   /// Removes a pocket no item goes into.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let pocket = try pocket(project, name)
      let users = try users(project, name)

      guard users.isEmpty else
      {
         throw DocumentError("pocket \(JsonText.repr(name)) holds \(BattleChecks.listed(users)): move them to " +
                             "another pocket first")
      }

      try keeping(project) {
         project.data_of(POCKETS_KEY).array(POCKETS_KEY)?.items.removeAll { $0.object === pocket }
      }
   }

   /// Renames a pocket; its items follow. Answers how many did.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> Int
   {
      let pocket = try pocket(project, old)
      let new = try check_name(project, given, current: old)

      guard new != old else
      {
         return 0
      }

      return try keeping(project) {
         pocket[NAME_KEY] = .string(new)
         let items = items(project, in: old)
         items.forEach { $0[ITEM_POCKET_KEY] = .string(new) }
         return items.count
      }
   }

   /// Moves a pocket up or down, and its part of the bag with it. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let pocket = try pocket(project, name)

      guard let list = project.data_of(POCKETS_KEY).array(POCKETS_KEY),
            let place = list.items.firstIndex(where: { $0.object === pocket }),
            list.items.indices.contains(place + delta) else
      {
         return false
      }

      return try keeping(project) { BattleEditing.move(list, place, by: delta) }
   }

   /// Sets a pocket's label, slots, the most of one item, or its order; the engine's value is left out.
   public static func set(_ project: BattleProject, _ name: String, _ field: String, _ value: Json) throws
   {
      let pocket = try pocket(project, name)

      guard FIELDS.contains(field) else
      {
         throw DocumentError("a pocket's field is one of \(BattleChecks.listed(FIELDS)) (got \(JsonText.repr(field)))")
      }

      guard ![CAPACITY_KEY, QUANTITY_KEY].contains(field) || value.integer != nil else
      {
         throw DocumentError("\(field): a whole number (got \(JsonText.repr(value)))")
      }

      guard field != SORT_KEY || SORT_RULES.contains(value.text ?? "") else
      {
         throw DocumentError("sort: one of \(BattleChecks.listed(SORT_RULES)) (got \(JsonText.repr(value)))")
      }

      let defaults: [String: Json] = [LABEL_KEY: pocket[NAME_KEY], SORT_KEY: .string(SORT_RULES[0]),
                                      QUANTITY_KEY: .int(BattleInventory.DEFAULT_QUANTITY_MAX)]
      try keeping(project) { pocket.set(field, value == defaults[field] ? .none : .some(value)) }
   }

   /// Puts every item of a pocket into another one, or without one out of the bag. Answers how many there were.
   @discardableResult
   public static func move_items(_ project: BattleProject, from old: String, to new: String?) throws -> Int
   {
      _ = try pocket(project, old)
      _ = try new.map { try pocket(project, $0) }

      return try keeping(project) {
         let items = items(project, in: old)
         items.forEach { $0.set(ITEM_POCKET_KEY, new.map(Json.string)) }
         return items.count
      }
   }
}

extension BattleInventory.Pocket
{
   /// A pocket of which only the name matters.
   init(named name: String)
   {
      self.init(name: name, label: [], label_text: name, capacity: 0, quantity_max: 0, sort: "", sort_id: 0, first: 0,
                stacks: "", close_up: true, store: false, flags: 0)
   }
}
