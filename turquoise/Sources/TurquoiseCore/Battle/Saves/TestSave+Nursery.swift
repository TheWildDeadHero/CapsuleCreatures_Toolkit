/// The nurseries of a test save. Changes run inside `change`.
///
/// Entries name their nursery only where the structure names its nurseries; a name of nil is the first one.
extension TestSave
{
   private static let HELD_KEY = "nursery"
   private static let HOME_KEY = "nursery"
   private static let RESULT_KEY = "nursery_result"
   private static let RESULTS_KEY = "nursery_results"
   private static let GAINED_KEY = "gained"

   /// The highest level and experience a save holds of a creature in a nursery.
   public static let MAX_STAY_LEVEL = Int(UInt8.max)
   public static let MAX_GAINED = Int(UInt32.max)

   /// A creature a nursery keeps.
   public struct Stay
   {
      public let creature: Creature

      /// The experience it gained there.
      public let gained: Int
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The nursery an entry is in.
   private func home(_ stated: String?) -> String? { stated ?? NurseryEdits.names(project).first }

   var held_entries: [JsonObject] { TestSave.by_slot(data.objects(TestSave.HELD_KEY)) }

   /// The nursery an entry names, or nil.
   static func stated_home(_ entry: JsonObject) -> String? { entry.text(HOME_KEY) }

   static func gained(_ entry: JsonObject) -> Int { entry.integer(GAINED_KEY) ?? 0 }

   /// What waits to be taken, each with the nursery it names.
   var result_entries: [(home: String?, entry: JsonObject)]
   {
      let named = TestSave.members(of: data.child(TestSave.RESULTS_KEY)).compactMap { name, value in
         value.object.map { (Optional(name), $0) }
      }
      return (data.child(TestSave.RESULT_KEY).map { [(nil, $0)] } ?? []) + named
   }

   /// The creatures a nursery keeps, by slot.
   public func held(in nursery: String? = nil) -> [Stay]
   {
      return held_entries.filter { home(TestSave.stated_home($0)) == home(nursery) }.map {
         Stay(creature: Creature($0), gained: TestSave.gained($0))
      }
   }

   /// The creature or egg that waits in a nursery, or nil.
   public func result(in nursery: String? = nil) -> Creature?
   {
      return result_entries.first { home($0.home) == home(nursery) }.map { Creature($0.entry) }
   }

   /// A nursery's slots.
   public func slot_count(of nursery: String? = nil) -> Int { NurseryEdits.row(project, nursery)?.slots ?? 0 }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Leaves a creature in a slot, in place of the one there.
   public func put_held(slot: Int, _ species: String, level: Int = NEW_LEVEL, gained: Int = 0,
                        in nursery: String? = nil) throws
   {
      _ = try NurseryEdits.nursery(project, nursery)
      _ = try TestSave.whole(slot, 0, slot_count(of: nursery) - 1, "nursery slot")
      try check_species(species)
      _ = try TestSave.whole(level, 1, TestSave.MAX_STAY_LEVEL, "level")
      _ = try TestSave.whole(gained, 0, TestSave.MAX_GAINED, "experience gained")
      remove_held(slot, nursery)

      let home = NurseryEdits.is_named(project) ? home(nursery) : nil
      let entry = JsonObject([(TestSave.SLOT_KEY, .int(slot)), (TestSave.SPECIES_KEY, .string(species)),
                              (TestSave.LEVEL_KEY, .int(level))])
      let made = JsonObject((home.map { [(TestSave.HOME_KEY, .string($0))] } ?? []) + entry.entries)
      made.set(TestSave.GAINED_KEY, gained == 0 ? .none : .some(.int(gained)))
      data.array_or_new(TestSave.HELD_KEY).append(.object(made))
   }

   /// Empties a slot, and says whether a creature was in it.
   @discardableResult
   private func remove_held(_ slot: Int, _ nursery: String?) -> Bool
   {
      guard let entries = data.array(TestSave.HELD_KEY), let place = entries.items.firstIndex(where: { value in
         value.object.map { $0.integer(TestSave.SLOT_KEY) == slot && home(TestSave.stated_home($0)) == home(nursery) }
            ?? false
      }) else
      {
         return false
      }

      entries.items.remove(at: place)

      if entries.count == 0
      {
         data.remove(TestSave.HELD_KEY)
      }

      return true
   }

   /// Takes a creature back.
   public func take_held(slot: Int, in nursery: String? = nil) throws
   {
      guard remove_held(slot, nursery) else
      {
         throw DocumentError("nursery slot \(slot) is empty")
      }
   }

   private func drop_result(_ nursery: String?)
   {
      if home(nil) == home(nursery)
      {
         data.remove(TestSave.RESULT_KEY)
      }

      if let named = data.child(TestSave.RESULTS_KEY)
      {
         home(nursery).map { named.remove($0) }

         if named.count == 0
         {
            data.remove(TestSave.RESULTS_KEY)
         }
      }
   }

   /// Sets what waits to be taken: an egg with some steps left, or a creature.
   public func set_result(_ species: String, hatch: Int? = nil, level: Int = 1, in nursery: String? = nil) throws
   {
      _ = try NurseryEdits.nursery(project, nursery)
      try check_species(species)
      _ = try TestSave.whole(level, 1, TestSave.MAX_STAY_LEVEL, "level")

      let entry = JsonObject([(TestSave.SPECIES_KEY, .string(species)), (TestSave.LEVEL_KEY, .int(level))])
      entry.set(TestSave.HATCH_KEY, try hatch.map { .int(try checked_hatch($0)) })
      drop_result(nursery)

      if NurseryEdits.is_named(project), let home = home(nursery)
      {
         data.child_or_new(TestSave.RESULTS_KEY)[home] = .object(entry)
      }
      else
      {
         data[TestSave.RESULT_KEY] = .object(entry)
      }
   }

   /// Removes what waits to be taken.
   public func clear_result(in nursery: String? = nil) { drop_result(nursery) }

   // -- checking -----------------------------------------------------------------------------------------------------

   private func problems(of entry: JsonObject, _ place: String, _ species: Set<String>) -> [String]
   {
      var problems: [String] = []
      let (level, hatch) = (entry[TestSave.LEVEL_KEY], entry[TestSave.HATCH_KEY])

      if entry.text(TestSave.SPECIES_KEY).map(species.contains) != true
      {
         problems.append("\(place): unknown species \(JsonText.repr(entry[TestSave.SPECIES_KEY]))")
      }

      if level.integer.map((1...TestSave.MAX_STAY_LEVEL).contains) != true
      {
         problems.append("\(place): level \(JsonText.repr(level))")
      }

      guard entry.has(TestSave.HATCH_KEY) else
      {
         return problems
      }

      guard EggEdits.is_stated(project) else
      {
         return problems + ["\(place): an egg, but the structure states no eggs"]
      }

      let most = EggEdits.counter_max(project)
      return problems + (hatch.integer.map((0...most).contains) == true ? []
                         : ["\(place): hatch counter \(JsonText.repr(hatch)) (0-\(most))"])
   }

   private static func called(_ stated: String?) -> String { stated.map { "nursery \($0)" } ?? "nursery" }

   private func held_problems(_ species: Set<String>) -> [String]
   {
      let names = NurseryEdits.names(project)
      var (problems, seen): ([String], Set<String>) = ([], [])

      for entry in held_entries
      {
         let (slot, stated) = (entry[TestSave.SLOT_KEY], TestSave.stated_home(entry))
         let (home, called) = (home(stated), TestSave.called(stated))
         let (slots, place) = (slot_count(of: home), "\(home ?? ""):\(slot.integer ?? -1)")

         if let home, !names.contains(home)
         {
            problems.append("\(called): the structure states no nursery \(JsonText.repr(home))")
         }

         if slots == 0 || slot.integer.map((0..<max(slots, 1)).contains) != true
         {
            problems.append("\(called): slot \(JsonText.repr(slot)) (the nursery has \(slots) slots)")
         }
         else if seen.contains(place)
         {
            problems.append("\(called): slot \(slot.words) twice")
         }

         seen.insert(place)
         problems += self.problems(of: entry, "\(called) slot \(slot.words)", species)
         let gained = entry.get(TestSave.GAINED_KEY, missing: 0)

         if gained.integer.map((0...TestSave.MAX_GAINED).contains) != true
         {
            problems.append("\(called) slot \(slot.words): experience gained \(JsonText.repr(gained))")
         }
      }

      return problems
   }

   func nursery_problems() throws -> [String]
   {
      let species = Set(project.names_of("species"))
      let names = NurseryEdits.names(project)
      var problems: [String] = []
      var waiting: Set<String?> = []

      if !(held_entries.isEmpty && result_entries.isEmpty), names.isEmpty
      {
         problems.append("nursery records, but the structure states no nursery")
      }

      problems += held_problems(species)

      for (stated, entry) in result_entries
      {
         let (home, called) = (home(stated), "\(TestSave.called(stated)) result")

         if let home, !names.contains(home)
         {
            problems.append("\(called): the structure states no nursery \(JsonText.repr(home))")
         }
         else if waiting.contains(home)
         {
            problems.append("\(called): twice")
         }

         waiting.insert(home)
         problems += self.problems(of: entry, called, species)
      }

      return problems + boxed_entries.filter { $0.has(TestSave.HATCH_KEY) }.flatMap {
         self.problems(of: $0, "boxes: slot \($0[TestSave.SLOT_KEY].words)", species)
      }
   }
}
