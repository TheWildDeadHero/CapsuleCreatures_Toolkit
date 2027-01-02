/// The texts of a table beside those of the other languages.
struct TableLanguages
{
   /// A key's text in a language.
   struct Entry: Equatable
   {
      enum Source
      {
         /// The language's own, or one for every language.
         case own

         /// The fallback language's, which a build takes instead.
         case fallback
         case missing
      }

      let text: String
      let source: Source
   }

   /// A key with its text in each language.
   typealias Row = (key: String, entries: [Entry])

   static let MISSING = "(missing)"

   /// Missing keys named for each language.
   private static let MISSING_SHOWN = 8

   /// The languages of the tables, in order.
   let languages: [String]

   /// The language a build takes, or nil.
   let build: String?
   let rows: [Row]

   /// What there is to say about the languages.
   let notes: [String]

   /// What the compiler says against the manifest's languages, or nil.
   let problem: String?

   /// - Parameters:
   ///   - tables: every table that belongs to the shown one's texts, that one included.
   ///   - missing_only: only the keys that a language lacks.
   init(_ shown: Document, among tables: [Document], _ project: AssetProject, open: [String: JsonObject],
        missing_only: Bool)
   {
      let data = tables.map { (path: $0.path, data: $0.data) }
      let matrix = Dictionary(uniqueKeysWithValues: AssetTables.key_matrix(data).map { ($0.key, $0.tables) })
      let own = shown.data.get(AssetTables.LANGUAGE, missing: "").words
      let found = Set(data.map { $0.data.get(AssetTables.LANGUAGE, missing: "").words }).subtracting([""]).sorted()
      let languages = found.isEmpty ? [own] : found
      let fallback = AssetTables.language(project, AssetTables.FALLBACK)
      let by_path = Dictionary(uniqueKeysWithValues: tables.map { ($0.path, $0) })

      func entry(_ key: String, _ language: String) -> Entry
      {
         let places = matrix[key] ?? [:]

         if let path = places[language] ?? places[""]
         {
            return Entry(text: TableLanguages.text(by_path[path], key), source: .own)
         }

         guard let fallback, fallback != language, let path = places[fallback] else
         {
            return Entry(text: TableLanguages.MISSING, source: .missing)
         }

         return Entry(text: "(\(fallback)) \(TableLanguages.text(by_path[path], key))", source: .fallback)
      }

      (self.languages, build) = (languages, AssetTables.build_language(project, open: open))
      rows = TextTableEdits.rows(shown).map { row in (row.key, languages.map { entry(row.key, $0) }) }
         .filter { !missing_only || $0.entries.contains { $0.source != .own } }

      let taken = "A build takes \(build ?? "no language")" + (fallback.map { ", with \($0) for what it lacks" } ?? "")
      notes = [taken] + AssetTables.missing_translations(data).map { language, keys in
         let filled = AssetTables.fallback_keys(data, language, fallback: fallback).count
         return "\(language) lacks \(keys.count) keys" + (filled > 0 ? " (\(filled) from \(fallback ?? ""))" : "") +
                ": " +
                keys.prefix(TableLanguages.MISSING_SHOWN).joined(separator: ", ") +
                (keys.count > TableLanguages.MISSING_SHOWN ? "..." : "")
      }
      problem = AssetTables.language_problem(project, open: open)
   }

   /// A text on one line.
   private static func text(_ table: Document?, _ key: String) -> String
   {
      let row = table.flatMap { try? TextTableEdits.entry($0, key) }
      return (row?.text ?? "").replacingOccurrences(of: "\n", with: "\\n")
   }
}
