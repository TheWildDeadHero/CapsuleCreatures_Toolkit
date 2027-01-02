import Foundation

/// The parts of a scenario as text a person types: turns' choices, answers and the cells of the tables.
public enum BenchText
{
   private static let CHOICE_SEPARATOR = " | "
   private static let TARGET_MARK = "@"
   private static let LIST_SEPARATOR = ","
   private static let SLOT_SEPARATOR = "/"

   /// What a cell says for "none": an empty one leaves the value out.
   private static let NONE = "-"
   private static let WORDS_ALONE = ["first", "run"]

   /// The lines of a text without their ends.
   static func lines(_ text: String) -> [String]
   {
      var lines = text.split(omittingEmptySubsequences: false, whereSeparator: \.isNewline).map(String.init)

      if lines.last == ""
      {
         lines.removeLast()
      }

      return lines
   }

   private static func is_number(_ text: some StringProtocol) -> Bool
   {
      return !text.isEmpty && text.allSatisfy { $0.isASCII && $0.isNumber }
   }

   // -- choices ------------------------------------------------------------------------------------------------------

   private static func text(ofChoice choice: Json) -> String
   {
      if let choices = choice.array
      {
         return choices.items.map(text(ofChoice:)).joined(separator: CHOICE_SEPARATOR)
      }

      if let word = choice.text
      {
         return word
      }

      if let given = choice.object, given.has("move")
      {
         return "move \(given["move"].words)" +
                (given.has("target") ? " \(TARGET_MARK)\(given["target"].words)" : "")
      }

      if let given = choice.object, given.has("switch")
      {
         return "switch \(given["switch"].words)"
      }

      return JsonText.format_flat(choice)
   }

   private static func choice(_ given: String) throws -> Json
   {
      let text = given.trimmed

      guard !WORDS_ALONE.contains(text) else
      {
         return .string(text)
      }

      let parts = text.split(separator: " ", maxSplits: 1, omittingEmptySubsequences: false)
      let word = parts[0]
      let rest = parts.count > 1 ? String(parts[1]).trimmed : ""

      if word == "switch", is_number(rest), let member = Int(rest)
      {
         return ["switch": .int(member)]
      }

      guard word == "move", !rest.isEmpty else
      {
         throw DocumentError("\(JsonText.repr(given)): a choice is first, run, move SLOT|NAME [\(TARGET_MARK)TARGET] " +
                             "or switch MEMBER")
      }

      let mark = rest.range(of: TARGET_MARK, options: .backwards)
      let what = (mark.map { String(rest[..<$0.lowerBound]) } ?? rest).trimmed
      let target = mark.map { String(rest[$0.upperBound...]).trimmed }

      guard !what.isEmpty, target.map(is_number) != false else
      {
         throw DocumentError("\(JsonText.repr(given)): move SLOT|NAME [\(TARGET_MARK)TARGET]")
      }

      let made = JsonObject([("move", is_number(what) ? Int(what).map(Json.int) ?? .big(what) : .string(what))])
      made.set("target", target.map { Int($0).map(Json.int) ?? .big($0) })
      return .object(made)
   }

   /// Every turn's choices, one turn for each line: "first", "run", "move 2", "move Strike @1", "switch 1"; those of
   /// several positions with " | " between.
   public static func text(ofChoices choices: [Json]) -> String
   {
      return choices.map(text(ofChoice:)).joined(separator: "\n")
   }

   private static func read<Value>(_ text: String, _ what: String, _ read: (String) throws -> Value) throws -> [Value]
   {
      return try lines(text).enumerated().filter { !$0.element.is_blank }.map { index, line in
         do
         {
            return try read(line)
         }
         catch
         {
            throw DocumentError("\(what) line \(index + 1): \(TurquoiseCore.words(for: error))")
         }
      }
   }

   /// Every turn's choices from their text; blank lines are left out.
   public static func choices(_ text: String) throws -> [Json]
   {
      return try read(text, "choices") { line in
         let parts = line.components(separatedBy: CHOICE_SEPARATOR.trimmed)
         return parts.count == 1 ? try choice(parts[0]) : .array(JsonArray(try parts.map(choice)))
      }
   }

   // -- answers ------------------------------------------------------------------------------------------------------

   /// The answers to effect code's questions, one for each line: "learn_move 0".
   public static func text(ofAnswers answers: [Json]) -> String
   {
      return answers.map { answer in
         guard let given = answer.object, given.count == 1 else
         {
            return JsonText.format_flat(answer)
         }

         return "\(given.keys[0]) \(given[given.keys[0]].words)"
      }.joined(separator: "\n")
   }

   /// The answers from their text; blank lines are left out.
   public static func answers(_ text: String) throws -> [Json]
   {
      return try read(text, "answers") { line in
         let parts = line.trimmed.split(separator: " ", maxSplits: 1, omittingEmptySubsequences: false)
         let kind = String(parts[0])
         let value = parts.count > 1 ? String(parts[1]).trimmed : ""

         guard BenchLanguage.ANSWER_KINDS.contains(kind), is_number(value) else
         {
            throw DocumentError("\(JsonText.repr(line.trimmed)): KIND N with KIND one of " +
                                BattleChecks.listed(BenchLanguage.ANSWER_KINDS))
         }

         return [kind: Int(value).map(Json.int) ?? .big(value)]
      }
   }

   // -- cells --------------------------------------------------------------------------------------------------------

   /// A column of the bench's tables and how its value is written.
   public struct Column
   {
      public enum Kind
      {
         case number
         case name

         /// Names with "," between; "-" is an empty one.
         case names

         /// "attack +2, defence -1".
         case stages

         /// "confusion 2, protect_chain 1".
         case counts

         /// "ep 5, uses 3/3/1".
         case pools
      }

      public let key: String
      public let kind: Kind

      init(_ key: String, _ kind: Kind)
      {
         self.key = key
         self.kind = kind
      }
   }

   public static let PARTY_COLUMNS = [Column("side", .number), Column("controller", .name), Column("flags", .names),
                                      Column("data", .name)]
   public static let MEMBER_COLUMNS = [Column("species", .name), Column("level", .number), Column("item", .name),
                                       Column("trait", .name), Column("moves", .names), Column("hp", .number),
                                       Column("status", .name), Column("resources", .pools)]
   public static let POKE_COLUMNS = [Column("party", .number), Column("member", .number), Column("hp", .number),
                                     Column("status", .name), Column("status_counter", .number),
                                     Column("status_aux", .number), Column("counters", .counts), Column("item", .name),
                                     Column("volatiles", .names), Column("stages", .stages),
                                     Column("resources", .pools)]

   private static func joined(_ parts: [String]) -> String { parts.joined(separator: LIST_SEPARATOR + " ") }

   private static func text(ofCell value: Json, _ kind: Column.Kind) -> String
   {
      switch (kind, value)
      {
         case (.names, .array(let names)):
            return joined(names.items.map { $0.is_null ? NONE : $0.words })

         case (.stages, .object(let stages)):
            return joined(stages.entries.map { name, value in
               "\(name) " + (value.integer.map { $0 < 0 ? "\($0)" : "+\($0)" } ?? value.words)
            })

         case (.counts, .object(let counts)):
            return joined(counts.entries.map { "\($0) \($1.words)" })

         case (.pools, .object(let pools)):
            return joined(pools.entries.map { name, value in
               "\(name) " + (value.array?.items.map(\.words).joined(separator: SLOT_SEPARATOR) ?? value.words)
            })

         default:
            return value.words
      }
   }

   private static func parts(_ text: String) -> [String]
   {
      return text.components(separatedBy: LIST_SEPARATOR).map(\.trimmed).filter { !$0.isEmpty }
   }

   /// A name and what follows its last space, or nil when either is missing.
   private static func pair(_ part: String) -> (name: String, value: String)?
   {
      guard let space = part.lastIndex(of: " ") else
      {
         return nil
      }

      return (String(part[..<space]).trimmed, String(part[part.index(after: space)...]))
   }

   private static func stages(_ text: String) throws -> Json
   {
      let made = JsonObject()

      for part in parts(text)
      {
         guard let (name, value) = pair(part), !name.isEmpty, let number = Int(value) else
         {
            throw DocumentError("\(JsonText.repr(part)): a stage is NAME VALUE (e.g. attack +2)")
         }

         made[name] = .int(number)
      }

      return .object(made)
   }

   private static func pools(_ text: String) throws -> Json
   {
      let made = JsonObject()

      for part in parts(text)
      {
         let found = pair(part)
         let values = (found?.value ?? "").components(separatedBy: SLOT_SEPARATOR).map { Int($0) }

         guard let name = found?.name, !name.isEmpty, !values.contains(nil) else
         {
            throw DocumentError("\(JsonText.repr(part)): a resource is NAME VALUE or NAME V/V/... (one per move slot)")
         }

         made[name] = values.count > 1 ? .integers(values.compactMap { $0 }) : .int(values[0]!)
      }

      return .object(made)
   }

   /// What a cell's text says: nil when it is empty, null for "-".
   private static func value(_ given: String, _ column: Column) throws -> Json?
   {
      let text = given.trimmed

      guard !text.isEmpty else
      {
         return .none
      }

      switch column.kind
      {
         case .number:
            guard let number = Int(text) else
            {
               throw DocumentError("\(column.key): \(JsonText.repr(text)) is not a number")
            }

            return .int(number)

         case .name:
            return .some(text == NONE ? .null : .string(text))

         case .names:
            return .array(JsonArray(parts(text).map { $0 == NONE ? .null : .string($0) }))

         case .stages, .counts:
            return try stages(text)

         case .pools:
            return try pools(text)
      }
   }

   /// A party, member or poke as the cells of a table's row.
   public static func cells(_ row: JsonObject, _ columns: [Column]) -> [String]
   {
      return columns.map { column in
         guard row.has(column.key) else
         {
            return ""
         }

         return row[column.key].is_null ? NONE : text(ofCell: row[column.key], column.kind)
      }
   }

   /// A party, member or poke from a table's cells: what the table shows comes first, and the keys it does not show
   /// stay as they were.
   public static func row(_ cells: [String], _ columns: [Column], base: JsonObject? = nil) throws -> JsonObject
   {
      let made = JsonObject()

      for (column, text) in zip(columns, cells)
      {
         if let value = try value(text, column)
         {
            made[column.key] = value
         }
      }

      for (key, value) in base?.entries.map({ $0 }) ?? [] where !columns.contains(where: { $0.key == key })
      {
         made[key] = value.copy()
      }

      return made
   }
}
