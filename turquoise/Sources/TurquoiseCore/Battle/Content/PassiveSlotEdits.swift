/// The structure's passive slots: how many passives a species may have, and which of them new creatures may get.
/// Changes run inside `BattleProject.edit`; the species' passives, the parties' members and the bench scenarios
/// follow.
public enum PassiveSlotEdits
{
   private static let SLOTS_KEY = "passive_slots"
   private static let NAME_KEY = "name"
   private static let ROLLED_KEY = "rolled"
   private static let SPECIES_KEY = "passives"
   private static let MEMBER_KEY = "passive"
   private static let SELECTOR_ROLE = "passive_selector"

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func entries(_ project: BattleProject) -> [JsonObject]
   {
      let given = project.data_of(SLOTS_KEY).array(SLOTS_KEY) ?? SpeciesFields.default_passive_slots
      return given.objects.filter { $0.text(NAME_KEY) != nil }
   }

   /// The slots' names in order.
   public static func names(_ project: BattleProject) -> [String]
   {
      return entries(project).compactMap { $0.text(NAME_KEY) }
   }

   /// The most slots every chosen platform's engine holds.
   public static func most(_ targets: [String]? = nil) throws -> Int
   {
      return try StatEdits.chosen(targets).map { try BattlePlatform.limits($0).max_passive_slots }.min() ?? 0
   }

   /// The highest slot number a record can hold; nil without a place for it.
   public static func selector_max(_ project: BattleProject) -> Int?
   {
      return (try? project.compiled_layout()).flatMap { layout in
         layout.role_info(SELECTOR_ROLE) == nil ? nil : layout.role_max_value(SELECTOR_ROLE)
      }
   }

   private static func index(_ project: BattleProject, _ name: String) throws -> Int
   {
      let names = names(project)

      guard let index = names.firstIndex(of: name) else
      {
         throw DocumentError("no passive slot \(JsonText.repr(name)) (slots: \(BattleChecks.listed(names)))")
      }

      return index
   }

   /// The slot a party's member has: its name, its number, or the first without either.
   private static func slot(of member: JsonObject, _ names: [String]) -> Int?
   {
      let value = member.get(MEMBER_KEY, missing: 0)
      return value.text.map(names.firstIndex) ?? value.integer.flatMap { names.indices.contains($0) ? $0 : nil }
   }

   private static func members(_ party: JsonObject) -> [(offset: Int, element: JsonObject)]
   {
      return (party.array("members")?.items ?? []).enumerated().compactMap { index, member in
         member.object.map { (index, $0) }
      }
   }

   private static func passives(_ species: JsonObject, at index: Int) -> Bool
   {
      let given = species.array(SPECIES_KEY)?.items ?? []
      return given.indices.contains(index) && !given[index].is_null
   }

   /// A slot and how many species and party members use it.
   public struct Row
   {
      public let index: Int
      public let name: String

      /// Whether new creatures may get it.
      public let rolled: Bool
      public let species: Int
      public let members: Int
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      let names = names(project)
      let slots = project.rows("parties").flatMap(members).map { slot(of: $0.element, names) }

      return entries(project).enumerated().map { index, entry in
         Row(index: index, name: names[index], rolled: entry[ROLLED_KEY].flag ?? SpeciesFields.DEFAULT_ROLLED,
             species: project.rows("species").filter { passives($0, at: index) }.count,
             members: slots.filter { $0 == index }.count)
      }
   }

   /// What uses a slot: the species with a passive in it and the party members that state it.
   public static func users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      let (index, names) = (try index(project, name), names(project))

      return project.rows("species").filter { passives($0, at: index) }.map { "species \($0[NAME_KEY].words)" } +
             project.rows("parties").flatMap { party in
                members(party).filter { $0.element.has(MEMBER_KEY) && slot(of: $0.element, names) == index }.map {
                   "party \(party[NAME_KEY].words) member \($0.offset)"
                }
             }
   }

   /// The slots against what every platform's engine and the record hold.
   public static func budget(_ project: BattleProject, _ targets: [String]? = nil) throws -> String
   {
      let count = names(project).count
      let chosen = StatEdits.chosen(targets)
      let text = "\(count)/\(try most(targets)) passive slots (\(BattleChecks.listed(chosen)))"

      guard let highest = selector_max(project) else
      {
         return text + "; the record has no \(SELECTOR_ROLE) role (every creature has the first slot)"
      }

      return text + "; \(SELECTOR_ROLE) holds 0-\(highest)" +
             (count - 1 <= highest ? "" : ": too narrow for slot \(count - 1)")
   }

   /// What removing a slot, or moving it, does to saved creatures: they keep the slot's number. Nil when records hold
   /// none, or there is no room to move.
   /// - Parameter delta: how far it moves, or nil for a removal.
   public static func saved_records_warning(_ project: BattleProject, _ name: String,
                                            moving delta: Int? = nil) throws -> String?
   {
      guard selector_max(project) != nil else
      {
         return nil
      }

      let (index, names) = (try index(project, name), names(project))
      let quoted = names.map { JsonText.repr($0) }
      let keep = "Saved creature records keep the slot number their \(SELECTOR_ROLE) role holds (the data's numbers " +
                 "follow, saved games do not)"

      guard let delta else
      {
         let shifted = (index..<names.count - 1).map { "those of \(quoted[$0]) the passive of \(quoted[$0 + 1])" }
         let last = "those of \(quoted[names.count - 1]) (number \(names.count - 1), then no slot) the first filled " +
                    "rolled slot's passive"
         return "\(keep): after the removal saved creatures get another passive: " +
                "\((shifted + [last]).joined(separator: "; "))."
      }

      let other = index + delta

      guard names.indices.contains(other) else
      {
         return nil
      }

      return "\(keep): after the move saved creatures of slot \(index) (\(quoted[index])) get the passive of " +
             "\(quoted[other]) and those of slot \(other) (\(quoted[other])) the passive of \(quoted[index])."
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func guarded<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      let most = try most(project.targets())

      return try project.guarded(by: {
         try SpeciesFields.passive_slots(Manifests.strip(project.data_of(SLOTS_KEY)[SLOTS_KEY]), limit: most,
                                         BattleProject.STRUCTURE_PLACE)
      }, change)
   }

   /// The list to change; the engine's own is written first when the structure states none.
   private static func list(_ project: BattleProject) -> JsonArray
   {
      let data = project.data_of(SLOTS_KEY)

      if data.array(SLOTS_KEY) == nil
      {
         data[SLOTS_KEY] = .array(SpeciesFields.default_passive_slots)
      }

      return data.array_or_new(SLOTS_KEY)
   }

   private static func check(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a passive slot's name is a lower-case identifier (got \(JsonText.repr(given)))")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a passive slot \(JsonText.repr(name))")
      }

      return name
   }

   /// Changes the passives of the species with a place for a slot; empty places at the end go.
   /// - Parameter place: The slot's place; nil changes every species.
   private static func change_species(_ project: BattleProject, from place: Int?, _ change: (inout [Json]) -> Void)
   {
      for species in project.rows("species")
      {
         if var passives = species.array(SPECIES_KEY)?.items, passives.count > place ?? -1
         {
            change(&passives)

            while passives.last?.is_null == true
            {
               passives.removeLast()
            }

            species[SPECIES_KEY] = .array(JsonArray(passives))
         }
      }
   }

   /// Renumbers the party members' slots and the scenarios'. A member naming a slot keeps the name; one naming a slot
   /// that is gone gets the first.
   private static func renumber(_ project: BattleProject, _ label: String, _ moved: (Int) -> Int?) throws
   {
      let names = names(project)

      for (_, member) in project.rows("parties").flatMap(members)
      {
         if let number = member.integer(MEMBER_KEY)
         {
            member.set(MEMBER_KEY, moved(number).map(Json.int))
         }
         else if let name = member.text(MEMBER_KEY), !names.contains(name)
         {
            member.remove(MEMBER_KEY)
         }
      }

      try BenchFollow.passive_slots(project, label, moved)
   }

   /// Adds a slot; the passives and numbers from its place on move one down. Returns its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ given: String, rolled: Bool = true,
                          at index: Int? = nil) throws -> Int
   {
      let name = try check(project, given)
      let (count, most) = (names(project).count, try most(project.targets()))

      guard count < most else
      {
         throw DocumentError("at most \(most) passive slots (the engine's limit on every target)")
      }

      let place = BattleEditing.place(index, in: count)
      let entry = JsonObject([(NAME_KEY, .string(name))])
      entry.set(ROLLED_KEY, rolled == SpeciesFields.DEFAULT_ROLLED ? .none : .bool(rolled))

      return try guarded(project)
      {
         change_species(project, from: place) { $0.insert(.null, at: place) }

         try renumber(project, "Add passive slot") { $0 >= place ? $0 + 1 : $0 }
         list(project).items.insert(.object(entry), at: place)
         return place
      }
   }

   /// Removes a slot with its place in every species; the members that had it get the first. Returns what used it.
   @discardableResult
   public static func remove(_ project: BattleProject, _ name: String) throws -> [String]
   {
      let index = try index(project, name)

      guard names(project).count > 1 else
      {
         throw DocumentError("a structure has at least one passive slot")
      }

      let lost = try users(project, name)

      try guarded(project)
      {
         change_species(project, from: index) { $0.remove(at: index) }

         list(project).items.removeAll { $0.object?.text(NAME_KEY) == name }
         try renumber(project, "Remove passive slot") { $0 == index ? nil : $0 > index ? $0 - 1 : $0 }
      }

      return lost
   }

   /// Renames a slot; the members naming it follow. Says how many.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> Int
   {
      let index = try index(project, old)
      let new = try check(project, given, current: old)

      guard new != old else
      {
         return 0
      }

      return try guarded(project)
      {
         let found = project.rows("parties").flatMap(members).map(\.element).filter { $0.text(MEMBER_KEY) == old }
         found.forEach { $0[MEMBER_KEY] = .string(new) }
         _ = list(project)
         entries(project)[index][NAME_KEY] = .string(new)
         return found.count
      }
   }

   /// Moves a slot up or down with the passives in it. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let index = try index(project, name)
      let other = index + delta

      guard names(project).indices.contains(other) else
      {
         return false
      }

      try guarded(project)
      {
         change_species(project, from: nil) { passives in
            passives += Array(repeating: .null, count: max(0, max(index, other) + 1 - passives.count))
            passives.swapAt(index, other)
         }

         let list = list(project)
         let slots = entries(project)
         let places = [slots[index], slots[other]].map { slot in list.items.firstIndex { $0.object === slot }! }
         list.items.swapAt(places[0], places[1])
         try renumber(project, "Move passive slot") { $0 == index ? other : $0 == other ? index : $0 }
      }

      return true
   }

   /// Sets whether new creatures may get a slot's passive.
   public static func set_rolled(_ project: BattleProject, _ name: String, _ rolled: Bool) throws
   {
      let index = try index(project, name)

      try guarded(project)
      {
         _ = list(project)
         entries(project)[index].set(ROLLED_KEY, rolled == SpeciesFields.DEFAULT_ROLLED ? .none : .bool(rolled))
      }
   }
}
