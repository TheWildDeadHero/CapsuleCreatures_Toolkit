/// What the texts of an asset manifest are encoded and measured with: the code page, the placeholders of the scripts,
/// and the fonts compiled so far.
final class TextSettings
{
   let page: CodePage

   /// How the game writes field texts.
   let game: GameTexts

   /// The placeholders of the scripts manifest, or nil when it declares none.
   let placeholders: ScriptPlaceholders?

   /// Fonts being edited, by their paths: their data is used instead of the file's.
   var open_fonts: [String: Document] = [:]

   private var fonts: [String: CompiledFont] = [:]

   init(page: CodePage, _ placeholders: ScriptPlaceholders? = nil) throws
   {
      self.page = page
      self.placeholders = placeholders?.field == nil ? nil : placeholders
      game = try self.placeholders.map { try GameTexts(page: page, $0) } ?? GameTexts(page: page)
   }

   /// The settings of the game an asset manifest belongs to.
   /// - Parameter page: the page of its project, used when no other lies beside the manifest.
   static func read(for manifest: String, page: CodePage) throws -> TextSettings
   {
      var page = page

      if let file = TextFiles.code_page(for: manifest)
      {
         do
         {
            page = try CodePage(JsonText.load(file), Files.name(of: file))
         }
         catch
         {
            throw DocumentError(words(for: error))
         }
      }

      guard let scripts = TextFiles.scripts(naming: TextFiles.owner(of: manifest) ?? manifest) else
      {
         return try TextSettings(page: page)
      }

      do
      {
         let data = try JsonText.load(scripts)

         // Without placeholders braces are characters, and the battle data doesn't matter.
         return data.has("placeholders") ? try TextSettings(page: page, ScriptPlaceholders(
            data, page: page, RecordRoles.read(data, at: scripts))) : try TextSettings(page: page)
      }
      catch
      {
         throw DocumentError("\(Files.name(of: scripts)): \(words(for: error))")
      }
   }

   /// A font compiled for the page.
   func font(_ path: String) throws -> CompiledFont
   {
      if let open = open_fonts[path]
      {
         return try FontEdits.compile(open, page)
      }

      do
      {
         let font = try fonts[path] ?? FontCompiler.load(path, page)
         fonts[path] = font
         return font
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// A table text's codes.
   func encode(_ text: String, _ where_: String) throws -> [Int]
   {
      do
      {
         return try game.encode(.string(text), where_)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// What a preview shows for each placeholder: a term's text, else its name in capitals.
   func stand_ins() -> [Int: [Int]]
   {
      var shown = game.terms

      for (name, argument) in game.field?.placeholders ?? [:] where shown[argument] == nil
      {
         shown[argument] = stand_in(name)
      }

      return shown
   }

   /// A placeholder's name in capitals up to a colon, without the characters the page lacks.
   private func stand_in(_ name: String) -> [Int]
   {
      let shown = name.split(separator: ":", omittingEmptySubsequences: false).first ?? ""
      return shown.uppercased().unicodeScalars.flatMap { page.codes(of: String($0)) ?? [] }
   }
}
