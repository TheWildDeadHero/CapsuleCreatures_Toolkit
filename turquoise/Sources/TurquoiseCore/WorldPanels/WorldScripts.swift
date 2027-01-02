import Foundation

/// The scripts, flags and variables a world's files may name, from its scripts manifest.
final class WorldScripts
{
   /// What was found.
   struct Names
   {
      /// In the order they are declared.
      var scripts: [String] = []
      var flags: [String] = []
      var variables: [(name: String, range: ClosedRange<Int>)] = []

      /// Scripts that may wait, directly or through calls.
      var waiting: Set<String> = []

      /// Scripts that use their object's switches, directly or through calls.
      var using_switches: Set<String> = []

      /// Why they can't be trusted, or nil.
      var problem: String?

      /// The bestiary whose names they may use, or nil.
      var bestiary: String?

      /// The first error of the scripts, when they were read but do not compile.
      var error: String?

      /// The manifest's file, or nil when the world and its game name none.
      var file: String?

      /// The names as the compilers check with them.
      var checked: WorldNames
      {
         var names = WorldNames()

         if let file
         {
            names.source = Files.name(of: file)
            names.scripts = WorldScripts.numbered(scripts)
            names.flags = WorldScripts.numbered(flags)
            names.waiting = waiting
            names.self_scripts = using_switches
            names.variables = Dictionary(variables.enumerated().map { ($1.name, .init(id: $0, range: $1.range)) },
                                         uniquingKeysWith: { first, _ in first })
         }

         return names
      }
   }

   private static let KEY = "scripts"

   private let world: World
   private let engine: () throws -> String
   private var found = Names()

   /// Grows each time the names were read again.
   private(set) var reading = 0

   /// When the files the names come from changed last.
   private var read_at: [Date?]?

   /// - Parameter engine: gives the engine's folder; it fails when none is found.
   init(_ world: World, engine: @escaping () throws -> String)
   {
      self.world = world
      self.engine = engine
   }

   private static func numbered(_ names: [String]) -> [String: Int]
   {
      return Dictionary(names.enumerated().map { ($1, $0) }, uniquingKeysWith: { first, _ in first })
   }

   /// The game's code page of scripts and names.
   func page() throws -> CodePage { try EngineFolder.default_page(engine()) }

   /// The scripts manifest: the one the world names, else the one its game does.
   private var file: String?
   {
      if let own = world.file.data.text(WorldScripts.KEY), !own.isEmpty
      {
         return Files.join(Files.folder(of: world.file.path), own)
      }

      guard let project = ProjectManifest.find(for: world.file.path), let data = try? JsonText.load(project) else
      {
         return nil
      }

      return try? ProjectManifest.files(data, at: project)[WorldScripts.KEY]
   }

   /// The names, read again when a file they come from changed.
   var names: Names
   {
      guard let file else
      {
         read_at = nil
         return Names(problem: "the world names no scripts manifest")
      }

      let folder = Files.folder(of: file)
      let sources = (try? JsonText.load(file))?.texts("sources").map { Files.join(folder, $0) } ?? []
      let paths = [file, world.file.path] + sources

      if changes(paths) != read_at || found.file != file
      {
         reading += 1
         found = read(file)
         read_at = changes(paths)
      }

      return found
   }

   /// When files and the bestiary whose names the scripts use changed.
   private func changes(_ paths: [String]) -> [Date?]
   {
      return (paths + [found.bestiary].compactMap { $0 }).map(Files.changed)
   }

   private func read(_ file: String) -> Names
   {
      var names = Names(file: file)
      let name = Files.name(of: file)

      do
      {
         let project = try ScriptProject.open(file)
         let surroundings = try ScriptSurroundings(project.manifest, at: file, engine: engine())
         let check = surroundings.check(project.manifest, project.texts)
         names.bestiary = surroundings.bestiary

         if let bank = check.bank
         {
            let scripts = bank.scripts.prefix(bank.script_count)
            names.scripts = scripts.map(\.name)
            names.waiting = Set(scripts.filter(\.waits).map(\.name))
            names.using_switches = bank.self_switch_users
            names.flags = bank.flags
            names.variables = bank.variables.map { ($0.name, $0.lowest...$0.highest) }
         }
         else
         {
            // The names are still good for picking; only checks have to wait.
            names.scripts = check.outline.names(.script)
            names.flags = check.outline.names(.flag)
            names.error = check.diagnostics.first(where: \.is_error)?.message ?? ""
            names.problem = "\(name) does not compile: \(names.error ?? "")"
         }
      }
      catch
      {
         names.problem = "cannot read \(name): \(words(for: error))"
      }

      return names
   }
}
