/// The world's plots: ground that things grow on.
public struct Plots
{
   /// Who keeps the plots' state: the engine, or the game's own code.
   public static let STORAGES = ["engine", "game"]

   private static let MAX_STAGES = 8
   private static let MAX_HOURS = 0xFFFF
   private static let MAX_BYTE = 0xFF
   private static let MAX_ENTRIES = 0xFFFE

   private static let KEYS: Set = ["storage", "types", "crops", "places"]
   private static let TYPE_KEYS: Set = ["id", "stages", "water", "ripe_hours", "regrow", "replant", "sprite"]
   private static let CROP_KEYS: Set = ["id", "item", "type", "stage_hours", "yield", "sprite"]
   private static let PLACE_KEYS: Set = ["map", "object", "type", "name", "start"]

   /// A kind of plot.
   public struct Kind: Equatable
   {
      public let id: String
      public let stages: Int
      public let water: Bool
      public let ripe_hours: Int
      public let regrow: Int
      public let replant: Bool

      /// Its sprite's key, or 0.
      public let sprite: UInt32
   }

   /// Something that grows.
   public struct Crop: Equatable
   {
      public let id: String

      /// The item's number, from 1.
      public let item: Int

      /// The plot type's place in the list.
      public let kind: Int
      public let stage_hours: Int
      public let least: Int
      public let most: Int
      public let sprite: UInt32
   }

   /// A map object that is a plot.
   public struct Place: Equatable
   {
      /// The map's index.
      public let map: Int

      /// The object's index on it.
      public let object: Int
      public let kind: Int

      /// The crop it starts with, from 1, or 0.
      public let start: Int

      /// Its name, or an empty text.
      public let name: String
   }

   /// The place of who keeps the state in `STORAGES`.
   public let storage: Int
   public let kinds: [Kind]
   public let crops: [Crop]
   public let places: [Place]

   /// The world's plots, or nil without any.
   /// - Parameters:
   ///   - objects: each map's object names, in their order.
   ///   - items: the battle data's item names, asked for when a crop names one; nil without battle data.
   public init?(_ world: JsonObject, _ map_names: [String], objects: [String: [String]],
                items: () throws -> [String]?) throws
   {
      guard world.has("plots") else
      {
         return nil
      }

      let where_ = "world plots"
      let plots = try Manifests.check_keys(world["plots"], Plots.KEYS, where_)

      guard let storage = plots.get("storage", missing: .string(Plots.STORAGES[0])).text
                               .flatMap(Plots.STORAGES.firstIndex) else
      {
         throw ManifestError("\(where_): storage must be one of \(Plots.STORAGES.joined(separator: ", "))")
      }

      self.storage = storage
      let types = try Plots.entries(plots.get("types", missing: []), Plots.TYPE_KEYS, "\(where_) type", Plots.MAX_BYTE)

      guard !types.isEmpty else
      {
         throw ManifestError("\(where_): needs a type")
      }

      let kinds = try types.map { try Plots.kind($0, "\(where_) type \(JsonText.repr($0["id"]))") }
      let given = try Plots.entries(plots.get("crops", missing: []), Plots.CROP_KEYS, "\(where_) crop",
                                    Plots.MAX_ENTRIES)
      let item_names = given.contains { $0.text("item") != nil } ? try items() : nil
      let kind_ids = kinds.map(\.id)
      let crops = try given.map {
         try Plots.crop($0, kind_ids, item_names, "\(where_) crop \(JsonText.repr($0["id"]))")
      }

      guard let listed = plots.get("places", missing: []).array, listed.count <= Plots.MAX_ENTRIES else
      {
         throw ManifestError("\(where_): places is a list of up to \(Plots.MAX_ENTRIES)")
      }

      var places: [Place] = []

      for (i, value) in listed.items.enumerated()
      {
         let at = "\(where_) place \(i)"
         let fields = try Manifests.check_keys(value, Plots.PLACE_KEYS, at)
         places.append(try Plots.place(fields, map_names, objects, kind_ids, crops, taken: places.map(\.name), at))
      }

      let is_ordered = zip(places, places.dropFirst()).allSatisfy { ($0.map, $0.object) < ($1.map, $1.object) }

      guard is_ordered else
      {
         throw ManifestError("\(where_): places are listed in the world's map order, then local ID, each object once " +
                             "(a plot's id is its place's index)")
      }

      self.kinds = kinds
      self.crops = crops
      self.places = places
   }

   private static func entries(_ value: Json, _ keys: Set<String>, _ where_: String, _ most: Int) throws -> [JsonObject]
   {
      guard let listed = value.array, listed.count <= most else
      {
         throw ManifestError("\(where_): a list of up to \(most)")
      }

      let entries = try listed.items.enumerated().map { i, value in
         let fields = try Manifests.check_keys(value, keys, "\(where_) \(i)")

         guard fields.text("id")?.isEmpty == false else
         {
            throw ManifestError("\(where_) \(i): needs an id")
         }

         return fields
      }

      guard entries.compactMap({ $0.text("id") }).distinct().count == entries.count else
      {
         throw ManifestError("\(where_): ids must be distinct")
      }

      return entries
   }

   private static func sprite(_ value: Json, _ where_: String) throws -> UInt32
   {
      let prefix = "sprite:"

      guard let name = value.text, name.hasPrefix(prefix) else
      {
         throw ManifestError("\(where_): a sprite asset reference, 'sprite:NAME'")
      }

      return try Manifests.asset_key("sprite", String(name.dropFirst(prefix.count)), where_)
   }

   private static func kind(_ fields: JsonObject, _ where_: String) throws -> Kind
   {
      let flag = { (key: String) throws -> Bool in
         guard let flag = fields.get(key, missing: false).flag else
         {
            throw ManifestError("\(where_) \(key): true or false")
         }

         return flag
      }

      let stages = try Manifests.integer(fields["stages"], 1, MAX_STAGES, "\(where_) stages")
      let water = try flag("water")
      let ripe = try Manifests.integer(fields.get("ripe_hours", missing: 0), 0, MAX_HOURS, "\(where_) ripe_hours")
      let regrow = try Manifests.integer(fields.get("regrow", missing: 0), 0, MAX_BYTE, "\(where_) regrow")
      let replant = try flag("replant")
      return Kind(id: fields.text("id") ?? "", stages: stages, water: water, ripe_hours: ripe, regrow: regrow,
                  replant: replant, sprite: fields.has("sprite") ? try sprite(fields["sprite"], "\(where_) sprite") : 0)
   }

   private static func crop(_ fields: JsonObject, _ kinds: [String], _ items: [String]?,
                            _ where_: String) throws -> Crop
   {
      var item = 0

      if let name = fields.text("item")
      {
         guard let index = items?.firstIndex(of: name) else
         {
            throw ManifestError("\(where_): item \(JsonText.repr(name)) is no item of the world's battle data")
         }

         item = index + 1
      }
      else
      {
         item = try Manifests.integer(fields["item"], 1, MAX_HOURS, "\(where_) item")
      }

      guard let kind = fields.text("type").flatMap(kinds.firstIndex) else
      {
         throw ManifestError("\(where_): unknown type \(JsonText.repr(fields["type"]))")
      }

      let given = fields.get("yield", missing: 1)
      let bounds = given.array.map { $0.count == 2 ? $0.items : [.null, .null] } ?? [given, given]
      let least = try Manifests.integer(bounds[0], 0, MAX_BYTE, "\(where_) yield")
      let most = try Manifests.integer(bounds[1], least, MAX_BYTE,
                                       "\(where_) yield (its maximum is at least its minimum)")
      let hours = try Manifests.integer(fields["stage_hours"], 1, MAX_HOURS, "\(where_) stage_hours")
      return Crop(id: fields.text("id") ?? "", item: item, kind: kind, stage_hours: hours, least: least, most: most,
                  sprite: try sprite(fields["sprite"], "\(where_) sprite"))
   }

   private static func place(_ fields: JsonObject, _ map_names: [String], _ objects: [String: [String]],
                             _ kinds: [String], _ crops: [Crop], taken: [String], _ where_: String) throws -> Place
   {
      guard let map = fields.text("map"), let map_index = map_names.firstIndex(of: map) else
      {
         throw ManifestError("\(where_): unknown map \(JsonText.repr(fields["map"]))")
      }

      let on_map = objects[map] ?? []
      let given = fields["object"]
      let object = given.text == nil ? try Manifests.integer(given, 0, MAX_BYTE, "\(where_) object")
                                     : given.text.flatMap(on_map.firstIndex)

      guard let object, object < on_map.count else
      {
         throw ManifestError("\(where_): map \(JsonText.repr(map)) has no object \(JsonText.repr(given))")
      }

      guard let kind = fields.text("type").flatMap(kinds.firstIndex) else
      {
         throw ManifestError("\(where_): unknown type \(JsonText.repr(fields["type"]))")
      }

      var start = 0

      if fields.has("start")
      {
         let shown = JsonText.repr(fields["start"])

         guard let crop = fields.text("start").flatMap({ id in crops.firstIndex { $0.id == id } }) else
         {
            throw ManifestError("\(where_): unknown start crop \(shown)")
         }

         guard crops[crop].kind == kind else
         {
            throw ManifestError("\(where_): start crop \(shown) is of another type")
         }

         start = crop + 1
      }

      let name = fields["name"]

      guard name.is_null || name.text.map({ !$0.isEmpty && !taken.contains($0) }) == true else
      {
         throw ManifestError("\(where_): name must be a distinct name")
      }

      return Place(map: map_index, object: object, kind: kind, start: start, name: name.text ?? "")
   }
}
