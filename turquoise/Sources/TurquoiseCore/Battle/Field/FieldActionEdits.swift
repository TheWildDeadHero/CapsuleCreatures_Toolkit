/// What a party member can do on the field (Structure > Field actions). Changes run inside `BattleProject.edit`.
public enum FieldActionEdits
{
   private static let LABEL_KEY = "label"
   private static let REQUIRES_KEY = "requires"
   private static let TARGET_KEY = "target"
   private static let ASK_KEY = "ask"
   private static let PROMPT_KEY = "prompt"
   private static let SCRIPT_KEY = "script"
   private static let DEFAULT_ASK = true
   private static let RENAME_LABEL = "Rename field action"
   private static let IN_SCRIPTS = GameScripts.Statement(word: "field_action", kinds: ["available"])

   /// What an action can be used on; the first is an action of the menu, used anywhere.
   public static let TARGETS = FieldActions.TARGET_KINDS
   public static let MENU_TARGET = FieldActions.TARGET_KINDS[0]
   public static let MAX_PROMPT = FieldActions.MAX_PROMPT_CHARS

   /// The variable an action's script reads its member from.
   public static let MEMBER_VARIABLE = ScriptCompiler.FieldNames.MEMBER

   /// The world's list of each target's names.
   private static let WORLD_LISTS = ["behavior": "behaviors", "object": "object_kinds", "tag": "map_tags"]

   static let RECORDS = NamedRecords(key: FieldActions.FIELD_ACTIONS_KEY, singular: "field action",
                                     most: FieldActions.MAX_FIELD_ACTIONS) { project in
      let given = project.data_of(FieldActions.FIELD_ACTIONS_KEY)[FieldActions.FIELD_ACTIONS_KEY]
      _ = try FieldActions.records(Manifests.strip(given), BattleProject.STRUCTURE_PLACE)
   }

   /// An action with the engine's values for what it leaves out.
   public struct Row
   {
      public let index: Int
      public let name: String

      /// What menus show.
      public let label: String

      /// What the member must fulfil; empty for any member.
      public let requires: String

      /// What it is used on: the kind, and the name.
      public let target: String
      public let target_name: String

      /// Whether it asks first, and the question.
      public let ask: Bool
      public let prompt: String
      public let script: String

      /// The script that asks and then runs `script`; empty for an action that does not ask.
      public let ask_script: String
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func names(_ project: BattleProject) -> [String] { RECORDS.names(project) }

   private static func target(of action: JsonObject) -> (kind: String, name: String)
   {
      guard let target = action.child(TARGET_KEY), target.count == 1, let kind = target.keys.first else
      {
         return (MENU_TARGET, "")
      }

      return (kind, target[kind].words)
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      return RECORDS.records(project).enumerated().map { index, action in
         let name = action.text(NamedRecords.NAME_KEY)!
         let label = action.get(LABEL_KEY, missing: .string(name)).words
         let ask = action.get(ASK_KEY, missing: .bool(DEFAULT_ASK)).is_truthy
         let question = FieldActions.DEFAULT_PROMPT.replacingOccurrences(of: "{label}", with: label)
         let target = target(of: action)
         return Row(index: index, name: name, label: label, requires: action.text(REQUIRES_KEY) ?? "",
                    target: target.kind, target_name: target.name, ask: ask,
                    prompt: action.text(PROMPT_KEY) ?? question, script: action.get(SCRIPT_KEY, missing: "").words,
                    ask_script: ask ? FieldActions.ASK_SCRIPT_PREFIX + name : "")
      }
   }

   /// What is wrong with the records alone, or nil; `requirement_problem` checks what they require.
   public static func problem(_ project: BattleProject) -> String? { RECORDS.problem(project) }

   /// The names a target of a kind may have: the world's, and those the actions name already.
   public static func target_choices(_ project: BattleProject, _ kind: String) -> [String]
   {
      guard kind != MENU_TARGET else
      {
         return []
      }

      var names = WORLD_LISTS[kind].flatMap { BattleGameWorld(project)?.world.lists[$0] } ?? []

      for target in RECORDS.records(project).map(target(of:)) where target.kind == kind && !names.contains(target.name)
      {
         names.append(target.name)
      }

      return names
   }

   /// The game's scripts, flags and variables, by "script", "flag" and "var".
   public static func script_names(_ project: BattleProject) -> [String: [String]]
   {
      let names = GameScripts(project)?.names ?? [:]
      return Dictionary(uniqueKeysWithValues: GameScripts.Kind.allCases.map { ($0.rawValue, names[$0] ?? []) })
   }

   private static func sorted(_ words: [String]) -> [String]
   {
      return words.sorted { $0.unicodeScalars.lexicographicallyPrecedes($1.unicodeScalars) }
   }

   /// What a requirement may read: the member, its passive, and the game's flags and variables.
   public static func requirement_words(_ project: BattleProject) -> [String]
   {
      var words: [String] = []

      if let compiled = try? project.compiled()
      {
         let prefixes = FieldActions.GAME_REF_KINDS.map { "\($0)." }
         let read = compiled.transform.scope.ranges.keys
         words = sorted(read.filter { word in !prefixes.contains(where: word.hasPrefix) })
         words += sorted(compiled.names["moves"].map(FieldActions.move_word).filter { !words.contains($0) })
         words += sorted(compiled.names["passives"].map(FieldActions.passive_word))
         words += words.contains(FieldActions.PASSIVE_INPUT) ? [] : [FieldActions.PASSIVE_INPUT]
      }

      let names = GameScripts(project)?.names ?? [:]
      return words + [GameScripts.Kind.flag, .var].flatMap { kind in
         (names[kind] ?? []).map { "\(kind.rawValue).\($0)" }
      }
   }

   /// What is wrong with a requirement for an action, with the whole battle data as it is now; nil for nothing.
   public static func requirement_problem(_ project: BattleProject, _ name: String, _ text: String) -> String?
   {
      let given = RECORDS.records(project).filter { $0.text(NamedRecords.NAME_KEY) == name }
      let before = given.map { Array($0.entries) }
      given.forEach { $0.set(REQUIRES_KEY, text.is_blank ? .none : .some(.string(text))) }
      let problem = project.problem_now()

      for (action, entries) in zip(given, before)
      {
         // Everything goes back to its place.
         action.keys.forEach { action.remove($0) }
         entries.forEach { action[$0.0] = $0.1 }
      }

      if let problem
      {
         return problem
      }

      guard let declared = GameScripts(project)?.declared else
      {
         return nil
      }

      let unknown = FieldActions.game_refs([text]).first { reference in
         GameScripts.Kind(rawValue: reference.kind).flatMap { declared[$0] }?.contains(reference.name) != true
      }

      return unknown.map { "a requirement reads \($0.input), which the scripts do not declare" }
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   /// Which member of a party would do each action: its place, or nil when none can.
   /// - Parameter game: values of the game's flags and variables ("flag.NAME", "var.NAME"); the others are 0.
   public static func preview(_ project: BattleProject, _ party: [JsonObject],
                              game: [String: Int] = [:]) throws -> OrderedMap<String, Int?>
   {
      let compiled = try project.compiled()
      let members = party.map { CreaturePreview(compiled, $0) }
      return OrderedMap(try compiled.field_actions.actions.map { action in
         (action.name, try members.firstIndex { try $0.can_do(action, game: game) })
      })
   }

   /// The members of a party as records for `preview`. One without moves of its own knows those it has learnt by its
   /// level.
   public static func party_records(_ project: BattleProject, _ party: String) throws -> [JsonObject]
   {
      guard let found = project.rows("parties").first(where: { $0.text(NamedRecords.NAME_KEY) == party }) else
      {
         throw DocumentError("no party \(JsonText.repr(party))")
      }

      return found.objects("members").map { member in
         let level = member.get("level", missing: 1).whole ?? 0
         var moves = member.array("moves")?.texts

         if moves == nil
         {
            let species = project.rows("species").first { $0[NamedRecords.NAME_KEY] == member["species"] }
            let learnt = species?.array("learnset")?.arrays.filter { $0.count == LEARNT_LENGTH } ?? []
            moves = learnt.filter { ($0.items[0].whole ?? 0) <= level }.compactMap(\.items[1].text)
         }

         return JsonObject([("species", member["species"]), ("level", .int(level)), ("moves", .strings(moves ?? []))])
      }
   }

   /// An entry of a learnset is a level and a move.
   private static let LEARNT_LENGTH = 2

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func check_script(_ given: String) throws -> Json
   {
      guard !given.is_blank else
      {
         throw DocumentError("a field action needs the script it runs")
      }

      return .string(given.trimmed)
   }

   /// A target as an action holds it; nil for one of the menu.
   private static func target(_ kind: String, _ given: String?) throws -> Json?
   {
      guard TARGETS.contains(kind) else
      {
         throw DocumentError("target: one of \(BattleChecks.listed(TARGETS)) (got \(JsonText.repr(kind)))")
      }

      guard kind != MENU_TARGET else
      {
         return .none
      }

      guard let name = given?.trimmed, !name.isEmpty else
      {
         throw DocumentError("a \(kind) target needs a name")
      }

      return .some(.object(JsonObject([(kind, .string(name))])))
   }

   /// Adds an action that asks first and that any member can do.
   public static func add(_ project: BattleProject, _ given: String, script: String, target kind: String = MENU_TARGET,
                          target_name: String? = nil, at index: Int? = nil) throws
   {
      let action = JsonObject([(NamedRecords.NAME_KEY, .string(try RECORDS.check_name(project, given)))])
      try RECORDS.check_room(project)
      action.set(TARGET_KEY, try target(kind, target_name))
      action[SCRIPT_KEY] = try check_script(script)
      try RECORDS.insert(project, action, at: index)
   }

   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      try RECORDS.remove(project, name, users: [])
   }

   /// Renames an action; the game's scripts follow. Says where.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> [String]
   {
      let new = try RECORDS.check_name(project, given, current: old)
      let renamed = try RECORDS.record(project, old)
      try RECORDS.guarded(project) { renamed[NamedRecords.NAME_KEY] = .string(new) }
      return try GameScripts.follow(project, IN_SCRIPTS, old, to: new, label: RENAME_LABEL)
   }

   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      try RECORDS.move(project, name, by: delta)
   }

   /// Sets what menus show; empty for the name.
   public static func set_label(_ project: BattleProject, _ name: String, _ label: String) throws
   {
      try RECORDS.set_label(project, name, label)
   }

   /// Sets what a member must fulfil; empty for any member.
   public static func set_requires(_ project: BattleProject, _ name: String, _ given: String) throws
   {
      let text = given.trimmed

      if let problem = requirement_problem(project, name, text)
      {
         throw DocumentError(problem)
      }

      try RECORDS.set(project, name, REQUIRES_KEY, text.isEmpty ? .none : .some(.string(text)))
   }

   /// Sets what an action is used on.
   public static func set_target(_ project: BattleProject, _ name: String, _ kind: String,
                                 _ target_name: String? = nil) throws
   {
      let action = try RECORDS.record(project, name)
      let target = try target(kind, target_name)

      try RECORDS.guarded(project) {
         action.remove(TARGET_KEY)
         action.set(TARGET_KEY, target)
      }
   }

   /// Sets whether an action asks first.
   public static func set_ask(_ project: BattleProject, _ name: String, _ ask: Bool) throws
   {
      try RECORDS.set_flag(project, name, ASK_KEY, ask, own: DEFAULT_ASK)
   }

   /// Sets the question; empty for the engine's own.
   public static func set_prompt(_ project: BattleProject, _ name: String, _ given: String) throws
   {
      let prompt = given.trimmed

      guard prompt.unicodeScalars.count <= MAX_PROMPT else
      {
         throw DocumentError("a prompt is at most \(MAX_PROMPT) letters")
      }

      try RECORDS.set(project, name, PROMPT_KEY, prompt.isEmpty ? .none : .some(.string(prompt)))
   }

   /// Sets the script an action runs.
   public static func set_script(_ project: BattleProject, _ name: String, _ script: String) throws
   {
      try RECORDS.set(project, name, SCRIPT_KEY, check_script(script))
   }
}
