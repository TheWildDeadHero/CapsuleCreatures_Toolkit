import Foundation

/// Every text of a game that its build encodes with the game's code page, and where it is.
struct TextUse
{
   let place: String
   let text: String

   /// Whether braces in it are markup.
   let has_markup: Bool

   private static let MARKUP = Pattern(#"\{[^{}]*\}"#)

   init(_ place: String, _ text: String, has_markup: Bool = false)
   {
      self.place = place
      self.text = text
      self.has_markup = has_markup
   }

   /// What of it reaches the page.
   var plain: String { has_markup ? TextUse.MARKUP.replace(in: text) { _ in "" } : text }

   /// The texts of a game, file by file. A file that cannot be read has none here; its own page says what is wrong.
   static func all(_ project: Document, engine: String) throws -> [TextUse]
   {
      let files = try ProjectManifest.files(project.data, at: project.path)
      let readers: [(String, (String) -> [TextUse])] = [
         ("maps", locations), ("assets", assets), ("scripts", { scripts($0, engine) }), ("battle", BattleTextUses.all)]

      return readers.flatMap { key, read in
         files[key].flatMap { Files.is_file($0) ? read($0) : nil } ?? []
      }
   }

   private static func assets(_ path: String) -> [TextUse]
   {
      let entries = (try? JsonText.load(path))?.objects("assets") ?? []

      return entries.filter { $0.text("kind") == "text" }.compactMap { asset in
         asset.text("text").map { TextUse("assets: \(asset["key"].is_null ? "None" : asset["key"].words)", $0) }
      }
   }

   private static func locations(_ path: String) -> [TextUse]
   {
      let found = (try? JsonText.load(path))?.child("locations") ?? JsonObject()

      return found.entries.compactMap { key, location in
         location.object?.text("name").map { TextUse("world: location \(key)", $0) }
      }
   }

   /// The texts in the sources of the scripts.
   private static func scripts(_ path: String, _ engine: String) -> [TextUse]
   {
      guard let sources = (try? JsonText.load(path))?["sources"].array,
            let machine = try? ScriptMachine(engine: engine) else
      {
         return []
      }

      let keywords = ScriptLanguage(machine).keywords

      return sources.items.flatMap { source -> [TextUse] in
         let relative = source.words
         let file = Files.join(Files.folder(of: path), relative)

         guard let text = try? Files.text(file),
               let tokens = try? ScriptLexer.tokens(text, file: Files.name(of: file), keywords: keywords) else
         {
            return []
         }

         return tokens.filter { $0.kind == .text }.map { TextUse("scripts: \(relative) line \($0.line)", $0.text) }
      }
   }
}
