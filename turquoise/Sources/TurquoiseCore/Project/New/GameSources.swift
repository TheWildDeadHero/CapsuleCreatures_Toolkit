import Foundation

/// Where new games come from: the toolkit with its own templates, the engine with its samples, the reference rules
/// beside them, and the templates of plugins.
struct GameSources
{
   private static let TEMPLATES = "templates"
   private static let ENGINE_SAMPLES = "samples"
   private static let APPS = "apps"
   private static let SCENE = "starter_scene"

   /// Names a checkout of the reference rules.
   private static let REFERENCE_VARIABLE = "CAPSULE_REFERENCE"
   private static let REFERENCE_REPOSITORY = "CapsuleCreatures_PocketProject"
   private static let REFERENCE_RULES = "rules"

   /// The repository the toolkit is a folder of, and how copies of it to work in are named.
   private static let UMBRELLA = "CapsuleCreatures"
   private static let WORK_COPY = Pattern(#"-work\d*$"#)
   private static let WORK_ENDING = "-work"
   private static let EDITOR = "editor"

   /// The folder with the toolkit's Python package, or nil when the toolkit was not found.
   let toolkit: String?

   /// The engine's folder, or nil when it was not found.
   let engine: String?
   var environment = ProcessInfo.processInfo.environment

   /// The templates plugins give, with the plugin's id.
   var plugin_templates: [(plugin: String, path: String)] = []

   /// The toolkit's Python package.
   private var package: String? { toolkit.map { Files.join($0, ToolkitFolder.PACKAGE) } }

   /// The toolkit's whole checkout: the package is in a folder of it, but not in the application.
   private var toolkit_root: String?
   {
      return toolkit.map { Files.name(of: $0) == GameSources.EDITOR ? Files.folder(of: $0) : $0 }
   }

   /// A file of the first scene new games get.
   func scene_file(_ name: String) throws -> String
   {
      guard let package else
      {
         throw DocumentError("The toolkit's files were not found, so there is nothing to make a new game from.")
      }

      return Files.join(package, "\(GameSources.SCENE)/\(name)")
   }

   /// The folders with a file of a name in them, in a folder.
   private static func manifests(_ folder: String, _ file: String) -> [String]
   {
      return Files.folders(in: folder).map { Files.join($0, file) }.filter(Files.exists)
   }

   // -- templates ----------------------------------------------------------------------------------------------------

   /// The reference rules: a checkout named by the environment, or one beside the toolkit, the one of the same work
   /// copy first.
   private var reference: String?
   {
      var places = [environment[GameSources.REFERENCE_VARIABLE]].compactMap { $0 }.filter { !$0.isEmpty }

      if let root = toolkit_root
      {
         let above = Files.folder(of: root)
         let copy = Files.name(of: above).hasPrefix(GameSources.UMBRELLA) ? above : root
         let own = GameSources.WORK_COPY.first(in: Files.name(of: copy)).map { $0.text(0) }
         places += ([own].compactMap { $0 } + [GameSources.WORK_ENDING, ""]).map {
            Files.join(Files.folder(of: copy),
                       "\(GameSources.REFERENCE_REPOSITORY)\($0)/\(GameSources.REFERENCE_RULES)")
         }
      }

      return places.first { Files.is_folder(Files.join($0, GameSources.TEMPLATES)) }.map(Files.real_path)
   }

   /// Every template: the toolkit's own, the engine's samples, the reference rules', then the plugins'. A name that is
   /// found again is left out.
   func templates() -> (found: [GameTemplate], problems: [String])
   {
      let groups: [(String?, GameTemplate.Origin)] = [
         (package.map { Files.join($0, GameSources.TEMPLATES) }, .built_in),
         (engine.map { Files.join($0, GameSources.ENGINE_SAMPLES) }, .engine),
         (reference.map { Files.join($0, GameSources.TEMPLATES) }, .reference)]
      var read: [() throws -> GameTemplate] = []

      for (folder, origin) in groups
      {
         read += (folder.map { GameSources.manifests($0, GameTemplate.FILE) } ?? []).map { path in
            { try GameTemplate(path: path, origin) }
         }
      }

      read += plugin_templates.map { plugin, path in
         {
            do
            {
               return try GameTemplate(path: path, .plugin, plugin: plugin)
            }
            catch
            {
               throw DocumentError("plugin \(plugin): \(words(for: error))")
            }
         }
      }

      var found: [GameTemplate] = []
      var problems = engine == nil ? ["The engine was not found: its samples are missing here."] : []

      for template in read
      {
         do
         {
            let made = try template()

            if let first = found.first(where: { $0.id == made.id })
            {
               problems.append("template \(JsonText.repr(made.id)) of \(made.folder) is left out: \(first.label) has " +
                               "that id")
            }
            else
            {
               found.append(made)
            }
         }
         catch
         {
            problems.append(words(for: error))
         }
      }

      return (found, problems)
   }

   // -- samples ------------------------------------------------------------------------------------------------------

   /// The engine's sample games that can be copied.
   func samples() -> (found: [SampleGame], problems: [String])
   {
      guard let engine else
      {
         return ([], ["The engine was not found: its samples are missing here."])
      }

      var found: [SampleGame] = []
      var problems: [String] = []

      for path in GameSources.manifests(Files.join(engine, GameSources.APPS), SampleGame.FILE)
      {
         do
         {
            found.append(try SampleGame(path: path))
         }
         catch
         {
            problems.append(words(for: error))
         }
      }

      return (found, problems)
   }

   /// The folders a copy never goes into: the engine and the toolkit.
   var protected_folders: [String] { [toolkit_root, engine].compactMap { $0 }.map(Files.real_path) }

   /// The engine's sample world, or nil when it is not there.
   var sandbox_world: String?
   {
      let path = engine.map { Files.join($0, "apps/sandbox_map/data/world.json") }
      return path.flatMap { Files.is_file($0) ? $0 : nil }
   }
}
