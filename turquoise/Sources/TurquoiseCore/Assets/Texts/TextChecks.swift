/// A page of credits.
struct CreditsEntry: Equatable
{
   var heading: String
   var names: String
}

/// Checks and changes the single texts of an asset manifest, and its credits.
enum TextChecks
{
   /// Columns of 8 pixels across the screen.
   static let SCREEN_COLUMNS = 30

   /// Lines of names a page of credits shows.
   static let NAMES_ROWS = 4

   /// The start of credits keys unless the user says otherwise.
   static let CREDITS = "CREDITS"

   private static let KEY_START = "text:"
   private static let HEADING = "HEAD"
   private static let NAMES = "NAMES"

   /// The fewest digits of a page's number in its keys.
   private static let DIGITS = 2

   /// What marks a problem that stops the build.
   static let ERROR = "error: "

   /// What is wrong with a text where it is shown.
   static func problems(_ text: String, columns: Int = SCREEN_COLUMNS, rows: Int? = nil, _ page: CodePage) -> [String]
   {
      let lines = text.components(separatedBy: "\n")
      let pieces = lines.map(page.pieces)
      let bad = Set(pieces.joined().filter { $0.codes == nil }.map(\.text))
         .sorted { $0.unicodeScalars.lexicographicallyPrecedes($1.unicodeScalars) }
      var found: [String] = []

      if !bad.isEmpty
      {
         found.append("\(ERROR)not in the code page \(JsonText.repr(page.id)): " +
                      bad.map { JsonText.repr($0) }.joined(separator: " "))
      }

      for (index, line) in pieces.enumerated()
      {
         // Cells, not characters: one piece may print several codes.
         let width = line.reduce(0) { $0 + ($1.codes?.count ?? 1) }

         if width > columns
         {
            found.append("line \(index + 1) is \(width) characters; \(columns) fit")
         }
      }

      if let rows, lines.count > rows
      {
         found.append("\(lines.count) lines; \(rows) fit")
      }

      return found
   }

   /// Which half of which page of credits a key names, or nil.
   private static func credits_part(_ key: String, _ prefix: String) -> (is_heading: Bool, number: Int)?
   {
      let upper = key.uppercased()

      for half in [HEADING, NAMES]
      {
         let start = "\(KEY_START)\(prefix) \(half) ".uppercased()

         if upper.hasPrefix(start)
         {
            let digits = upper.dropFirst(start.count)
            let is_number = !digits.isEmpty && digits.allSatisfy { $0.isASCII && $0.isNumber }
            return is_number ? Int(digits).map { (half == HEADING, $0) } : nil
         }
      }

      return nil
   }

   /// Whether a key belongs to a page of credits.
   static func is_credits(_ key: String, _ prefix: String = CREDITS) -> Bool { credits_part(key, prefix) != nil }

   private static func is_credits(_ asset: JsonObject, _ prefix: String) -> Bool
   {
      return asset.text("kind") == AssetCompiler.Kind.TEXT && is_credits(asset.text("key") ?? "", prefix)
   }

   /// The pages of credits by their numbers; a missing half is empty.
   static func credits(_ project: AssetProject, _ prefix: String = CREDITS) -> [CreditsEntry]
   {
      var pages: [Int: CreditsEntry] = [:]

      for asset in project.assets(AssetCompiler.Kind.TEXT)
      {
         guard let part = credits_part(asset.text("key") ?? "", prefix) else
         {
            continue
         }

         let text = asset.text("text") ?? ""
         var page = pages[part.number] ?? CreditsEntry(heading: "", names: "")
         page.heading = part.is_heading ? text : page.heading
         page.names = part.is_heading ? page.names : text
         pages[part.number] = page
      }

      return pages.sorted { $0.key < $1.key }.map(\.value)
   }

   /// Replaces the credits by pages numbered from 1. They take the place of the first old page.
   static func set_credits(_ project: AssetProject, _ pages: [CreditsEntry], _ prefix: String = CREDITS) throws
   {
      let list = project.data.array_or_new("assets")
      let is_old = list.items.map { $0.object.map { is_credits($0, prefix) } == true }
      let at = is_old.firstIndex(of: true) ?? list.count
      let digits = max(DIGITS, String(pages.count).count)

      let made = pages.enumerated().flatMap { index, page in
         let number = String(index + 1)
         let shown = String(repeating: "0", count: digits - number.count) + number
         return [(HEADING, page.heading), (NAMES, page.names)].map { half, text in
            JsonObject([("key", .string("\(KEY_START)\(prefix) \(half) \(shown)")),
                        ("kind", .string(AssetCompiler.Kind.TEXT)), ("text", .string(text))])
         }
      }

      // Nothing before the first old page is taken out, so its place stays the same.
      let kept = zip(list.items, is_old).filter { !$1 }.map { $0.0 }
      list.items = Array(kept[..<at]) + made.map(Json.object) + Array(kept[at...])

      for asset in made
      {
         try project.check_new_key(asset["key"], ignoring: asset)
      }
   }

   /// Reads credits from a plain text: pages between empty lines, each with its heading first.
   static func parse_credits(_ text: String) -> [CreditsEntry]
   {
      let lines = text.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")

      return lines.split { $0.trimmed.isEmpty }.map { block in
         let trimmed = block.map { String($0.reversed().drop(while: \.isWhitespace).reversed()) }
         return CreditsEntry(heading: trimmed[0].trimmed, names: trimmed.dropFirst().joined(separator: "\n"))
      }
   }

   /// Writes credits as the plain text `parse_credits` reads.
   static func format_credits(_ pages: [CreditsEntry]) -> String
   {
      let blocks = pages.map { $0.heading + ($0.names.isEmpty ? "" : "\n" + $0.names) }
      return blocks.joined(separator: "\n\n") + (pages.isEmpty ? "" : "\n")
   }

   /// Sets a text; one that doesn't exist yet is added.
   static func set_text(_ project: AssetProject, _ key: String, _ text: String) throws
   {
      guard let asset = project.find(key) else
      {
         try project.add(JsonObject([("key", .string(key)), ("kind", .string(AssetCompiler.Kind.TEXT)),
                                     ("text", .string(text))]))
         return
      }

      guard asset.text("kind") == AssetCompiler.Kind.TEXT else
      {
         throw DocumentError("\(JsonText.repr(key)) is a \(asset["kind"].words), not a text")
      }

      asset["text"] = .string(text)
   }
}
