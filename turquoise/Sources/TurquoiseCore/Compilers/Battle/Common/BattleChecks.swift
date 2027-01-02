import Foundation

/// Value checks of the battle compiler, with its wording (the engine's tools/battlec/common.py).
public enum BattleChecks
{
   public static let U8_MAX = 0xFF
   public static let U16_MAX = 0xFFFF
   static let I16_MAX = 0x7FFF
   static let I8_MIN = -0x80
   static let I8_MAX = 0x7F

   /// "None" in a field of 8 bits, and of 16.
   public static let NONE8 = 0xFF
   public static let NONE16 = 0xFFFF

   /// x1 in 8-bit fixed point, and the largest such factor.
   public static let Q8_ONE = 256
   static let Q8_MAX = 0x7FFF

   public static let PERCENT = 100

   /// Numbers in a pair ([n, m] odds, [min, max] turns, [level, move]).
   static let PAIR = 2

   /// Largest denominator a decimal number is approximated with.
   private static let DENOMINATOR_LIMIT = 4096

   /// Refuses anything but an object with known keys.
   @discardableResult
   static func keys(_ value: Json, _ allowed: Set<String>, _ where_: String) throws -> JsonObject
   {
      guard let found = value.object else
      {
         throw ManifestError("\(where_): must be an object")
      }

      let unknown = found.keys.filter { !allowed.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw ManifestError("\(where_): unknown key(s) \(listed(unknown))")
      }

      return found
   }

   /// A whole number inside a range.
   @discardableResult
   static func integer(_ value: Json, _ lowest: Int, _ highest: Int, _ where_: String) throws -> Int
   {
      guard let number = value.integer, number >= lowest, number <= highest else
      {
         throw ManifestError("\(where_): must be an integer \(lowest)-\(highest), got \(JsonText.repr(value))")
      }

      return number
   }

   /// A fraction ("1/8", "50%", 0.125 or a whole number), as it is written: "2/4" stays 2 over 4.
   static func fraction(_ value: Json, _ where_: String) throws -> BattleValues.Ratio
   {
      switch value
      {
         case .bool:
            throw ManifestError("\(where_): expected a fraction")

         case .int(let number):
            return BattleValues.Ratio(number, 1)

         case .double(let number):
            if let found = Fraction(number, limit: DENOMINATOR_LIMIT)
            {
               return BattleValues.Ratio(found.n, found.d)
            }

         case .string(let text):
            if let found = ratio(text)
            {
               return found
            }

         default:
            break
      }

      throw ManifestError("\(where_): expected a fraction like \"1/8\", \"30%\" or 0.125, got \(JsonText.repr(value))")
   }

   private static func ratio(_ text: String) -> BattleValues.Ratio?
   {
      let parts = text.split(separator: "/", omittingEmptySubsequences: false).map { $0.trimmed_spaces }

      if parts.count == PAIR, parts.allSatisfy({ !$0.isEmpty && $0.utf8.allSatisfy(\.is_digit) }),
         let n = Int(parts[0]), let d = Int(parts[1])
      {
         return d > 0 ? BattleValues.Ratio(n, d) : nil
      }

      // A percentage has digits on both sides of its point.
      let number = text.trimmed_spaces.dropLast()

      guard text.trimmed_spaces.hasSuffix("%"), number.last?.isWhitespace == true || number.last?.isNumber == true,
            !number.trimmed_spaces.hasPrefix("."), !number.trimmed_spaces.hasSuffix(".") else
      {
         return nil
      }

      return Fraction(text).map { BattleValues.Ratio($0.n, $0.d) }
   }

   /// A multiplier in 8-bit fixed point, rounded to the nearest.
   static func q8(_ value: Json, _ where_: String, _ lowest: Int = 0, _ highest: Int = Q8_MAX) throws -> Int
   {
      let ratio = try fraction(value, where_)
      let doubled = ratio.n.multipliedReportingOverflow(by: Q8_ONE * PAIR)
      let found = doubled.overflow ? Int.max : floor_divide(doubled.partialValue + ratio.d, PAIR * ratio.d)

      guard found >= lowest, found <= highest else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) is out of range")
      }

      return found
   }

   /// Division that rounds down.
   static func floor_divide(_ a: Int, _ b: Int) -> Int { a / b - (a % b != 0 && (a < 0) != (b < 0) ? 1 : 0) }

   /// Whole-number odds: "1/3", "30%" or [n, m], at most 1.
   static func odds(_ value: Json, _ where_: String, limit: Int = U16_MAX) throws -> BattleValues.Ratio
   {
      let found: BattleValues.Ratio

      if let pair = value.array, pair.count == PAIR
      {
         found = BattleValues.Ratio(try integer(pair[0], 0, limit, where_), try integer(pair[1], 1, limit, where_))
      }
      else
      {
         found = try fraction(value, where_)
      }

      guard found.d <= limit, found.n <= found.d else
      {
         throw ManifestError("\(where_): odds \(JsonText.repr(value)) must be at most 1 with a denominator up to " +
                             "\(limit)")
      }

      return found
   }

   /// A true or false key with a default.
   static func flag(_ entry: JsonObject, _ key: String, _ missing: Bool, _ where_: String) throws -> Bool
   {
      guard let found = entry.get(key, missing: .bool(missing)).flag else
      {
         throw ManifestError("\(where_).\(key): true or false")
      }

      return found
   }

   /// A constant's name made from a shown name: capitals, digits and underscores.
   public static func identifier(_ name: String) -> String
   {
      let parts = name.utf8.split { !($0.is_lower || $0.is_upper || $0.is_digit) }.map { String(Substring($0)) }
      let found = parts.joined(separator: "_").uppercased()
      return found.isEmpty || found.utf8.first!.is_digit ? "_" + found : found
   }

   /// Whether a name is lower case, digits and underscores with a letter first.
   static func is_lower_name(_ name: String) -> Bool { RulesetLanguage.is_formula_name(name) }

   /// Names with commas between them.
   static func listed(_ names: some Sequence<String>) -> String { names.joined(separator: ", ") }
}

extension StringProtocol
{
   /// The text without spaces at its ends.
   var trimmed_spaces: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}

/// The numbers of one kind of entry by name.
public struct BattleNames
{
   /// What the names are, for messages.
   public let kind: String

   /// The names, in the order of their numbers.
   public let names: [String]

   /// The number of the first.
   public let first: Int

   private let numbers: [String: Int]

   /// Reads the names of a manifest's entries.
   init(_ kind: String, _ entries: [Json], _ where_: String, first: Int = 0) throws
   {
      var numbers: [String: Int] = [:]

      for (index, entry) in entries.enumerated()
      {
         guard let name = entry.object?.text("name"), !name.is_blank else
         {
            throw ManifestError("\(where_)[\(index)]: needs a name")
         }

         guard numbers[name] == nil else
         {
            throw ManifestError("\(where_)[\(index)]: duplicate \(kind) \(JsonText.repr(name))")
         }

         numbers[name] = first + index
      }

      self.kind = kind
      self.first = first
      self.numbers = numbers
      names = entries.map { $0.object!.text("name")! }
   }

   /// Numbers some names that are known to differ.
   init(_ kind: String, names: [String], first: Int = 0)
   {
      self.kind = kind
      self.names = names
      self.first = first
      numbers = Dictionary(names.enumerated().map { ($1, first + $0) }) { $1 }
   }

   /// A name's number, or nil when it is unknown.
   public func number(_ name: String) -> Int? { numbers[name] }

   /// A name's number.
   func number(_ value: Json, _ where_: String) throws -> Int
   {
      guard let found = value.text.flatMap({ numbers[$0] }) else
      {
         throw ManifestError("\(where_): unknown \(kind) \(JsonText.repr(value))")
      }

      return found
   }

   /// The name with a number.
   public func name(of number: Int) -> String? { names.indices.contains(number - first) ? names[number - first] : nil }
}

/// Encodes the texts of one compile: with the game's code page, its terms and its field placeholders.
struct BattleTexts
{
   let page: CodePage

   /// The words of each concept.
   var terms = JsonObject()

   /// The arguments of the game's own placeholders.
   var field: [String: Int] = [:]

   /// The codes of a name, which has no terms.
   func text(_ value: Json, _ where_: String, _ placeholders: Set<String> = []) throws -> [Int]
   {
      var markup = CodePage.Markup()
      markup.placeholders = placeholders
      return try page.encode(value, where_, markup)
   }

   /// The codes of a text that may use terms and the game's placeholders.
   func term_text(_ value: Json, _ where_: String, _ placeholders: Set<String> = []) throws -> [Int]
   {
      var markup = CodePage.Markup()
      markup.placeholders = placeholders.union(field.keys)
      markup.known.merge(field) { $1 }
      markup.terms = terms
      return try page.encode(value, where_, markup)
   }
}

extension Json
{
   /// What a loop of the engine's compilers goes over: a list's values, a text's letters or an object's keys.
   var sequence: [Json]?
   {
      return array?.items ?? text.map { $0.unicodeScalars.map { .string(String($0)) } } ??
             object?.keys.map(Json.string)
   }
}

extension JsonObject
{
   /// The values under a key as the engine goes over them; none when the key is missing.
   func sequence(_ key: String, _ where_: String) throws -> [Json]
   {
      guard has(key) else
      {
         return []
      }

      guard let values = self[key].sequence else
      {
         throw ManifestError("\(where_).\(key) must be a list")
      }

      return values
   }

   /// A text of 1 to `most` letters under a key.
   func short_text(_ key: String, missing: Json = nil, _ most: Int) -> String?
   {
      return get(key, missing: missing).text.flatMap { (1...most).contains($0.unicodeScalars.count) ? $0 : nil }
   }
}
