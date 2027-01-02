import Foundation

/// The code page a game names in its project manifest, with the fonts of its language.
enum GameCodePage
{
   private static let FOLDER = "data/text"
   private static let ENDING = ".codepage.json"
   private static let DEFAULT_PAGE = "assets/text/ascii.codepage.json"
   private static let DEFAULT_FONT = "assets/fonts/default_8x8.txt"

   private static func text_section(_ project: Document) throws -> JsonObject
   {
      if project.data["text"].is_null
      {
         return JsonObject()
      }

      guard let text = project.data.child("text") else
      {
         throw DocumentError("\(Files.name(of: project.path)): \"text\" must be an object")
      }

      return text
   }

   /// The language the game names, or nil.
   static func language(_ project: Document) throws -> String?
   {
      return try text_section(project).text("language").flatMap { $0.isEmpty ? nil : $0 }
   }

   /// The file of the game's page; nil: the game uses the engine's.
   static func path(_ project: Document) throws -> String?
   {
      guard let language = try language(project) else
      {
         return nil
      }

      guard let relative = try text_section(project).child("code_pages")?.text(language), !relative.isEmpty else
      {
         throw DocumentError("\(Files.name(of: project.path)): text.code_pages names no code page for the language " +
                             JsonText.repr(language))
      }

      return Files.join(ProjectManifest.game_folder(project.path), relative)
   }

   /// Opens the game's own page to change it.
   static func open(_ project: Document) throws -> Document
   {
      guard let path = try path(project) else
      {
         throw DocumentError("The game uses the engine's own code page (printable ASCII).")
      }

      return try Document.open(path, schema: CodePage.SCHEMA)
   }

   static func engine_page(_ engine: String) throws -> CodePage
   {
      return try CodePage(JsonText.load(Files.join(engine, DEFAULT_PAGE)), Files.name(of: DEFAULT_PAGE))
   }

   /// Gives the game its own copy of a page, the engine's unless given, and names it in the project (one undo step).
   /// - Returns: the new file.
   @discardableResult
   static func give_own(_ project: Document, engine: String, source: String? = nil, language: String? = nil,
                        replaces: Bool = false) throws -> String
   {
      let from = source ?? Files.join(engine, DEFAULT_PAGE)

      guard let data = try? JsonText.load(from) else
      {
         throw DocumentError("cannot read \(from) as JSON")
      }

      let language = try language ?? CodePageEdits.check(data).id
      let relative = "\(FOLDER)/\(language)\(ENDING)"
      let path = Files.join(ProjectManifest.game_folder(project.path), relative)

      try project.edit("Own code page")
      {
         guard project.data.get("text", missing: [:]).object != nil else
         {
            throw DocumentError("the project's \"text\" must be an object")
         }

         let text = project.data.child_or_new("text")
         let pages = text.child_or_new("code_pages")

         if pages.has(language), !replaces
         {
            throw DocumentError("the project already has a code page for \(JsonText.repr(language)) " +
                                "(\(pages[language].words)); replace it to import another")
         }

         let page = data.shallow_copy()
         page["id"] = .string(language)
         try JsonText.save(path, .object(page))
         pages[language] = .string(relative)
         text["language"] = .string(language)
      }

      return path
   }

   // -- fonts --------------------------------------------------------------------------------------------------------

   /// The font files of the game's language: the font, then files that add glyphs.
   static func fonts(_ project: Document, engine: String) throws -> [String]
   {
      let own = try language(project).flatMap { try text_section(project).child("fonts")?[$0] } ?? .null

      if own.is_null
      {
         return [Files.join(engine, DEFAULT_FONT)]
      }

      let names = own.array?.items.map(\.words) ?? [own.words]
      return names.map { Files.join(ProjectManifest.game_folder(project.path), $0) }
   }

   /// The font with the glyphs of all its files. One given twice keeps its first glyph; `problem` reports it.
   static func font(_ project: Document, engine: String) throws -> CellFont
   {
      return try joined(project, engine, keeps_first: true)
   }

   private static func joined(_ project: Document, _ engine: String, keeps_first: Bool) throws -> CellFont
   {
      let files = try fonts(project, engine: engine)
      var font = try CellFont(files.first ?? "")

      for file in files.dropFirst()
      {
         try font.add(CellFont(file), Files.name(of: file), keeps_first: keeps_first)
      }

      return font
   }

   /// Why the build would refuse the fonts with a page, or nil.
   static func font_problem(_ project: Document, _ page: CodePage, engine: String) -> String?
   {
      do
      {
         try joined(project, engine, keeps_first: false).check(page)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// The characters the game's texts use that a page lacks, each with the places that use it.
   static func missing(_ project: Document, _ page: CodePage, engine: String) throws -> OrderedMap<String, [String]>
   {
      var found = OrderedMap<String, [String]>([])

      for use in try TextUse.all(project, engine: engine)
      {
         for character in page.missing(in: use.plain, skipped: ["\n"])
         {
            found[character] = (found[character] ?? []) + [use.place]
         }
      }

      return found
   }
}
