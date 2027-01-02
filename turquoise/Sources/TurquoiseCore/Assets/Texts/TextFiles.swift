import Foundation

/// Finds the files that belong to an asset manifest's texts.
enum TextFiles
{
   private static let CODE_PAGE_ENDING = ".codepage.json"
   private static let SCRIPTS = "scripts.json"
   private static let MANIFEST_ENDING = ".json"

   /// Folders above a table or font in which its manifest may lie, its own folder included.
   private static let OWNER_FOLDERS = 3

   /// Folders below a manifest's in which its scripts manifest may lie.
   private static let SCRIPTS_DEPTH = 2

   /// The code page of an imported game's texts: the only one in the manifest's folder or the one above. Nil when the
   /// manifest belongs to a project, which names its page itself.
   static func code_page(for manifest: String) -> String?
   {
      guard ProjectManifest.find(for: manifest) == nil else
      {
         return nil
      }

      let folder = Files.folder(of: manifest)

      return [folder, Files.folder(of: folder)].lazy.map {
         files(in: $0, ending: CODE_PAGE_ENDING)
      }.first { $0.count == 1 }?.first
   }

   /// The files of a folder whose names end in a text, in order.
   static func files(in folder: String, ending: String) -> [String]
   {
      let names = (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []
      return names.filter { $0.hasSuffix(ending) }.sorted().map { Files.join(folder, $0) }
   }

   /// The asset manifest that lists a text table or names a font; for a manifest the manifest itself. Nil: none near
   /// it.
   static func owner(of path: String) -> String?
   {
      let path = Files.full_path(path)
      var folder = path

      for _ in 0..<OWNER_FOLDERS
      {
         folder = Files.folder(of: folder)

         for candidate in files(in: folder, ending: MANIFEST_ENDING) where lists(candidate, path)
         {
            return candidate
         }
      }

      return nil
   }

   /// Whether an asset manifest is a file, or lists it as a table or names it as a font.
   private static func lists(_ manifest: String, _ path: String) -> Bool
   {
      // Only asset manifests are parsed: folders of tables may be large.
      guard let content = try? Files.read(manifest),
            String(decoding: content, as: UTF8.self).contains(AssetCompiler.SCHEMA),
            let data = try? JsonText.load(manifest), data.text("schema") == AssetCompiler.SCHEMA else
      {
         return false
      }

      let folder = Files.folder(of: manifest)
      let tables = data.array(AssetTables.TABLES)?.items.map(\.words) ?? []
      let fonts = data.objects("assets").filter { $0.text("kind") == AssetCompiler.Kind.FONT }
         .compactMap { $0.text("font") }
      return manifest == path || (tables + fonts).contains { Files.join(folder, $0) == path }
   }

   /// The scripts manifest that names an asset manifest: the project's, else one near it.
   static func scripts(naming manifest: String) -> String?
   {
      let manifest = Files.full_path(manifest)

      if let project = ProjectManifest.find(for: manifest), let data = try? JsonText.load(project),
         let named = try? ProjectManifest.files(data, at: project)["scripts"], Files.exists(named)
      {
         return named
      }

      let folder = Files.folder(of: manifest)

      for start in [folder, Files.folder(of: folder)]
      {
         var folders = [start]

         for _ in 0...SCRIPTS_DEPTH
         {
            for candidate in folders.map({ Files.join($0, SCRIPTS) }) where names(candidate, manifest)
            {
               return candidate
            }

            folders = folders.flatMap(Files.folders)
         }
      }

      return nil
   }

   private static func names(_ scripts: String, _ manifest: String) -> Bool
   {
      let relative = Files.exists(scripts) ? (try? JsonText.load(scripts))?.text("assets") : nil
      return relative.map { Files.join(Files.folder(of: scripts), $0) == manifest } == true
   }
}
