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

   private var documents = OrderedMap<String, Document>()
   private var tileset_cache: [String: (key: String, result: Compiled<Tileset>)] = [:]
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

   /// The tilesets the world lists.
   public var tileset_names: [String] { file.data.child(Kind.tileset.key)?.keys ?? [] }

   /// The maps the world lists.
   public var map_names: [String] { file.data.child(Kind.map.key)?.keys ?? [] }

   /// The world's behaviors, in index order.
   public var behavior_names: [String] { file.data.objects("behaviors").map { $0.text("name") ?? "?" } }

   /// Whether a document has unsaved changes.
   public var dirty: Bool { file.dirty || documents.values.contains(where: \.dirty) }

   // -- documents ----------------------------------------------------------------------------------------------------

   /// A map's document.
   public func map(_ name: String) throws -> Document { try document(.map, name) }

   /// A tileset's document.
   public func tileset(_ name: String) throws -> Document { try document(.tileset, name) }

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
   /// that was not written.
   public func save_all() throws
   {
      for document in documents.values + [file] where document.dirty
      {
         try document.save()
      }
   }

   /// Adds a blank map (written with the next save). The first map of a world gets its start position, so it compiles.
   @discardableResult
   public func add_map(_ name: String, tilesets: [String], group: [String]) throws -> Document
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

      guard !documents.contains(path), !Files.exists(path) else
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
      }

      return try started(World.new_map(name, tilesets), path, .map)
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
   private func started(_ data: JsonObject, _ path: String, _ kind: Kind) throws -> Document
   {
      let document = try Document(data: data, path: path, schema: kind.schema)
      document.mark_unsaved()
      documents[path] = document
      return document
   }

   private func resolve(_ relative: String) -> String { Files.join(Files.folder(of: file.path), relative) }

   private func document(_ kind: Kind, _ name: String) throws -> Document
   {
      guard let relative = file.data.child(kind.key)?.text(name) else
      {
         throw DocumentError("the world has no \(kind.rawValue) \(JsonText.repr(name))")
      }

      let path = resolve(relative)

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
         : JsonObject([("schema", .string(kind.schema)), ("id", .string(name)), ("sheets", []), ("metatiles", [])])
      return try started(empty, path, kind)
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
         return try TilesetCompiler.compile(name, path: document.path, document.data)
      }

      // A failed compile may be waiting for an image to be fixed, so it is not kept.
      tileset_cache[name] = result.value.map { (tileset_key(name, $0), result) }
      return result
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

      let result = Compiled { try MapCompiler.compile(name, source.data, tilesets, WorldRules(world: file.data)) }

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
