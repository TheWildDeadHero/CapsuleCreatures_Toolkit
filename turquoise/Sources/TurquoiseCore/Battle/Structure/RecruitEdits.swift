/// How items recruit wild creatures (Structure > Recruit): the checks, their bonuses, what the record keeps and what
/// the battle says. Changes run inside `BattleProject.edit`.
public enum RecruitEdits
{
   static let SECTION_KEY = BattleRecruit.RECRUIT_KEY
   private static let CHECKS_KEY = "checks"
   private static let RATE_KEY = "rate"
   private static let STATUS_BONUS_KEY = "status_bonus"
   private static let OWNED_KEY = "owned"
   private static let KEEP_KEY = "keep"
   private static let REFUSAL_CONSUMES_KEY = "refusal_consumes"
   private static let ITEM_ROLE_KEY = "item_role"
   private static let MESSAGES_KEY = "messages"
   private static let BREAK_FREE_KEY = "break_free"
   private static let PIPELINES_KEY = "pipelines"
   private static let FIELDS = [CHECKS_KEY, RATE_KEY, OWNED_KEY, ITEM_ROLE_KEY]

   /// The checks of a new section.
   public static let NEW_CHECKS = 3

   public static let MAX_CHECKS = BattleRecruit.MAX_CHECKS
   public static let MAX_BREAK_FREE = BattleRecruit.MAX_BREAK_FREE
   public static let MAX_STATUS_BONUS = BattleRecruit.MAX_STATUS_BONUS

   /// The moments a message may be said at, what a record may keep, the refusals that may use the item up, and what
   /// happens with creatures somebody owns.
   public static let MOMENTS = BattleRecruit.MESSAGE_MOMENTS
   public static let KEEPS = BattleRecruit.KEEPS
   public static let REFUSALS = BattleRecruit.REFUSALS
   public static let OWNED_CHOICES = BattleRecruit.OWNED

   /// The bonus of a creature without a status.
   public static let NO_STATUS = BattleRecruit.NO_STATUS

   public static let PIPELINE = BattleRecruit.RECRUIT_PIPELINE

   /// The chance of a check in the neutral pipeline is out of this.
   private static let NEUTRAL_OUT_OF = 100

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Whether the structure states recruiting; else no item can recruit.
   public static func is_stated(_ project: BattleProject) -> Bool { project.section(SECTION_KEY) != nil }

   /// The section as given.
   public static func given(_ project: BattleProject) -> JsonObject { project.section(SECTION_KEY) ?? JsonObject() }

   public static func status_names(_ project: BattleProject) -> [String] { project.names_of("statuses") }

   /// The species fields a rate may be, the record's roles, and the battle's messages.
   public static func rate_choices(_ project: BattleProject) -> [String] { SpeciesFieldEdits.names(project) }
   public static func role_choices(_ project: BattleProject) -> [String] { RecordEdits.role_names(project) }
   public static func message_choices(_ project: BattleProject) -> [String] { MessageEdits.given(project).keys }

   /// The section with the engine's values for what it leaves out.
   public static func section(_ project: BattleProject) -> JsonObject
   {
      let given = given(project)
      let bonuses = given.child(STATUS_BONUS_KEY) ?? JsonObject()
      let none = bonuses.get(NO_STATUS, missing: .int(BattleRecruit.DEFAULT_STATUS_BONUS))
      let bonus = JsonObject([(NO_STATUS, none)])
      status_names(project).forEach { bonus[$0] = bonuses.get($0, missing: none) }

      let messages = given.child(MESSAGES_KEY) ?? JsonObject()
      let free = given.get(BREAK_FREE_KEY, missing: [])

      return JsonObject([
         (CHECKS_KEY, given.get(CHECKS_KEY, missing: 0)), (RATE_KEY, given[RATE_KEY]),
         (STATUS_BONUS_KEY, .object(bonus)), (OWNED_KEY, given.get(OWNED_KEY, missing: .string(OWNED_CHOICES[0]))),
         (KEEP_KEY, given.get(KEEP_KEY, missing: .strings(KEEPS))), (ITEM_ROLE_KEY, given[ITEM_ROLE_KEY]),
         (MESSAGES_KEY, .object(JsonObject(MOMENTS.map { ($0, messages[$0]) }))),
         (REFUSAL_CONSUMES_KEY, given.get(REFUSAL_CONSUMES_KEY, missing: [])),
         (BREAK_FREE_KEY, free.text == nil ? free : .array(JsonArray([free])))])
   }

   /// Whether the ruleset lists its own recruiting pipeline, which the checks need.
   public static func has_pipeline(_ project: BattleProject) -> Bool
   {
      return project.ruleset.data.child(PIPELINES_KEY)?.has(PIPELINE) == true
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func enabled(_ project: BattleProject) throws -> JsonObject
   {
      guard let section = project.section(SECTION_KEY) else
      {
         throw DocumentError("the structure states no recruitment: enable it first")
      }

      return section
   }

   /// Lets items recruit, with a number of checks and the engine's other rules.
   public static func enable(_ project: BattleProject, checks: Int = NEW_CHECKS) throws
   {
      guard !is_stated(project) else
      {
         throw DocumentError("the structure states recruitment already")
      }

      guard has_pipeline(project) else
      {
         throw DocumentError("the checks draw against the ruleset's \(PIPELINE) pipeline: add it first " +
                             "(Logic > Pipelines, or the page's Add pipeline)")
      }

      try project.guarded { project.data_of(SECTION_KEY)[SECTION_KEY] = [CHECKS_KEY: .int(checks)] }
   }

   /// Takes recruiting out; items' code that recruits then fails.
   public static func disable(_ project: BattleProject) throws
   {
      _ = try enabled(project)
      try project.guarded { project.data_of(SECTION_KEY).remove(SECTION_KEY) }
   }

   private static func check_choice(_ value: String?, _ choices: [String], _ field: String) throws
   {
      guard value == nil || choices.contains(value!) else
      {
         throw DocumentError("\(field): one of \(BattleEditing.listed(choices)), or none (got " +
                             "\(JsonText.repr(value!)))")
      }
   }

   /// Sets the checks, the species field of the rate, what happens with owned creatures, or the role that gets the
   /// item. Null or no text takes the rate or the role out.
   public static func set(_ project: BattleProject, _ field: String, _ given: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("a recruit field is one of \(BattleChecks.listed(FIELDS)) (got \(JsonText.repr(field)))")
      }

      var value = given.present

      switch field
      {
         case CHECKS_KEY:
            guard let checks = given.integer else
            {
               throw DocumentError("checks: a whole number 1-\(MAX_CHECKS) (got \(JsonText.repr(given)))")
            }

            guard (1...MAX_CHECKS).contains(checks) else
            {
               throw DocumentError("checks: 1-\(MAX_CHECKS) (got \(checks))")
            }

         case RATE_KEY, ITEM_ROLE_KEY:
            let name = given.text.flatMap { $0.isEmpty ? nil : $0 }
            try check_choice(name, field == RATE_KEY ? rate_choices(project) : role_choices(project), field)
            value = name.map(Json.string)

         default:
            guard OWNED_CHOICES.contains(given.text ?? "") else
            {
               throw DocumentError("owned: one of \(BattleChecks.listed(OWNED_CHOICES)) (got \(JsonText.repr(given)))")
            }

            value = given.text == OWNED_CHOICES[0] ? .none : .some(given)
      }

      let section = try enabled(project)
      try project.guarded { section.set(field, value) }
   }

   /// Sets one entry of a table of the section; an empty table goes.
   private static func set_entry(_ project: BattleProject, _ table: String, _ key: String, _ value: Json?) throws
   {
      let section = try enabled(project)

      try project.guarded {
         let entries = section.child(table) ?? JsonObject()
         entries.set(key, value)
         section.set(table, entries.count == 0 ? .none : .some(.object(entries)))
      }
   }

   /// Sets a status's bonus; nil gives it the bonus of no status, and that one the engine's.
   public static func set_status_bonus(_ project: BattleProject, _ status: String, _ value: Int?) throws
   {
      let statuses = status_names(project)

      guard status == NO_STATUS || statuses.contains(status) else
      {
         throw DocumentError("no status \(JsonText.repr(status)) (statuses: \(BattleEditing.listed(statuses)))")
      }

      if let value, !(0...MAX_STATUS_BONUS).contains(value)
      {
         throw DocumentError("a status bonus is 0-\(MAX_STATUS_BONUS) (got \(value))")
      }

      try set_entry(project, STATUS_BONUS_KEY, status, value.map(Json.int))
   }

   /// Sets a list of choices in their own order; the engine's list is left out.
   private static func set_choices(_ project: BattleProject, _ key: String, _ given: [String], _ choices: [String],
                                   missing: [String]) throws
   {
      guard given.allSatisfy(choices.contains), Set(given).count == given.count else
      {
         throw DocumentError("\(key): a list of \(BattleChecks.listed(choices)) (each once; got " +
                             "\(JsonText.repr(.strings(given))))")
      }

      let ordered = choices.filter(given.contains)
      let section = try enabled(project)
      try project.guarded { section.set(key, ordered == missing ? .none : .some(.strings(ordered))) }
   }

   /// Sets which changes of the battle the record keeps.
   public static func set_keep(_ project: BattleProject, _ kept: [String]) throws
   {
      try set_choices(project, KEEP_KEY, kept, KEEPS, missing: KEEPS)
   }

   /// Sets the refusals that still use the item up.
   public static func set_refusal_consumes(_ project: BattleProject, _ refused: [String]) throws
   {
      try set_choices(project, REFUSAL_CONSUMES_KEY, refused, REFUSALS, missing: [])
   }

   /// Sets the message of a moment; nil for silence.
   public static func set_message(_ project: BattleProject, _ moment: String, _ key: String?) throws
   {
      guard MOMENTS.contains(moment) else
      {
         throw DocumentError("a recruit moment is one of \(BattleChecks.listed(MOMENTS)) " +
                             "(got \(JsonText.repr(moment)))")
      }

      let name = key?.isEmpty == true ? nil : key
      try check_choice(name, message_choices(project), "\(MESSAGES_KEY).\(moment)")
      try set_entry(project, MESSAGES_KEY, moment, name.map(Json.string))
   }

   /// Sets what is said when the creature breaks free, by the number of checks passed; the last counts for more.
   public static func set_break_free(_ project: BattleProject, _ keys: [String]) throws
   {
      guard keys.count <= MAX_BREAK_FREE else
      {
         throw DocumentError("at most \(MAX_BREAK_FREE) \"broke free\" messages")
      }

      let choices = message_choices(project)
      try keys.forEach { try check_choice($0.isEmpty ? nil : $0, choices, BREAK_FREE_KEY) }
      let section = try enabled(project)
      try project.guarded { section.set(BREAK_FREE_KEY, keys.isEmpty ? .none : .some(.strings(keys))) }
   }

   /// Gives the ruleset a neutral pipeline: rate, item bonus and status bonus are percent per check, and a bonus of 100
   /// is sure. Runs inside `BattleProject.edit_ruleset`.
   public static func add_pipeline(_ project: BattleProject) throws
   {
      let pipelines = project.ruleset.data.child_or_new(PIPELINES_KEY)

      guard !pipelines.has(PIPELINE) else
      {
         throw DocumentError("the ruleset lists \(PIPELINE) already")
      }

      pipelines[PIPELINE] = [
         ["let": "chance", "expr": .string("clamp(recruit_rate + bonus + status_bonus, 0, \(NEUTRAL_OUT_OF))")],
         ["let": "out_of", "expr": .string("\(NEUTRAL_OUT_OF)")],
         ["let": "sure", "expr": .string("bonus >= \(NEUTRAL_OUT_OF)")]]
   }

   // -- following ----------------------------------------------------------------------------------------------------

   /// Follows a message's rename; answers where the section names it.
   static func follow_message(_ data: JsonObject, _ key: String, to new: String?) -> [String]
   {
      guard let section = data.child(SECTION_KEY) else
      {
         return []
      }

      var walk = ReferenceWalk(key, to: new)
      let messages = section.child(MESSAGES_KEY)
      messages?.keys.forEach { walk.value(messages, $0, "\(SECTION_KEY): \(MESSAGES_KEY).\($0)") }
      walk.value(section, BREAK_FREE_KEY, "\(SECTION_KEY): \(BREAK_FREE_KEY)")

      if let free = section.array(BREAK_FREE_KEY)
      {
         for index in free.items.indices where free.items[index].text == key
         {
            walk.found.append("\(SECTION_KEY): \(BREAK_FREE_KEY)[\(index)]")
            free.items[index] = .string(new ?? key)
         }
      }

      return walk.found
   }

   /// Follows a status's rename into the bonuses.
   static func follow_status(_ data: JsonObject, _ walk: inout ReferenceWalk)
   {
      walk.key(of: data.child(SECTION_KEY)?.child(STATUS_BONUS_KEY), "\(SECTION_KEY): \(STATUS_BONUS_KEY)")
   }

   /// Follows a species field's rename into the rate.
   static func follow_field(_ data: JsonObject, _ old: String, to new: String?)
   {
      var walk = ReferenceWalk(old, to: new)
      walk.value(data.child(SECTION_KEY), RATE_KEY, RATE_KEY)
   }

   /// Follows a record role's rename into the role that gets the item.
   static func follow_role(_ data: JsonObject, _ old: String, to new: String?)
   {
      var walk = ReferenceWalk(old, to: new)
      walk.value(data.child(SECTION_KEY), ITEM_ROLE_KEY, ITEM_ROLE_KEY)
   }
}
