/// The boxes of a test save. Changes run inside `change`.
extension TestSave
{
   private static let BOXES_KEY = "boxes"
   private static let CURRENT_KEY = "current_box"

   static let SLOT_KEY = "slot"
   static let SPECIES_KEY = "species"
   static let LEVEL_KEY = "level"
   static let HATCH_KEY = "hatch"
   private static let LEVEL_ROLE = "level"

   /// The level of a new creature.
   public static let NEW_LEVEL = 5

   /// A creature or an egg of the save.
   public struct Creature
   {
      public let slot: Int
      public let species: String
      public let level: Int

      /// The steps an egg has left; nil for a creature.
      public let hatch: Int?

      init(_ entry: JsonObject)
      {
         slot = entry.integer(TestSave.SLOT_KEY) ?? -1
         species = entry[TestSave.SPECIES_KEY].words
         level = entry.integer(TestSave.LEVEL_KEY) ?? 1
         hatch = entry.integer(TestSave.HATCH_KEY)
      }
   }

   /// The entries of the boxes, by slot.
   var boxed_entries: [JsonObject] { TestSave.by_slot(data.objects(TestSave.BOXES_KEY)) }

   static func by_slot(_ entries: [JsonObject]) -> [JsonObject]
   {
      let places = entries.enumerated().map { (slot: $0.element.integer(SLOT_KEY) ?? -1, index: $0.offset) }
      return places.sorted { $0 < $1 }.map { entries[$0.index] }
   }

   /// The creatures in the boxes, by slot.
   public var boxed: [Creature] { boxed_entries.map(Creature.init) }

   /// The box the game opens first.
   public var current_box: Int { data.integer(TestSave.CURRENT_KEY) ?? 0 }

   private func first_free(_ slots: Range<Int>) -> Int?
   {
      let used = Set(boxed_entries.compactMap { $0.integer(TestSave.SLOT_KEY) })
      return slots.first { !used.contains($0) }
   }

   /// The highest level a record holds.
   public func max_level() -> Int
   {
      return (try? project.compiled())?.layout.role_max_value(TestSave.LEVEL_ROLE) ?? TestSave.NEW_LEVEL
   }

   func check_species(_ species: String) throws
   {
      guard project.names_of("species").contains(species) else
      {
         throw DocumentError("no species \(JsonText.repr(species))")
      }
   }

   /// Puts a creature into a slot, or into the first free one: of the current box, else of any.
   /// - Returns: the slot.
   @discardableResult
   public func put_creature(_ species: String, level: Int = NEW_LEVEL, slot given: Int? = nil) throws -> Int
   {
      let slots = StorageEdits.slot_count(project)

      guard slots != 0 else
      {
         throw DocumentError("the structure states no storage boxes")
      }

      try check_species(species)

      guard level >= 1 else
      {
         throw DocumentError("a level is 1 or more (got \(level))")
      }

      let size = StorageEdits.size(project)
      let box = min(current_box, max(0, StorageEdits.count(project) - 1))

      guard let slot = given ?? first_free(box * size..<(box + 1) * size) ?? first_free(0..<slots) else
      {
         throw DocumentError("every box is full (\(slots) slots)")
      }

      guard (0..<slots).contains(slot) else
      {
         throw DocumentError("storage slot \(slot): the boxes have \(slots) slots")
      }

      guard !boxed_entries.contains(where: { $0.integer(TestSave.SLOT_KEY) == slot }) else
      {
         throw DocumentError("storage slot \(slot) holds a creature already")
      }

      data.array_or_new(TestSave.BOXES_KEY).append(.object(JsonObject([
         (TestSave.SLOT_KEY, .int(slot)), (TestSave.SPECIES_KEY, .string(species)), (TestSave.LEVEL_KEY, .int(level))
      ])))
      return slot
   }

   private func boxed_place(_ slot: Int) throws -> (entries: JsonArray, place: Int, entry: JsonObject)
   {
      guard let entries = data.array(TestSave.BOXES_KEY), let place = entries.items.firstIndex(where: {
         $0.object?.integer(TestSave.SLOT_KEY) == slot
      }), let entry = entries.items[place].object else
      {
         throw DocumentError("storage slot \(slot) is empty")
      }

      return (entries, place, entry)
   }

   /// Takes a creature out of its slot.
   public func remove_creature(slot: Int) throws
   {
      let found = try boxed_place(slot)
      found.entries.items.remove(at: found.place)
   }

   /// Makes a boxed creature an egg with some steps left, or a creature again.
   public func set_boxed_egg(slot: Int, hatch: Int?) throws
   {
      let entry = try boxed_place(slot).entry
      entry.set(TestSave.HATCH_KEY, try hatch.map { .int(try checked_hatch($0)) })
   }

   /// An egg's counter, checked against what the game's records hold.
   func checked_hatch(_ hatch: Int) throws -> Int
   {
      guard EggEdits.is_stated(project) else
      {
         throw DocumentError("the structure states no eggs")
      }

      return try TestSave.whole(hatch, 0, EggEdits.counter_max(project), "hatch counter")
   }

   static func whole(_ value: Int, _ lowest: Int, _ highest: Int, _ what: String) throws -> Int
   {
      guard value >= lowest, value <= highest else
      {
         throw DocumentError("\(what): \(lowest) to \(highest) (got \(value))")
      }

      return value
   }

   /// Sets the box the game opens first.
   public func set_current_box(_ box: Int) throws
   {
      let count = StorageEdits.count(project)

      guard (0..<max(1, count)).contains(box) else
      {
         throw DocumentError("no box \(box) (\(count) boxes)")
      }

      data.set(TestSave.CURRENT_KEY, box == 0 ? .none : .some(.int(box)))
   }

   func box_problems() -> [String]
   {
      let (entries, slots) = (boxed_entries, StorageEdits.slot_count(project))

      guard entries.isEmpty || slots != 0 else
      {
         return ["\(entries.count) boxed creature(s), but the structure states no storage boxes"]
      }

      let species = Set(project.names_of("species"))
      var problems: [String] = []
      var seen: Set<Int> = []

      for entry in entries
      {
         let (slot, level) = (entry[TestSave.SLOT_KEY], entry[TestSave.LEVEL_KEY])

         if slot.integer.map((0..<max(0, slots)).contains) != true
         {
            problems.append("boxes: slot \(JsonText.repr(slot)) (the boxes have \(slots) slots)")
         }
         else if seen.contains(slot.integer!)
         {
            problems.append("boxes: slot \(slot.words) twice")
         }

         seen.insert(slot.integer ?? -1)

         if entry.text(TestSave.SPECIES_KEY).map(species.contains) != true
         {
            let name = JsonText.repr(entry[TestSave.SPECIES_KEY])
            problems.append("boxes: slot \(slot.words): unknown species \(name)")
         }

         if level.integer.map({ $0 >= 1 }) != true
         {
            problems.append("boxes: slot \(slot.words): level \(JsonText.repr(level))")
         }
      }

      let count = StorageEdits.count(project)

      if current_box != 0, !(0..<max(0, count)).contains(current_box)
      {
         problems.append("current box \(current_box) (\(count) boxes)")
      }

      return problems
   }
}
