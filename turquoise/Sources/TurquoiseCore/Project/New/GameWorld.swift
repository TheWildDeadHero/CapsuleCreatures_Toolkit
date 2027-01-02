/// The world of a game: the "maps" key of its project manifest.
///
/// A world in the game's folder is named as it is; one outside is imported into the game's own world first. The world
/// then takes its species from the game's battle data. Nothing is written until everything has worked.
struct GameWorld
{
   /// What adding a world to a game does.
   struct Plan
   {
      enum Action: String
      {
         /// The game names the world already.
         case linked

         /// Only the project manifest changes.
         case link

         /// The world's maps are copied into the game's own world.
         case copy = "import"
      }

      let action: Action

      /// The world picked, and the one the game names afterwards.
      let source: String
      let target: String

      /// How the project manifest names it, and what it named before, if that was another.
      let relative: String
      let replaces: String?

      /// Whether the game's own world is made for it.
      let creates: Bool
   }

   private static let KEY = "maps"
   private static let FOLDER = "data"
   private static let DEFAULT_ID = "world"

   /// The number of the last name tried for a new world.
   private static let LAST_NUMBER = 99

   /// The data files a manifest names, in their order.
   private static let FILE_KEYS = ["maps", "assets", "scripts", "battle", "audio", "bestiary"]

   private let project: Document
   private let folder: String

   init(_ project: Document)
   {
      self.project = project
      folder = Files.real_path(ProjectManifest.game_folder(project.path))
   }

   private func file(_ key: String) throws -> String?
   {
      return try ProjectManifest.files(project.data, at: project.path)[key].map(Files.real_path)
   }

   private static func is_world(_ path: String) -> Bool { (try? World.open(path)) != nil }

   /// The first free name for a new world.
   /// - Parameter keeps_world: whether a world that is there already will do.
   private func new_file(keeps_world: Bool) throws -> String
   {
      let names = ["world.json"] + (2...GameWorld.LAST_NUMBER).map { "world_\($0).json" }
      let paths = names.map { Files.join(folder, "\(GameWorld.FOLDER)/\($0)") }

      if keeps_world, GameWorld.is_world(paths[0])
      {
         return paths[0]
      }

      guard let free = paths.first(where: { !Files.exists($0) }) else
      {
         throw DocumentError("no free name for a new world beside \(paths[0])")
      }

      return free
   }

   private func start(_ path: String) throws -> World
   {
      let name = project.data.text("name") ?? ""
      let id = [name, Files.name(of: folder), GameWorld.DEFAULT_ID].first { !$0.isEmpty }
      return try World.create(path, id: id ?? GameWorld.DEFAULT_ID)
   }

   // -- the parts of an addition -------------------------------------------------------------------------------------

   /// Points a world at the game's battle data when it names none, or some outside the game.
   /// - Returns: what was done, or nil.
   private func follow_battle(_ world: World) throws -> String?
   {
      guard let battle = try file("battle"), Files.is_file(battle) else
      {
         return nil
      }

      let named = world.file.data.text("battle").map { Files.real_path(world.resolve($0)) }

      guard named.map({ PlainPath.is_inside($0, folder) }) != true else
      {
         return nil
      }

      let relative = Files.relative(battle, to: Files.real_path(Files.folder(of: world.file.path)))
      try world.file.edit("Battle data") { EncounterEdits.set_battle(world.file.data, relative) }
      return "battle data: \(relative) (the game's)"
   }

   private func link(_ relative: String) throws
   {
      guard project.data.text(GameWorld.KEY) != relative else
      {
         return
      }

      try project.edit("Add world to game")
      {
         if project.data.has(GameWorld.KEY)
         {
            project.data[GameWorld.KEY] = .string(relative)
         }
         else
         {
            project.data.insert([(GameWorld.KEY, .string(relative))], before: GameWorld.FILE_KEYS.contains)
         }
      }
   }

   private func save(_ world: World, as relative: String) throws
   {
      try world.save_all()
      try link(relative)
      try project.save()
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   /// Makes a new world for a game that has none.
   /// - Parameter is_starter: whether it gets a tileset and a map to start with.
   /// - Returns: what was done.
   func create(engine: String, is_starter: Bool = false) throws -> [String]
   {
      let named = try file(GameWorld.KEY)

      if let named, Files.exists(named)
      {
         throw DocumentError("the game has a world already (\(project.data[GameWorld.KEY].words))")
      }

      let target = try named.flatMap { PlainPath.is_inside($0, folder) ? $0 : nil } ?? new_file(keeps_world: false)
      let relative = Files.relative(target, to: folder)
      let world = try start(target)
      var lines = is_starter ? ["new world \(relative)"] + (try StarterWorld.fill(world, engine: engine))
                             : ["new empty world \(relative) (no tileset or map yet)"]
      lines += [try follow_battle(world)].compactMap { $0 }
      try save(world, as: relative)
      return lines + ["\(GameWorld.KEY): \(relative)"]
   }

   /// What adding a world would do.
   func plan(_ picked: String) throws -> Plan
   {
      let source = Files.real_path(picked)

      do
      {
         _ = try World.open(source)
      }
      catch
      {
         throw DocumentError("\(source): not a world file (\(words(for: error)))")
      }

      let current = try file(GameWorld.KEY)
      let named = project.data.text(GameWorld.KEY)

      if PlainPath.is_inside(source, folder)
      {
         let is_linked = current == source
         return Plan(action: is_linked ? .linked : .link, source: source, target: source,
                     relative: Files.relative(source, to: folder), replaces: is_linked ? nil : named, creates: false)
      }

      let own = current.flatMap { path in
         PlainPath.is_inside(path, folder) && (!Files.exists(path) || GameWorld.is_world(path)) ? path : nil
      }
      let target = try own ?? new_file(keeps_world: true)
      return Plan(action: .copy, source: source, target: target, relative: Files.relative(target, to: folder),
                  replaces: current == target ? nil : named, creates: !Files.exists(target))
   }

   /// The world a plan's maps go into: the game's, or a new one no file holds yet.
   func target(of plan: Plan) throws -> World
   {
      return try plan.creates ? start(plan.target) : World.open(plan.target)
   }

   /// Adds a world to the game.
   /// - Parameter maps: the maps to import when it is outside the game; nil: all of them.
   /// - Returns: what was done.
   func add(_ picked: String, maps: [String]? = nil, tilesets: [String] = [], engine: String) throws -> [String]
   {
      let plan = try plan(picked)

      guard plan.action != .linked else
      {
         return ["the game names this world already (\(plan.relative))"]
      }

      let world = try target(of: plan)
      var lines: [String] = []

      if plan.action == .copy
      {
         let origin = try World.open(plan.source)
         let chosen = maps ?? origin.map_names

         guard !chosen.isEmpty || !tilesets.isEmpty else
         {
            throw DocumentError("\(plan.source): nothing to import (the world has no maps)")
         }

         lines += try WorldImport(into: world, from: origin, engine: engine).run(maps: chosen, tilesets: tilesets)
      }

      lines += [try follow_battle(world)].compactMap { $0 }
      try save(world, as: plan.relative)
      return lines + ["\(GameWorld.KEY): \(plan.relative)" + (plan.replaces.map { " (was \($0))" } ?? "")]
   }
}
