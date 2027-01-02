/// What the battle says (Content > Messages): the engine's messages and the game's own. Changes run inside
/// `BattleProject.edit`.
public enum MessageEdits
{
   private static let MESSAGES_KEY = "messages"
   private static let CHART_KEY = "chart"
   private static let MESSAGE_FIELD = "message"
   private static let RENAME_LABEL = "Rename message"

   /// Whether the engine needs a message, may do without it, or does not know it.
   public enum Kind: String
   {
      case required
      case optional
      case game
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The messages as given.
   public static func given(_ project: BattleProject) -> JsonObject { project.section(MESSAGES_KEY) ?? JsonObject() }

   public static let ENGINE_KEYS = BattleMessages.MESSAGES

   /// The most messages a game adds.
   public static let MAX_GAME_MESSAGES = BattleMessages.MAX_MESSAGES - ENGINE_KEYS.count

   /// The game's own messages, in order.
   public static func game_keys(_ project: BattleProject) -> [String] { BattleMessages.game_messages(given(project)) }

   public static func kind(of key: String) -> Kind
   {
      return !ENGINE_KEYS.contains(key) ? .game : BattleMessages.OPTIONAL_MESSAGES.contains(key) ? .optional : .required
   }

   /// The placeholders a message takes: who acts and on whom, and what its moment is about.
   public static func arguments(_ project: BattleProject, of key: String) -> [String]
   {
      let items = CombineReferences.messages_with_items(project.merged()).contains(key) ? ["item"] : []
      let own = BattleMessages.MESSAGE_ARGS[key].map { [$0] } ?? []
      return BattleMessages.MESSAGE_BASE_ARGS.union(own + items).sorted()
   }

   /// A message as the page shows it.
   public struct Row
   {
      public let key: String
      public let kind: Kind

      /// Its number, or nil for an optional message the data leaves out.
      public let id: Int?
      public let given: Bool
      public let text: String?
      public let args: [String]
   }

   /// Every message the data can have, in the engine's order.
   public static func rows(_ project: BattleProject) -> [Row]
   {
      let given = given(project)
      let ids = BattleMessages.declared_messages(given)

      return (ENGINE_KEYS + game_keys(project)).enumerated().map { index, key in
         Row(key: key, kind: kind(of: key), id: ids[index] == nil ? nil : index, given: given.has(key),
             text: given.text(key), args: arguments(project, of: key))
      }
   }

   /// The optional messages the data leaves out.
   public static func absent_optional(_ project: BattleProject) -> [String]
   {
      let given = given(project)
      return ENGINE_KEYS.filter { BattleMessages.OPTIONAL_MESSAGES.contains($0) && !given.has($0) }
   }

   /// What is wrong with a message's text, or nil.
   public static func text_problem(_ project: BattleProject, _ key: String, _ text: String) -> String?
   {
      return project.text_problem(text, "\(MESSAGES_KEY).\(key)", Set(arguments(project, of: key)))
   }

   /// Why a key can't name a message, or nil.
   public static func key_problem(_ project: BattleProject, _ key: String, current: String? = nil) -> String?
   {
      guard BattleChecks.is_lower_name(key) else
      {
         return "a message of the battle's own needs a lower-case identifier for its key, got \(JsonText.repr(key))"
      }

      if let (_, why) = BattleMessages.RETIRED_MESSAGES.first(where: { $0.0 == key })
      {
         return why
      }

      guard !ENGINE_KEYS.contains(key) else
      {
         return "\(JsonText.repr(key)) is an engine message (add an optional one with its own key)"
      }

      return key != current && given(project).has(key) ? "there is already a message \(JsonText.repr(key))" : nil
   }

   // -- uses ---------------------------------------------------------------------------------------------------------

   /// Finds a message outside the effect code; with a new key these places follow.
   private static func follow(_ project: BattleProject, _ key: String, to new: String?) -> [String]
   {
      let data = project.merged()
      var walk = ReferenceWalk(key, to: new)

      if let chart = data.child(CHART_KEY)
      {
         let options = chart.child(MESSAGES_KEY)
         options?.keys.forEach { walk.value(options, $0, "chart: messages.\($0)") }

         for tier in chart.objects("tiers")
         {
            walk.value(tier, MESSAGE_FIELD, "chart: tier \(JsonText.repr(tier["name"]))")
         }
      }

      for (kind, list) in ConditionEdits.LISTS.entries
      {
         for record in data.objects(list)
         {
            let texts = record.child("texts")

            for slot in texts?.keys ?? []
            {
               walk.value(texts?.child(slot), MESSAGE_FIELD, "\(kind) \(JsonText.repr(record["name"])): text \(slot)")
            }
         }
      }

      return walk.found + RecruitEdits.follow_message(data, key, to: new) +
             StepEffectEdits.follow_message(data, key, to: new) + CombineReferences.follow_message(data, key, to: new)
   }

   /// Everything that says a message.
   public static func uses(_ project: BattleProject, _ key: String) throws -> [String]
   {
      return LogicReferences.per_owner(try LogicReferences.follow(project, [MESSAGES_KEY], key, to: nil)) +
             follow(project, key, to: nil)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func set(_ project: BattleProject, _ key: String, _ text: String) throws
   {
      if let problem = text_problem(project, key, text)
      {
         throw DocumentError(problem)
      }

      let data = project.data_of(MESSAGES_KEY)

      guard !data.has(MESSAGES_KEY) || data.child(MESSAGES_KEY) != nil else
      {
         throw DocumentError("the battle's messages must be an object {key: text}")
      }

      data.child_or_new(MESSAGES_KEY)[key] = .string(text)
   }

   /// Sets a message's text; an optional one the data leaves out is added.
   public static func set_text(_ project: BattleProject, _ key: String, _ text: String) throws
   {
      guard ENGINE_KEYS.contains(key) || given(project).has(key) else
      {
         throw DocumentError("no message \(JsonText.repr(key)) (add a message of the battle's own first)")
      }

      try set(project, key, text)
   }

   /// Adds an optional message the data leaves out, or one of the game's own after the others. Answers its key.
   @discardableResult
   public static func add(_ project: BattleProject, _ given_key: String, text: String? = nil) throws -> String
   {
      let key = given_key.trimmed

      if ENGINE_KEYS.contains(key)
      {
         guard kind(of: key) == .optional, !given(project).has(key) else
         {
            throw DocumentError("the data already has the message \(JsonText.repr(key))")
         }
      }
      else
      {
         if let problem = key_problem(project, key)
         {
            throw DocumentError(problem)
         }

         guard game_keys(project).count < MAX_GAME_MESSAGES else
         {
            throw DocumentError("a battle declares at most \(MAX_GAME_MESSAGES) messages of its own (message ids up " +
                                "to \(BattleMessages.MAX_MESSAGES - 1))")
         }
      }

      try set(project, key, text ?? BlankBattle.battle().child(MESSAGES_KEY)?.text(key) ?? "")
      return key
   }

   /// Removes a message the engine can do without and nothing says.
   public static func remove(_ project: BattleProject, _ key: String) throws
   {
      guard given(project).has(key) else
      {
         throw DocumentError("no message \(JsonText.repr(key))")
      }

      guard kind(of: key) != .required else
      {
         throw DocumentError("\(JsonText.repr(key)) is a message the engine always says (it cannot be removed)")
      }

      let uses = try uses(project, key)

      guard uses.isEmpty else
      {
         throw DocumentError("the message \(JsonText.repr(key)) is still used by: \(BattleChecks.listed(uses))")
      }

      given(project).remove(key)
   }

   /// Renames one of the game's own messages, which keeps its place; everything that says it follows. Answers where.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given_key: String) throws -> [String]
   {
      let new = given_key.trimmed

      guard given(project).has(old), kind(of: old) == .game else
      {
         throw DocumentError("\(JsonText.repr(old)) is not a message of the battle's own (engine messages keep " +
                             "their keys)")
      }

      guard new != old else
      {
         return []
      }

      if let problem = key_problem(project, new, current: old)
      {
         throw DocumentError(problem)
      }

      let followed = try LogicReferences.follow(project, [MESSAGES_KEY], old, to: new, RENAME_LABEL) +
                     follow(project, old, to: new)
      given(project).rename_in_place(old, to: new)
      return followed
   }
}

extension BattleProject
{
   /// What is wrong with a text the battle shows, or nil: its placeholders, its words for the game's concepts, and
   /// letters the game's font lacks.
   func text_problem(_ text: String, _ place: String, _ placeholders: Set<String>) -> String?
   {
      let given = data_of("terms").get("terms", missing: .object(JsonObject()))
      let terms = (try? BattleTerms.compile(given, "terms")) ??
                  (try? BattleTerms.compile(.object(JsonObject()), "terms"))
      let texts = BattleTexts(page: page, terms: terms ?? JsonObject())

      do
      {
         _ = try texts.term_text(.string(text), place, placeholders)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }
}
