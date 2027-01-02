/// The creature record as its page shows it: the roles with their shapes, and how the record fits the platforms.
extension RecordEdits
{
   /// Where a role comes from.
   public enum Kind: String
   {
      case engine, custom, unknown
   }

   /// What decides how many elements a role has.
   public enum CountRule: String
   {
      /// Always one.
      case one

      /// One per stat, or per move slot.
      case stat, move

      /// The layout chooses.
      case chosen

      /// The game's own role.
      case custom
   }

   /// A role of the record.
   public struct Row
   {
      public let index: Int
      public let name: String?
      public let kind: Kind

      /// Its number, which scripts may use.
      public var id: Int?

      /// The bits of an element, how many the engine takes, and whether the layout chooses them.
      public var width: Int?
      public var width_max: Int?
      public var width_editable = false

      /// Elements.
      public var count: Int?
      public var count_rule: CountRule?
      public var count_max: Int?
      public var count_editable = false

      /// What an element is in a new record; nil for the engine's roles.
      public var `default`: Int?

      /// Whether battles need it.
      public let required: Bool

      /// Whether the layout names it the short way of an engine role that is the game's own now.
      public let legacy: Bool

      /// Whether the record holds it; else it is computed on reading.
      public let stored: Bool

      /// The record's bits it takes.
      public var bits: Int?

      /// What a transfer to another game finds it by, in words and as numbers.
      public var transfer: [String] = []
      public var transfer_values: [Int] = []
   }

   /// The roles in the record's order.
   public static func rows(_ project: BattleProject) -> [Row]
   {
      let listed = listed(project)
      let stats = StatEdits.rows(project).map { $0.transfer ?? "" }

      // Roles computed on reading take the numbers after every stored one's.
      var next_stored = RecordRoleTable.CUSTOM_ROLE_BASE
      var next_unstored = next_stored + listed.count { is_custom($0) && is_stored($0) }

      return listed.enumerated().map { index, entry in
         let name = name(of: entry)
         let (stored, legacy) = (is_stored(entry), entry.text != nil && is_custom(entry))
         let kind: Kind = is_custom(entry) ? .custom : name.flatMap(RecordRoleTable.role) == nil ? .unknown : .engine
         var row = Row(index: index, name: name, kind: kind,
                       required: name.map(RecordRoleTable.REQUIRED_ROLES.contains) == true, legacy: legacy,
                       stored: stored)

         switch kind
         {
            case .custom:
               row.id = stored ? next_stored : next_unstored
               next_stored += stored ? 1 : 0
               next_unstored += stored ? 0 : 1
               shape_custom(&row, entry.object, legacy ? name.flatMap(RecordRoleTable.role) : nil)

            case .engine:
               shape_engine(&row, entry.object, project, stats)

            case .unknown:
               break
         }

         row.bits = row.width.flatMap { width in row.count.map { stored ? width * $0 : 0 } }
         return row
      }
   }

   private static func shape_custom(_ row: inout Row, _ entry: JsonObject?, _ old: RecordRoleTable.Role?)
   {
      row.width = old?.width ?? entry?.integer("width")
      row.width_max = RecordRoleTable.MAX_ROLE_BITS
      row.width_editable = true
      row.count = old?.count ?? entry?.get("count", missing: 1).integer
      row.count_rule = .custom
      row.count_max = RecordRoleTable.MAX_CUSTOM_COUNT
      row.count_editable = true
      row.default = old == nil ? entry?.get("default", missing: 0).integer : 0

      if row.stored, let name = row.name
      {
         row.transfer = [RecordRoleTable.ROLE_KEY_PREFIX + name]
         row.transfer_values = [RecordRoleTable.role_key(name)]
      }
   }

   private static func shape_engine(_ row: inout Row, _ entry: JsonObject?, _ project: BattleProject,
                                    _ stats: [String])
   {
      guard let name = row.name, let role = RecordRoleTable.role(name) else
      {
         return
      }

      row.id = RecordRoleTable.number(name)
      row.width = entry?.has("width") == true ? entry?.integer("width") : role.width
      row.width_max = RecordRoleTable.role_width_max(name)
      row.width_editable = RecordRoleTable.ROLE_MAX_WIDTHS[name] != nil
      row.count_max = RecordRoleTable.role_count_max(name)
      row.count_editable = RecordRoleTable.ROLE_MAX_COUNTS[name] != nil
      row.transfer = [BY_NUMBER]

      switch role.rule
      {
         case .stat:
            (row.count_rule, row.count) = (.stat, stats.count)
            row.transfer = stats
            row.transfer_values = stats.map(RecordRoleTable.stat_key)

         case .move:
            (row.count_rule, row.count) = (.move, move_slots(project))

         default:
            row.count_rule = role.rule == .chosen ? .chosen : .one
            row.count = entry?.has("count") == true ? entry?.integer("count") : role.count
      }
   }

   /// What a transfer finds the engine's own roles by.
   private static let BY_NUMBER = "by ID"

   /// What a transfer finds a role by, as the page shows it.
   public static func transfer_text(_ row: Row, with_numbers: Bool = true) -> String
   {
      guard row.stored else
      {
         return "(computed on read: not transferred)"
      }

      guard with_numbers, row.kind == .custom, !row.transfer_values.isEmpty else
      {
         return row.transfer.isEmpty ? "-" : BattleChecks.listed(row.transfer)
      }

      return BattleChecks.listed(zip(row.transfer, row.transfer_values).map { "\($0) \(hash_text($1))" })
   }

   private static let HASH_DIGITS = 8

   /// A layout's hash as the page shows it.
   public static func hash_text(_ hash: Int?) -> String
   {
      return hash.map { "0x" + $0.hexadecimal(digits: HASH_DIGITS) } ?? "?"
   }

   // -- the platforms ------------------------------------------------------------------------------------------------

   /// The record's bytes of what a platform stores.
   public struct Budget
   {
      public let target: String
      public let used: Int
      public let most: Int

      public var text: String { "\(used)/\(most) B \(target)" }
   }

   /// The record as the engine lays it out.
   public struct Report
   {
      public let bytes: Int?
      public let bits: Int?
      public let hash: Int?

      /// Why the layout does not compile, or nil.
      public let error: String?
      public let party_size: Int
      public let move_slots: Int

      /// The roles computed on reading.
      public let unstored: [String]
      public var budgets: [Budget] = []

      /// What the record breaks on each platform.
      public var problems: [String] = []

      /// The hash of the layout the file on disk has: saved games of it load no more once the two differ.
      public let saved_hash: Int?
      public var hash_changed: Bool { hash != nil && saved_hash != nil && hash != saved_hash }
   }

   public static func report(_ project: BattleProject, targets: [String]? = nil) throws -> Report
   {
      let result = Result { try project.compiled_layout() }
      let layout = try? result.get()
      var problem: String?

      if case .failure(let error) = result
      {
         problem = words(for: error)
      }

      let unstored = listed(project).filter { !is_stored($0) }.compactMap(name)
      var report = Report(bytes: layout?.bytes, bits: layout?.bits, hash: layout?.hash, error: problem,
                          party_size: party_size(project), move_slots: move_slots(project), unstored: unstored,
                          saved_hash: saved_hash(project))

      for target in StatEdits.chosen(targets)
      {
         let limits = try limits(target)

         if let bytes = layout?.bytes
         {
            report.budgets.append(Budget(target: target, used: bytes, most: limits.max_record_bytes))

            if bytes > limits.max_record_bytes
            {
               report.problems.append("\(target): the record needs \(bytes) bytes, the engine stores at most " +
                                      "\(limits.max_record_bytes)")
            }
         }

         if report.party_size > limits.max_party_size
         {
            report.problems.append("\(target): a party of \(report.party_size), the engine holds at most " +
                                   "\(limits.max_party_size)")
         }
      }

      return report
   }

   static func limits(_ target: String) throws -> BattlePlatform
   {
      do
      {
         return try BattlePlatform.limits(target)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// The hash of the layout in the structure's file as last saved.
   private static func saved_hash(_ project: BattleProject) -> Int?
   {
      guard let data = try? JsonText.load(project.structure.path) else
      {
         return nil
      }

      return (try? BattleProject.layout(data[LAYOUT_KEY], stat_count: data.objects("stats").count))?.hash
   }
}
