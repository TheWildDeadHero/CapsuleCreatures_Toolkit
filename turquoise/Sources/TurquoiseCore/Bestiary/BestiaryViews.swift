/// What the engine computes for an entry, with names.
extension Bestiary
{
   /// An area of an entry's habitat.
   public struct HabitatRecord: Equatable
   {
      public let area: String

      /// The methods the species appears by there.
      public let methods: [String]

      /// What every appearance there requires.
      public let conditions: [String]

      /// Per method, its tier; none without tiers, or for an area an override adds.
      public let tiers: [String]

      /// Per method, the best share of a table.
      public let shares: [Fraction]
   }

   public struct HabitatView
   {
      /// What the world's tables give.
      public let computed: [HabitatRecord]

      /// What the game reads: after the override.
      public let records: [HabitatRecord]

      /// The areas the override adds, and those it takes out.
      public let added: [String]
      public let removed: [String]
      public let is_hidden: Bool
   }

   /// A level of the worlds tree as an entry sees it.
   public struct LevelRow: Equatable
   {
      public let kind: TreeLevel.Kind
      public let name: String

      /// Whether one of the entry's areas is under it.
      public let lives: Bool

      /// The areas under it.
      public let areas: [String]
   }

   public struct HeldItem: Equatable
   {
      public let item: String
      public let chance: String
      public let share: Int
      public let out_of: Int
   }

   public struct TaskProgress: Equatable
   {
      public let task: String
      public let counter: String
      public let value: Int

      /// The steps reached, of how many.
      public let reached: Int
      public let steps: Int
      public let points: Int
   }

   public struct ResearchView
   {
      public let tasks: [TaskProgress]
      public let points: Int

      /// The level reached; 0: none.
      public let level: Int

      /// The points each level needs.
      public let levels: [Int]
   }

   /// What the player knows of an entry.
   public enum DexState: String, CaseIterable
   {
      case unseen, seen, caught
   }

   private func index(_ key: String, _ bestiary: CompiledBestiary) throws -> Int
   {
      guard let found = bestiary.entries.firstIndex(where: { $0.key == key }) else
      {
         throw DocumentError("no entry \(JsonText.repr(key))")
      }

      return found
   }

   // -- the habitat --------------------------------------------------------------------------------------------------

   /// An entry's habitat, or nil when the bestiary doesn't compile or has no habitat function.
   public func habitat(_ key: String) throws -> HabitatView?
   {
      guard let bestiary = result.value, let habitat = bestiary.habitat else
      {
         return nil
      }

      let entry = try index(key, bestiary)
      let areas = bestiary.areas.map(\.name)

      func names(_ all: [String], _ mask: Int) -> [String]
      {
         return all.enumerated().filter { mask >> $0.offset & 1 == 1 }.map(\.element)
      }

      func named(_ records: [CompiledBestiary.HabitatRecord]) -> [HabitatRecord]
      {
         return records.map {
            HabitatRecord(area: areas[$0.area], methods: names(habitat.methods, $0.methods),
                          conditions: names(habitat.conditions, $0.conditions),
                          tiers: $0.tiers.map { habitat.tier_names[$0] }, shares: $0.shares)
         }
      }

      let change = habitat.overrides[entry]
      return HabitatView(computed: named(habitat.computed[entry]), records: named(habitat.records[entry]),
                         added: change?.add.map { areas[$0] } ?? [], removed: change?.remove.map { areas[$0] } ?? [],
                         is_hidden: habitat.is_hidden[entry])
   }

   /// Every level of the worlds tree with the areas under it and whether the entry lives there; none without a tree.
   public func habitat_levels(_ key: String) throws -> [LevelRow]
   {
      guard let view = try habitat(key), let bestiary = result.value, let places = bestiary.places else
      {
         return []
      }

      let lived = Set(view.records.map(\.area))
      return TreeLevel.Kind.allCases.flatMap { kind in
         (places.names[kind] ?? []).enumerated().map { i, name in
            let under = zip(bestiary.areas, places.areas).filter { $1?.levels[kind] == i }.map { $0.0.name }
            return LevelRow(kind: kind, name: name, lives: under.contains(where: lived.contains), areas: under)
         }
      }
   }

   /// Where each area sits in the worlds tree; areas without maps are left out.
   public var area_places: [String: String]
   {
      guard let bestiary = result.value, let places = bestiary.places else
      {
         return [:]
      }

      return Dictionary(uniqueKeysWithValues: zip(bestiary.areas, places.areas).compactMap { area, place in
         place.map { (area.name, $0.label) }
      })
   }

   /// The areas of an entry's habitat with its most common tier in each; nil: it has none there.
   public func area_tiers(_ key: String) throws -> OrderedMap<String, Int?>
   {
      guard let bestiary = result.value, let habitat = bestiary.habitat else
      {
         return OrderedMap()
      }

      let records = habitat.records[try index(key, bestiary)]
      return OrderedMap(records.map { (bestiary.areas[$0.area].name, $0.tiers.min()) })
   }

   /// The maps an entry's habitat covers, each with its most common tier there.
   public func map_tints(_ key: String) throws -> OrderedMap<String, Int?>
   {
      let tiers = try area_tiers(key)
      var found = OrderedMap<String, Int?>()

      for area in areas
      {
         guard let tier = tiers[area["name"].words] else
         {
            continue
         }

         for map in area.texts("maps")
         {
            let known = found[map] ?? nil
            found[map] = .some([known, tier].compactMap { $0 }.min())
         }
      }

      return found
   }

   // -- held items ---------------------------------------------------------------------------------------------------

   /// What an entry's species may hold, in the draw's order; nil without a held items function.
   public func held_items(_ key: String) throws -> [HeldItem]?
   {
      guard let bestiary = result.value, let held = bestiary.held_items else
      {
         return nil
      }

      return held.records[try index(key, bestiary)].map {
         HeldItem(item: $0.item, chance: BestiaryText.chance($0.chance), share: $0.share, out_of: held.out_of)
      }
   }

   // -- research and reveal ------------------------------------------------------------------------------------------

   private func places(_ counters: [String: Int], _ bestiary: CompiledBestiary) throws -> [Int: Int]
   {
      let names = bestiary.parameters.map(\.name)
      let unknown = counters.keys.filter { !names.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("no parameter \(unknown.map(JsonText.repr).joined(separator: ", "))")
      }

      return Dictionary(uniqueKeysWithValues: counters.compactMap { name, value in
         names.firstIndex(of: name).map { ($0, value) }
      })
   }

   /// An entry's research when its counters have some values (those left out are 0); nil without a research function.
   public func research(_ key: String, _ counters: [String: Int] = [:]) throws -> ResearchView?
   {
      guard let bestiary = result.value, let research = bestiary.research else
      {
         return nil
      }

      let entry = try index(key, bestiary)
      let values = try places(counters, bestiary)
      let tasks = research.tasks.enumerated().filter { $1.entries?.contains(entry) != false }.map { i, task in
         let reached = research.steps(i, entry: entry, values)
         return TaskProgress(task: task.name, counter: task.counter_name, value: values[task.counter] ?? 0,
                             reached: reached, steps: task.steps.count,
                             points: task.steps.prefix(reached).reduce(0) { $0 + $1.points })
      }
      let points = research.points(entry: entry, values)
      return ResearchView(tasks: tasks, points: points, level: research.level(points), levels: research.levels)
   }

   /// What an entry shows by the reveal rules.
   /// - Parameter entry: whose research level the counters give; nil: only the tasks of every entry count.
   public func reveal(_ state: DexState, _ counters: [String: Int] = [:],
                      entry: String? = nil) throws -> [(name: String, is_shown: Bool)]
   {
      guard let bestiary = result.value else
      {
         return []
      }

      let values = try places(counters, bestiary)
      var progress = EntryProgress(is_seen: state != .unseen, is_caught: state == .caught, counters: values)

      if let research = bestiary.research
      {
         // No task names an entry below 0.
         let place = try entry.map { try index($0, bestiary) } ?? -1
         progress.research_level = research.level(research.points(entry: place, values))
      }

      return bestiary.parameters.enumerated().map { ($1.name, bestiary.shows($0, progress)) } +
             bestiary.functions.enumerated().filter { $1.kind != .reveal }.map {
                ($1.name, bestiary.shows(BestiaryFormat.FUNCTION_SUBJECT + $0, progress))
             }
   }
}
