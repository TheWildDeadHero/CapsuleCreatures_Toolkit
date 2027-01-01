import Foundation

/// The conditions creatures, sides and the field can have (Structure > Conditions): statuses, weathers, volatile
/// conditions, and those of a side or of the field. Changes run inside `BattleProject.edit`.
public enum ConditionEdits
{
   /// The kinds of conditions with their lists, in the engine's order.
   public static let LISTS = OrderedMap(LogicSources.LOGIC_KINDS.entries.filter {
      EffectLanguage.CONDITION_KINDS.contains($0.0)
   })

   public static let KINDS = LISTS.keys

   /// The kinds whose effect code may change the ruleset's points.
   public static let HANDLER_KINDS = KINDS.filter { PointHandlers.OWNER_LISTS.contains(LISTS[$0]!) }

   private static let NAME_KEY = "name"
   private static let TEXTS_KEY = "texts"
   private static let MESSAGE_KEY = "message"
   private static let RENAME_LABEL = "Rename "

   public static func list_key(_ kind: String) throws -> String
   {
      guard let list = LISTS[kind] else
      {
         throw DocumentError("unknown condition kind \(JsonText.repr(kind)) (kinds: \(BattleChecks.listed(KINDS)))")
      }

      return list
   }

   // -- the engine's tables ------------------------------------------------------------------------------------------

   /// The text slots a kind's own effect code shows; the game may add others.
   public static func template_slots(_ kind: String) -> [String]
   {
      switch kind
      {
         case "volatile":
            return BattleConditions.VOLATILE_TEXT_SLOTS

         case "side_condition", "field_condition":
            return BattleConditions.CONDITION_TEXT_SLOTS

         default:
            return []
      }
   }

   /// The text slots of a status or a weather, which has no others.
   public static func fixed_slots(_ kind: String) -> [String]
   {
      return kind == "status" ? BattleConditions.STATUS_TEXTS : kind == "weather" ? BattleConditions.WEATHER_TEXTS : []
   }

   /// The placeholders a kind's texts take.
   public static func text_arguments(_ kind: String) -> [String]
   {
      switch kind
      {
         case "status":
            return BattleConditions.STATUS_TEXT_ARGS.sorted()

         case "weather":
            return BattleConditions.WEATHER_TEXT_ARGS.sorted()

         default:
            return BattleConditions.CONDITION_TEXT_ARGS.sorted()
      }
   }

   /// The messages of the battle a text may stand for.
   public static func messages(_ project: BattleProject) -> [String]
   {
      return BattleMessages.declared_messages(MessageEdits.given(project)).compactMap { $0 }
   }

   /// The most conditions of a kind.
   public static func max_records(_ kind: String) -> Int
   {
      switch kind
      {
         case "status":
            return BattleConditions.MAX_STATUSES

         case "volatile":
            return BattleConditions.MAX_VOLATILES

         case "weather":
            return CompiledBattle.limit("weathers")

         case "side_condition":
            return BattleConditions.MAX_SIDE_CONDS

         default:
            return BattleConditions.MAX_FIELD_CONDS
      }
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func names(_ project: BattleProject, _ kind: String) throws -> [String]
   {
      return project.names_of(try list_key(kind))
   }

   static func record(_ project: BattleProject, _ kind: String, _ name: String) throws -> JsonObject
   {
      let list = try list_key(kind)

      guard let record = project.rows(list).first(where: { $0.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no \(kind) \(JsonText.repr(name)) (\(list): " +
                             "\(BattleEditing.listed(project.names_of(list))))")
      }

      return record
   }

   /// A condition as given, for reading.
   public static func fields(_ project: BattleProject, of name: String, _ kind: String) throws -> JsonObject
   {
      return try record(project, kind, name).copy()
   }

   /// How long a volatile condition lasts: a word, or for a range also its turns.
   public static func duration(of record: JsonObject) -> (word: String, turns: ValueRange?)
   {
      let duration = record.get("duration", missing: .string(ConditionFields.DEFAULT_DURATION))

      if let range = duration.array
      {
         let lowest = range.items.first?.integer ?? 0
         let highest = range.count > 1 ? range.items[1].integer ?? lowest : lowest
         return (ConditionFields.RANGE_DURATION, ValueRange(lowest, highest))
      }

      return (duration.text ?? ConditionFields.DEFAULT_DURATION, nil)
   }

   /// How much of the engine's fixed room something uses.
   public struct Budget
   {
      public let label: String
      public let used: Int
      public let most: Int
      public let note: String

      public var text: String
      {
         return "\(label) \(used)/\(most)\(used > most ? " OVER" : "")\(note.isEmpty ? "" : " (\(note))")"
      }
   }

   private static func has_counter(_ record: JsonObject) -> Bool
   {
      return record["counter"].is_truthy || record.array("duration") != nil || !record["chain"].is_null
   }

   /// The most statuses for the record's bits, and why.
   private static func status_room(_ project: BattleProject) -> (most: Int, note: String)
   {
      let choice = project.section("monster_layout")?.get("status_bits", missing: "auto") ?? "auto"
      let count = project.names_of("statuses").count
      let most = BattleConditions.MAX_STATUSES

      guard let bits = try? RecordLayout.status_id_bits(choice, count, "status_bits") else
      {
         return (most, "too many for the status id bits")
      }

      return choice.text == "auto" ? (most, "\(bits) id bits (auto: up to \(RecordLayout.MAX_STATUS_BITS))")
                                   : (min(most, (1 << bits) - 1), "\(bits) id bits (status_bits \(choice.words))")
   }

   /// The room all conditions use.
   public static func budget(_ project: BattleProject) -> [Budget]
   {
      let volatiles = project.rows("volatiles")
      let statuses = status_room(project)

      return [
         Budget(label: "volatile bits", used: volatiles.count, most: BattleConditions.MAX_VOLATILES, note: ""),
         Budget(label: "volatile counters", used: volatiles.count(where: has_counter),
                most: BattleConditions.MAX_COUNTERS, note: ""),
         Budget(label: "volatile words", used: volatiles.count { $0["word"].is_truthy },
                most: BattleConditions.MAX_WORDS, note: ""),
         Budget(label: "bound volatiles", used: volatiles.count { !$0["bound_to"].is_null },
                most: BattleConditions.MAX_BOUND, note: ""),
         Budget(label: "status ids", used: project.names_of("statuses").count, most: statuses.most,
                note: statuses.note),
         Budget(label: "weathers", used: project.names_of("weathers").count, most: max_records("weather"), note: ""),
         Budget(label: "side conditions", used: project.names_of("side_conditions").count,
                most: BattleConditions.MAX_SIDE_CONDS, note: ""),
         Budget(label: "field conditions", used: project.names_of("field_conditions").count,
                most: BattleConditions.MAX_FIELD_CONDS, note: "")]
   }

   /// What is wrong with a condition's text, or nil.
   public static func text_problem(_ project: BattleProject, _ kind: String, _ text: String) -> String?
   {
      return project.text_problem(text, "text", Set(text_arguments(kind)))
   }

   private static func check_name(_ project: BattleProject, _ kind: String, _ given: String,
                                  current: String? = nil) throws -> String
   {
      let name = try BattleEditing.name(given)

      guard try name == current || !names(project, kind).contains(name) else
      {
         throw DocumentError("there is already a \(kind) \(JsonText.repr(name))")
      }

      do
      {
         _ = try BattleTexts(page: project.page).text(.string(name), NAME_KEY)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }

      return name
   }

   // -- the lists ----------------------------------------------------------------------------------------------------

   /// Adds a condition with the texts the engine needs, or like another one. Answers its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ kind: String, _ given: String, copy_of copied: String? = nil,
                          at index: Int? = nil) throws -> Int
   {
      let list = try list_key(kind)
      let name = try check_name(project, kind, given)
      let most = max_records(kind)

      guard project.names_of(list).count < most else
      {
         throw DocumentError("at most \(most) \(list) (the engine's limit)")
      }

      let entry = try copied.map { try record(project, kind, $0).copy() } ?? BattleEntries.new_entry(list)
      let made = JsonObject([(NAME_KEY, .string(name))] + entry.entries.filter { $0.0 != NAME_KEY })
      let records = project.data_of(list).array_or_new(list)
      let place = BattleEditing.place(index, in: records.count)
      records.items.insert(.object(made), at: place)
      return place
   }

   /// The effect code that names a condition, its own included.
   public static func uses(_ project: BattleProject, _ kind: String, _ name: String) throws -> [String]
   {
      return try LogicReferences.follow(project, [list_key(kind)], name, to: nil)
   }

   /// Removes a condition no effect code names and the ruleset does not need.
   public static func remove(_ project: BattleProject, _ kind: String, _ name: String) throws
   {
      let removed = try record(project, kind, name)
      let users = LogicReferences.per_owner(try uses(project, kind, name))

      guard users.isEmpty else
      {
         let shown = Set(users).sorted { $0.unicodeScalars.lexicographicallyPrecedes($1.unicodeScalars) }
            .prefix(BattleEditing.REFERENCES_SHOWN)
         throw DocumentError("\(kind) \(JsonText.repr(name)) is still named by: \(BattleChecks.listed(shown))")
      }

      let before = RulesetBinding.problem(project)
      let list = try list_key(kind)
      project.data_of(list).array(list)?.items.removeAll { $0.object === removed }
      try RulesetBinding.check_kept(project, "\(kind) \(JsonText.repr(name))", before)
   }

   /// Renames a condition; the effect code and the recruiting bonuses follow. Answers how many places did.
   @discardableResult
   public static func rename(_ project: BattleProject, _ kind: String, _ old: String, to given: String) throws -> Int
   {
      let renamed = try record(project, kind, old)
      let new = try check_name(project, kind, given, current: old)

      guard new != old else
      {
         return 0
      }

      var count = try LogicReferences.follow(project, [list_key(kind)], old, to: new, RENAME_LABEL + kind).count

      if kind == "status"
      {
         var walk = ReferenceWalk(old, to: new)
         RecruitEdits.follow_status(project.merged(), &walk)
         count += walk.found.count
      }

      renamed[NAME_KEY] = .string(new)
      return count
   }

   /// Moves a condition up or down its list. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ kind: String, _ name: String, by delta: Int) throws -> Bool
   {
      let record = try record(project, kind, name)
      let list = try list_key(kind)
      let place = project.data_of(list).position(in: list, of: record)
      return project.data_of(list).array(list).map { BattleEditing.move($0, place ?? 0, by: delta) } ?? false
   }

   // -- fields and texts ---------------------------------------------------------------------------------------------

   /// Sets one field of a condition; null leaves it to the engine.
   public static func set(_ project: BattleProject, _ kind: String, _ name: String, _ key: String, _ given: Json) throws
   {
      let record = try record(project, kind, name)
      let known = ConditionFields.FIELDS[kind] ?? OrderedMap()

      guard let field = known[key] else
      {
         throw DocumentError("unknown \(kind) field \(JsonText.repr(key)) (fields: " +
                             "\(BattleChecks.listed(known.keys)); the name: rename; texts: text)")
      }

      let value = try ConditionFields.value(given, field, "\(kind).\(key)", record, project)
      record.set(key, value)

      // Where a duration counts down only goes with a range.
      if kind == "volatile", key == "duration", value?.array == nil
      {
         record.remove("counts")
      }
   }

   private static func text(_ project: BattleProject, _ kind: String, _ value: Json) throws -> Json
   {
      if let message = value.object
      {
         guard fixed_slots(kind).isEmpty else
         {
            throw DocumentError("a \(kind)'s texts are texts (engine messages: volatiles, side and field conditions)")
         }

         guard message.keys == [MESSAGE_KEY], messages(project).contains(message.text(MESSAGE_KEY) ?? "") else
         {
            throw DocumentError("{\"message\": KEY} names an engine message the battle data gives (an optional one " +
                                "needs its text in the messages first)")
         }

         return value.copy()
      }

      guard let text = value.text else
      {
         throw DocumentError("a text is a string")
      }

      if let problem = text_problem(project, kind, text)
      {
         throw DocumentError(problem)
      }

      return value
   }

   /// Sets one text of a condition: a text, one of the battle's messages as {"message": key}, or null for none.
   public static func set_text(_ project: BattleProject, _ kind: String, _ name: String, _ slot: String,
                               _ value: Json) throws
   {
      let record = try record(project, kind, name)
      let fixed = fixed_slots(kind)

      guard fixed.isEmpty || fixed.contains(slot) else
      {
         throw DocumentError("a \(kind)'s text slots are \(BattleChecks.listed(fixed)) (got \(JsonText.repr(slot)))")
      }

      guard !fixed.isEmpty || BattleChecks.is_lower_name(slot) else
      {
         throw DocumentError("a text slot is a lower-case name (got \(JsonText.repr(slot)))")
      }

      guard !value.is_null else
      {
         record.child(TEXTS_KEY)?.remove(slot)

         if record.child(TEXTS_KEY)?.count == 0
         {
            record.remove(TEXTS_KEY)
         }

         return
      }

      let checked = try text(project, kind, value)
      record.child_or_new(TEXTS_KEY)[slot] = checked
   }

   /// A text of a condition, or null for a slot without one.
   public struct SlotText
   {
      public let slot: String
      public let value: Json
   }

   /// A condition's texts: first the engine's slots, then the game's own.
   public static func texts(_ project: BattleProject, _ kind: String, _ name: String) throws -> [SlotText]
   {
      let given = try record(project, kind, name).child(TEXTS_KEY) ?? JsonObject()
      let fixed = fixed_slots(kind)
      let first = fixed.isEmpty ? template_slots(kind).filter(given.has) : fixed
      return (first + given.keys.filter { !first.contains($0) }).map { SlotText(slot: $0, value: given[$0].copy()) }
   }
}
