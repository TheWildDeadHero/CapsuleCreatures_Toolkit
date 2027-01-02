/// Where plugins' data can be: each kind of record that can carry some.
enum AttachPoint: String, CaseIterable
{
   case project, world, map, cell, layer, battle, species, move, item, party, presenter, asset, bestiary, area

   /// The keys of the project manifest that name the files.
   private enum File
   {
      static let WORLD = "maps"
      static let BATTLE = "battle"
      static let ASSETS = "assets"
      static let BESTIARY = "bestiary"
   }

   /// The list of the battle data its records are in, or nil.
   var battle_list: String?
   {
      switch self
      {
         case .species:
            return "species"

         case .move:
            return "moves"

         case .item:
            return "items"

         case .party:
            return "parties"

         case .presenter:
            return "presenters"

         default:
            return nil
      }
   }

   /// Where the data is kept, for messages.
   var place: String
   {
      switch self
      {
         case .project:
            return "reference/project.json: \"ext\""

         case .world:
            return "world.json: \"ext\""

         case .map:
            return "a map file: \"ext\""

         case .cell:
            return "a map file: \"cell_ext\": {plugin: [{\"at\": [x, y], ...}]}"

         case .layer:
            return "a map file: an entry of \"layers\": \"ext\""

         case .battle:
            return "battle.json: \"ext\" (the battle data as a whole: game-wide settings)"

         case .party:
            return "battle.json: an entry of \"parties\" (an opponent's battle): \"ext\""

         case .species, .move, .item, .presenter:
            return "battle.json: an entry of \"\(battle_list ?? "")\": \"ext\""

         case .asset:
            return "assets.json: an entry of \"assets\": \"ext\""

         case .bestiary:
            return "the bestiary (project.json \"bestiary\"): \"ext\" (the bestiary as a whole)"

         case .area:
            return "the bestiary: an entry of \"areas\": \"ext\""
      }
   }

   static func named(_ name: String) throws -> AttachPoint
   {
      guard let found = AttachPoint(rawValue: name) else
      {
         let known = allCases.map(\.rawValue).joined(separator: ", ")
         throw DocumentError("there is no attach point \(JsonText.repr(name)) (there are \(known))")
      }

      return found
   }

   // -- records ------------------------------------------------------------------------------------------------------

   /// The records data can be on, in the order of the files. For cells there is one for each map, which `find` turns
   /// into a cell's.
   /// - Parameter manifest: the game's project manifest.
   /// - Parameter read: gives a file as it is edited now.
   func targets(_ manifest: String, read: (String) throws -> JsonObject) throws -> [BlockTarget]
   {
      let project = try read(manifest)
      let folder = Files.folder(of: Files.folder(of: manifest))

      func file(_ key: String) -> String?
      {
         return project.text(key).flatMap { $0.isEmpty ? nil : Files.real_path(Files.join(folder, $0)) }
      }

      func whole(_ path: String?) -> [BlockTarget] { path.map { [BlockTarget(self, rawValue, $0)] } ?? [] }

      func entries(_ path: String?, _ list: String, _ key: String) throws -> [BlockTarget]
      {
         guard let path else
         {
            return []
         }

         return try (read(path).array(list)?.items ?? []).enumerated().compactMap { n, entry in
            entry.object?.text(key).map { BlockTarget(self, $0, path, [.key(list), .index(n)]) }
         }
      }

      switch self
      {
         case .project:
            return whole(manifest)

         case .world:
            return whole(file(File.WORLD))

         case .map, .cell, .layer:
            return try file(File.WORLD).map { try maps($0, read) } ?? []

         case .battle:
            return whole(file(File.BATTLE))

         case .species, .move, .item, .party, .presenter:
            return try entries(file(File.BATTLE), battle_list ?? "", "name")

         case .asset:
            return try entries(file(File.ASSETS), "assets", "key")

         case .bestiary:
            return whole(file(File.BESTIARY))

         case .area:
            return try entries(file(File.BESTIARY), "areas", "name")
      }
   }

   private func maps(_ world: String, _ read: (String) throws -> JsonObject) throws -> [BlockTarget]
   {
      let maps = try (read(world).child("maps")?.entries).map(Array.init) ?? []
      return try maps.flatMap { name, relative -> [BlockTarget] in
         guard let relative = relative.text else
         {
            return []
         }

         let path = Files.real_path(Files.join(Files.folder(of: world), relative))

         guard self == .layer else
         {
            return [BlockTarget(self, name, path)]
         }

         return try (read(path).array("layers")?.items ?? []).enumerated().compactMap { n, layer in
            layer.object.map { layer in
               BlockTarget(self, "\(name)/\(layer.get("bg", missing: .int(n)).words)", path,
                           [.key("layers"), .index(n)])
            }
         }
      }
   }

   /// A record by its name.
   func find(_ name: String, _ manifest: String, read: (String) throws -> JsonObject) throws -> BlockTarget
   {
      if self == .cell
      {
         let (map, cell) = try BlockTarget.parse_cell(name)

         guard let found = try targets(manifest, read: read).first(where: { $0.name == map }) else
         {
            throw DocumentError("there is no map \(JsonText.repr(map))")
         }

         return BlockTarget(self, name, found.path, cell: cell)
      }

      guard let found = try targets(manifest, read: read).first(where: { $0.name == name }) else
      {
         throw DocumentError("there is no \(rawValue) \(JsonText.repr(name)) " +
                             "(a block goes on a record of the file itself)")
      }

      return found
   }
}
