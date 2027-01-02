/// Finds the files of a game from another of its files: through its project, or by looking around.
enum GameFiles
{
   static let WORLD = "world.json"
   static let ASSETS = "assets.json"

   /// A file the game's project names, or nil.
   static func named(_ key: String, for file: String) -> String?
   {
      guard let project = ProjectManifest.find(for: file),
            let relative = (try? JsonText.load(project))?.text(key), !relative.isEmpty else
      {
         return nil
      }

      // The project lies in a folder of its own inside the game's.
      let path = Files.join(Files.folder(of: Files.folder(of: project)), relative)
      return Files.exists(path) ? path : nil
   }

   /// The files of a name beside a file, in the folder above and in the folders of both.
   static func nearby(_ name: String, _ file: String) -> [String]
   {
      let here = Files.folder(of: file)
      let folders = [here, Files.folder(of: here)].flatMap { [$0] + Files.folders(in: $0) }
      return folders.map { Files.join($0, name) }.distinct().filter(Files.exists)
   }

   /// The file the game's project names, else those of a name around a file.
   static func find(_ key: String, _ name: String, for file: String) -> [String]
   {
      return named(key, for: file).map { [$0] } ?? nearby(name, file)
   }

   /// The worlds an asset manifest's game has.
   static func worlds(for assets: String) -> [String] { find("maps", WORLD, for: assets) }

   /// The scripts of an asset manifest's game: those its project names, else those of the first world that names some.
   static func scripts(for assets: String) -> String?
   {
      return named("scripts", for: assets) ?? worlds(for: assets).lazy.compactMap { world in
         let relative = (try? JsonText.load(world))?.text("scripts")
         return relative.map { Files.join(Files.folder(of: world), $0) }.flatMap { Files.exists($0) ? $0 : nil }
      }.first
   }
}
