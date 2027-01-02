import Foundation

/// A regular expression with Python's meaning of matching: anywhere, at the start or the whole text.
struct Pattern
{
   /// One match: the texts of its groups; group 0 is the whole match.
   struct Match
   {
      private let found: NSTextCheckingResult
      private let text: NSString

      fileprivate init(_ found: NSTextCheckingResult, _ text: NSString)
      {
         self.found = found
         self.text = text
      }

      /// The text of a group, or nil when it took no part in the match.
      subscript(group: Int) -> String?
      {
         let range = found.range(at: group)
         return range.location == NSNotFound ? nil : text.substring(with: range)
      }

      /// The text of a group that every match has.
      func text(_ group: Int) -> String { self[group] ?? "" }

      /// Where the match starts and ends, in UTF-16 units.
      var span: Range<Int> { found.range.location..<found.range.location + found.range.length }
   }

   private let expression: NSRegularExpression

   /// - Parameter pattern: a pattern of the program's own, so it is always well formed.
   init(_ pattern: String, _ options: NSRegularExpression.Options = [])
   {
      expression = try! NSRegularExpression(pattern: pattern, options: options)
   }

   /// The first match anywhere.
   func first(in text: String) -> Match? { match(text, []) }

   /// A match at the text's start.
   func start(of text: String) -> Match? { match(text, .anchored) }

   /// A match of the whole text.
   func whole(_ text: String) -> Match?
   {
      let units = text.utf16.count
      return all(in: text, .anchored).first { $0.span == 0..<units }
   }

   /// Every match, in order.
   func all(in text: String) -> [Match] { all(in: text, []) }

   /// The text with every match replaced.
   func replace(in text: String, _ change: (Match) -> String) -> String
   {
      let source = text as NSString
      var made = ""
      var place = 0

      for match in all(in: text)
      {
         made += source.substring(with: NSRange(location: place, length: match.span.lowerBound - place)) + change(match)
         place = match.span.upperBound
      }

      return made + source.substring(from: place)
   }

   private func all(in text: String, _ options: NSRegularExpression.MatchingOptions) -> [Match]
   {
      let source = text as NSString
      return expression.matches(in: text, options: options, range: NSRange(location: 0, length: source.length)).map {
         Match($0, source)
      }
   }

   private func match(_ text: String, _ options: NSRegularExpression.MatchingOptions) -> Match?
   {
      let source = text as NSString
      return expression.firstMatch(in: text, options: options, range: NSRange(location: 0, length: source.length)).map {
         Match($0, source)
      }
   }
}
