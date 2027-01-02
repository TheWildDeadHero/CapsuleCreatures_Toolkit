import TurquoiseCore

/// A compiled map as JSON, with the names the engine's map compiler uses, to compare the two.
enum CompiledDump
{
   private static let HEX_RADIX = 16

   /// The keys of a map a worlds tree may fill in.
   private static let RESOLVED_KEYS = ["can_run", "darkness", "tags", "escape_point", "encounters", "location", "kind",
                                       "events"]

   /// Dumps a map.
   /// - Parameter resolved: the manifest it was compiled from.
   static func of(_ map: CompiledMap, resolved: JsonObject) -> JsonObject
   {
      let (grid, border) = (map.grid, map.border_area)

      return JsonObject([
         ("key", .int(Int(map.key))),
         ("layers", list(map.layers) { .integers([$0.bg, $0.priority]) }),
         ("dictionary", .strings(map.dictionary)),
         ("metatiles", list(map.metatiles) { .integers($0) }),
         ("tiles", list(map.tiles, tile)),
         ("palettes", list(map.palettes) { .integers($0.map(\.bgr555)) }),
         ("anims", list(map.animations, animation)),
         ("chunks", list(map.chunks) { chunk in
            [.int(chunk.at.x), .int(chunk.at.y), .integers(chunk.cells), list(chunk.layers) { .integers($0) }]
         }),
         ("grid", .integers([grid.x, grid.y, grid.w, grid.h])),
         ("border_area", .integers([border.x, border.y, border.w, border.h])),
         ("border", list(map.border) { .integers($0) }),
         ("backdrop", .int(map.backdrop.bgr555)),
         ("flags", .int(map.flags)),
         ("darkness", .int(map.darkness)),
         ("tags", .int(map.tags)),
         ("object_view", .integers(map.object_view)),
         ("override_sets", list(map.override_sets, override_set)),
         ("resolved", .array(JsonArray(RESOLVED_KEYS.map { Manifests.strip(resolved[$0]) }))),
      ])
   }

   private static func list<Value>(_ values: [Value], _ convert: (Value) -> Json) -> Json
   {
      return .array(JsonArray(values.map(convert)))
   }

   private static func tile(_ tile: Tile) -> Json
   {
      return .string((0..<Tile.PIXELS).map { i in
         String(tile.pixel(i % Tile.SIZE, i / Tile.SIZE, flips: 0), radix: HEX_RADIX)
      }.joined())
   }

   private static func animation(_ animation: MapAnimation) -> Json
   {
      let source = animation.source
      let targets = zip(source.targets, animation.first).map { target, first -> Json in
         [.int(first), .int(target.offset), .optional(target.phase)]
      }

      return [.string(animation.name), .int(source.count), .int(source.period), .int(source.flags),
              list(source.frames) { list($0, tile) }, .array(JsonArray(targets))]
   }

   private static func override_set(_ set: OverrideSet) -> Json
   {
      let cells = list(set.cells) { change in
         [.int(change.cell.x), .int(change.cell.y), .int(change.layer),
          change.entries.map { .integers($0) } ?? .null, .int(change.metatile)]
      }

      return [.string(set.name), .string(set.persist), .optional(set.persist_name), .int(set.value), cells]
   }
}
