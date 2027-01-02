import Foundation

/// A command as a line of text and back, as a shell reads it.
enum ShellWords
{
   private static let QUOTE: Character = "'"
   private static let DOUBLE_QUOTE: Character = "\""
   private static let ESCAPE: Character = "\\"

   /// What "\" keeps its meaning before inside double quotes.
   private static let ESCAPED_IN_QUOTES: Set<Character> = [DOUBLE_QUOTE, ESCAPE]
   private static let SPACES: Set<Character> = [" ", "\t", "\n", "\r", "\r\n"]
   private static let PLAIN = Set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_@%+=:,./-")

   private static func quoted(_ word: String) -> String
   {
      if !word.isEmpty, word.allSatisfy(PLAIN.contains)
      {
         return word
      }

      return "'" + word.replacingOccurrences(of: "'", with: "'\"'\"'") + "'"
   }

   /// The words as a line.
   static func join(_ words: [String]) -> String { words.map(quoted).joined(separator: " ") }

   /// The words of a line.
   static func split(_ line: String) throws -> [String]
   {
      var words: [String] = []
      var word: String?
      var quote: Character?
      var characters = Array(line)[...]

      while let next = characters.popFirst()
      {
         if let open = quote
         {
            if next == open
            {
               quote = nil
            }
            else if next == ESCAPE, open == DOUBLE_QUOTE
            {
               guard let escaped = characters.popFirst() else
               {
                  throw DocumentError("No escaped character")
               }

               word?.append(ESCAPED_IN_QUOTES.contains(escaped) ? String(escaped) : "\(ESCAPE)\(escaped)")
            }
            else
            {
               word?.append(next)
            }
         }
         else if next == QUOTE || next == DOUBLE_QUOTE
         {
            quote = next
            word = word ?? ""
         }
         else if next == ESCAPE
         {
            guard let escaped = characters.popFirst() else
            {
               throw DocumentError("No escaped character")
            }

            word = (word ?? "") + String(escaped)
         }
         else if SPACES.contains(next)
         {
            word.map { words.append($0) }
            word = nil
         }
         else
         {
            word = (word ?? "") + String(next)
         }
      }

      guard quote == nil else
      {
         throw DocumentError("No closing quotation")
      }

      return words + [word].compactMap { $0 }
   }
}
