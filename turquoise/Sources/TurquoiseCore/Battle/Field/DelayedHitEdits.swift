/// The hits that land some turns after their move (Structure > Delayed hits). Changes run inside `BattleProject.edit`.
public enum DelayedHitEdits
{
   private static let AT_USE_KEY = "at_use"
   private static let ACCURACY_KEY = "accuracy"
   private static let MISS_KEY = "miss_message"
   private static let RENAME_LABEL = "Rename delayed hit"

   /// What a landing may take from the time its move was used.
   public static let AT_USE = BattleDelayedHits.AT_USE
   public static let FLAGS = BattleDelayedHits.HIT_FLAGS
   public static let MAX_ACCURACY = BattleDelayedHits.MAX_ACCURACY
   public static let DEFAULT_MISS_MESSAGE = BattleDelayedHits.DEFAULT_MISS_MESSAGE

   /// The value of a flag a record leaves out.
   public static let DEFAULT_FLAG = true

   static let RECORDS = NamedRecords(key: "delayed_hits", singular: "delayed hit") { project in
      let messages = project.merged().child("messages") ?? JsonObject()
      _ = try BattleDelayedHits.hits(Manifests.strip(project.data_of("delayed_hits")["delayed_hits"]),
                                     BattleMessages.declared_messages(messages), BattleProject.STRUCTURE_PLACE)
   }

   /// A delayed hit with the engine's values for what it leaves out.
   public struct Row
   {
      public let index: Int
      public let name: String
      public let at_use: [String]
      public let flags: OrderedMap<String, Bool>

      /// The accuracy of its landing; 0 for no check.
      public let accuracy: Int
      public let miss_message: String

      /// The effect code that names it.
      public let users: [String]
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func names(_ project: BattleProject) -> [String] { RECORDS.names(project) }

   public static func rows(_ project: BattleProject) throws -> [Row]
   {
      return try RECORDS.records(project).enumerated().map { index, hit in
         let name = hit.text(NamedRecords.NAME_KEY)!
         let flags = FLAGS.map { ($0, hit.get($0, missing: .bool(DEFAULT_FLAG)).is_truthy) }
         return Row(index: index, name: name,
                    at_use: hit.has(AT_USE_KEY) ? hit.array(AT_USE_KEY)?.items.map(\.words) ?? [] : AT_USE,
                    flags: OrderedMap(flags), accuracy: hit[ACCURACY_KEY].whole ?? 0,
                    miss_message: hit.get(MISS_KEY, missing: .string(DEFAULT_MISS_MESSAGE)).words,
                    users: try RECORDS.users(project, name))
      }
   }

   /// What is wrong with the records alone, or nil.
   public static func problem(_ project: BattleProject) -> String? { RECORDS.problem(project) }

   /// The messages a miss may say.
   public static func message_choices(_ project: BattleProject) -> [String]
   {
      return LogicNames.lists(project)["messages"] ?? []
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Adds a hit that takes everything from the time of use, is typed, may be critical and always lands.
   public static func add(_ project: BattleProject, _ given: String, at index: Int? = nil) throws
   {
      let name = try RECORDS.check_name(project, given)
      try RECORDS.insert(project, JsonObject([(NamedRecords.NAME_KEY, .string(name))]), at: index)
   }

   /// Removes a hit no effect code names.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      _ = try RECORDS.record(project, name)
      try RECORDS.remove(project, name, users: RECORDS.users(project, name))
   }

   /// Renames a hit; the effect code follows. Says where.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> [String]
   {
      let new = try RECORDS.check_name(project, given, current: old)
      let renamed = try RECORDS.record(project, old)
      return try RECORDS.guarded(project) {
         renamed[NamedRecords.NAME_KEY] = .string(new)
         return try LogicReferences.follow(project, [RECORDS.key], old, to: new, RENAME_LABEL)
      }
   }

   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      try RECORDS.move(project, name, by: delta)
   }

   /// Sets what a hit takes from the time of use.
   public static func set_at_use(_ project: BattleProject, _ name: String, _ values: [String]) throws
   {
      let unknown = values.filter { !AT_USE.contains($0) }

      guard unknown.isEmpty else
      {
         throw DocumentError("at_use: \(BattleChecks.listed(AT_USE)) (not \(BattleChecks.listed(unknown)))")
      }

      let ordered = AT_USE.filter(values.contains)
      try RECORDS.set(project, name, AT_USE_KEY, ordered == AT_USE ? .none : .some(.strings(ordered)))
   }

   /// Sets whether a hit has its type's effect, or may be critical.
   public static func set_flag(_ project: BattleProject, _ name: String, _ flag: String, _ value: Bool) throws
   {
      guard FLAGS.contains(flag) else
      {
         throw DocumentError("a delayed hit's flags are \(BattleChecks.listed(FLAGS)) (not \(JsonText.repr(flag)))")
      }

      try RECORDS.set_flag(project, name, flag, value, own: DEFAULT_FLAG)
   }

   /// Sets the accuracy of a hit's landing; 0 for no check.
   public static func set_accuracy(_ project: BattleProject, _ name: String, _ accuracy: Int) throws
   {
      guard (0...MAX_ACCURACY).contains(accuracy) else
      {
         throw DocumentError("a landing accuracy is 0 to \(MAX_ACCURACY) (got \(accuracy))")
      }

      try RECORDS.set(project, name, ACCURACY_KEY, accuracy == 0 ? .none : .some(.int(accuracy)))
   }

   /// Sets the message of a landing that misses.
   public static func set_miss_message(_ project: BattleProject, _ name: String, _ message: String) throws
   {
      let choices = message_choices(project)

      guard choices.isEmpty || choices.contains(message) else
      {
         throw DocumentError("miss_message: one of the battle's messages (not \(JsonText.repr(message)))")
      }

      try RECORDS.set(project, name, MISS_KEY, message == DEFAULT_MISS_MESSAGE ? .none : .some(.string(message)))
   }
}
