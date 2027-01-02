import Foundation

/// What a compile gave: a result, or the reason there is none.
public enum Compiled<Value>
{
   case ready(Value)
   case failed(String)

   /// Runs a compile, turning a broken manifest or an unreadable file into its message.
   init(_ compile: () throws -> Value)
   {
      do
      {
         self = .ready(try compile())
      }
      catch
      {
         self = .failed(words(for: error))
      }
   }

   /// The result, or nil.
   public var value: Value?
   {
      if case .ready(let value) = self { return value }
      return nil
   }

   /// The reason there is no result, or nil.
   public var error: String?
   {
      if case .failed(let error) = self { return error }
      return nil
   }
}

/// An open world: its manifest and the tilesets and maps it lists. Each file is a document of its own, opened when it
/// is first needed and saved with the others. Compiles are kept until something they read changes.
public final class World
{
   /// Compiled maps kept, the most recently used: a large world has hundreds.
   private static let MAP_CACHE_SIZE = 8

   /// Where the start position lands on the first map of a world, x and y.
   private static let NEW_START = 3

   /// The kinds of file a world lists.
   private enum Kind: String
   {
      case map
      case tileset

      /// The world's key that lists them.
      var key: String { rawValue + "s" }

      var schema: String { self == .map ? MapFormat.MAP_SCHEMA : MapFormat.TILESET_SCHEMA }
   }

   /// The world manifest's document.
   public let file: Document

   /// The game's battle data while its page has it open: its species and field actions count as they are there, saved
   /// or not.
   var open_battle: () -> BattleProject? = { nil }

   private var documents = OrderedMap<String, Document>()
   private var tileset_cache: [String: (key: String, result: Compiled<Tileset>)] = [:]
   private var tree_cache: (revision: Int, tree: Compiled<WorldTree?>)?
   private var map_cache = OrderedMap<String, (key: String, result: Compiled<CompiledMap>)>()

   private init(file: Document)
   {
      self.file = file
   }

   /// Opens a world file.
   public static func open(_ path: String) throws -> World
   {
      return World(file: try Document.open(path, schema: MapFormat.WORLD_SCHEMA))
   }

   /// Starts a world no file holds yet, written with the first save.
   static func create(_ path: String, id: String) throws -> World
   {
      let data = JsonObject([("schema", .string(MapFormat.WORLD_SCHEMA)), ("id", .string(id)),
                             ("vehicle_classes", ["foot"]), ("behaviors", [["name": "normal"]]),
                             (Kind.tileset.key, .object(JsonObject())), (Kind.map.key, .object(JsonObject()))])
      let document = try Document(data: data, path: path, schema: MapFormat.WORLD_SCHEMA)
      document.mark_unsaved()
      return World(file: document)
   }

   /// The tilesets the world lists.
   public var tileset_names: [String] { file.data.child(Kind.tileset.key)?.keys ?? [] }

   /// The maps the world lists.
   public var map_names: [String] { file.data.child(Kind.map.key)?.keys ?? [] }

   /// The world's behaviors, in index order.
   public var behavior_names: [String] { file.data.objects("behaviors").map { $0.text("name") ?? "?" } }

   /// Whether a document has unsaved changes.
   public var dirty: Bool { file.dirty || documents.values.contains(where: \.dirty) }

   /// The documents with unsaved changes.
   var unsaved: [Document] { ([file] + documents.values).filter(\.dirty) }

   // -- documents ----------------------------------------------------------------------------------------------------

   /// A map's document.
   public func map(_ name: String) throws -> Document { try document(.map, name) }

   /// A tileset's document.
   public func tileset(_ name: String) throws -> Document { try document(.tileset, name) }

   /// The document of the world's own file, a map's or another open one; nil when a path is none of them.
   func document(at path: String) throws -> Document?
   {
      let place = Files.real_path(path)

      if let open = ([file] + documents.values).first(where: { Files.real_path($0.path) == place })
      {
         return open
      }

      return try map_names.first { (try? self.path(.map, $0)).map(Files.real_path) == place }.map(map)
   }

   /// A file of encounter tables, by its full path. One that isn't written yet starts empty.
   func encounter_file(_ path: String) throws -> Document
   {
      if let found = documents[path]
      {
         return found
      }

      if Files.exists(path)
      {
         let opened = try Document.open(path, schema: EncounterCompiler.SCHEMA)
         documents[path] = opened
         return opened
      }

      let name = Files.name(of: path).split(separator: ".").first.map(String.init) ?? ""
      let empty = JsonObject([("schema", .string(EncounterCompiler.SCHEMA)), ("id", .string(name)), ("tables", [])])
      return try started(empty, path, EncounterCompiler.SCHEMA)
   }

   /// What the open documents hold: it is another after each change of one.
   var state: String { ([file] + documents.values).map { "\($0.revision)" }.joined(separator: ",") }

   /// Whether a path is a file or an open document.
   func is_taken(_ path: String) -> Bool { documents.contains(path) || Files.exists(path) }

   /// Whether a path is an open encounter file without tables that was never written.
   func is_unused(_ path: String) -> Bool
   {
      return !Files.exists(path) && documents[path].map { EncounterEdits.tables($0.data).isEmpty } == true
   }

   /// Why a map's file cannot be opened, or nil when it can.
   public func map_problem(_ name: String) -> String? { Compiled { try map(name) }.error }

   /// A tileset's metatile names in order. A tileset the world does not list, or whose file cannot be read, has none;
   /// compiling a map that uses it says why.
   public func metatile_names(_ tileset_name: String) -> [String]
   {
      guard tileset_names.contains(tileset_name), let document = try? tileset(tileset_name) else
      {
         return []
      }

      return document.data.objects("metatiles").map { $0.text("name") ?? "?" }
   }

   /// The tilesets of this world a map draws from.
   public func tilesets(of map: JsonObject) -> [String]
   {
      return MapDictionary.tilesets(map, world_tilesets: tileset_names).filter(tileset_names.contains)
   }

   /// Saves every document with changes. The world file goes last, so a failed save never leaves it listing a file
   /// that was not written. The battle data's field actions then follow the object kinds and map tags it renamed.
   /// - Returns: the field actions that did.
   @discardableResult
   public func save_all() throws -> [String]
   {
      for document in documents.values where document.dirty
      {
         try document.save()
      }

      guard file.dirty else
      {
         return []
      }

      let before = BattleTargets.saved_names(file.path)
      try file.save()
      let renames = BattleTargets.renames(from: before, to: BattleTargets.saved_names(file.path))
      return try renames.flatMap { try BattleTargets.follow(file.path, $0, in: open_battle()) }
   }

   /// Adds a blank map (written with the next save). The first map of a world gets its start position, so it compiles.
   /// - Parameter subregion: where it goes in the worlds tree; nil: with the start map.
   @discardableResult
   public func add_map(_ name: String, tilesets: [String], group: [String],
                       subregion: String? = nil) throws -> Document
   {
      guard !name.isEmpty, !name.contains(where: { "/\\:".contains($0) }) else
      {
         throw DocumentError("names have no '/', '\\' or ':'")
      }

      guard !map_names.contains(name) else
      {
         throw DocumentError("the world already has a map \(JsonText.repr(name))")
      }

      if let unknown = tilesets.first(where: { !tileset_names.contains($0) })
      {
         throw DocumentError("the world has no tileset \(JsonText.repr(unknown))")
      }

      let relative = "maps/\(name).json"
      let path = resolve(relative)

      guard !is_taken(path) else
      {
         throw DocumentError("\(relative) already exists")
      }

      try file.edit("Add map")
      {
         file.data.child_or_new(Kind.map.key)[name] = .string(relative)

         if file.data.child("start") == nil
         {
            file.data["start"] = ["map": .string(name), "x": .int(World.NEW_START), "y": .int(World.NEW_START),
                                  "facing": "down"]
         }

         if !group.isEmpty
         {
            try MapGroups.move_map(file.data, name: name, to: group)
         }

         if let subregion = subregion ?? RegionEdits.subregion_for_new_map(file.data)
         {
            try RegionEdits.move(file.data, map: name, to: subregion)
         }
      }

      return try started(World.new_map(name, tilesets), path, Kind.map.schema)
   }

   /// Adds an empty tileset (written with the next save).
   @discardableResult
   public func add_tileset(_ name: String) throws -> Document
   {
      guard !name.isEmpty, !name.contains(where: { "/\\:".contains($0) }) else
      {
         throw DocumentError("names have no '/', '\\' or ':'")
      }

      guard !tileset_names.contains(name) else
      {
         throw DocumentError("the world already has a tileset \(JsonText.repr(name))")
      }

      let relative = "tilesets/\(name).json"
      let path = resolve(relative)

      guard !is_taken(path) else
      {
         throw DocumentError("\(relative) already exists")
      }

      try file.edit("Add tileset") { file.data.child_or_new(Kind.tileset.key)[name] = .string(relative) }
      return try started(World.new_tileset(name), path, Kind.tileset.schema)
   }

   private static func new_tileset(_ name: String) -> JsonObject
   {
      return JsonObject([("schema", .string(MapFormat.TILESET_SCHEMA)), ("id", .string(name)), ("sheets", []),
                         ("metatiles", [])])
   }

   /// Changes a tileset. Maps that number every metatile of their tilesets follow its order, in the same undo step.
   /// - Returns: the maps that did.
   func edit_tileset(_ label: String, _ name: String, _ change: (Document) throws -> Void) throws -> [String]
   {
      let document = try tileset(name)
      let before = metatile_names(name)
      var followed: [String] = []

      try EditGroup.run(label)
      {
         try document.edit(label) { try change(document) }

         guard metatile_names(name) != before else
         {
            return
         }

         for map_name in map_names
         {
            if let map = try? map(map_name), MapDictionary.uses_all(map.data)
            {
               try map.edit("Follow tileset")
               {
                  if try MapDictionary.follow(map.data, name, before: before, metatile_names)
                  {
                     followed.append(map_name)
                  }
               }
            }
         }
      }

      return followed
   }

   /// Renames a metatile, in the maps that list it too.
   /// - Returns: those maps.
   func rename_metatile(_ tileset_name: String, _ old: String, to new: String) throws -> [String]
   {
      let document = try tileset(tileset_name)
      let (listed, renamed) = ("\(tileset_name)/\(old)", "\(tileset_name)/\(new)")
      var changed: [String] = []

      try EditGroup.run("Rename metatile")
      {
         try document.edit("Rename metatile") { try TilesetEdits.rename_metatile(document.data, old, to: new) }

         for name in map_names
         {
            if let map = try? map(name), map.data.texts("metatiles").contains(listed)
            {
               try map.edit("Rename metatile") { MapDictionary.rename_metatile(map.data, listed, to: renamed) }
               changed.append(name)
            }
         }
      }

      return changed
   }

   /// The tilesets most maps load a tileset with, itself included.
   func companions(of tileset: String) -> [String]
   {
      var counts: [[String]: Int] = [:]

      for name in map_names
      {
         if let map = try? map(name)
         {
            let uses = tilesets(of: map.data)
            counts[uses, default: 0] += uses.contains(tileset) ? 1 : 0
         }
      }

      let most = counts.values.max() ?? 0

      // Of the lists used as often, always the same one: the first in order.
      return most == 0 ? [tileset] : counts.filter { $1 == most }.keys.min { $0.lexicographicallyPrecedes($1) } ?? [tileset]
   }

   private static func new_map(_ name: String, _ tilesets: [String]) -> JsonObject
   {
      let layers = MapFormat.DEFAULT_LAYERS

      return JsonObject([
         ("schema", .string(MapFormat.MAP_SCHEMA)),
         ("id", .string(name)),
         ("tilesets", .strings(tilesets)),
         ("layers", .array(JsonArray(layers.map { layer in
            ["bg": .int(layer.bg), "priority": .int(layer.priority), "content": .string(MapFormat.LAYER_CONTENT),
             "purpose": .string(layer.purpose)]
         }))),
         ("metatiles", []),
         ("chunks", []),
         ("border", ["size": [1, 1], "layers": .array(JsonArray(layers.map { _ in [nil] }))]),
      ])
   }

   /// Keeps a document no file holds yet, to be written with the next save.
   private func started(_ data: JsonObject, _ path: String, _ schema: String) throws -> Document
   {
      let document = try Document(data: data, path: path, schema: schema)
      document.mark_unsaved()
      documents[path] = document
      return document
   }

   /// Takes over a new file's content, written with the next save.
   @discardableResult
   func adopt(_ path: String, _ schema: String, _ data: JsonObject) throws -> Document
   {
      guard !is_taken(path) else
      {
         throw DocumentError("\(Files.name(of: path)) already exists")
      }

      return try started(data, path, schema)
   }

   /// Takes over a map the world lists already.
   func adopt_map(_ name: String, _ data: JsonObject) throws
   {
      try adopt(path(.map, name), MapFormat.MAP_SCHEMA, data)
   }

   /// Takes over a tileset the world lists already.
   func adopt_tileset(_ name: String, _ data: JsonObject) throws -> Document
   {
      return try adopt(path(.tileset, name), MapFormat.TILESET_SCHEMA, data)
   }

   /// The full path of a file the world names.
   func resolve(_ relative: String) -> String { Files.join(Files.folder(of: file.path), relative) }

   private func path(_ kind: Kind, _ name: String) throws -> String
   {
      guard let relative = file.data.child(kind.key)?.text(name) else
      {
         throw DocumentError("the world has no \(kind.rawValue) \(JsonText.repr(name))")
      }

      return resolve(relative)
   }

   private func document(_ kind: Kind, _ name: String) throws -> Document
   {
      let path = try path(kind, name)

      if let found = documents[path]
      {
         return found
      }

      if Files.exists(path)
      {
         let opened = try Document.open(path, schema: kind.schema)
         documents[path] = opened
         return opened
      }

      // Listed but never written (an earlier save failed): it starts empty and is written with the next save.
      let empty = kind == .map
         ? World.new_map(name, [])
         : World.new_tileset(name)
      return try started(empty, path, kind.schema)
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   /// A tileset, compiled once per change of its manifest or its images.
   public func compiled_tileset(_ name: String) -> Compiled<Tileset>
   {
      if let hit = tileset_cache[name], hit.key == tileset_key(name, hit.result.value)
      {
         return hit.result
      }

      let result = Compiled { () throws -> Tileset in
         let document = try tileset(name)
         return try TilesetCompiler.compile(name, path: document.path, document.data, images: document.pending_images)
      }

      // A failed compile may be waiting for an image to be fixed, so it is not kept.
      tileset_cache[name] = result.value.map { (tileset_key(name, $0), result) }
      return result
   }

   /// The world's worlds tree, checked, or nil when it has none.
   func tree() throws -> WorldTree?
   {
      if tree_cache?.revision != file.revision
      {
         tree_cache = (file.revision, Compiled {
            try WorldTree(world: Manifests.strip(file.data), map_names: map_names)
         })
      }

      switch tree_cache?.tree
      {
         case .ready(let tree):
            return tree

         case .failed(let error):
            throw ManifestError(error)

         case nil:
            return nil
      }
   }

   /// A map as the compilers read it: with the values its subregion, region and world give it. Without a tree it is the
   /// map itself.
   public func resolved_map(_ name: String) throws -> JsonObject
   {
      let document = try map(name)
      return try tree()?.resolved_map(name, document.data, map_path: document.path, world_path: file.path)
             ?? document.data
   }

   /// A map to draw while the tree is broken, as it is between adding a level and filling it: the map without the keys
   /// that need a tree. The Regions tab names the problem.
   private func map_without_tree(_ name: String) throws -> JsonObject
   {
      let map = try map(name).data.shallow_copy()
      TreeProperty.TREE_ONLY_KEYS.forEach(map.remove)
      return map
   }

   /// A map, compiled as the build does: a broken worlds tree or advanced configuration refuses every map.
   public func built_map(_ name: String) -> Compiled<CompiledMap>
   {
      let problem = Compiled { () throws -> Void in
         _ = try DisplayNames.advanced(Manifests.strip(file.data))
         _ = try resolved_map(name)
      }.error

      return problem.map(Compiled.failed) ?? compiled_map(name)
   }

   /// A map, compiled against the tilesets it draws from.
   public func compiled_map(_ name: String) -> Compiled<CompiledMap>
   {
      let source: Document

      do
      {
         source = try map(name)
      }
      catch
      {
         return .failed(words(for: error))
      }

      var tilesets: [String: Tileset] = [:]
      var key = "\(source.revision)|\(file.revision)"

      for use in self.tilesets(of: source.data).distinct()
      {
         switch compiled_tileset(use)
         {
            case .ready(let tileset):
               tilesets[use] = tileset
               key += "|" + tileset_key(use, tileset)

            case .failed(let error):
               return .failed(error)
         }
      }

      if let hit = map_cache[name], hit.key == key
      {
         return hit.result
      }

      let result = Compiled { 
         let map = try (try? resolved_map(name)) ?? map_without_tree(name)
         return try MapCompiler.compile(name, map, tilesets, WorldRules(world: file.data))
      }

      // The newest entry goes last, so the first one is the longest unused.
      map_cache.remove(name)
      map_cache[name] = (key, result)

      if map_cache.count > World.MAP_CACHE_SIZE, let oldest = map_cache.keys.first
      {
         map_cache.remove(oldest)
      }

      return result
   }

   /// A map without cells whose dictionary is every metatile of a tileset, for pickers. A fixed tileset's metatiles
   /// may draw tiles other tilesets place, so it is compiled with the tilesets the edited map loads.
   public func compiled_preview(_ name: String, context: [String]) -> Compiled<CompiledMap>
   {
      let own = compiled_tileset(name)

      guard let wanted = own.value else
      {
         return .failed(own.error ?? "")
      }

      var loaded = [wanted]

      if wanted.place != nil
      {
         loaded = (context + [name]).distinct().compactMap { compiled_tileset($0).value }.filter { $0.place != nil }
      }

      let preview = JsonObject([
         ("schema", .string(MapFormat.MAP_SCHEMA)),
         ("tilesets", .strings(loaded.map(\.name))),
         ("metatiles", .strings(wanted.metatiles.keys.map { "\(name)/\($0)" })),
      ])

      return Compiled {
         try MapCompiler.compile("\(name) preview", preview,
                                 Dictionary(uniqueKeysWithValues: loaded.map { ($0.name, $0) }),
                                 WorldRules(world: file.data))
      }
   }

   /// What a tileset's pictures depend on: it changes whenever they may have to be drawn again.
   public func tileset_key(_ name: String) -> String
   {
      return compiled_tileset(name).value.map { tileset_key(name, $0) } ?? "\(name): broken"
   }

   /// What a tileset's compile depends on: its revision and its images' file times.
   private func tileset_key(_ name: String, _ compiled: Tileset?) -> String
   {
      let times = (compiled?.files ?? []).map { path in
         Files.changed(path).map { "\($0.timeIntervalSinceReferenceDate)" } ?? "-"
      }

      return "\(name):\((try? tileset(name))?.revision ?? 0):\(times.joined(separator: ","))"
   }
}
