import Foundation

/// Changes that follow into the game's saved scenarios, and keys of older scenarios brought up to date.
public enum BenchFollow
{
   private static let MIGRATE_LABEL = "Migrate bench scenarios"

   /// The saved and the open scenarios a test picks; an open one as it is now.
   private static func documents(_ project: BattleProject, _ is_wanted: (JsonObject) -> Bool) -> [Document]
   {
      let saved = BenchScenario.paths(project)
      let paths = saved + project.scenarios.keys.filter { !saved.contains($0) }

      return paths.compactMap { path in
         let content = project.scenarios[path]?.data ?? (try? JsonText.load(path))
         return content.map(is_wanted) == true ? try? project.scenario(path) : nil
      }
   }

   /// Renames an entry in the scenarios that name it, inside the edit running now. Returns the places.
   static func rename(_ project: BattleProject, _ list: String, _ old: String, to new: String?,
                      _ label: String) throws -> [String]
   {
      guard let new, new != old, BenchNames.follows(list) else
      {
         return []
      }

      func places(_ scenario: JsonObject) -> [BenchNames.Place]
      {
         return BenchNames.places(scenario).filter { $0.list == list && $0.name == old }
      }

      return try documents(project) { !places($0).isEmpty }.flatMap { document in
         let found = places(document.data)
         try document.edit(label) { found.forEach { $0.put(new) } }
         return found.map { "\(BenchScenario.relative_name(project, document.path)): \($0.place)" }
      }
   }

   private static func members(_ scenario: JsonObject) -> [JsonObject]
   {
      return scenario.objects("parties").flatMap { $0.objects("members") }
   }

   /// Renumbers the members' passive slots, inside the edit running now.
   /// - Parameter moved: a slot's new number, or nil when it went.
   static func passive_slots(_ project: BattleProject, _ label: String, _ moved: (Int) -> Int?) throws
   {
      let key = BenchLanguage.SLOT_KEY

      func moves(_ member: JsonObject) -> Bool { member.integer(key).map { moved($0) != $0 } == true }

      for document in documents(project, { members($0).contains(where: moves) })
      {
         try document.edit(label)
         {
            for member in members(document.data) where moves(member)
            {
               member.set(key, moved(member.integer(key)!).map(Json.int))
            }
         }
      }
   }

   // -- keys with a new name -----------------------------------------------------------------------------------------

   private static func has_retired_keys(_ scenario: JsonObject) -> Bool
   {
      return scenario.objects("pokes").contains { poke in
         BenchLanguage.RETIRED_POKE_KEYS.contains { poke.has($0.0) }
      }
   }

   /// The scenarios that still write keys under a former name.
   public static func outdated(_ project: BattleProject) -> [String]
   {
      return documents(project, has_retired_keys).map { BenchScenario.relative_name(project, $0.path) }
   }

   /// Renames the former keys of every scenario as one undo step. Returns what changed.
   @discardableResult
   public static func migrate(_ project: BattleProject) throws -> [String]
   {
      var changes: [String] = []

      try EditGroup.run(MIGRATE_LABEL)
      {
         for document in documents(project, has_retired_keys)
         {
            try document.edit(MIGRATE_LABEL)
            {
               changes += migrate(document.data).map {
                  "\(BenchScenario.relative_name(project, document.path)): \($0)"
               }
            }
         }
      }

      return changes
   }

   private static func migrate(_ scenario: JsonObject) -> [String]
   {
      return (scenario.array("pokes")?.items ?? []).enumerated().flatMap { index, value -> [String] in
         guard let poke = value.object else
         {
            return []
         }

         return BenchLanguage.RETIRED_POKE_KEYS.compactMap { old, new in
            guard poke.has(old) else
            {
               return nil
            }

            // A poke with both keeps the new one's value.
            if poke.has(new)
            {
               poke.remove(old)
            }
            else
            {
               poke.rename_in_place(old, to: new)
            }

            return "pokes[\(index)].\(old) -> \(new)"
         }
      }
   }
}
