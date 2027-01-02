import Foundation

/// Finds what to color in a script source.
public struct ScriptColors
{
   private static let TYPES: Set = ["u8", "u16", "u32", "permanent", "daily", "area", "map", "yes", "no", "true",
                                    "false"]

   /// Comments, texts, references to assets, numbers and words. An unfinished block comment goes on to the end.
   private static let PARTS = try! NSRegularExpression(pattern: #"""
      (//[^\n]*|/\*[\s\S]*?(?:\*/|\z))
      |("(?:[^"\\\n]|\\.)*")
      |([A-Za-z_][A-Za-z0-9_]*):(?:"(?:[^"\\\n]|\\.)*"|([A-Za-z0-9_][A-Za-z0-9_.'-]*))
      |(-?\b(?:0[xX][0-9A-Fa-f]+|[0-9]+)\b)
      |([A-Za-z_][A-Za-z0-9_]*)
      """#, options: .allowCommentsAndWhitespace)

   /// The groups of the pattern.
   private enum Part
   {
      static let COMMENT = 1
      static let TEXT = 2
      static let NAME_SPACE = 3
      static let ASSET = 4
      static let NUMBER = 5
   }

   private let keywords: Set<String>
   private let reserved: Set<String>

   public init(_ words: ScriptWords, _ language: ScriptLanguage)
   {
      keywords = words.keywords
      reserved = language.keywords
   }

   /// The stretches to color, in order. Places count UTF-16 units.
   public func spans(_ source: String) -> [CodeField.Span]
   {
      let text = source as NSString
      var spans: [CodeField.Span] = []
      var at = 0

      while let match = ScriptColors.PARTS.firstMatch(in: source, range: NSRange(location: at, length: text.length - at))
      {
         let group = { (index: Int) -> String? in
            let range = match.range(at: index)
            return range.location == NSNotFound ? nil : text.substring(with: range)
         }
         var range = match.range
         let kind: CodeField.SpanKind?

         if group(Part.COMMENT) != nil
         {
            kind = .comment
         }
         else if group(Part.TEXT) != nil
         {
            kind = .text
         }
         else if group(Part.NUMBER) != nil
         {
            kind = .number
         }
         else if let name_space = group(Part.NAME_SPACE)
         {
            // Next to a word of the language the colon stands alone: "flag seen:daily".
            if reserved.contains(name_space) || group(Part.ASSET).map(reserved.contains) == true
            {
               range = match.range(at: Part.NAME_SPACE)
               kind = word(name_space)
            }
            else
            {
               kind = .reference
            }
         }
         else
         {
            kind = word(text.substring(with: range))
         }

         if let kind
         {
            spans.append(CodeField.Span(range.location, range.length, kind))
         }

         at = range.location + range.length
      }

      return spans
   }

   private func word(_ text: String) -> CodeField.SpanKind?
   {
      return ScriptColors.TYPES.contains(text) ? .type : keywords.contains(text) ? .keyword : nil
   }
}
