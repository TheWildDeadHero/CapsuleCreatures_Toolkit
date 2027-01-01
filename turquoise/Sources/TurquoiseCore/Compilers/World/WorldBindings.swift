/// How sprites of different rows and levels cover each other.
public struct DrawOrder: Equatable
{
   static let MAX_BYTE = 255
   static let BIAS = -128...127
   static let MAX_WRAP = 256
   private static let KEYS: Set = ["elevation_base", "bias", "row_pixels", "rows", "row_step", "add", "wrap"]

   /// The engine's own rule, used for what a world leaves out.
   static let DEFAULTS = ["bias": 8, "row_pixels": 16, "rows": 16, "row_step": 2, "add": 1, "wrap": 256]

   /// A starting value per level.
   public let base: [Int]
   public let bias: Int

   /// The bits of a sprite's bottom edge that count.
   public let mask: Int

   /// The row's height, as a power of two.
   public let row_shift: Int
   public let rows: Int
   public let row_step: Int
   public let add: Int

   /// The world's rule, or nil for the engine's own.
   public init?(_ world: JsonObject) throws
   {
      guard world.has("draw_order") else
      {
         return nil
      }

      let where_ = "world draw_order"
      let fields = try Manifests.check_keys(world["draw_order"], DrawOrder.KEYS, where_)
      let no_bases = Json.integers(Array(repeating: 0, count: Elevation.COUNT))

      guard let bases = fields.get("elevation_base", missing: no_bases).array, bases.count == Elevation.COUNT else
      {
         throw ManifestError("\(where_): elevation_base needs \(Elevation.COUNT) values (one per elevation)")
      }

      let read = { (key: String, allowed: ClosedRange<Int>) throws -> Int in
         try Manifests.integer(fields.get(key, missing: .int(DrawOrder.DEFAULTS[key] ?? 0)), allowed.lowerBound,
                               allowed.upperBound, "\(where_) \(key)")
      }

      base = try bases.items.map { try Manifests.integer($0, 0, DrawOrder.MAX_BYTE, "\(where_) elevation_base") }
      let row_pixels = try read("row_pixels", 1...DrawOrder.MAX_WRAP)
      let wrap = try read("wrap", 1...DrawOrder.MAX_WRAP)

      guard row_pixels.nonzeroBitCount == 1, wrap.nonzeroBitCount == 1 else
      {
         throw ManifestError("\(where_): row_pixels and wrap are powers of two")
      }

      bias = try read("bias", DrawOrder.BIAS)
      mask = wrap - 1
      row_shift = row_pixels.trailingZeroBitCount
      rows = try read("rows", 0...DrawOrder.MAX_BYTE)
      row_step = try read("row_step", 0...DrawOrder.MAX_BYTE)
      add = try read("add", 0...DrawOrder.MAX_BYTE)
   }
}

/// A door asset bound to a metatile or to a warp's cell.
public struct DoorBinding: Equatable
{
   static let ANY_TILESET = "*"
   static let NAME_SPACE = "door"
   private static let MAX_BINDINGS = 255
   private static let KEYS: Set = ["tileset", "metatile", "door"]

   /// The door asset's key.
   public let key: UInt32

   /// The metatile it is on, or nil for a warp's door.
   public let metatile: Int?

   /// The warp's cell, or nil for a metatile's door.
   public let cell: Cell?

   /// A door reference's key.
   static func key(_ reference: String, _ where_: String) throws -> UInt32
   {
      return try Manifests.asset_key(NAME_SPACE, String(reference.dropFirst(NAME_SPACE.count + 1)), where_)
   }

   /// Whether a value names a door asset.
   static func reference(_ value: Json) -> String?
   {
      return value.text.flatMap { $0.hasPrefix(NAME_SPACE + ":") ? $0 : nil }
   }

   /// Every map's doors: those of its warps first, then the world's by metatile.
   public static func read(_ world: JsonObject, _ maps: [(name: String, dictionary: [String])],
                           _ events: [String: MapEvents]) throws -> [String: [DoorBinding]]
   {
      let listed = try Manifests.list(world, "doors", "world: doors lists door bindings")

      let rules = try listed.items.enumerated().map { i, value in
         let where_ = "world door binding \(i)"
         let fields = try Manifests.check_keys(value, KEYS, where_)

         guard let door = reference(fields["door"]) else
         {
            throw ManifestError("\(where_): door names a door asset (\"door:NAME\")")
         }

         guard let tileset = fields.text("tileset"), let metatile = fields.text("metatile") else
         {
            throw ManifestError("\(where_): needs a tileset (or \"*\") and a metatile name")
         }

         return (tileset: tileset, metatile: metatile, key: try key(door, where_))
      }

      var bindings: [String: [DoorBinding]] = [:]

      for (name, dictionary) in maps
      {
         let warps = (events[name]?.doors ?? []).map { DoorBinding(key: $0.key, metatile: nil, cell: $0.cell) }
         let entries = dictionary.map { $0.split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false) }

         let shown = rules.flatMap { rule in
            entries.enumerated().filter { _, entry in
               entry.count == 2 && entry[1] == rule.metatile &&
               (rule.tileset == ANY_TILESET || entry[0] == rule.tileset)
            }.map { DoorBinding(key: rule.key, metatile: $0.offset, cell: nil) }
         }

         let found = warps + shown

         guard found.count <= MAX_BINDINGS else
         {
            throw ManifestError("map \(JsonText.repr(name)): \(found.count) door bindings; at most \(MAX_BINDINGS)")
         }

         bindings[name] = found
      }

      return bindings
   }
}

/// A script that runs when the player acts on a kind of ground.
public struct Interaction: Equatable
{
   /// Any direction, and any vehicle class.
   public static let ANY_DIRECTION = Direction.ANY
   public static let ANY_VEHICLE = 0xFF

   private static let MAX_INTERACTIONS = 0xFFFF
   static let KEYS: Set = ["behavior", "script", "facing", "vehicle", "flag", "same_level", "after_actions"]

   public let behavior: Int
   public let script: Int
   public let facing: Int
   public let vehicle: Int

   /// The flag that must be set, or `EventCompiler.NO_CONDITION`.
   public let flag: Int

   /// Whether only ground on the player's level counts.
   public let same_level: Bool

   /// Whether the field actions get their turn first.
   public let after_actions: Bool

   /// The world's interactions, in order.
   public static func read(_ world: JsonObject, behaviors: [String], classes: [String],
                           _ names: WorldNames) throws -> [Interaction]
   {
      guard let listed = world.get("interactions", missing: []).array, listed.count <= MAX_INTERACTIONS else
      {
         throw ManifestError("world: interactions lists up to \(MAX_INTERACTIONS) rules")
      }

      return try listed.items.enumerated().map { i, value in
         let where_ = "world interaction \(i)"
         let fields = try Manifests.check_keys(value, KEYS, where_)

         guard let behavior = fields.text("behavior").flatMap(behaviors.firstIndex) else
         {
            throw ManifestError("\(where_): unknown behavior \(JsonText.repr(fields["behavior"]))")
         }

         let facing = Direction(fields["facing"])

         guard facing != nil || fields["facing"].is_null else
         {
            throw ManifestError("\(where_): facing must be one of \(Direction.LISTED)")
         }

         let vehicle = fields.text("vehicle").flatMap(classes.firstIndex)

         guard vehicle != nil || fields["vehicle"].is_null else
         {
            throw ManifestError("\(where_): unknown vehicle class \(JsonText.repr(fields["vehicle"]))")
         }

         let flags = try ["same_level", "after_actions"].map { key in
            guard let flag = fields.get(key, missing: false).flag else
            {
               throw ManifestError("\(where_): \(key) must be true or false")
            }

            return flag
         }

         let script = try names.script(fields["script"], where_)
         let flag = fields["flag"].is_null ? EventCompiler.NO_CONDITION : try names.flag(fields["flag"], where_)
         return Interaction(behavior: behavior, script: script, facing: facing?.number ?? ANY_DIRECTION,
                            vehicle: vehicle ?? ANY_VEHICLE, flag: flag, same_level: flags[0], after_actions: flags[1])
      }
   }
}

/// What happens when several spotters see the player at once.
public struct SpotterRule: Equatable
{
   /// Who comes first, in the engine's order.
   public static let ORDERS = ["nearest", "local"]

   private static let MAX_POSITIONS = 3
   private static let KEYS: Set = ["script", "positions", "order"]

   public let script: Int

   /// How many may come at once.
   public let positions: Int

   /// The place of who comes first in `ORDERS`.
   public let order: Int

   /// The world's rule, or nil without one.
   public init?(_ world: JsonObject, _ names: WorldNames) throws
   {
      guard world.has("spotters") else
      {
         return nil
      }

      let where_ = "world spotters"
      let fields = try Manifests.check_keys(world["spotters"], SpotterRule.KEYS, where_)

      guard let positions = fields.get("positions", missing: 1).integer,
            (1...SpotterRule.MAX_POSITIONS).contains(positions) else
      {
         throw ManifestError("\(where_): positions must be 1-\(SpotterRule.MAX_POSITIONS)")
      }

      let orders = SpotterRule.ORDERS

      guard let order = fields.get("order", missing: .string(orders[0])).text.flatMap(orders.firstIndex) else
      {
         throw ManifestError("\(where_): order must be one of \(orders.joined(separator: ", "))")
      }

      self.positions = positions
      self.order = order
      script = try names.script(fields["script"], where_)
   }
}
