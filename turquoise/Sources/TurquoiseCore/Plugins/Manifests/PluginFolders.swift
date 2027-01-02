/// The game a file belongs to and the plugins it lists: only those load.
enum PluginFolders
{
   /// The key of the project manifest that lists them.
   static let KEY = "plugins"

   private static let PROJECT = "reference/project.json"

   /// How many folders above a file's own are looked in for the game.
   private static let DEPTH = 3

   /// The game's manifest in the nearest folder above a file for which a check holds.
   private static func search(_ path: String, _ is_wanted: (_ manifest: String, _ folder: String) -> Bool) -> String?
   {
      var folder = Files.folder(of: Files.real_path(path))

      for _ in 0...DEPTH
      {
         let manifest = Files.join(folder, PROJECT)

         if Files.is_file(manifest), is_wanted(manifest, folder)
         {
            return manifest
         }

         if folder == "/"
         {
            break
         }

         folder = Files.folder(of: folder)
      }

      return nil
   }

   private static func project(_ manifest: String) -> JsonObject?
   {
      let data = try? JsonText.parse(Files.text(manifest)).object
      return data?.text("schema") == GameFile.PROJECT_SCHEMA ? data : nil
   }

   /// The manifest of the game a file belongs to: the file itself, or the one that names it.
   static func game(of path: String) -> String?
   {
      let wanted = Files.real_path(path)
      return search(path)
      { manifest, folder in
         let named = project(manifest)?.entries.compactMap { $1.text } ?? []
         return Files.real_path(manifest) == wanted ||
            named.contains { !$0.isEmpty && Files.real_path(Files.join(folder, $0)) == wanted }
      }
   }

   /// The manifest of the game whose world this is.
   static func game(of_world path: String) -> String?
   {
      let wanted = Files.real_path(path)
      return search(path)
      { manifest, folder in
         project(manifest)?.text("maps").map { Files.real_path(Files.join(folder, $0)) == wanted } ?? false
      }
   }

   /// The plugin folders a game lists, with their full paths.
   static func listed(_ data: JsonObject, at manifest: String) throws -> [String]
   {
      let folder = Files.folder(of: Files.folder(of: manifest))

      guard let listed = data.get(KEY, missing: []).array, listed.texts.count == listed.count else
      {
         throw DocumentError("\(manifest): plugins lists plugin folders (relative to \(folder))")
      }

      return listed.texts.map { Files.real_path(Files.join(folder, $0)) }
   }

   /// Whether a game lists a plugin with a connector, as the plugins' manifests say; without one the engine's part for
   /// them is not needed.
   static func has_connector(_ data: JsonObject, at manifest: String) -> Bool
   {
      guard let folders = try? listed(data, at: manifest) else
      {
         return true
      }

      return folders.contains
      { folder in
         let manifest = try? JsonText.parse(Files.text(Files.join(folder, PluginManifest.FILE))).object
         return manifest.map { !$0["connector"].is_null } ?? false
      }
   }
}
