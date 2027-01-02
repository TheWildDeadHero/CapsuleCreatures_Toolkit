import Foundation

/// Finds, makes and changes screen plans: files that hold a full-screen scene's layers, palettes, windows and sprites.
/// Run the changes inside an edit of the plan's document.
enum ScreenPlans
{
   static let SCHEMA = "capsule.screen-plan/1"
   static let SUFFIX = ".screen.json"

   /// The transitions a screen has, with what a new plan sets them to.
   static let TRANSITIONS: [(key: String, missing: String)] =
      [("open", "to_black"), ("in", "from_black"), ("out", "to_black")]

   /// The layers each display mode shows, and those of them that turn and scale.
   static let LAYERS = [[0, 1, 2, 3], [0, 1, 2], [2, 3]]
   static let TURNING = [[], [2], [2, 3]]

   /// The folder beside the manifest new plans go to.
   private static let FOLDER = "screens"
   private static let ASSETS = "assets"
   private static let DEFAULT_ASSETS = "../assets.json"
   private static let NAME = "name"
   private static let MODE = "mode"
   private static let STEPS = "steps"
   private static let FADES = "transitions"
   private static let STYLE = "fade_style"

   // -- files --------------------------------------------------------------------------------------------------------

   /// The plans beside a manifest and in its folder for screens that name it.
   static func files(of manifest: String) -> [String]
   {
      let folder = Files.folder(of: manifest)

      return [folder, Files.join(folder, FOLDER)].flatMap { folder in
         ((try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []).filter { $0.hasSuffix(SUFFIX) }.sorted()
            .map { Files.full_path(Files.join(folder, $0)) }
      }.filter { path in
         guard let data = (try? JsonText.load(path)), data.text("schema") == SCHEMA else
         {
            return false
         }

         return Files.full_path(Files.join(Files.folder(of: path), data[ASSETS].words)) == Files.full_path(manifest)
      }
   }

   static func open(_ path: String) throws -> Document
   {
      do
      {
         return try Document.open(path, schema: SCHEMA)
      }
      catch
      {
         throw DocumentError("cannot read \(path): \(words(for: error))")
      }
   }

   /// Writes a new plan for a manifest.
   static func create(for manifest: String, _ name: String, _ rules: PlanRules) throws -> Document
   {
      try check_name(.string(name))
      let path = Files.join(Files.folder(of: manifest), "\(FOLDER)/\(name)\(SUFFIX)")

      guard !Files.exists(path) else
      {
         throw DocumentError("\(Files.name(of: path)) exists")
      }

      let lists = PlanSection.allCases.map { ($0.rawValue, Json.array(JsonArray())) }
      let data = JsonObject([("schema", .string(SCHEMA)), (NAME, .string(name)),
                             (ASSETS, .string("../" + Files.name(of: manifest))), (MODE, 0)] + lists +
                            [(STEPS, .strings(rules.default_steps)), (FADES, .object(new_transitions()))])
      try JsonText.save(path, .object(data))
      return try open(path)
   }

   private static func new_transitions() -> JsonObject
   {
      return JsonObject(TRANSITIONS.map { ($0.key, .string($0.missing)) })
   }

   /// The manifest a plan draws from.
   static func manifest(of plan: Document) -> String
   {
      let assets = plan.data.get(ASSETS, missing: .string(DEFAULT_ASSETS)).words
      return Files.full_path(Files.join(Files.folder(of: plan.path), assets))
   }

   static func check_name(_ name: Json) throws
   {
      guard name.text.map(PlanField.is_name) == true else
      {
         throw DocumentError("a plan's name is snake_case (letters, digits, _), got \(JsonText.repr(name))")
      }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   static func name(_ plan: JsonObject) -> String { plan[NAME].text ?? "" }
   static func mode(_ plan: JsonObject) -> Int { plan.integer(MODE) ?? 0 }
   static func steps(_ plan: JsonObject, _ rules: PlanRules) -> [String]
   {
      return plan.has(STEPS) ? (plan.array(STEPS)?.items ?? []).map(\.words) : rules.default_steps
   }

   static func items(_ plan: JsonObject, _ section: PlanSection) -> [PlanItem]
   {
      return plan.objects(section.rawValue).map { PlanItem(section: section, data: $0) }
   }

   static func transition(_ plan: JsonObject, _ which: String) -> Json
   {
      let missing = Json.string(TRANSITIONS.first { $0.key == which }?.missing ?? "")
      return plan.child(FADES)?.get(which, missing: missing) ?? missing
   }

   /// How the plan's fades step: the engine's way, unless it says otherwise.
   static func style(_ plan: JsonObject, _ rules: PlanRules) -> FadeStyle
   {
      return rules.default_style.with(plan.child(STYLE))
   }

   /// The levels of one of the plan's transitions, call by call; none without a fade.
   static func levels(_ plan: JsonObject, _ which: String, _ rules: PlanRules) throws -> [ScreenFade.Level]
   {
      return try ScreenFade.read(transition(plan, which))?.levels(style(plan, rules)) ?? []
   }

   // -- items --------------------------------------------------------------------------------------------------------

   private static func list(_ plan: Document, _ section: PlanSection) throws -> JsonArray
   {
      guard !plan.data.has(section.rawValue) || plan.data.array(section.rawValue) != nil else
      {
         throw DocumentError("\(section.rawValue) is not a list; fix the file by hand")
      }

      return plan.data.array_or_new(section.rawValue)
   }

   private static func item(_ plan: Document, _ section: PlanSection, _ index: Int,
                            counts: Bool = true) throws -> JsonArray
   {
      let items = try list(plan, section)

      guard items.items.indices.contains(index) else
      {
         let count = counts ? " (it has \(items.count))" : ""
         throw DocumentError("\(section.rawValue) has no item \(index)\(count)")
      }

      return items
   }

   /// Adds an item at the end of a list. A layer gets the first free number, a sheet the next tag.
   /// - Returns: its place.
   @discardableResult
   static func add(_ plan: Document, _ section: PlanSection, _ fields: [(String, Json)],
                   _ rules: PlanRules) throws -> Int
   {
      let items = try list(plan, section)
      let there = self.items(plan.data, section)
      let given = JsonObject(fields)

      if section == .layers && !given.has("bg")
      {
         let taken = Set(there.filter { !$0.flag("later") }.map { $0.number("bg") })
         let free = (0..<PlanField.LAYERS).first { !taken.contains($0) } ?? 0
         given["bg"] = .int(free)
         given["screen_block"] = given.get("screen_block", missing: .int(PlanField.SCREEN_BLOCKS - 1 - free))
      }

      if section == .sheets && !given.has("tag")
      {
         given["tag"] = .int((there.map { $0.number("tag") }.max() ?? 0) + 1)
      }

      let made = JsonObject((PlanField.ALL[section] ?? []).map { ($0.key, $0.missing) })

      for (key, value) in given.entries
      {
         made[key] = try PlanField.find(section, key).checked(value, rules)
      }

      items.items.append(.object(made))
      return items.count - 1
   }

   static func set(_ plan: Document, _ section: PlanSection, _ index: Int, _ fields: [(String, Json)],
                   _ rules: PlanRules) throws
   {
      let items = try item(plan, section, index)
      let checked = try fields.map { ($0, try PlanField.find(section, $0).checked($1, rules)) }
      checked.forEach { items.items[index].object?[$0] = $1 }
   }

   static func remove(_ plan: Document, _ section: PlanSection, _ index: Int) throws
   {
      try item(plan, section, index, counts: false).items.remove(at: index)
   }

   /// Moves an item in its list, whose order is the one things are loaded in. At the end it stays.
   /// - Returns: its new place.
   @discardableResult
   static func move(_ plan: Document, _ section: PlanSection, _ index: Int, by step: Int) throws -> Int
   {
      let items = try list(plan, section)
      let to = index + step

      guard items.items.indices.contains(index), items.items.indices.contains(to) else
      {
         return index
      }

      items.items.swapAt(index, to)
      return to
   }

   // -- the plan -----------------------------------------------------------------------------------------------------

   static func set_name(_ plan: Document, _ name: String) throws
   {
      try check_name(.string(name))
      plan.data[NAME] = .string(name)
   }

   static func set_mode(_ plan: Document, _ mode: Int) throws
   {
      guard LAYERS.indices.contains(mode) else
      {
         throw DocumentError("mode is 0-\(LAYERS.count - 1)")
      }

      plan.data[MODE] = .int(mode)
   }

   /// Sets what the screen does in each frame, in order.
   static func set_steps(_ plan: Document, _ steps: [String], _ rules: PlanRules) throws
   {
      let known = rules.steps.map(\.word)
      let unknown = steps.filter { !known.contains($0) }

      guard unknown.isEmpty else
      {
         throw DocumentError("unknown steps \(unknown.joined(separator: ", ")) (known: " +
                             "\(known.joined(separator: ", ")))")
      }

      guard steps.count <= rules.most_steps else
      {
         throw DocumentError("\(steps.count) steps; a screen's frame has at most \(rules.most_steps)")
      }

      plan.data[STEPS] = .strings(steps)
   }

   static func set_transition(_ plan: Document, _ which: String, _ value: Json) throws
   {
      _ = try ScreenFade.read(value)

      if !plan.data.has(FADES)
      {
         plan.data[FADES] = .object(new_transitions())
      }

      plan.data.child(FADES)?[which] = value
   }
}
