/// Checks a scenario's keys, kinds and ranges, as the bench does before it looks at the game's data.
struct BenchShape
{
   private typealias Words = BenchLanguage
   private static let NUMBER_OF_ONE = 1

   private(set) var problems: [String] = []

   /// The problems of a scenario, each after its place; none when it is well formed.
   static func problems(_ scenario: Json) -> [String]
   {
      var check = BenchShape()
      check.scenario(scenario)
      return check.problems
   }

   // -- parts --------------------------------------------------------------------------------------------------------

   private mutating func integer(_ place: String, _ value: Json, _ lowest: Int, _ highest: Int)
   {
      if value.integer.map({ (lowest...highest).contains($0) }) != true
      {
         problems.append("\(place): an integer \(lowest)..\(highest)")
      }
   }

   private mutating func integers(_ place: String, _ given: JsonObject, _ limits: [(String, Int)])
   {
      for (key, highest) in limits where given.has(key)
      {
         integer("\(place).\(key)", given[key], 0, highest)
      }
   }

   /// An object with known keys only, or nil when the value is none.
   private mutating func object(_ place: String, _ value: Json, _ known: Set<String>) -> JsonObject?
   {
      guard let found = value.object else
      {
         problems.append("\(place.isEmpty ? "scenario" : place): an object")
         return nil
      }

      for key in found.keys where !known.contains(key)
      {
         problems.append("\(place.isEmpty ? "" : place + ".")\(key): unknown member")
      }

      return found
   }

   private mutating func name(_ place: String, _ value: Json, or_null: Bool = false)
   {
      if value.text == nil && !(or_null && value.is_null)
      {
         problems.append("\(place): a name" + (or_null ? " or null" : ""))
      }
   }

   private mutating func names(_ place: String, _ given: JsonObject, _ keys: [String], or_null: Bool = false)
   {
      for key in keys where given.has(key)
      {
         name("\(place).\(key)", given[key], or_null: or_null)
      }
   }

   private mutating func flag(_ key: String, _ given: JsonObject)
   {
      if given.has(key) && given[key].flag == nil
      {
         problems.append("\(key): true or false")
      }
   }

   private mutating func choice(_ place: String, _ value: Json)
   {
      guard value != "first", value != "run" else
      {
         return
      }

      if let given = value.object, given.has("item")
      {
         if !Words.ITEM_CHOICE_KEYS.isSuperset(of: given.keys)
         {
            problems.append("\(place): an item choice has \(BattleChecks.listed(Words.ITEM_CHOICE_KEYS.sorted()))")
         }

         name("\(place).item", given["item"])
         integers(place, given, ["target", "member", "slot"].map { ($0, BattleChecks.U8_MAX) })
         return
      }

      guard let given = value.object, Words.MOVE_CHOICE_KEYS.isSuperset(of: given.keys),
            given.has("move") != given.has("switch") else
      {
         problems.append("\(place): \"first\", \"run\", {\"move\": slot or name, \"target\": n} or " +
                         "{\"switch\": member}")
         return
      }

      if given.has("move") && given.text("move") == nil && given.integer("move") == nil
      {
         problems.append("\(place).move: a slot or a move name")
      }

      integers(place, given, ["target", "switch"].map { ($0, BattleChecks.U8_MAX) })
   }

   private mutating func resources(_ place: String, _ value: Json)
   {
      guard let given = value.object else
      {
         problems.append("\(place): an object of resource name: value (or a list, one per move slot)")
         return
      }

      for (name, amount) in given.entries
      {
         if let amounts = amount.array
         {
            for (index, one) in amounts.items.enumerated()
            {
               integer("\(place).\(name)[\(index)]", one, 0, BattleChecks.U16_MAX)
            }
         }
         else
         {
            integer("\(place).\(name)", amount, 0, BattleChecks.U16_MAX)
         }
      }
   }

   /// An object of numbers by name, and what it is called when it is none.
   private mutating func numbers(_ place: String, _ value: Json, _ lowest: Int, _ highest: Int, _ what: String)
   {
      guard let given = value.object else
      {
         problems.append("\(place): an object of \(what)")
         return
      }

      for (name, number) in given.entries
      {
         integer("\(place).\(name)", number, lowest, highest)
      }
   }

   private mutating func member(_ place: String, _ value: Json)
   {
      var shown = value

      if let given = value.object?.shallow_copy()
      {
         for (key, why) in Words.RETIRED_MEMBER_KEYS where given.has(key)
         {
            problems.append("\(place).\(key): \(why)")
            given.remove(key)
         }

         shown = .object(given)
      }

      guard let given = object(place, shown, Words.MEMBER_KEYS) else
      {
         return
      }

      if !given.has("species") || !given.has("level")
      {
         problems.append("\(place): a member needs \"species\" and \"level\"")
      }

      names(place, given, ["species"])

      if given.has("level")
      {
         integer("\(place).level", given["level"], 1, BattleChecks.U8_MAX)
      }

      names(place, given, ["trait"])
      names(place, given, ["item", "status"], or_null: true)
      integers(place, given, [("seed", Words.HIGHEST_SEED), (Words.SLOT_KEY, BattleChecks.U8_MAX),
                              ("hp", BattleChecks.U16_MAX), ("status_counter", BattleChecks.U8_MAX),
                              ("experience", Words.HIGHEST_SEED)])

      if given.has("moves")
      {
         list("\(place).moves", given["moves"], "a list of move names")
         { check, place, move in
            check.name(place, move, or_null: true)
         }
      }

      if given.has("resources")
      {
         resources("\(place).resources", given["resources"])
      }
   }

   private mutating func list(_ place: String, _ value: Json, _ what: String,
                              _ check: (inout BenchShape, String, Json) -> Void)
   {
      guard let given = value.array else
      {
         problems.append("\(place): \(what)")
         return
      }

      for (index, entry) in given.items.enumerated()
      {
         check(&self, "\(place)[\(index)]", entry)
      }
   }

   private mutating func party(_ place: String, _ value: Json)
   {
      guard let given = object(place, value, Words.PARTY_KEYS) else
      {
         return
      }

      if given.has("side")
      {
         integers(place, given, [("side", BattleChecks.U8_MAX)])
      }
      else
      {
         problems.append("\(place): a party needs \"side\"")
      }

      if given.has("controller") && given.text("controller").map(Words.CONTROLLERS.contains) != true
      {
         problems.append("\(place).controller: one of \(BattleChecks.listed(Words.CONTROLLERS))")
      }

      integers(place, given, [("rank", BattleChecks.U8_MAX)])
      names(place, given, ["ai"])

      if given.has("bag")
      {
         numbers("\(place).bag", given["bag"], 1, BattleChecks.U16_MAX, "item name -> count")
      }

      let flags = given.get("flags", missing: []).array

      if flags?.items.allSatisfy({ $0.text.map(Words.PARTY_FLAGS.contains) == true }) != true
      {
         problems.append("\(place).flags: a list of \(BattleChecks.listed(Words.PARTY_FLAGS))")
      }

      if given.has("data") == given.has("members")
      {
         problems.append("\(place): either \"data\" (a party of the data) or \"members\" (records)")
      }
      else if given.has("data")
      {
         name("\(place).data", given["data"])
      }
      else if given.array("members")?.items.isEmpty != false
      {
         problems.append("\(place).members: a non-empty list")
      }
      else
      {
         list("\(place).members", given["members"], "") { $0.member($1, $2) }
      }
   }

   private mutating func poke(_ place: String, _ value: Json)
   {
      if let given = value.object
      {
         for (old, new) in Words.RETIRED_POKE_KEYS where given.has(old)
         {
            problems.append("\(place).\(old): the poke key is \(JsonText.repr(new)) now (the engine's generic name)")
         }
      }

      guard let given = object(place, value, Words.POKE_KEYS) else
      {
         return
      }

      if !given.has("party") || !given.has("member")
      {
         problems.append("\(place): a poke needs \"party\" and \"member\"")
      }

      integers(place, given, [("party", Words.MAX_PARTIES - 1), ("member", BattleChecks.U8_MAX),
                              ("hp", BattleChecks.U16_MAX), ("status_counter", BattleChecks.U8_MAX),
                              ("status_aux", BattleChecks.U8_MAX)])
      names(place, given, ["status", "item"], or_null: true)

      if given.has("counters")
      {
         numbers("\(place).counters", given["counters"], 0, BattleChecks.U8_MAX, "volatile name: counter value")
      }

      if given.has("volatiles")
      {
         list("\(place).volatiles", given["volatiles"], "a list of volatile names") { $0.name($1, $2) }
      }

      if given.has("resources")
      {
         resources("\(place).resources", given["resources"])
      }

      if given.has("stages")
      {
         let limit = RulesetLanguage.STAGE_LIMIT
         numbers("\(place).stages", given["stages"], -limit, limit, "stage name: value")
      }
   }

   private mutating func answer(_ place: String, _ value: Json)
   {
      guard let given = value.object, given.count == BenchShape.NUMBER_OF_ONE,
            Words.ANSWER_KINDS.contains(given.keys[0]) else
      {
         problems.append("\(place): {kind: value} with kind one of \(BattleChecks.listed(Words.ANSWER_KINDS))")
         return
      }

      integers(place, given, [(given.keys[0], BattleChecks.U8_MAX)])
   }

   /// A turn's choice, or its choices, one for each position.
   private mutating func turn(_ place: String, _ value: Json)
   {
      guard let choices = value.array else
      {
         choice(place, value)
         return
      }

      if choices.count == 0
      {
         problems.append("\(place): a non-empty list of choices")
      }

      list(place, value, "") { $0.choice($1, $2) }
   }

   private mutating func stop(_ value: Json)
   {
      guard value != .string(Words.STOP_END) else
      {
         return
      }

      guard let given = value.object, given.count == BenchShape.NUMBER_OF_ONE,
            Words.STOP_KINDS.dropFirst().contains(given.keys[0]) else
      {
         problems.append("stop: \"end\", {\"turns\": n} or {\"steps\": n}")
         return
      }

      integer("stop.\(given.keys[0])", given[given.keys[0]], 1, BattleChecks.U16_MAX)
   }

   // -- the whole ----------------------------------------------------------------------------------------------------

   private mutating func scenario(_ value: Json)
   {
      guard let given = object("", value, Words.SCENARIO_KEYS) else
      {
         return
      }

      if given.text("schema") != Words.SCHEMA
      {
         problems.append("schema: \(JsonText.repr(Words.SCHEMA))")
      }

      for key in ["name", "description", "expect"] where given.has(key) && given.text(key) == nil
      {
         problems.append("\(key): a string")
      }

      if given.has("rng") && !Words.is_generator_name(given["rng"])
      {
         problems.append("rng: a generator name (lower-case letters, digits and _; \"default\": the engine's)")
      }

      if given.has("format")
      {
         name("format", given["format"])
      }

      if given.has("seed")
      {
         integer("seed", given["seed"], 0, Words.HIGHEST_SEED)
      }
      else
      {
         problems.append("scenario: a scenario needs \"seed\"")
      }

      flag("no_escape", given)
      flag(Words.OWNER_TEXTS_KEY, given)

      if let field = object("field", given.get("field", missing: [:]), Words.FIELD_KEYS)
      {
         names("field", field, ["weather"], or_null: true)
         integers("field", field, [("weather_turns", BattleChecks.U8_MAX)])
      }

      if let parties = given.array("parties"), (1...Words.MAX_PARTIES).contains(parties.count)
      {
         list("parties", given["parties"], "") { $0.party($1, $2) }
      }
      else
      {
         problems.append("parties: a list of 1 to \(Words.MAX_PARTIES) parties")
      }

      list("pokes", given.get("pokes", missing: []), "a list") { $0.poke($1, $2) }
      list("answers", given.get("answers", missing: []), "a list") { $0.answer($1, $2) }
      list("choices", given.get("choices", missing: []), "a list") { $0.turn($1, $2) }
      stop(given.get("stop", missing: .string(Words.STOP_END)))

      if given.has("step_limit")
      {
         integer("step_limit", given["step_limit"], 1, Words.MOST_STEPS)
      }

      if let trace = object("trace", given.get("trace", missing: [:]), Set(Words.TRACES))
      {
         for (key, value) in trace.entries where value.flag == nil
         {
            problems.append("trace.\(key): true or false")
         }
      }
   }
}
