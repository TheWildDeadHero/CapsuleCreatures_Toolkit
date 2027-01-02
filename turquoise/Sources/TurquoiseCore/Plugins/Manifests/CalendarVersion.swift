import Foundation

/// A calendar version, YYYY.MM.DD.MMMM: the UTC date and the minutes since midnight, always with its zeros, so versions
/// sort as numbers and as text.
struct CalendarVersion: Comparable
{
   private static let SHAPE = Pattern(#"([0-9]{4})\.([0-9]{2})\.([0-9]{2})\.([0-9]{4})"#)
   private static let CLAUSE = Pattern(#"\s*(>=|<=|==|>|<)\s*(\S+)\s*"#)
   private static let PARTS = 1...4

   /// The groups of a clause.
   private static let OPERATOR = 1
   private static let VERSION = 2

   private static let MONTHS = 12
   private static let DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
   private static let FEBRUARY = 2
   private static let LEAP_DAY = 29
   private static let LEAP_YEARS = (every: 4, not_every: 100, but_every: 400)
   private static let LAST_MINUTE = 1439

   /// Months a part of the plugin interface keeps working after it was given up.
   private static let NOTICE_MONTHS = 6

   private let numbers: [Int]

   private static func days(_ year: Int, _ month: Int) -> Int
   {
      let is_leap = year % LEAP_YEARS.every == 0 &&
                    (year % LEAP_YEARS.not_every != 0 || year % LEAP_YEARS.but_every == 0)
      return month == FEBRUARY && is_leap ? LEAP_DAY : DAYS[month - 1]
   }

   /// Reads a version. Throws when it is not written with all its zeros, or is no real date and minute.
   init(_ value: Json) throws
   {
      guard let found = value.text.flatMap(CalendarVersion.SHAPE.whole) else
      {
         throw DocumentError("version \(JsonText.repr(value)) must be zero-padded YYYY.MM.DD.MMMM (UTC date, minutes " +
                             "since 00:00)")
      }

      numbers = CalendarVersion.PARTS.compactMap { Int(found.text($0)) }
      let (year, month, day, minutes) = (numbers[0], numbers[1], numbers[2], numbers[3])

      guard 1...CalendarVersion.MONTHS ~= month, 1...CalendarVersion.days(year, month) ~= day,
            minutes <= CalendarVersion.LAST_MINUTE else
      {
         throw DocumentError("version \(JsonText.repr(value)) is not a real UTC date and minute")
      }
   }

   init(_ text: String) throws { try self.init(.string(text)) }

   static func < (a: CalendarVersion, b: CalendarVersion) -> Bool { a.numbers.lexicographicallyPrecedes(b.numbers) }

   /// Whether the version meets a requirement such as ">=2026.10.01.0000, <2027.01.01.0000".
   func satisfies(_ requirement: String) throws -> Bool
   {
      for clause in requirement.components(separatedBy: ",")
      {
         guard let found = CalendarVersion.CLAUSE.whole(clause) else
         {
            throw DocumentError("requirement \(JsonText.repr(requirement)): each clause is an operator and a version")
         }

         let other = try CalendarVersion(found.text(CalendarVersion.VERSION))
         let is_met: Bool

         switch found.text(CalendarVersion.OPERATOR)
         {
            case ">=":
               is_met = self >= other

            case "<=":
               is_met = self <= other

            case "==":
               is_met = self == other

            case ">":
               is_met = self > other

            default:
               is_met = self < other
         }

         // The clauses after one that is not met are not read.
         if !is_met
         {
            return false
         }
      }

      return true
   }

   /// The first date on which something given up in this version may be gone, YYYY.MM.DD.
   var removable_from: String
   {
      let month = numbers[1] - 1 + CalendarVersion.NOTICE_MONTHS
      let (new_year, new_month) = (numbers[0] + month / CalendarVersion.MONTHS, month % CalendarVersion.MONTHS + 1)
      let day = min(numbers[2], CalendarVersion.days(new_year, new_month))
      return String(format: "%04d.%02d.%02d", new_year, new_month, day)
   }
}
