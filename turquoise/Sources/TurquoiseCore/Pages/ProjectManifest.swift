/// A game's project manifest (reference/project.json) and the files it names.
public enum ProjectManifest
{
   private static let FILE = "reference/project.json"

   /// The data files a manifest may name.
   private static let FILE_KEYS = ["maps", "assets", "scripts", "battle", "audio", "bestiary"]

   /// The project manifest of the game a file belongs to, or nil outside any game.
   public static func find(for file: String) -> String?
   {
      var folder = Files.full_path(file)

      repeat
      {
         folder = Files.folder(of: folder)
         let manifest = Files.join(folder, FILE)

         if Files.exists(manifest)
         {
            return manifest
         }
      }
      while folder != "/"

      return nil
   }

   /// The game's folder, the one reference/ is in: the manifest's paths count from it.
   static func game_folder(_ manifest: String) -> String { Files.folder(of: Files.folder(of: manifest)) }

   /// The full paths of the data files a manifest names; a file may be missing.
   public static func files(_ data: JsonObject, at manifest: String) throws -> [String: String]
   {
      var files: [String: String] = [:]

      for key in FILE_KEYS where !data[key].is_null
      {
         guard let relative = data.text(key), !relative.isEmpty else
         {
            throw DocumentError("\(Files.name(of: manifest)): \(JsonText.repr(key)) must be a path relative to the " +
                                "game folder")
         }

         files[key] = Files.join(game_folder(manifest), relative)
      }

      return files
   }

   /// The code page of the game's language, or nil when it names none: the engine's own is used.
   static func code_page(_ data: JsonObject, at manifest: String) throws -> CodePage?
   {
      guard let text = data.child("text"), let language = text.text("language"), !language.isEmpty else
      {
         return nil
      }

      guard let relative = text.child("code_pages")?.text(language), !relative.isEmpty else
      {
         throw DocumentError("\(Files.name(of: manifest)): text.code_pages names no code page for the language " +
                             JsonText.repr(language))
      }

      return try CodePage(JsonText.load(Files.join(game_folder(manifest), relative)), Files.name(of: relative))
   }
}
