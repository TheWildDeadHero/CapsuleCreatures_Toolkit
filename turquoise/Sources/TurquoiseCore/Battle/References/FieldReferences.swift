/// Follows renames into the expressions and scripts of the lead rules, field actions, step effects, combination
/// methods, nurseries and calls. Each function finds the places that read an entry and, with a new name, rewrites them.
enum FieldReferences
{
   /// The two halves a wide custom role is read by.
   static let HALF_SUFFIXES = ["_hi", "_lo"]

   /// Follows words. After a record's name (first.knows.dive) the rest of the word is what renames; a bare rest
   /// (first.level) is the combination language's own and left to it.
   private static func follow_words(_ data: JsonObject, _ walk: inout ReferenceWalk, _ rename: (String) -> String?)
   {
      walk.words(ExpressionPlaces.all(data))
      { word, place in
         guard let (head, tail) = ExpressionWords.parts(word), place.roles.contains(head) else
         {
            return rename(word)
         }

         return tail.contains(".") ? rename(tail).map { "\(head).\($0)" } : nil
      }
   }

   private static func follow(_ data: JsonObject, _ old: String, _ new: String?,
                              _ words: (String) -> [String]) -> [String]
   {
      let names = Dictionary(zip(words(old), words(new ?? old)), uniquingKeysWith: { $1 })
      var walk = ReferenceWalk(old, to: new)
      follow_words(data, &walk) { names[$0] }
      return walk.found
   }

   /// A move's rename: knows.MOVE.
   static func follow_move(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, old, new) { [FieldActions.move_word($0)] }
   }

   /// A passive's rename: passive.NAME.
   static func follow_passive(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, old, new) { [FieldActions.passive_word($0)] }
   }

   /// An item's words: bare and after item.
   static func item_words(_ name: String) -> [String]
   {
      return ["", WhenScope.ITEM_PREFIX].map { ExpressionWords.word($0, name) }
   }

   static func follow_item(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, old, new, item_words)
   }

   /// A custom role's inputs: its value and the halves of a wide one.
   static func role_words(_ name: String) -> [String] { [name] + HALF_SUFFIXES.map { name + $0 } }

   /// A custom role's rename: its value, its halves and a list's elements (NAME.0).
   static func follow_role(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      let names = Dictionary(zip(role_words(old), role_words(new ?? old)), uniquingKeysWith: { $1 })
      var walk = ReferenceWalk(old, to: new)

      follow_words(data, &walk)
      { word in
         if let (head, element) = ExpressionWords.parts(word), head == old, element.allSatisfy(\.isNumber)
         {
            return "\(new ?? old).\(element)"
         }

         return names[word]
      }

      return walk.found
   }

   static func species_field_word(_ name: String) -> String { BattleProgression.SPECIES_PREFIX + name }

   static func follow_species_field(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, old, new) { [species_field_word($0)] }
   }

   /// A stat's inputs: stat.NAME and each per-stat role's ROLE.NAME.
   static func stat_words(_ name: String) -> [String]
   {
      return [WhenScope.STAT_PREFIX + name] + RecordRoleTable.PER_STAT_ROLES.map { "\($0).\(name)" }
   }

   static func follow_stat(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, old, new, stat_words)
   }

   /// A script flag's or variable's rename: flag.NAME, var.NAME.
   static func follow_game_name(_ data: JsonObject, kind: String, _ old: String, to new: String?) -> [String]
   {
      return follow(data, old, new) { ["\(kind).\($0)"] }
   }

   /// A game script's rename: the field actions, step effects, the eggs' hatch script and the calls' events.
   static func follow_script(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for key in ["field_actions", "step_effects"]
      {
         for (index, record) in data.objects(key).enumerated()
         {
            walk.value(record, "script", "\(key)[\(index)] \(record["name"].words): script")
         }
      }

      walk.value(data.child("eggs"), "hatch_script", "eggs.hatch_script")

      if let scripts = data.child("calls")?.child("scripts")
      {
         scripts.keys.forEach { walk.value(scripts, $0, "calls.scripts.\($0)") }
      }

      return walk.found
   }

   private static let GAME_KINDS = ["script", "flag", "var"]

   /// Follows a rename of the game's scripts into its battle data and saves the files it changed.
   /// - Parameter kind: "script", "flag" or "var".
   static func follow_game_rename(_ battle_path: String?, kind: String, _ old: String,
                                  to new: String) throws -> [String]
   {
      guard let battle_path, GAME_KINDS.contains(kind), old != new,
            let project = try? BattleProject.open(battle_path) else
      {
         return []
      }

      let found = try follow_game_rename(project, kind: kind, old, to: new)

      if !found.isEmpty
      {
         try project.save_all()
      }

      return found
   }

   /// Follows a rename of the game's scripts into open battle data as one undo step.
   static func follow_game_rename(_ project: BattleProject, kind: String, _ old: String,
                                  to new: String) throws -> [String]
   {
      guard GAME_KINDS.contains(kind), old != new else
      {
         return []
      }

      let follow = { (new: String?) in
         kind == "script" ? follow_script(project.merged(), old, to: new)
                          : follow_game_name(project.merged(), kind: kind, old, to: new)
      }

      guard !follow(nil).isEmpty else
      {
         return []
      }

      return try project.edit("Follow the scripts' rename of \(old)") { follow(new) }
   }
}

/// Follows renames into the eggs and nurseries.
enum EggReferences
{
   private static let EGGS = "eggs"
   private static let NURSERY = "nursery"
   private static let NURSERIES = "nurseries"

   /// The nurseries, the one or the list, with what messages call each.
   static func nurseries(_ data: JsonObject) -> [(place: String, nursery: JsonObject)]
   {
      if data.array(NURSERIES) != nil
      {
         return data.objects(NURSERIES).map { ("\(NURSERIES) \($0["name"].words)", $0) }
      }

      return data.child(NURSERY).map { [(NURSERY, $0)] } ?? []
   }

   private static func follow(_ data: JsonObject, eggs: [String] = [], nursery: String? = nil, _ old: String,
                              _ new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)
      eggs.forEach { walk.value(data.child(EGGS), $0, "\(EGGS).\($0)") }

      if let nursery
      {
         nurseries(data).forEach { walk.value($0.nursery, nursery, "\($0.place).\(nursery)") }
      }

      return walk.found
   }

   /// A custom role's rename: the egg role and the hatch counter.
   static func follow_role(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, eggs: ["role", "counter"], old, new)
   }

   /// A species field's rename: the hatch cycles and the egg's look.
   static func follow_species_field(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, eggs: ["cycles_field", "sprite_field"], old, new)
   }

   /// A step effect's rename: the egg cycle and the nursery check.
   static func follow_step_effect(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, eggs: ["step_effect"], nursery: "check", old, new)
   }

   /// A combination method's rename: the nursery's method.
   static func follow_method(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      return follow(data, nursery: "method", old, new)
   }
}

/// Follows renames into the calls.
enum CallReferences
{
   private static func methods(_ data: JsonObject) -> [JsonObject] { data.child("calls")?.objects("methods") ?? [] }

   /// A custom role's rename: the roles the changes write.
   static func follow_role(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)

      for method in methods(data)
      {
         for (moment, rows) in (method.child("changes")?.entries).map(Array.init) ?? []
         {
            rows.array?.objects.forEach
            {
               walk.value($0, "role", "call method \(method["name"].words): changes.\(moment)")
            }
         }
      }

      return walk.found
   }

   /// A step effect's rename: the incoming methods' checks.
   static func follow_step_effect(_ data: JsonObject, _ old: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(old, to: new)
      methods(data).forEach { walk.value($0, "check", "call method \($0["name"].words): check") }
      return walk.found
   }
}
