/// A scenario as the Bench page's form shows it: texts, numbers and the cells of its tables. What a user types may not
/// be a scenario yet, so the form keeps it until it can be read.
struct BenchForm
{
   /// The tables of the form.
   enum Table: String, CaseIterable
   {
      case parties, members, pokes

      var columns: [BenchText.Column]
      {
         switch self
         {
            case .parties: BenchText.PARTY_COLUMNS
            case .members: BenchText.MEMBER_COLUMNS
            case .pokes: BenchText.POKE_COLUMNS
         }
      }
   }

   /// What the form's numbers may be.
   static let SEEDS = 0...BenchLanguage.HIGHEST_SEED
   static let WEATHER_TURNS = 0...BattleChecks.U8_MAX
   static let STOP_COUNTS = 1...BattleChecks.U16_MAX

   private static let NO_COUNT = 1

   var name: String
   var description: String

   /// The format's name, or nil for the bench's own choice.
   var format: String?
   var seed: Int
   var is_escape_forbidden: Bool
   var shows_owner_texts: Bool
   var weather: String?

   /// The turns the weather lasts; 0 leaves them to the bench.
   var weather_turns: Int

   /// The cells of each table. The members are those of the party picked; a party of the data shows its own.
   var cells: [Table: [[String]]] = [:]
   let party: Int
   var choices: String
   var answers: String
   var stop_kind: String
   var stop_count: Int
   var traces: Set<String>

   /// - Parameter party: the party whose members are shown.
   init(_ scenario: JsonObject, party: Int, _ project: BattleProject)
   {
      func number(_ value: Json, _ range: ClosedRange<Int>) -> Int
      {
         return min(max(value.integer ?? range.lowerBound, range.lowerBound), range.upperBound)
      }

      name = scenario.get("name", missing: "").words
      description = scenario.get("description", missing: "").words
      format = scenario["format"].present?.words
      seed = number(scenario.get("seed", missing: .int(BenchScenario.DEFAULT_SEED)), BenchForm.SEEDS)
      is_escape_forbidden = scenario["no_escape"].flag == true
      shows_owner_texts = BenchScenario.shows_owner_texts(scenario)

      let field = scenario.child("field")
      let given_weather = field?["weather"] ?? .null
      weather = given_weather.is_truthy ? given_weather.words : nil
      weather_turns = number(field?.get("weather_turns", missing: 0) ?? 0, BenchForm.WEATHER_TURNS)

      let parties = scenario.array("parties")?.items ?? []
      self.party = min(party, max(0, parties.count - 1))
      cells[.parties] = BenchForm.cells(parties, .parties)
      cells[.members] = BenchForm.cells(BenchForm.members(scenario, self.party, project), .members)
      cells[.pokes] = BenchForm.cells(scenario.array("pokes")?.items ?? [], .pokes)

      choices = BenchText.text(ofChoices: scenario.array("choices")?.items ?? [])
      answers = BenchText.text(ofAnswers: scenario.array("answers")?.items ?? [])

      let stop = scenario.child("stop").flatMap { $0.count == 1 ? $0 : nil }
      stop_kind = stop?.keys[0] ?? BenchLanguage.STOP_END
      stop_count = number(stop.map { $0[$0.keys[0]] } ?? .int(BenchForm.NO_COUNT), BenchForm.STOP_COUNTS)
      traces = Set(BenchScenario.traces(scenario))
   }

   private static func cells(_ rows: [Json], _ table: Table) -> [[String]]
   {
      return rows.map { BenchText.cells($0.object ?? JsonObject(), table.columns) }
   }

   // -- parties ------------------------------------------------------------------------------------------------------

   /// A party of a scenario, or nil when there is none at its place.
   static func party(_ scenario: JsonObject, _ index: Int) -> JsonObject?
   {
      let parties = scenario.array("parties")?.items ?? []
      return parties.indices.contains(index) ? parties[index].object : nil
   }

   /// Whether a party lists its members itself instead of naming one of the data's.
   static func has_own_members(_ party: JsonObject?) -> Bool { party.map { !$0.has("data") } ?? false }

   /// The members of the data's party a scenario's party names.
   private static func data_members(_ party: JsonObject?, _ project: BattleProject) -> [Json]
   {
      guard let name = party?["data"].text else
      {
         return []
      }

      return project.rows("parties").first { $0.text("name") == name }?.array("members")?.items ?? []
   }

   private static func members(_ scenario: JsonObject, _ index: Int, _ project: BattleProject) -> [Json]
   {
      let party = party(scenario, index)
      return has_own_members(party) ? party?.array("members")?.items ?? [] : data_members(party, project)
   }

   /// A copy of the data's members for a party that gets its own, with what a scenario can hold.
   private static func copied_members(_ party: JsonObject?, _ project: BattleProject) -> [Json]
   {
      let known = Set(BenchText.MEMBER_COLUMNS.map(\.key))

      return data_members(party, project).compactMap(\.object).map { member in
         .object(JsonObject(member.entries.filter { known.contains($0.0) }.map { ($0, $1.copy()) }))
      }
   }

   // -- reading it back ----------------------------------------------------------------------------------------------

   private func rows(_ table: Table, _ bases: [Json]) throws -> [JsonObject]
   {
      return try (cells[table] ?? []).enumerated().map { index, texts in
         let base = bases.indices.contains(index) ? bases[index].object : nil

         do
         {
            return try BenchText.row(texts, table.columns, base: base)
         }
         catch
         {
            throw DocumentError("row \(index + 1): \(words(for: error))")
         }
      }
   }

   private static func list(_ rows: [JsonObject]) -> Json { .array(JsonArray(rows.map(Json.object))) }

   /// The scenario the form stands for. What it doesn't show stays as in the scenario it was made of.
   func scenario(_ old: JsonObject, _ project: BattleProject) throws -> JsonObject
   {
      let made = old.copy()
      made["schema"] = .string(BenchLanguage.SCHEMA)
      made.set("name", name.trimmed.isEmpty ? nil : .string(name.trimmed))
      made.set("description", description.trimmed.isEmpty ? nil : .string(description.trimmed))
      made.set("format", format.map(Json.string))
      made["seed"] = .int(seed)
      made.set("no_escape", is_escape_forbidden ? .some(true) : .none)
      made.set(BenchLanguage.OWNER_TEXTS_KEY, shows_owner_texts ? .some(true) : .none)

      let field = old.child("field")?.copy() ?? JsonObject()
      field.set("weather", weather.map(Json.string))
      field.set("weather_turns", weather_turns == 0 ? nil : .int(weather_turns))
      made.set("field", field.count == 0 ? nil : .object(field))

      made["parties"] = BenchForm.list(try parties(old, project))
      let pokes = try rows(.pokes, old.array("pokes")?.items ?? [])
      made.set("pokes", pokes.isEmpty ? nil : BenchForm.list(pokes))

      let (choices, answers) = (try BenchText.choices(choices), try BenchText.answers(answers))
      made.set("choices", choices.isEmpty ? nil : .array(JsonArray(choices)))
      made.set("answers", answers.isEmpty ? nil : .array(JsonArray(answers)))
      made.set("stop", stop_kind == BenchLanguage.STOP_END ? nil : [stop_kind: .int(stop_count)])

      let trace = BenchLanguage.TRACES.filter(traces.contains).map { ($0, Json.bool(true)) }
      made.set("trace", trace.isEmpty ? nil : .object(JsonObject(trace)))
      return made
   }

   private func parties(_ old: JsonObject, _ project: BattleProject) throws -> [JsonObject]
   {
      let old_parties = old.array("parties")?.items ?? []
      let parties = try rows(.parties, old_parties)

      for (index, party) in parties.enumerated()
      {
         let was = BenchForm.party(old, index)

         if party.has("data")
         {
            party.remove("members")
         }
         else if index == self.party && BenchForm.has_own_members(was)
         {
            party["members"] = BenchForm.list(try rows(.members, party.array("members")?.items ?? []))
         }
         else if !party.has("members")
         {
            party["members"] = .array(JsonArray(BenchForm.copied_members(was, project)))
         }
      }

      return parties
   }

   // -- rows ---------------------------------------------------------------------------------------------------------

   /// The scenario with another row in a table: a party of the foe, a member of the party picked, or a poke. Nil when
   /// the picked party has no members of its own.
   static func adding(_ table: Table, to old: JsonObject, party index: Int, _ project: BattleProject) -> JsonObject?
   {
      let made = old.copy()
      let level = BenchScenario.new_member_level(project, made, party: table == .members ? index : nil)
      let species = project.names_of("species").first ?? ""
      let member: Json = ["species": .string(species), "level": .int(level)]

      switch table
      {
         case .parties:
            append(["side": .int(BenchScenario.FOE_SIDE), "controller": .string(BenchLanguage.CONTROLLERS[0]),
                    "members": [member]], to: "parties", of: made)

         case .members:
            guard let party = party(made, index), has_own_members(party) else
            {
               return nil
            }

            append(member, to: "members", of: party)

         case .pokes:
            append(["party": 0, "member": 0], to: "pokes", of: made)
      }

      return made
   }

   private static func append(_ row: Json, to key: String, of owner: JsonObject)
   {
      owner[key] = .array(JsonArray((owner.array(key)?.items ?? []) + [row]))
   }

   /// The scenario without a row of a table, or nil when there is none.
   static func removing(_ row: Int, _ table: Table, from old: JsonObject, party index: Int) -> JsonObject?
   {
      let made = old.copy()
      let owner = table == .members ? party(made, index).flatMap { has_own_members($0) ? $0 : nil } : made

      guard let list = owner?.array(table.rawValue), list.items.indices.contains(row) else
      {
         return nil
      }

      list.items.remove(at: row)
      return made
   }
}
