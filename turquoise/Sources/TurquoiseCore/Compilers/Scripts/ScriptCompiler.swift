/// Compiles a game's scripts (the engine's tools/script_compiler.py) for checks: every error and warning a build would
/// give, and the sizes. `+Values`, `+Statements`, `+Games`, `+Fields` and `+Bank` hold its parts.
public final class ScriptCompiler
{
   /// What a compile reads besides the manifest and the sources' buffers.
   public struct Inputs
   {
      /// Reads a source by its path in the manifest.
      public var source: (String) throws -> String

      /// The game's code page.
      public var page: CodePage

      /// The kinds of the game's assets by key, or nil without an asset manifest.
      public var assets: [UInt32: String]?
      public var world: ScriptWorld?

      /// The game's battle manifest; it is asked only when the manifest names one.
      public var battle: () throws -> ScriptBattle

      /// The roles of the game's record layout; it is asked only when the manifest names one instead of a battle.
      public var record_layout: () throws -> ScriptBattle

      /// The game's bestiary, or nil without one.
      public var bestiary: () throws -> ScriptBestiary?

      public init(page: CodePage, source: @escaping (String) throws -> String)
      {
         self.page = page
         self.source = source
         battle = { ScriptBattle() }
         record_layout = { ScriptBattle() }
         bestiary = { nil }
      }
   }

   /// What the statements of one script add up to.
   final class Flow
   {
      var calls: Set<String> = []

      /// Scripts it goes on in without a call.
      var jumps: Set<String> = []
      var waits = false
   }

   /// Marks a variable among the dependencies of triggers; so there are at most as many flags, and variables.
   static let VARIABLE_MARK = 0x8000
   static let MAX_WORD = 0xFFFF
   static let MAX_BYTE = 0xFF
   private static let MAX_MART_ITEMS = 0xFFFF
   private static let MAX_ROUTE_STEPS = 256
   static let LONG_RANGE = Int(Int32.min)...Int(Int32.max)

   let machine: ScriptMachine
   let language: ScriptLanguage
   let inputs: Inputs
   private let manifest: JsonObject

   /// All errors and warnings, in the order they were found.
   public private(set) var diagnostics: [ScriptDiagnostic] = []

   /// The compiled scripts, or nil when the manifest itself is wrong. With errors its content means nothing.
   public internal(set) var bank: ScriptBank?

   /// How often each command was written.
   public internal(set) var operation_counts: [String: Int] = [:]

   // The declarations by name, and the names in order.
   public private(set) var flags = OrderedMap<String, ScriptNode>()
   public private(set) var variables = OrderedMap<String, ScriptNode>()
   public private(set) var constants = OrderedMap<String, ScriptNode>()
   public private(set) var natives = OrderedMap<String, ScriptNode>()
   public private(set) var scripts = OrderedMap<String, ScriptNode>()
   public private(set) var maps = OrderedMap<String, ScriptNode>()
   public private(set) var movements = OrderedMap<String, ScriptNode>()
   public private(set) var marts = OrderedMap<String, ScriptNode>()
   public private(set) var route_steps = OrderedMap<String, ScriptNode>()

   var settings: ScriptSettings?
   var battle = ScriptBattle()
   var bestiary: ScriptBestiary?
   var placeholders: ScriptPlaceholders?
   var used: Set<ScriptName> = []

   var flag_ids: [String: Int] = [:]
   var variable_ids: [String: Int] = [:]
   var native_ids: [String: Int] = [:]
   var script_ids: [String: Int] = [:]

   var text_pool: [Int] = []
   private var text_places: [[Int]: Int] = [:]

   /// Whether the script being written uses its object's switches.
   var uses_self_switches = false

   private var places: [String: ScriptNode] = [:]
   private var capital_names: [String: ScriptNode] = [:]

   /// Compiles a game's scripts.
   /// - Parameter manifest: the scripts manifest.
   public init(_ manifest: JsonObject, _ language: ScriptLanguage, _ inputs: Inputs)
   {
      self.manifest = manifest
      self.language = language
      self.inputs = inputs
      machine = language.machine

      do
      {
         try run()
      }
      catch let error as ScriptError
      {
         diagnostics.append(ScriptDiagnostic(is_error: true, reason: error.reason, file: error.file, line: error.line,
                                             column: error.column))
      }
      catch
      {
         self.error(words(for: error))
      }
   }

   // -- diagnostics --------------------------------------------------------------------------------------------------

   private func report(is_error: Bool, _ reason: String, _ node: ScriptNode?, _ file: String?)
   {
      diagnostics.append(ScriptDiagnostic(is_error: is_error, reason: reason, file: file ?? node?.text("file") ?? "",
                                          line: node?.integer("line") ?? 0, column: node?.integer("col") ?? 0))
   }

   func error(_ reason: String, _ node: ScriptNode? = nil, file: String? = nil)
   {
      report(is_error: true, reason, node, file)
   }

   func warn(_ reason: String, _ node: ScriptNode? = nil) { report(is_error: false, reason, node, nil) }

   /// Runs what may fail with a message; then the message is an error at a node.
   func attempt<Value>(_ node: ScriptNode?, or other: Value, _ work: () throws -> Value) -> Value
   {
      do
      {
         return try work()
      }
      catch
      {
         self.error(words(for: error), node)
         return other
      }
   }

   // -- the run ------------------------------------------------------------------------------------------------------

   private func run() throws
   {
      let settings = try ScriptSettings(manifest, machine)
      self.settings = settings

      if !manifest["battle"].is_null
      {
         guard manifest.text("battle") != nil else
         {
            throw ScriptError("battle must name the game's battle manifest")
         }

         guard manifest["record_layout"].is_null else
         {
            throw ScriptError("a record layout is for a game without battle data: this manifest names \"battle\"")
         }

         battle = try inputs.battle()
      }

      guard manifest["bestiary"].is_null || manifest.text("bestiary") != nil else
      {
         throw ScriptError("bestiary must name the game's bestiary manifest")
      }

      bestiary = try inputs.bestiary()

      if manifest["battle"].is_null, !manifest["record_layout"].is_null
      {
         guard manifest.text("record_layout") != nil else
         {
            throw ScriptError("record_layout must name the game's record layout file")
         }

         battle = try inputs.record_layout()
      }

      let placeholders = try ScriptPlaceholders(manifest, page: inputs.page, battle)
      self.placeholders = placeholders

      var files = settings.sources.compactMap(parse)
      files += try implicit_declarations(uses_darkness: files.contains(where: ScriptCompiler.has_darkness))

      for items in files
      {
         declare(items)
      }

      number_declarations()
      try build_bank(settings, placeholders)
   }

   private func parse(_ path: String) -> [ScriptNode]?
   {
      let text: String

      do
      {
         text = try inputs.source(path)
      }
      catch let problem as MessageError
      {
         error(problem.message, file: path)
         return nil
      }
      catch let problem
      {
         error("cannot read \(path): \(words(for: problem))", file: path)
         return nil
      }

      do
      {
         return try declarations(text, path)
      }
      catch let problem as ScriptError
      {
         diagnostics.append(ScriptDiagnostic(is_error: true, reason: problem.reason, file: problem.file,
                                             line: problem.line, column: problem.column))
      }
      catch let problem
      {
         error(words(for: problem), file: path)
      }

      return nil
   }

   private func declarations(_ source: String, _ file: String) throws -> [ScriptNode]
   {
      var parser = try ScriptParser(source, file: file, language)
      let items = try parser.declarations()
      items.forEach { ScriptCompiler.stamp(.object($0), file) }
      return items
   }

   /// Notes the source in every node, for the messages.
   private static func stamp(_ value: Json, _ file: String)
   {
      value.array?.items.forEach { stamp($0, file) }

      if let node = value.object
      {
         node.entries.forEach { stamp($1, file) }
         node["file"] = .string(file)
      }
   }

   /// Whether a source changes the darkness somewhere.
   private static func has_darkness(_ items: [ScriptNode]) -> Bool
   {
      func holds(_ value: Json) -> Bool
      {
         return value.array?.items.contains(where: holds) == true ||
                value.object.map { $0.text("k") == "darkness" || $0.entries.contains { holds($1) } } == true
      }

      return items.contains { holds(.object($0)) }
   }

   // -- what the battle and world manifests declare ------------------------------------------------------------------

   private static func quoted(_ text: String) -> String
   {
      let escapes: [Character: String] = ["\\": "\\\\", "\"": "\\\"", "\n": "\\n"]
      return "\"" + text.map { escapes[$0] ?? String($0) }.joined() + "\""
   }

   /// The variables, flags and scripts that come with field effects, actions, flight points, eggs and calls.
   private func implicit_declarations(uses_darkness: Bool) throws -> [[ScriptNode]]
   {
      let battle_file = manifest.text("battle") ?? ""
      let permanent = language.lifetimes[0]
      var files: [[ScriptNode]] = []

      let add = { [self] (file: String, lines: [String]) in
         let items = try declarations(lines.joined(separator: "\n") + "\n", file)
         files.append(items)
         used.formUnion(items.compactMap { item in
            ScriptName.Kind(rawValue: item.text("k") ?? "").flatMap { kind in
               kind == .script ? nil : ScriptName(kind, item.text("name") ?? "")
            }
         })
      }

      if !battle.field_effects.isEmpty
      {
         try add("\(battle_file): field_effects", battle.field_effects.flatMap { effect in
            ["var \(effect.variable) : u16 \(permanent);"] +
            (effect.expiry.map { ["script \(effect.end_script) { msgbox \(ScriptCompiler.quoted($0)); close_msg; }"] } ?? [])
         })
      }

      let is_dark = inputs.world?.is_dark == true || uses_darkness
      let has_points = inputs.world?.flight_points.isEmpty == false

      if !battle.field_actions.isEmpty || has_points || inputs.world?.has_escape == true || is_dark
      {
         try add(field_action_file, field_declarations(is_dark: is_dark))
      }

      used.formUnion(requirements)

      if !battle.step_effects.isEmpty
      {
         let have_script = battle.step_effects.contains { $0.script != nil }
         try add("\(battle_file): step_effects", battle.step_effects.map {
            "var \($0.variable) : u16 \(permanent) 0..\($0.every - 1);"
         } + (have_script ? ["var \(StepNames.MEMBER) : u8 map;",
                             "var \(StepNames.OUTCOME) : u8 map 0..\(StepNames.LAST_OUTCOME);"] : []))
      }

      let names_file = battle_file.split(separator: ":").first.map(String.init) ?? ""

      if battle.eggs.has_eggs
      {
         try add("\(names_file): eggs", ["var \(ScriptBattle.Eggs.MEMBER) : u8 map;"])
      }

      if !battle.calls.lists.isEmpty
      {
         try add("\(names_file): calls", ["var \(ScriptBattle.Calls.METHOD) : u8 map;",
                                          "var \(ScriptBattle.Calls.CONTACT) : u8 map;"])
      }

      used.formUnion(inputs.world?.uses ?? [])
      return files
   }

   /// The variables of step effects' scripts.
   enum StepNames
   {
      static let MEMBER = "step_effect_member"
      static let OUTCOME = "step_effect_outcome"

      /// Nothing, hurt, survived, fainted.
      static let LAST_OUTCOME = 3
   }

   /// The variables of field actions, the escape point and the darkness.
   enum FieldNames
   {
      static let MEMBER = "field_action_member"
      static let ANSWER = "field_action_answer"
      static let ESCAPE = ["escape_map_hi", "escape_map_lo", "escape_x", "escape_y", "escape_facing"]
      static let DARKNESS = "map_darkness"
      static let FLIGHT_FLAG = "flight_"
   }

   /// How messages name where field actions and flight points stand.
   var field_action_file: String
   {
      let name = manifest.text("battle").flatMap { $0.isEmpty ? nil : $0 } ?? manifest.text("world")
      return "\(name ?? "None"): field_actions / flight_points"
   }

   /// A manifest's name as messages show it.
   func manifest_name(_ key: String) -> String { manifest.text(key) ?? "None" }

   /// How messages name where combination methods stand.
   var combine_file: String { "\(manifest.text("battle") ?? "None"): combine_methods" }

   /// The flags and variables that requirements of field actions and other expressions read.
   var requirements: [ScriptName]
   {
      return ScriptBattle.references(in: battle.field_actions.map(\.requirement) + battle.expressions)
   }

   private func field_declarations(is_dark: Bool) -> [String]
   {
      let permanent = language.lifetimes[0]
      let asking = battle.field_actions.filter { $0.question != nil }
      var lines: [String] = []

      if !battle.field_actions.isEmpty
      {
         lines.append("var \(FieldNames.MEMBER) : u8 map;")
      }

      if !asking.isEmpty
      {
         lines.append("var \(FieldNames.ANSWER) : u8 map 0..1;")
      }

      lines += asking.map {
         "script \($0.asking_script) { msg \(ScriptCompiler.quoted($0.question ?? "")); " +
         "yesno -> var(\(FieldNames.ANSWER)); close_msg; if var(\(FieldNames.ANSWER)) == 1 { call \($0.script); } }"
      }
      lines += inputs.world?.flight_points.map { "flag \(FieldNames.FLIGHT_FLAG)\($0.name) : \(permanent);" } ?? []

      if inputs.world?.has_escape == true
      {
         lines += FieldNames.ESCAPE.map { "var \($0) : u16 \(permanent);" }
      }

      if is_dark
      {
         // One more than the level, so 0 is the map's own; it lasts until the next map, also over a save.
         lines.append("var \(FieldNames.DARKNESS) : u8 map 0..\(MapFormat.MAX_DARKNESS + 1);")
      }

      return lines
   }

   // -- declarations -------------------------------------------------------------------------------------------------

   /// The part of a "when" that this game takes.
   func chosen(_ node: ScriptNode) -> [ScriptNode]
   {
      return node.objects(is_chosen(node) ? "body" : "other")
   }

   private func is_chosen(_ node: ScriptNode) -> Bool
   {
      let is_negated = node["negate"].is_truthy

      if let glitch = node.text("glitch")
      {
         guard let is_on = settings?.glitches[glitch] else
         {
            error("unknown glitch \(JsonText.repr(glitch)) (the manifest's glitches list each glitch the sources name)",
                  node)
            return !is_negated
         }

         return is_on != is_negated
      }

      let named = node.array("games")?.items ?? []

      if let games = settings?.games
      {
         for game in named where !games.contains(game)
         {
            error("unknown game \(JsonText.repr(game)) (games: \(games.map(SequenceValue.shown).joined(separator: ", ")))",
                  node)
         }
      }

      return named.contains(settings?.game ?? .null) != is_negated
   }

   private func declare(_ items: [ScriptNode])
   {
      for item in items
      {
         switch item.text("k")
         {
            case "when":
               declare(chosen(item))

            case "map_scripts":
               declare_map(item)

            default:
               declare_name(item)
         }
      }
   }

   /// The triggers of a map. Maps' names are apart from all others.
   private func declare_map(_ item: ScriptNode)
   {
      let name = item.text("name") ?? ""

      guard !maps.contains(name) else
      {
         error("map_scripts \(JsonText.repr(name)) appears twice", item)
         return
      }

      if let world = inputs.world, !world.maps.contains(name)
      {
         error("map \(JsonText.repr(name)) is not in the world", item)
      }

      maps[name] = item
   }

   private func declare_name(_ item: ScriptNode)
   {
      let name = item.text("name") ?? ""
      let place = { (node: ScriptNode) in "\(node.text("file") ?? ""):\(node.integer("line") ?? 0)" }

      if let other = places[name]
      {
         error("\(JsonText.repr(name)) is already declared at \(place(other))", item)
         return
      }

      let capitals = name.uppercased()

      if let other = capital_names[capitals]
      {
         error("\(JsonText.repr(name)) differs from \(JsonText.repr(other["name"])) (\(place(other))) only in case; the " +
               "IDs header names both \(capitals)", item)
         return
      }

      capital_names[capitals] = item
      places[name] = item

      switch item.text("k")
      {
         case "flag":
            flags[name] = item

         case "var":
            declare_variable(name, item)

         case "const":
            if !ScriptCompiler.LONG_RANGE.contains(item.integer("value") ?? 0)
            {
               error("constants must fit 32 bits", item)
            }

            constants[name] = item

         case "native":
            let most = machine.constant("kMaxNativeArgs")

            if item.texts("params").count > most
            {
               error("a native takes at most \(most) arguments", item)
            }

            natives[name] = item

         case "script":
            scripts[name] = item

         case "movement":
            movements[name] = item

         case "mart":
            if item.objects("items").count > ScriptCompiler.MAX_MART_ITEMS
            {
               error("a mart lists at most \(ScriptCompiler.MAX_MART_ITEMS) items", item)
            }

            marts[name] = item

         default:
            if route_steps.count == ScriptCompiler.MAX_ROUTE_STEPS
            {
               error("at most \(ScriptCompiler.MAX_ROUTE_STEPS) game route steps", item)
            }

            route_steps[name] = item
      }
   }

   private func declare_variable(_ name: String, _ item: ScriptNode)
   {
      let type = item.text("type") ?? ""
      let (bytes, highest) = ScriptLanguage.TYPES[type] ?? (0, 0)
      var range = [0, highest]

      if let given = item.array("range")?.integers
      {
         if given[0] < 0 || given[0] > given[1] || given[1] > highest
         {
            error("range \(given[0])..\(given[1]) does not fit \(type) (0..\(highest))", item)
         }

         range = given
      }

      item["width"] = .int(bytes)
      item["lo"] = .int(range[0])
      item["hi"] = .int(range[1])
      variables[name] = item
   }

   /// Numbers the flags lifetime by lifetime, everything else in order.
   private func number_declarations()
   {
      let numbered = { (names: [String]) in
         Dictionary(names.enumerated().map { ($1, $0) }, uniquingKeysWith: { first, _ in first })
      }
      flag_ids = numbered(language.lifetimes.flatMap(flags(lasting:)))
      variable_ids = numbered(variables.keys)
      native_ids = numbered(natives.keys)
      script_ids = numbered(scripts.keys)

      if max(flags.count, variables.count) > ScriptCompiler.VARIABLE_MARK
      {
         error("too many flags or variables (32,768 of each at most)")
      }
   }

   /// The flags of a lifetime.
   func flags(lasting lifetime: String) -> [String]
   {
      return flags.entries.filter { $1.text("lifetime") == lifetime }.map(\.0)
   }

   // -- texts --------------------------------------------------------------------------------------------------------

   /// Where a text's codes stand in the bank; equal texts share a place.
   func place(of codes: [Int]) -> Int
   {
      if let known = text_places[codes]
      {
         return known
      }

      let place = text_pool.count
      text_places[codes] = place
      text_pool += codes
      return place
   }
}
