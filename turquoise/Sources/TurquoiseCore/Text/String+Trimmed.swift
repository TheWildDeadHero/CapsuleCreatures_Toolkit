import Foundation

extension String
{
   /// The text without white space at its ends.
   var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

   /// The text without any of some characters at its end.
   func trimmed_end(of characters: String) -> String
   {
      var kept = Substring(self)

      while let last = kept.last, characters.contains(last)
      {
         kept.removeLast()
      }

      return String(kept)
   }
}

extension String
{
   private static let LINE_ENDS: Set<Unicode.Scalar> = ["\n", "\u{B}", "\u{C}", "\u{1C}", "\u{1D}", "\u{1E}", "\u{85}",
                                                        "\u{2028}", "\u{2029}"]

   /// The lines of the text as Python's splitlines() gives them: every kind of line end counts, a last one adds no
   /// line.
   var python_lines: [String]
   {
      var lines: [String] = []
      var line = String.UnicodeScalarView()
      var is_open = false
      var last: Unicode.Scalar?

      for scalar in unicodeScalars
      {
         // The second half of a CR LF pair.
         let is_paired = scalar == "\n" && last == "\r"
         last = scalar

         if is_paired
         {
            continue
         }

         if scalar == "\r" || String.LINE_ENDS.contains(scalar)
         {
            lines.append(String(line))
            line = String.UnicodeScalarView()
            is_open = false
         }
         else
         {
            line.append(scalar)
            is_open = true
         }
      }

      return is_open ? lines + [String(line)] : lines
   }
}
