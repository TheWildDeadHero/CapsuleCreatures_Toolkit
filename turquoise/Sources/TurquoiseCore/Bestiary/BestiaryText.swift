import Foundation

/// How the bestiary's values are written in text fields, and read back.
public enum BestiaryText
{
   static let SEPARATOR = ","

   /// Between the flags of one item of a list of flags ("a+b, c").
   private static let FLAG_SEPARATOR = "+"

   /// A text that names nothing.
   static let NONE = "-"
   static let AT_LEAST = ">="
   private static let PERCENT = 100
   private static let PERCENT_DECIMALS = 1

   /// A hundredth of a percent: chances are shown as percentages down to it.
   private static let PERCENT_STEPS = 100
   private static let CHANCE_DIGITS = 2

   // -- lists --------------------------------------------------------------------------------------------------------

   /// "a, b" as names; an empty text and "-" are none.
   static func names(_ text: String, separator: String = SEPARATOR) -> [String]
   {
      guard !text.trimmed.isEmpty, text.trimmed != NONE else
      {
         return []
      }

      return text.components(separatedBy: separator).map(\.trimmed).filter { !$0.isEmpty }
   }

   static func joined(_ words: [String]) -> String { words.joined(separator: "\(SEPARATOR) ") }

   // -- values -------------------------------------------------------------------------------------------------------

   /// A value typed for a parameter of a kind: a number (decimal or 0x), a text as it is, a name, flags as "a, b", a
   /// list as "1, 2" and a list of flags as "a+b, c".
   public static func value(_ parameter: JsonObject, _ text: String) throws -> Json
   {
      let kind = parameter.text("kind") ?? ""

      guard kind == BestiaryFormat.LIST else
      {
         return kind == BestiaryFormat.ValueKind.text.rawValue ? .string(text) : try scalar(kind, text)
      }

      let item_kind = parameter.text("of") ?? ""
      return .array(JsonArray(try names(text).map { item in
         item_kind == BestiaryFormat.ValueKind.flags.rawValue ? .strings(names(item, separator: FLAG_SEPARATOR))
                                                              : try scalar(item_kind, item)
      }))
   }

   private static func scalar(_ kind: String, _ text: String) throws -> Json
   {
      switch kind
      {
         case BestiaryFormat.ValueKind.number.rawValue:
            guard let number = WholeNumber.read(text) else
            {
               throw DocumentError("a number, got \(JsonText.repr(text))")
            }

            return .int(number)

         case BestiaryFormat.ValueKind.flags.rawValue:
            return .strings(names(text, separator: text.contains(FLAG_SEPARATOR) ? FLAG_SEPARATOR : SEPARATOR))

         default:
            return .string(text.trimmed)
      }
   }

   /// A value as a text `value` reads back; empty for none.
   public static func format(_ parameter: JsonObject, _ value: Json) -> String
   {
      guard !value.is_null else
      {
         return ""
      }

      let kind = parameter.text("kind")

      guard let items = value.array?.items,
            kind == BestiaryFormat.ValueKind.flags.rawValue || kind == BestiaryFormat.LIST else
      {
         return value.words
      }

      let holds_flags = parameter.text("of") == BestiaryFormat.ValueKind.flags.rawValue
      return joined(items.map { item in
         guard holds_flags, let flags = item.array else
         {
            return item.words
         }

         return flags.items.map(\.words).joined(separator: FLAG_SEPARATOR)
      })
   }

   // -- shares -------------------------------------------------------------------------------------------------------

   /// A tier's least share as the manifest writes it: "20%" and "1/5" stay texts, a plain number becomes one.
   public static func share(_ text: String) throws -> Json
   {
      let text = text.trimmed

      guard !text.isEmpty else
      {
         throw DocumentError("a tier needs a min: the least share of a table, e.g. 20%, 1/5, 0.2 or 0")
      }

      switch try? JsonText.parse(text)
      {
         case .int(let number):
            return .int(number)

         case .double(let number):
            return .double(number)

         default:
            return .string(text)
      }
   }

   public static func format(share: Json) -> String { share.text ?? JsonText.format_flat(share) }

   /// A share as a percentage: "33.3%", "100%".
   public static func percent(_ share: Fraction) -> String
   {
      let number = Double(share.n) / Double(share.d) * Double(PERCENT)
      return without_zeros(String(format: "%.\(PERCENT_DECIMALS)f", number)) + "%"
   }

   /// A chance as an exact percentage, else as a fraction: "50%", "12.5%", "1/3".
   public static func chance(_ chance: Fraction) -> String
   {
      let steps = Fraction(chance.n * PERCENT * PERCENT_STEPS, chance.d)

      guard steps.d == 1 else
      {
         return "\(chance.n)/\(chance.d)"
      }

      return without_zeros(String(format: "%.\(CHANCE_DIGITS)f", Double(steps.n) / Double(PERCENT_STEPS))) + "%"
   }

   /// A decimal number without the zeros at its end.
   private static func without_zeros(_ text: String) -> String
   {
      return text.trimmed_end(of: "0").trimmed_end(of: ".")
   }

   // -- conditions ---------------------------------------------------------------------------------------------------

   /// A rule's condition: "seen", "caught", "COUNTER>=N" or "research_level>=N", several joined with ",".
   public static func condition(_ text: String) throws -> Json
   {
      let words = joined([BestiaryFormat.SEEN, BestiaryFormat.CAUGHT])
      let conditions = try names(text).map { part -> Json in
         let halves = part.components(separatedBy: AT_LEAST)

         guard halves.count > 1 else
         {
            guard [BestiaryFormat.SEEN, BestiaryFormat.CAUGHT].contains(part) else
            {
               throw DocumentError("\(JsonText.repr(part)): a condition is \(words), COUNTER\(AT_LEAST)N or " +
                                   "\(BestiaryFormat.RESEARCH_LEVEL)\(AT_LEAST)N")
            }

            return .string(part)
         }

         guard let least = WholeNumber.read(halves.dropFirst().joined(separator: AT_LEAST)) else
         {
            throw DocumentError("\(JsonText.repr(part)): COUNTER\(AT_LEAST)N takes a whole number")
         }

         let name = halves[0].trimmed
         let level = BestiaryFormat.RESEARCH_LEVEL
         return name == level ? .object(JsonObject([(level, .int(least))]))
                              : ["param": .string(name), "at_least": .int(least)]
      }

      guard let first = conditions.first else
      {
         throw DocumentError("a rule needs a condition: \(words) or COUNTER\(AT_LEAST)N")
      }

      return conditions.count == 1 ? first : .array(JsonArray(conditions))
   }

   public static func format(condition: Json) -> String
   {
      return joined((condition.array?.items ?? [condition]).map { part in
         guard let given = part.object else
         {
            return part.words
         }

         return given.has(BestiaryFormat.RESEARCH_LEVEL)
            ? "\(BestiaryFormat.RESEARCH_LEVEL)\(AT_LEAST)\(given[BestiaryFormat.RESEARCH_LEVEL].words)"
            : "\(given["param"].words)\(AT_LEAST)\(given["at_least"].words)"
      })
   }

   // -- numbers ------------------------------------------------------------------------------------------------------

   /// Whole numbers joined with ",".
   /// - Parameter what: what they are, for a refusal.
   public static func numbers(_ text: String, _ what: String) throws -> [Int]
   {
      let parts = names(text)
      let numbers = parts.compactMap(WholeNumber.read)

      guard numbers.count == parts.count else
      {
         throw DocumentError("\(what): whole numbers joined with ',', got \(JsonText.repr(text))")
      }

      return numbers
   }

   /// A task's points: one number for every step, or one each.
   public static func points(_ text: String) throws -> Json
   {
      let numbers = try numbers(text, "points")

      guard let first = numbers.first else
      {
         throw DocumentError("points: a number, or one number per step")
      }

      return numbers.count == 1 ? .int(first) : .integers(numbers)
   }

   /// A number or a list of them.
   public static func format(numbers: Json) -> String
   {
      return joined((numbers.array?.items ?? (numbers.is_null ? [] : [numbers])).map(\.words))
   }
}

/// Whole numbers as Python's int(text, 0) reads them.
enum WholeNumber
{
   private static let PREFIXES = [("0x", 16), ("0o", 8), ("0b", 2)]
   private static let DECIMAL = 10
   private static let GROUP = "_"

   /// Decimal, or with "0x", "0o" or "0b" in front; "_" may stand between digits. Nil: it is no number.
   static func read(_ text: String) -> Int?
   {
      var digits = text.trimmed.lowercased()
      var sign = ""

      if let first = digits.first, "+-".contains(first)
      {
         sign = first == "-" ? "-" : ""
         digits.removeFirst()
      }

      let prefix = PREFIXES.first { digits.hasPrefix($0.0) }
      digits.removeFirst(prefix?.0.count ?? 0)

      // A prefix may be followed by "_" itself.
      if prefix != nil, digits.hasPrefix(GROUP)
      {
         digits.removeFirst()
      }

      let groups = digits.components(separatedBy: GROUP)
      let joined = groups.joined()

      guard groups.allSatisfy({ !$0.isEmpty }), joined.first?.isASCII == true, !"+-".contains(joined.first ?? "+"),
            prefix != nil || !joined.hasPrefix("0") || joined.allSatisfy({ $0 == "0" }) else
      {
         return nil
      }

      return Int(sign + joined, radix: prefix?.1 ?? DECIMAL)
   }
}
