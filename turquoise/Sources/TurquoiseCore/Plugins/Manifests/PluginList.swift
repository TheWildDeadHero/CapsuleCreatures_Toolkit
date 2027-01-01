import Foundation

/// The plugins of a game as its project manifest lists them, and those in its folder that are off.
struct PluginList
{
   /// A plugin's folder: listed (on), or only there.
   struct Entry
   {
      /// As the manifest writes it, from the game's folder.
      let relative: String
      let folder: String
      let is_on: Bool

      /// Its manifest, or nil when it can't be read.
      let plugin: PluginManifest?

      /// Why it would not load, or nil.
      let problem: String?

      var title: String { plugin?.title ?? Files.name(of: folder) }
   }

   /// Where a game's own plugins are.
   static let FOLDER = "plugins"

   private static let OWN = "\(ToolkitFolder.PACKAGE)/extensions"

   let entries: [Entry]

   /// Reads the plugins, checking them in the order they load in.
   /// - Parameter toolkit: the folder with the toolkit's Python package, whose own parts load first; or nil.
   init(_ data: JsonObject, at manifest: String, toolkit: String?) throws
   {
      let game = ProjectManifest.game_folder(manifest)
      var checks = PluginChecks(studio: PluginChecks.version(of: toolkit))
      let own = PluginList.with_manifest(toolkit.map { Files.join($0, PluginList.OWN) })
      own.forEach { try? checks.add($0, is_own: true) }

      let listed = try PluginFolders.listed(data, at: manifest)
      let written = data.texts(PluginFolders.KEY)
      let on = zip(written, listed).map { relative, folder in
         let problem = Compiled { try checks.add(folder) }.error
         return Entry(relative: relative, folder: folder, is_on: true, plugin: try? PluginManifest.read(folder),
                      problem: problem)
      }

      // Those that are off are checked as if they came after the others.
      let off = PluginList.with_manifest(Files.join(game, PluginList.FOLDER)).filter {
         !listed.contains(Files.real_path($0))
      }.map { folder -> Entry in
         var checks = checks
         return Entry(relative: Files.relative(folder, to: game), folder: folder, is_on: false,
                      plugin: try? PluginManifest.read(folder), problem: Compiled { try checks.add(folder) }.error)
      }
      entries = on + off
   }

   private static func with_manifest(_ folder: String?) -> [String]
   {
      return folder.map(Files.folders(in:))?.filter { Files.exists(Files.join($0, PluginManifest.FILE)) } ?? []
   }

   // -- changes ------------------------------------------------------------------------------------------------------

   private static func edit(_ document: Document, _ label: String, _ change: (inout [String]) throws -> Void) throws
   {
      try document.edit(label)
      {
         _ = try PluginFolders.listed(document.data, at: document.path)
         var listed = document.data.texts(PluginFolders.KEY)
         try change(&listed)

         if listed.isEmpty
         {
            document.data.remove(PluginFolders.KEY)
         }
         else
         {
            document.data[PluginFolders.KEY] = .strings(listed)
         }
      }
   }

   /// Turns a plugin on: it loads after the others.
   static func turn_on(_ document: Document, _ entry: Entry) throws
   {
      try edit(document, "Turn on \(entry.title)") { $0.append(entry.relative) }
   }

   /// Turns a plugin off; its folder stays. The data it has on the game's records stays too, and the build refuses that
   /// without the plugin.
   static func turn_off(_ document: Document, _ entry: Entry) throws
   {
      try edit(document, "Turn off \(entry.title)") { $0.removeAll { $0 == entry.relative } }
   }

   /// Moves a plugin in the order they load in.
   static func move(_ document: Document, _ entry: Entry, by steps: Int) throws
   {
      try edit(document, "Move \(entry.title)")
      { listed in
         guard let from = listed.firstIndex(of: entry.relative), listed.indices.contains(from + steps) else
         {
            throw DocumentError("\(entry.title) is \(steps < 0 ? "first" : "last") already")
         }

         listed.insert(listed.remove(at: from), at: from + steps)
      }
   }

   /// Adds a plugin and turns it on. One from outside the game is copied into it, so the game stays whole.
   static func add(_ document: Document, from folder: String) throws
   {
      let plugin = try PluginManifest.read(folder)
      let game = ProjectManifest.game_folder(document.path)
      var place = Files.real_path(folder)

      if !PlainPath.is_inside(place, Files.real_path(game))
      {
         place = Files.join(game, "\(FOLDER)/\(Files.name(of: folder))")

         guard !Files.exists(place) else
         {
            throw DocumentError("\(place) exists already; turn that plugin on, or remove its folder first")
         }

         do
         {
            try FileManager.default.createDirectory(atPath: Files.folder(of: place), withIntermediateDirectories: true)
            try FileManager.default.copyItem(atPath: folder, toPath: place)
         }
         catch
         {
            throw DocumentError("\(plugin.title) was not copied into the game: \(error.localizedDescription)")
         }
      }

      guard try !PluginFolders.listed(document.data, at: document.path).contains(Files.real_path(place)) else
      {
         throw DocumentError("\(plugin.title) is on already")
      }

      let relative = Files.relative(Files.real_path(place), to: Files.real_path(game))
      try edit(document, "Add \(plugin.title)") { $0.append(relative) }
   }
}
