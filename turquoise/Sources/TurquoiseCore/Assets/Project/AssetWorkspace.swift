import Foundation

/// What the tabs of the Assets page work on together: the open manifest, the text tables and fonts it reaches, and what
/// the compiler said of it last.
final class AssetWorkspace
{
   let project: AssetProject

   /// What texts are encoded and measured with.
   let settings: TextSettings

   /// Why the game's own text settings can't be used, or nil.
   let settings_problem: String?

   /// The engine's numbers of text windows.
   let window_rules: TextWindowRules

   /// What the compiler said of each asset, by its key.
   private(set) var reports: [String: AssetReport] = [:]

   /// What is wrong with the manifest as a whole.
   private(set) var problems: [String] = []

   /// The tables and fonts opened so far, by their paths.
   private(set) var tables: [String: Document] = [:]
   private(set) var fonts: [String: Document] = [:]

   private static let FONTS = "fonts"
   private var screen_font: ScreenFont?

   init(_ project: AssetProject) throws
   {
      self.project = project
      window_rules = TextWindowRules(project.engine)

      do
      {
         settings = try TextSettings.read(for: project.document.path, page: project.page)
         settings_problem = nil
      }
      catch
      {
         settings = try TextSettings(page: project.page)
         settings_problem = words(for: error)
      }

      project.page = settings.page
      validate()
   }

   var path: String { project.document.path }

   /// The documents opened besides the manifest.
   var documents: [Document] { [tables, fonts].flatMap { $0.sorted { $0.key < $1.key }.map(\.value) } }

   /// The data of the opened tables: a language is chosen by what is in them now.
   var open_tables: [String: JsonObject] { tables.mapValues(\.data) }

   /// Compiles every asset.
   func validate()
   {
      let found = project.validate()
      problems = found.problems
      reports = Dictionary(found.reports.map { ($0.key.words, $0) }, uniquingKeysWith: { $1 })
   }

   /// How many assets there are and whether they compile, in a line.
   var summary: String
   {
      let bad = problems.count + reports.values.count { $0.error != nil }
      return "\(reports.count) assets · " + (bad > 0 ? "\(bad) with problems" : "all compile")
   }

   /// A text table to edit; every tab gets the same document.
   func table(_ path: String) throws -> Document
   {
      let table = try tables[path] ?? TextTableEdits.open(path)
      tables[path] = table
      return table
   }

   /// A font to edit; from now on texts are measured with it as it is here.
   func font(_ path: String) throws -> Document
   {
      let font = try fonts[path] ?? FontEdits.open(path)
      fonts[path] = font
      settings.open_fonts[path] = font
      return font
   }

   /// The compiled font of a font asset, with its unsaved changes; nil when it is missing or doesn't compile.
   func compiled_font(_ key: String) -> CompiledFont?
   {
      let path = AssetTables.fonts(project).first { $0.label == key }?.path
      return path.flatMap { try? settings.font($0) }
   }

   /// The text of a table's key, looked for in some tables first; else the words themselves, with "\\n" for a new line.
   func text(_ words: String, first: (TableReference) -> Bool = { _ in false }) -> String
   {
      let set = AssetTables.table_set(project)

      for reference in set.filter(first) + set.filter({ !first($0) })
      {
         if let table = try? table(reference.path), let row = try? TextTableEdits.entry(table, words)
         {
            return row.text
         }
      }

      return words.replacingOccurrences(of: "\\n", with: "\n")
   }

   /// The 8 by 8 font the game prints single texts in: its language's own, or the engine's.
   func printed_font() throws -> ScreenFont
   {
      if let screen_font
      {
         return screen_font
      }

      let made = try ScreenFont(game_fonts() ?? [Files.join(project.engine, ScreenFont.DEFAULT_FILE)], project.page)
      screen_font = made
      return made
   }

   /// The font files the game's project names for its language, or nil.
   private func game_fonts() -> [String]?
   {
      guard let manifest = ProjectManifest.find(for: path), let text = (try? JsonText.load(manifest))?.child("text"),
            let named = text.text(AssetTables.LANGUAGE).flatMap({ text.child(AssetWorkspace.FONTS)?[$0] }) else
      {
         return nil
      }

      let folder = Files.folder(of: Files.folder(of: manifest))
      let files = named.array?.texts ?? [named.text].compactMap { $0 }
      return files.isEmpty ? nil : files.map { Files.join(folder, $0) }
   }
}
