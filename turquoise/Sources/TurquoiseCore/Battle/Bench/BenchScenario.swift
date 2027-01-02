import Foundation

/// The game's bench scenarios: test battles saved as files in its bench folder. A scenario is a document of its own;
/// the project keeps the open ones, so renames follow into them.
public enum BenchScenario
{
   static let FOLDER = "bench"
   static let SUFFIX = ".json"
   private static let EXPECTED_SUFFIX = ".expected.txt"
   private static let EXPECT_KEY = "expect"
   private static let SAVE_EXPECTED_LABEL = "Save as expected"

   /// The seed of a new scenario.
   public static let DEFAULT_SEED = 1
   private static let PLAYER_SIDE = 0
   static let FOE_SIDE = 1

   // -- places -------------------------------------------------------------------------------------------------------

   /// The folder of the game the battle data belongs to, or the battle manifest's own folder when it is in none.
   static func game_folder(_ project: BattleProject) -> String
   {
      return ProjectManifest.find(for: project.battle.path).map { Files.folder(of: Files.folder(of: $0)) } ??
             Files.folder(of: project.battle.path)
   }

   /// Where the game's scenarios are.
   public static func folder(_ project: BattleProject) -> String { Files.join(game_folder(project), FOLDER) }

   /// A file's name as the pages show it: its path from the game's folder, or the full one outside it.
   public static func relative_name(_ project: BattleProject, _ path: String) -> String
   {
      let relative = Files.relative(path, to: game_folder(project))
      return relative.hasPrefix("../") ? Files.full_path(path) : relative
   }

   private static func content(_ path: String) -> Json?
   {
      return (try? Files.read(path)).flatMap { try? JsonText.parse(String(decoding: $0, as: UTF8.self)) }
   }

   /// The game's scenario files, by name. One that cannot be read is listed too, so its problem can be seen.
   public static func paths(_ project: BattleProject) -> [String]
   {
      let folder = folder(project)
      let names = (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []

      return names.filter { $0.hasSuffix(SUFFIX) }.sorted().map { Files.join(folder, $0) }.filter { path in
         content(path).map { $0.object?.text("schema") == BenchLanguage.SCHEMA } ?? true
      }
   }

   // -- opening ------------------------------------------------------------------------------------------------------

   /// Opens a scenario file as a document.
   static func open(_ path: String) throws -> Document
   {
      do
      {
         return try Document.open(path, schema: BenchLanguage.SCHEMA)
      }
      catch
      {
         throw DocumentError("\(Files.name(of: path)): \(TurquoiseCore.words(for: error))")
      }
   }

   /// A new scenario: the player's party and the foe's, each a party of the battle data. Without parties the player
   /// gets the data's first and the foe its second, or a creature nobody owns.
   /// - Parameter parties: the names of at most two parties.
   public static func new(_ project: BattleProject, _ name: String, format: String? = nil, parties: [String]? = nil,
                          seed: Int = DEFAULT_SEED) throws -> JsonObject
   {
      let (formats, known) = (project.names_of("formats"), project.names_of("parties"))

      if let format, !formats.contains(format)
      {
         throw DocumentError("no format \(JsonText.repr(format)) (formats: \(BattleEditing.listed(formats)))")
      }

      let picked = parties ?? Array(known.prefix(FOE_SIDE + 1))

      if let unknown = picked.first(where: { !known.contains($0) })
      {
         throw DocumentError("no party \(JsonText.repr(unknown)) in the battle data (parties: " +
                             "\(BattleEditing.listed(known)))")
      }

      guard picked.count <= FOE_SIDE + 1 else
      {
         throw DocumentError("a new scenario takes at most two parties: the player's and the foe's")
      }

      let made = JsonObject([("schema", .string(BenchLanguage.SCHEMA)), ("name", .string(name))])
      made.set("format", format.map(Json.string))
      made["seed"] = .int(seed)
      let rows = try [PLAYER_SIDE, FOE_SIDE].map { side in
         let controller = side == PLAYER_SIDE ? BenchLanguage.PLAYER_CONTROLLER : BenchLanguage.CONTROLLERS[0]
         let row = JsonObject([("side", .int(side)), ("controller", .string(controller))])

         if picked.indices.contains(side)
         {
            row["data"] = .string(picked[side])
         }
         else if let species = project.names_of("species").first
         {
            row.set("flags", side == FOE_SIDE ? .some(.strings([BenchLanguage.UNOWNED_FLAG])) : .none)
            let member = JsonObject([("species", .string(species)), ("level", .int(new_member_level(project)))])
            row["members"] = .array(JsonArray([.object(member)]))
         }
         else
         {
            throw DocumentError("the battle data has no species to put in a scenario")
         }

         return Json.object(row)
      }

      made["parties"] = .array(JsonArray(rows))
      let problems = BenchShape.problems(.object(made))

      guard problems.isEmpty else
      {
         throw DocumentError(problems.joined(separator: "; "))
      }

      return made
   }

   /// Writes a new scenario to the game's bench folder, and keeps it open in the project.
   @discardableResult
   public static func create(_ project: BattleProject, _ name: String, format: String? = nil,
                             parties: [String]? = nil, seed: Int = DEFAULT_SEED) throws -> Document
   {
      var stem = name.trimmed

      guard !stem.isEmpty, !stem.contains("/"), !stem.hasPrefix(".") else
      {
         throw DocumentError("\(JsonText.repr(name)): a scenario name is a plain file name (no folders)")
      }

      if stem.hasSuffix(SUFFIX)
      {
         stem.removeLast(SUFFIX.count)
      }

      let path = Files.join(folder(project), stem + SUFFIX)

      guard !Files.exists(path) else
      {
         throw DocumentError("\(relative_name(project, path)) already exists")
      }

      let content = try new(project, stem, format: format, parties: parties, seed: seed)
      try Document(data: content, path: path, schema: BenchLanguage.SCHEMA).save()
      return try project.scenario(path)
   }

   /// The level of a member the bench adds: the last member's of a scenario's party, else that of the battle data's
   /// first party, else the highest level.
   public static func new_member_level(_ project: BattleProject, _ scenario: JsonObject? = nil,
                                       party: Int? = nil) -> Int
   {
      var levels: [Json] = []

      if let party, let parties = scenario?.array("parties"), parties.items.indices.contains(party)
      {
         levels += (parties[party].object?.objects("members") ?? []).reversed().map { $0["level"] }
      }

      levels += project.rows("parties").first?.objects("members").map { $0["level"] } ?? []
      let highest = project.level_max
      return max(1, min(highest, levels.compactMap(\.integer).first ?? highest))
   }

   // -- checking -----------------------------------------------------------------------------------------------------

   /// The members whose passive slot the structure does not have.
   private static func slot_problems(_ scenario: JsonObject, _ project: BattleProject) -> [String]
   {
      let names = PassiveSlotEdits.names(project)
      let key = BenchLanguage.SLOT_KEY

      return (scenario.array("parties")?.items ?? []).enumerated().flatMap { index, party in
         (party.object?.array("members")?.items ?? []).enumerated().compactMap { number, member in
            member.object?.integer(key).flatMap { slot in
               names.indices.contains(slot) ? nil :
                  "parties[\(index)].members[\(number)].\(key): 0 to \(names.count - 1) (the passive slots " +
                  "\(BattleChecks.listed(names)))"
            }
         }
      }
   }

   /// A scenario's problems: its shape and, when that is right and a project is given, the names it uses.
   public static func problems(_ scenario: Json, _ project: BattleProject? = nil) -> [String]
   {
      let problems = BenchShape.problems(scenario)

      guard problems.isEmpty, let project, let scenario = scenario.object else
      {
         return problems
      }

      let found = (try? project.compiled()).map { BenchNames.problems(scenario, $0) } ?? []

      // A place the compiled data's check told of already is not told of twice.
      let unknown = BenchNames.unknown(scenario, project).filter { place, _ in
         !found.contains { $0 == place || $0.hasPrefix(place + ".") || $0.hasPrefix(place + ":") }
      }

      return found + unknown.map { "\($0.place): \($0.text)" } + slot_problems(scenario, project)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Replaces a scenario's content. Call it inside the document's `edit`. Says whether something changed.
   @discardableResult
   public static func set(_ document: Document, _ given: JsonObject) -> Bool
   {
      let new = given.copy()
      new["schema"] = .string(BenchLanguage.SCHEMA)

      guard new != document.data else
      {
         return false
      }

      document.data.keys.forEach(document.data.remove)
      new.entries.forEach { document.data[$0] = $1 }
      return true
   }

   /// Whether a scenario's transcript shows the owner texts of the effect logic.
   public static func shows_owner_texts(_ scenario: JsonObject) -> Bool
   {
      return scenario[BenchLanguage.OWNER_TEXTS_KEY].flag == true
   }

   /// Turns a scenario's owner texts on or off. Call it inside the document's `edit`. Says whether something changed.
   @discardableResult
   public static func set_owner_texts(_ document: Document, _ on: Bool) -> Bool
   {
      guard shows_owner_texts(document.data) != on else
      {
         return false
      }

      document.data.set(BenchLanguage.OWNER_TEXTS_KEY, on ? .some(true) : .none)
      return true
   }

   /// The generator a scenario's expected transcript was made with.
   public static func generator(_ scenario: JsonObject) -> String
   {
      let given = scenario["rng"]
      return BenchLanguage.is_generator_name(given) ? given.words : BenchLanguage.DEFAULT_RNG
   }

   /// The traces a scenario asks for.
   public static func traces(_ scenario: JsonObject) -> [String]
   {
      return BenchLanguage.TRACES.filter { scenario.child("trace")?[$0].flag == true }
   }

   // -- the expected transcript --------------------------------------------------------------------------------------

   /// The file of a scenario's expected transcript, or nil when it names none.
   public static func expected_path(_ document: Document) -> String?
   {
      return document.data.text(EXPECT_KEY).map { Files.join(Files.folder(of: document.path), $0) }
   }

   /// A scenario's expected transcript, or nil when there is none.
   public static func expected_text(_ document: Document) throws -> String?
   {
      guard let path = expected_path(document), Files.exists(path) else
      {
         return nil
      }

      return String(decoding: try Files.read(path), as: UTF8.self)
   }

   /// Saves a transcript as the scenario's expected one, beside the scenario, and saves the scenario. Returns the
   /// file.
   @discardableResult
   public static func save_expected(_ document: Document, _ transcript: String) throws -> String
   {
      let name = Files.name(of: document.path)
      let stem = name.hasSuffix(SUFFIX) ? String(name.dropLast(SUFFIX.count)) : name
      let relative = document.data.text(EXPECT_KEY) ?? stem + EXPECTED_SUFFIX
      let path = Files.join(Files.folder(of: document.path), relative)
      try Files.write(path, Array(transcript.utf8))

      if document.data.text(EXPECT_KEY) != relative
      {
         try document.edit(SAVE_EXPECTED_LABEL) { document.data[EXPECT_KEY] = .string(relative) }
      }

      if document.dirty
      {
         try document.save()
      }

      return path
   }

   /// What differs between an expected transcript and a run's: the first line that does; nothing when they are equal.
   public static func differences(_ expected: String, _ transcript: String, _ name: String = "expected") -> [String]
   {
      guard expected != transcript else
      {
         return []
      }

      let (wanted, got) = (BenchText.lines(expected), BenchText.lines(transcript))

      func line(_ lines: [String], _ index: Int) -> String { lines.indices.contains(index) ? lines[index] : "<end>" }

      let first = (0..<max(wanted.count, got.count)).first { line(wanted, $0) != line(got, $0) }

      return [first.map { "\(name):\($0 + 1)\n  expected: \(line(wanted, $0))\n  bench:    \(line(got, $0))" } ??
              "\(name): differs only in line endings"]
   }
}
