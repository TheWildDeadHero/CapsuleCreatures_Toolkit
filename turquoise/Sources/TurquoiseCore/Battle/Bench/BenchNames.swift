/// The names of the battle's entries a scenario uses.
enum BenchNames
{
   /// The lists a scenario names entries of, with the word for one entry.
   private static let LISTS: OrderedMap = OrderedMap([
      ("formats", "format"), ("weathers", "weather"), ("parties", "party"), ("species", "species"), ("moves", "move"),
      ("traits", "trait"), ("items", "item"), ("statuses", "status"), ("resources", "resource"),
      ("volatiles", "volatile"), ("stages", "stage"), ("ai_profiles", "AI profile")])

   /// The lists of entries; the others' names come from the effect logic's lists.
   private static let CONTENT_LISTS: Set = ["formats", "weathers", "parties", "species", "moves", "traits", "items",
                                            "statuses"]
   private static let MEMBER_NAMES = [("species", "species"), ("trait", "traits"), ("item", "items"),
                                      ("status", "statuses")]
   private static let POKE_NAMES = [("status", "statuses"), ("item", "items")]
   private static let POKE_KEYS = [("counters", "volatiles"), ("stages", "stages"), ("resources", "resources")]

   /// A place that names an entry.
   struct Place
   {
      let place: String
      let list: String
      let name: String

      /// Writes another name there.
      let put: (String) -> Void
   }

   /// The places of a scenario being gathered.
   private struct Gathering
   {
      var places: [Place] = []

      mutating func value(_ place: String, _ list: String, _ holder: JsonObject?, _ key: String)
      {
         if let holder, let name = holder.text(key)
         {
            places.append(Place(place: place, list: list, name: name) { holder[key] = .string($0) })
         }
      }

      mutating func values(_ place: String, _ list: String, _ given: JsonArray?)
      {
         guard let given else
         {
            return
         }

         for (index, value) in given.items.enumerated()
         {
            if let name = value.text
            {
               places.append(Place(place: "\(place)[\(index)]", list: list, name: name) {
                  given[index] = .string($0)
               })
            }
         }
      }

      mutating func keys(_ place: String, _ list: String, _ holder: JsonObject?)
      {
         for name in holder?.keys ?? []
         {
            places.append(Place(place: "\(place).\(name)", list: list, name: name) { new in
               holder?.rename_in_place(name, to: new)
            })
         }
      }
   }

   private static func numbered(_ value: Json) -> [(offset: Int, element: JsonObject)]
   {
      return (value.array?.items ?? []).enumerated().compactMap { index, item in item.object.map { (index, $0) } }
   }

   /// Every place a scenario names an entry of the battle data.
   static func places(_ scenario: JsonObject) -> [Place]
   {
      var found = Gathering()
      found.value("format", "formats", scenario, "format")
      found.value("field.weather", "weathers", scenario.child("field"), "weather")

      for (index, party) in numbered(scenario["parties"])
      {
         let place = "parties[\(index)]"
         found.value("\(place).data", "parties", party, "data")
         found.value("\(place).ai", "ai_profiles", party, "ai")

         for (index, member) in numbered(party["members"])
         {
            let place = "\(place).members[\(index)]"
            MEMBER_NAMES.forEach { found.value("\(place).\($0)", $1, member, $0) }
            found.values("\(place).moves", "moves", member.array("moves"))
            found.keys("\(place).resources", "resources", member.child("resources"))
         }
      }

      for (index, poke) in numbered(scenario["pokes"])
      {
         let place = "pokes[\(index)]"
         POKE_NAMES.forEach { found.value("\(place).\($0)", $1, poke, $0) }
         found.values("\(place).volatiles", "volatiles", poke.array("volatiles"))
         POKE_KEYS.forEach { found.keys("\(place).\($0)", $1, poke.child($0)) }
      }

      for (index, turn) in (scenario.array("choices")?.items ?? []).enumerated()
      {
         let place = "choices[\(index)]"
         found.value("\(place).move", "moves", turn.object, "move")

         for (index, choice) in numbered(turn)
         {
            found.value("\(place)[\(index)].move", "moves", choice, "move")
         }
      }

      return found.places
   }

   /// Whether scenarios name entries of a list.
   static func follows(_ list: String) -> Bool { LISTS.contains(list) }

   /// The names a scenario uses that the battle data does not have, with their places.
   static func unknown(_ scenario: JsonObject, _ project: BattleProject) -> [(place: String, text: String)]
   {
      let lists = LogicNames.lists(project)
      let known = Dictionary(uniqueKeysWithValues: LISTS.keys.map { list in
         (list, Set(CONTENT_LISTS.contains(list) ? project.names_of(list) : lists[list] ?? []))
      })

      return places(scenario).filter { !known[$0.list]!.contains($0.name) }.map {
         ($0.place, "unknown \(LISTS[$0.list]!) \(JsonText.repr($0.name))")
      }
   }

   // -- against the compiled data ------------------------------------------------------------------------------------

   private static func resource_problems(_ place: String, _ given: JsonObject, _ battle: CompiledBattle,
                                         in_record: Bool) -> [String]
   {
      return given.entries.flatMap { name, value -> [String] in
         let place = "\(place).\(name)"

         guard let resource = battle.resources.first(where: { $0.name == name }) else
         {
            let known = BattleEditing.listed(battle.resources.map(\.name))
            return ["\(place): unknown resource \(JsonText.repr(name)) (\(known))"]
         }

         var problems: [String] = []

         if resource.is_move != (value.array != nil)
         {
            problems.append("\(place): " + (resource.is_move ? "a list, one value per move slot" : "a number"))
         }
         else if resource.is_move, value.array!.integers.contains(where: { $0 > BattleChecks.U8_MAX })
         {
            problems.append("\(place): 0 to \(BattleChecks.U8_MAX) (a move pool is 8 bits)")
         }

         if in_record && resource.persist_name == nil
         {
            problems.append("\(place): refilled every battle (no persist role); poke it with pokes[].resources")
         }

         return problems
      }
   }

   private static func poke_problems(_ place: String, _ poke: JsonObject, _ battle: CompiledBattle) -> [String]
   {
      var problems = resource_problems("\(place).resources", poke.child("resources") ?? JsonObject(), battle,
                                       in_record: false)

      for (key, list) in POKE_NAMES
      {
         if let name = poke.text(key), !battle.names[list].contains(name)
         {
            problems.append("\(place).\(key): unknown \(key) \(JsonText.repr(name))")
         }
      }

      func volatile(_ name: String) -> BattleConditions.Volatile?
      {
         return battle.volatiles.last { $0.source_name == name }
      }

      for (index, name) in poke.texts("volatiles").enumerated() where volatile(name) == nil
      {
         problems.append("\(place).volatiles[\(index)]: unknown volatile \(JsonText.repr(name))")
      }

      for name in poke.child("counters")?.keys ?? []
      {
         let place = "\(place).counters.\(name)"

         if let found = volatile(name)
         {
            let lacks_counter = found.counter == BattleConditions.NO_SLOT
            problems += lacks_counter ? ["\(place): the volatile \(name) has no counter"] : []
         }
         else
         {
            problems.append("\(place): unknown volatile \(JsonText.repr(name))")
         }
      }

      for (name, value) in poke.child("stages").map({ Array($0.entries) }) ?? []
      {
         let place = "\(place).stages.\(name)"

         if let stage = battle.stages.last(where: { $0.name == name })
         {
            if let value = value.integer, !(stage.range.lo...stage.range.hi).contains(value)
            {
               problems.append("\(place): \(stage.range.lo) to \(stage.range.hi) (the stage's range)")
            }
         }
         else
         {
            let known = BattleEditing.listed(battle.stages.map(\.name))
            problems.append("\(place): unknown stage \(JsonText.repr(name)) (\(known))")
         }
      }

      return problems
   }

   /// The problems of a well-formed scenario's bags, resources and pokes with the compiled battle data.
   static func problems(_ scenario: JsonObject, _ battle: CompiledBattle) -> [String]
   {
      let parties = numbered(scenario["parties"]).flatMap { index, party in
         let place = "parties[\(index)]"
         return (party.child("bag")?.keys ?? []).filter { !battle.names["items"].contains($0) }.map {
            "\(place).bag.\($0): unknown item \(JsonText.repr($0))"
         } + numbered(party["members"]).flatMap { index, member in
            resource_problems("\(place).members[\(index)].resources", member.child("resources") ?? JsonObject(),
                              battle, in_record: true)
         }
      }

      return parties + numbered(scenario["pokes"]).flatMap { poke_problems("pokes[\($0)]", $1, battle) }
   }
}
