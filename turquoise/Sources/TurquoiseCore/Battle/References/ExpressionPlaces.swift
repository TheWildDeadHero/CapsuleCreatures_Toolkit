/// Where an expression of the battle data is.
struct ExpressionPlace
{
   /// The object that has it, and its key there.
   let holder: JsonObject
   let key: String

   /// The place in words.
   let label: String

   /// The names of records its words may start with: a method's slot roles, a call's contact and caller.
   var roles: Set<String> = []

   var text: String { holder.text(key) ?? "" }

   /// The place when the key holds an expression, else nothing.
   static func at(_ holder: JsonObject?, _ key: String, _ label: String, roles: Set<String> = []) -> [ExpressionPlace]
   {
      guard let holder, holder.text(key) != nil else
      {
         return []
      }

      return [ExpressionPlace(holder: holder, key: key, label: label, roles: roles)]
   }
}

/// The expressions of the battle data's sections, which name roles, stats, moves and other entries.
enum ExpressionPlaces
{
   private static let METHODS = CombineRecord.COMBINE_KEY
   private static let VALUE = "value"

   /// The methods of the battle data.
   static func methods(_ data: JsonObject) -> [JsonObject] { data.objects(METHODS) }

   static func slots(of method: JsonObject) -> [JsonObject] { method.child("inputs")?.objects("slots") ?? [] }

   static func roles(of method: JsonObject) -> [String] { slots(of: method).map { $0.get("role", missing: "").words } }

   /// A method's conditions over one input's record: the slots' requirements and the recipes' {"when": ...}.
   static func conditions(of method: JsonObject) -> [ExpressionPlace]
   {
      let name = "\(METHODS) \(method["name"].words)"

      let requirements = slots(of: method).enumerated().flatMap { index, slot in
         ExpressionPlace.at(slot, "requires", "\(name): slot \(index) requires")
      }

      let matchers = method.objects("results").enumerated().flatMap { index, rule in
         (rule.array("recipe")?.items ?? []).enumerated().flatMap { input, matcher in
            ExpressionPlace.at(matcher.object, "when", "\(name): rule \(index) input \(input) when")
         }
      }

      return requirements + matchers
   }

   /// A method's own expressions, which read all its inputs.
   static func values(of method: JsonObject) -> [ExpressionPlace]
   {
      let name = "\(METHODS) \(method["name"].words)"

      var places = slots(of: method).enumerated().flatMap { index, slot in
         ExpressionPlace.at(slot, "quantity", "\(name): slot \(index) quantity")
      }

      places += ["odds", "fee"].flatMap { ExpressionPlace.at(method.child($0), VALUE, "\(name): \($0)") }
      places += ExpressionPlace.at(method, "level", "\(name): level")

      for (index, rule) in method.objects("results").enumerated()
      {
         let place = "\(name): rule \(index)"
         places += ["when", "expression", "weight"].flatMap { ExpressionPlace.at(rule, $0, "\(place) \($0)") }
         places += ExpressionPlace.at(rule.child("chance"), VALUE, "\(place) chance")
         places += ExpressionPlace.at(rule, "pick", "\(place) pick")
         places += ExpressionPlace.at(rule.child("pick"), "where", "\(place) pick")
      }

      places += method.objects("lists").flatMap {
         ExpressionPlace.at($0, "amount", "\(name): list \($0["role"].words) amount")
      }

      let roles = Set(roles(of: method))
      return places.map { ExpressionPlace(holder: $0.holder, key: $0.key, label: $0.label, roles: roles) }
   }

   /// The nurseries' own expressions, over the held record.
   static func nurseries(_ data: JsonObject) -> [ExpressionPlace]
   {
      return EggReferences.nurseries(data).flatMap { place, nursery in
         ["gain", "fee"].flatMap {
            ExpressionPlace.at(nursery.child($0), VALUE, "\(place).\($0)", roles: [CombineScope.STAY_RECORD])
         }
      }
   }

   /// The calls' expressions, over the contact and the caller.
   static func calls(_ data: JsonObject) -> [ExpressionPlace]
   {
      let section = data.child("calls")
      let roles = Set(BattleCalls.RECORDS)

      let lists = (section?.objects("lists") ?? []).flatMap {
         ExpressionPlace.at($0, "accepts", "contact list \($0["name"].words): accepts", roles: roles)
      }

      return lists + (section?.objects("methods") ?? []).flatMap { method -> [ExpressionPlace] in
         let place = "call method \(method["name"].words)"
         let arrives = method.child("arrives")

         let values = ExpressionPlace.at(method, "requires", "\(place): requires", roles: roles) +
            ExpressionPlace.at(method.child("odds"), VALUE, "\(place): odds", roles: roles) +
            ExpressionPlace.at(method.child("fee"), VALUE, "\(place): fee", roles: roles) +
            ExpressionPlace.at(arrives, "after", "\(place): after", roles: roles) +
            ExpressionPlace.at(arrives?.child("odds"), VALUE, "\(place): arrive_odds", roles: roles) +
            ExpressionPlace.at(method, "rest", "\(place): rest", roles: roles)

         let changes = (method.child("changes")?.entries).map(Array.init) ?? []

         return values + changes.flatMap { moment, rows in
            (rows.array?.objects ?? []).flatMap {
               ExpressionPlace.at($0, VALUE, "\(place): \(moment) \($0["role"].words)", roles: roles)
            }
         }
      }
   }

   /// Every expression of the lead rules, field actions, combination methods, nurseries and calls.
   static func all(_ data: JsonObject) -> [ExpressionPlace]
   {
      let lead = ["when", FieldRules.HOOK_WHEN_KEY].flatMap {
         ExpressionPlace.at(data.child(FieldRules.LEAD_KEY), $0, "\(FieldRules.LEAD_KEY).\($0)")
      }

      let actions = data.objects("field_actions").enumerated().flatMap { index, action in
         ExpressionPlace.at(action, "requires", "field_actions[\(index)] \(action["name"].words): requires")
      }

      let combination = methods(data).flatMap { conditions(of: $0) + values(of: $0) }
      return lead + actions + combination + nurseries(data) + calls(data)
   }

   /// What reads the combination language: each method, the nurseries and the calls. The conditions come last.
   static func combination(_ data: JsonObject, with_conditions: Bool) -> [ExpressionPlace]
   {
      return methods(data).flatMap { values(of: $0) + (with_conditions ? conditions(of: $0) : []) } +
             nurseries(data) + calls(data)
   }
}
