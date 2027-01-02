/// Short ways to read and change the battle data's lists.
extension BattleProject
{
   /// The entries of a list, for reading.
   func rows(_ key: String) -> [JsonObject] { data_of(key).objects(key) }

   /// The names of a list's entries; entries without one are left out.
   func names_of(_ key: String) -> [String] { rows(key).compactMap { $0.text("name") } }

   /// A section that is an object, for reading, or nil.
   func section(_ key: String) -> JsonObject? { data_of(key).child(key) }

   /// The stats a creature has, in record order.
   public var stat_names: [String] { names_of("stats") }

   /// The growth tables of the structure.
   public var growth_names: [String] { section("growth")?.keys ?? [] }

   /// The structure's integer under rules when the compiler takes it, else the compiler's default.
   private func rule(_ key: String, missing: Int, _ range: ClosedRange<Int>) -> Int
   {
      return section("rules")?.integer(key).flatMap { range.contains($0) ? $0 : nil } ?? missing
   }

   /// The data's highest level: levels run from 1 to it.
   public var level_max: Int
   {
      return rule("level_max", missing: BattleProgression.DEFAULT_LEVEL_MAX,
                  BattleProgression.MIN_LEVEL_MAX...BattleProgression.MAX_LEVEL_MAX)
   }

   /// The most a stat's formula gives.
   var stat_cap: Int { rule("stat_cap", missing: BattleRules.DEFAULT_STAT_CAP, 0...Int.max) }

   /// The data's highest party rank: ranks run from 0 to it.
   public var rank_max: Int
   {
      return rule("rank_max", missing: BattleProgression.DEFAULT_RANK_MAX, 0...BattleChecks.U8_MAX)
   }

   /// Refuses a level the data does not have.
   func check_level(_ level: Int, _ what: String = "level") throws
   {
      guard (1...level_max).contains(level) else
      {
         throw DocumentError("\(what): 1 to \(level_max) (rules.level_max), got \(level)")
      }
   }
}

extension BattleProject
{
   /// Makes a change; refuses it with the engine's words when the data compiled before and does not after.
   func guarded<Value>(_ change: () throws -> Value) throws -> Value
   {
      let before = problem_now()
      let made = try change()

      if before == nil, let problem = problem_now()
      {
         throw DocumentError(problem)
      }

      return made
   }
}

/// Small refusals and list steps the edit functions share.
enum BattleEditing
{
   /// Most references a refused removal lists.
   static let REFERENCES_SHOWN = 6

   /// A name without the spaces around it; refused when nothing is left.
   static func name(_ given: String, _ refusal: String = "names can't be empty") throws -> String
   {
      let name = given.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError(refusal)
      }

      return name
   }

   /// The place a new entry goes to: the end without a wish, never outside the list.
   static func place(_ wished: Int?, in count: Int) -> Int { max(0, min(count, wished ?? count)) }

   /// Moves an entry of a list up or down. Says whether there was room.
   static func move(_ list: JsonArray, _ from: Int, by delta: Int) -> Bool
   {
      let to = from + delta

      guard list.items.indices.contains(to) else
      {
         return false
      }

      list.items.swapAt(from, to)
      return true
   }

   /// Names joined for a message, or a word for none.
   static func listed(_ names: some Collection<String>, none: String = "none") -> String
   {
      return names.isEmpty ? none : names.joined(separator: ", ")
   }

   static func repr(_ text: String) -> String { JsonText.repr(text) }
}

extension JsonObject
{
   /// The place an entry has in a list under a key, or nil.
   func position(in key: String, of entry: JsonObject) -> Int? { array(key)?.items.firstIndex { $0.object === entry } }

   /// Puts a value under a key right after another key, or at the end without that one.
   func place(_ key: String, _ value: Json, after previous: String)
   {
      let others = entries.filter { $0.0 != key }
      keys.forEach(remove)

      for (name, other) in others
      {
         self[name] = other

         if name == previous
         {
            self[key] = value
         }
      }

      if !has(key)
      {
         self[key] = value
      }
   }

   /// Sets a value, or removes the key without one.
   func set(_ key: String, _ value: Json?)
   {
      if let value, !value.is_null
      {
         self[key] = value
      }
      else
      {
         remove(key)
      }
   }

   /// Renames a key and keeps its place.
   func rename_in_place(_ key: String, to new_key: String)
   {
      guard key != new_key, has(key) else
      {
         return
      }

      let old = Array(entries)
      keys.forEach(remove)
      old.forEach { self[$0 == key ? new_key : $0] = $1 }
   }
}

extension Json
{
   /// The value, or nil for null.
   var present: Json? { is_null ? .none : .some(self) }
}

extension JsonArray
{
   /// Two of its objects change places.
   func swap(_ first: JsonObject, _ second: JsonObject)
   {
      if let first = items.firstIndex(where: { $0.object === first }),
         let second = items.firstIndex(where: { $0.object === second })
      {
         items.swapAt(first, second)
      }
   }
}

extension OrderedMap
{
   /// Its values without their order.
   var dictionary: [Key: Value] { Dictionary(uniqueKeysWithValues: entries.map { ($0, $1) }) }
}
