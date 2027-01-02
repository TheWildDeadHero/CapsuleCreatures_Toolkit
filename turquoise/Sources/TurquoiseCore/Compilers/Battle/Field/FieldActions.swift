/// What a party member can do on the field (parts of the engine's tools/battlec/field.py).
public struct FieldActions
{
   public static let FIELD_ACTIONS_KEY = "field_actions"
   public static let TARGET_KINDS = ["none", "behavior", "object", "tag"]
   public static let MAX_FIELD_ACTIONS = 32
   public static let MAX_GAME_REFS = 64
   public static let MAX_PROMPT_CHARS = 120
   public static let DEFAULT_PROMPT = "Use {label}?"
   public static let ASK_SCRIPT_PREFIX = "field_action_ask_"
   public static let KNOWS_PREFIX = "knows."
   public static let PASSIVE_INPUT = "passive"
   public static let PASSIVE_PREFIX = "passive."
   public static let GAME_REF_KINDS = ["flag", "var"]
   static let FLAG_RANGE = ValueRange(0, 1)
   static let VAR_RANGE = ValueRange(0, Int(Int32.max))
   public static let NO_ACTION_RULE = BattleChecks.NONE16
   private static let KEYS: Set = ["name", "label", "requires", "target", "ask", "prompt", "script", "allow_eggs"]

   /// An action.
   public struct Action
   {
      public let name: String
      public let label: String
      public let requires: String?

      /// The target's kind and name.
      public let target: String
      public let target_name: String?

      public let ask: Bool
      public let prompt: String?
      public let script: String

      /// The number of its condition.
      public internal(set) var rule = NO_ACTION_RULE

      /// The question it shows.
      public var question: String { prompt ?? DEFAULT_PROMPT.replacing("{label}", with: label) }
   }

   /// A flag or variable of the game that a condition reads.
   public struct GameReference: Hashable
   {
      public let kind: String
      public let name: String

      /// How conditions name it.
      public var input: String { "\(kind).\(name)" }

      var range: ValueRange { kind == GAME_REF_KINDS[0] ? FLAG_RANGE : VAR_RANGE }
   }

   public private(set) var actions: [Action]
   public private(set) var first_rule = NO_ACTION_RULE
   public let refs: [GameReference]

   /// A move's input in a condition.
   public static func move_word(_ name: String) -> String
   {
      return KNOWS_PREFIX + BattleChecks.identifier(name).lowercased()
   }

   /// A passive's word in a condition.
   public static func passive_word(_ name: String) -> String
   {
      return PASSIVE_PREFIX + BattleChecks.identifier(name).lowercased()
   }

   /// Reads the actions without their conditions.
   static func records(_ value: Json, _ where_: String) throws -> [Action]
   {
      var found: [Action] = []

      for (index, value) in try FieldRules.entries(value, FIELD_ACTIONS_KEY, MAX_FIELD_ACTIONS, where_).enumerated()
      {
         found.append(try record(value, found.map(\.name), "\(where_): \(FIELD_ACTIONS_KEY)[\(index)]"))
      }

      return found
   }

   private static func record(_ value: Json, _ before: [String], _ where_: String) throws -> Action
   {
      let entry = try BattleChecks.keys(value, KEYS, where_)
      let name = try FieldRules.own_name(entry, before, where_)
      let label = try FieldRules.label(entry, name, where_)

      guard entry["requires"].is_null || entry.text("requires")?.is_blank == false else
      {
         throw ManifestError("\(where_).requires: an expression over a party member and the game state")
      }

      let (target, target_name) = try target(entry["target"], where_)
      let ask = try BattleChecks.flag(entry, "ask", true, where_)

      guard entry["prompt"].is_null || entry.short_text("prompt", MAX_PROMPT_CHARS) != nil else
      {
         throw ManifestError("\(where_).prompt: a question of 1 to \(MAX_PROMPT_CHARS) letters")
      }

      guard let script = entry.text("script"), !script.isEmpty else
      {
         throw ManifestError("\(where_).script: the script it runs")
      }

      return Action(name: name, label: label, requires: entry.text("requires"), target: target,
                    target_name: target_name, ask: ask, prompt: entry.text("prompt"), script: script)
   }

   private static func target(_ value: Json, _ where_: String) throws -> (String, String?)
   {
      guard !value.is_null else
      {
         return (TARGET_KINDS[0], nil)
      }

      let kinds = Array(TARGET_KINDS.dropFirst())
      let given = try BattleChecks.keys(value, Set(kinds), "\(where_).target")

      guard given.count == 1, let name = given.text(given.keys[0]), !name.isEmpty else
      {
         throw ManifestError("\(where_).target: one of {\(BattleChecks.listed(kinds)): NAME}, or null (a menu action)")
      }

      return (given.keys[0], name)
   }

   /// The flags and variables some expressions read, by first appearance.
   static func game_refs(_ texts: [String]) -> [GameReference]
   {
      return texts.flatMap { DottedNames.found(in: $0, parts_most: 2) }.compactMap { name in
         let parts = name.split(separator: ".", maxSplits: 1).map(String.init)
         return parts.count == 2 && GAME_REF_KINDS.contains(parts[0]) ? GameReference(kind: parts[0], name: parts[1])
                                                                      : nil
      }.distinct()
   }

   /// Reads the actions; their conditions join the growth conditions.
   /// - Parameter texts: other expressions that read the game's flags and variables.
   init(_ value: Json, _ growth: inout BattleGrowth, moves: [String], passives: [String], texts: [String],
        _ where_: String) throws
   {
      actions = try FieldActions.records(value, where_)
      refs = FieldActions.game_refs(actions.map { $0.requires ?? "" } + texts)

      guard refs.count <= FieldActions.MAX_GAME_REFS else
      {
         throw ManifestError("\(where_): \(FieldActions.FIELD_ACTIONS_KEY) and combine_methods read \(refs.count) " +
                             "flags and variables (at most \(FieldActions.MAX_GAME_REFS))")
      }

      guard !actions.isEmpty else
      {
         return
      }

      try FieldActions.extend(&growth.scope, moves, passives, refs, where_)
      first_rule = growth.rules.count

      for index in actions.indices
      {
         let place = "\(where_): \(FieldActions.FIELD_ACTIONS_KEY)[\(index)].requires"
         let text = actions[index].requires ?? ""
         var rule = try GrowthRules.rule(.string(text.isEmpty ? "1" : text), on: [.string(FieldRules.LEAD_TRIGGER)],
                                         growth.scope, place)
         rule.owner = "\(FieldActions.FIELD_ACTIONS_KEY):\(actions[index].name)"
         actions[index].rule = growth.rules.count
         growth.rules.append(rule)
      }
   }

   /// Adds what an action's condition reads besides a growth condition.
   private static func extend(_ scope: inout WhenScope, _ moves: [String], _ passives: [String],
                              _ refs: [GameReference], _ where_: String) throws
   {
      for word in moves.map(move_word) where !scope.ranges.contains(word)
      {
         scope.add(word, FLAG_RANGE, .creature)
      }

      guard !scope.ranges.contains(PASSIVE_INPUT) else
      {
         throw ManifestError("\(where_): a role or input named '\(PASSIVE_INPUT)' hides the field actions' passive " +
                             "input; rename it")
      }

      scope.add(PASSIVE_INPUT, ValueRange(0, passives.count), .creature)

      for (index, passive) in passives.enumerated() where scope.constants[passive_word(passive)] == nil
      {
         scope.add(word: passive_word(passive), index + 1)
      }

      for reference in refs
      {
         scope.add(reference.input, reference.range, .game)
      }
   }
}

/// Finds names with dots in expressions.
enum DottedNames
{
   private static func is_first(_ byte: UInt8) -> Bool { byte.is_lower || byte.is_upper || byte.is_underscore }

   private static func is_part(_ byte: UInt8) -> Bool { is_first(byte) || byte.is_digit }

   /// The dotted names of a text. A name may not follow a letter, digit or dot.
   /// - Parameter parts_most: how many parts of a longer name are taken.
   static func found(in text: String, parts_most: Int = Int.max) -> [String]
   {
      let bytes = Array(text.utf8)
      let dot = UInt8(ascii: ".")
      var found: [String] = []
      var at = 0

      while at < bytes.count
      {
         guard is_part(bytes[at]) || bytes[at] == dot else
         {
            at += 1
            continue
         }

         let start = at

         while at < bytes.count && (is_part(bytes[at]) || bytes[at] == dot)
         {
            at += 1
         }

         let run = bytes[start..<at]
         let parts = run.split(separator: dot,
                               omittingEmptySubsequences: false).map { String(decoding: $0, as: UTF8.self) }
         let taken = parts.prefix(parts_most).prefix { !$0.isEmpty }

         if is_first(run.first!) && taken.count > 1 && (parts_most == Int.max || is_first(taken[1].utf8.first!))
         {
            found.append(taken.joined(separator: "."))
         }
      }

      return found
   }
}
