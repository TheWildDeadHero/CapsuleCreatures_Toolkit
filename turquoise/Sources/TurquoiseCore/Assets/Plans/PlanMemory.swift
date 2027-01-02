/// The compiled assets a plan names. Each is compiled once.
final class PlanAssets
{
   private let project: AssetProject
   private var known: [String: CompiledAsset] = [:]

   /// Why an asset can't be used, by its key.
   private(set) var errors: [String: String] = [:]

   init(_ project: AssetProject) { self.project = project }

   private func find(_ key: String, _ kind: String) -> CompiledAsset?
   {
      guard !key.isEmpty, known[key] == nil, errors[key] == nil else
      {
         return known[key]
      }

      guard let asset = project.find(key) else
      {
         errors[key] = "no such asset in the manifest"
         return nil
      }

      guard asset.text("kind") == kind else
      {
         errors[key] = "is a \(asset["kind"].words), not a \(kind)"
         return nil
      }

      let report = project.compile(asset)
      known[key] = report.error == nil ? report.compiled : nil
      errors[key] = known[key] == nil ? report.error ?? "does not compile" : nil
      return known[key]
   }

   func tiles(_ key: String) -> CompiledTiles?
   {
      guard case .tiles(let tiles) = find(key, AssetCompiler.Kind.TILES) else
      {
         return nil
      }

      return tiles
   }

   func map(_ key: String) -> CompiledTilemap?
   {
      guard case .tilemap(let map) = find(key, AssetCompiler.Kind.TILEMAP) else
      {
         return nil
      }

      return map
   }

   func palette(_ key: String) -> [Int]?
   {
      guard case .palette(let colors) = find(key, AssetCompiler.Kind.PALETTE) else
      {
         return nil
      }

      return colors
   }
}

/// A layer of a plan in its display mode.
struct PlanLayer
{
   private static let CELLS = [(32, 32), (64, 32), (32, 64), (64, 64)]
   private static let BLOCK = ScreenGraphics.ROW_CELLS
   private static let TURNING_CELLS = 16
   static let ENTRY_BYTES = 2
   static let BLOCK_BYTES = 0x800
   static let TILE_BLOCK_BYTES = 0x4000

   let item: PlanItem

   /// Whether it turns and scales: its map has an entry of one byte, its tiles 256 colors.
   let turns: Bool

   init(_ item: PlanItem, mode: Int)
   {
      self.item = item
      turns = ScreenPlans.TURNING.indices.contains(mode) && ScreenPlans.TURNING[mode].contains(item.number("bg"))
   }

   var number: Int { item.number("bg") }
   var bits: Int { turns || item.flag("bpp8") ? Tile.BITS_8BPP : Tile.BITS_4BPP }
   var tile_bytes: Int { Tile.PIXELS * bits / Tile.BITS_8BPP }

   /// Where its tiles and its map begin in the video memory of backgrounds.
   var tiles_at: Int { item.number("char_block") * PlanLayer.TILE_BLOCK_BYTES }
   var map_at: Int { item.number("screen_block") * PlanLayer.BLOCK_BYTES }

   /// The map's cells.
   var size: (w: Int, h: Int)
   {
      let size = item.number("screen_size")
      let side = PlanLayer.TURNING_CELLS << size
      return turns ? (side, side) : PlanLayer.CELLS[size]
   }

   var map_bytes: Int { size.w * size.h * (turns ? 1 : PlanLayer.ENTRY_BYTES) }

   /// The place of a cell's entry in the map: a wide map's right half is a block of its own.
   func entry(_ x: Int, _ y: Int) -> Int
   {
      let (w, h) = size
      let (x, y) = (PlanLayer.wrap(x, w), PlanLayer.wrap(y, h))

      if turns
      {
         return y * w + x
      }

      let block = PlanLayer.BLOCK
      return (y / block * (w / block) + x / block) * block * block + y % block * block + x % block
   }

   /// A number brought into 0..<count from either side.
   static func wrap(_ number: Int, _ count: Int) -> Int { ((number % count) + count) % count }
}

/// Where a plan's parts lie in video memory.
struct PlanMemory
{
   /// Bytes of the video memory backgrounds have.
   static let BACKGROUND_BYTES = 0x10000

   private static let BLOCK_WIDTH = 20
   private static let SIZE_WIDTH = 6
   private static let ADDRESS_DIGITS = 4
   private static let HEX = 16

   /// Bytes of the backgrounds' video memory the plan writes.
   struct Region
   {
      /// Whose they are, in words.
      let owner: String
      let is_map: Bool
      let start: Int

      /// One past the last.
      let end: Int
      let layer: Int

      /// What is loaded; the same twice at one place is no clash.
      let source: String

      var span: String { "0x\(PlanMemory.hex(start))-0x\(PlanMemory.hex(end - 1))" }
   }

   /// The tiles of a sheet in the memory of sprites.
   struct Sheet
   {
      let tag: Int

      /// Its first tile, or nil when it doesn't fit.
      let start: Int?
      let count: Int

      /// What is loaded, or nil when they are only kept free.
      let tiles: CompiledTiles?
   }

   let plan: JsonObject
   let assets: PlanAssets
   let mode: Int

   /// The layers by their number: those of the plan, or those applied later in their place.
   let layers: [PlanLayer]
   let regions: [Region]
   let sheets: [Sheet]

   /// The bank each palette tag of sprites gets: the first free one.
   let banks: [(tag: Int, bank: Int)]

   init(_ plan: JsonObject, _ assets: PlanAssets, later: Bool)
   {
      (self.plan, self.assets, mode) = (plan, assets, ScreenPlans.mode(plan))
      layers = PlanMemory.layers(plan, later: later)
      regions = layers.flatMap { PlanMemory.regions($0, ScreenPlans.items(plan, .windows), assets) }
      sheets = PlanMemory.placed(ScreenPlans.items(plan, .sheets), assets)

      let tags = ScreenPlans.items(plan, .palettes).filter { $0.text("target") == PlanField.SPRITE }
         .map { $0.number("tag") }.distinct()
      banks = tags.prefix(PlanField.BANKS).enumerated().map { ($1, $0) }
   }

   static func layers(_ plan: JsonObject, later: Bool) -> [PlanLayer]
   {
      let all = ScreenPlans.items(plan, .layers)
      let used = all.filter { !$0.flag("later") } + (later ? all.filter { $0.flag("later") } : [])
      let by_number = Dictionary(used.map { ($0.number("bg"), $0) }, uniquingKeysWith: { $1 })
      return by_number.sorted { $0.key < $1.key }.map { PlanLayer($0.value, mode: ScreenPlans.mode(plan)) }
   }

   private static func regions(_ layer: PlanLayer, _ windows: [PlanItem], _ assets: PlanAssets) -> [Region]
   {
      let (number, bytes) = (layer.number, layer.tile_bytes)
      let key = layer.item.text("tiles")
      var found: [Region] = []

      if let tiles = assets.tiles(key)
      {
         let first = layer.item.number("first_tile") + layer.item.number("tiles_offset")
         let start = layer.tiles_at + first * bytes
         found.append(Region(owner: "BG\(number) tiles (\(key))", is_map: false, start: start,
                             end: start + tiles.count * bytes, layer: number, source: key))
      }

      for window in windows where window.number("bg") == number
      {
         let name = window["name"].words
         let start = layer.tiles_at + window.number("first_tile") * bytes
         found.append(Region(owner: "window \(name) tiles (BG\(number))", is_map: false, start: start,
                             end: start + window.number("w") * window.number("h") * bytes, layer: number,
                             source: "window:\(name)"))
      }

      return found + [Region(owner: "BG\(number) map", is_map: true, start: layer.map_at,
                             end: layer.map_at + layer.map_bytes, layer: number, source: "map\(number)")]
   }

   /// Gives each sheet the first free tiles that are enough, as the engine does.
   private static func placed(_ sheets: [PlanItem], _ assets: PlanAssets) -> [Sheet]
   {
      var used = Array(repeating: false, count: PlanField.SPRITE_TILES)

      return sheets.map { sheet in
         let tiles = assets.tiles(sheet.text("tiles"))
         let count = tiles?.count ?? sheet.number("reserve")
         var (run, start) = (0, Int?.none)

         for tile in used.indices where start == nil && count > 0
         {
            run = used[tile] ? 0 : run + 1
            start = run == count ? tile - count + 1 : nil
         }

         start.map { used.replaceSubrange($0..<$0 + count, with: Array(repeating: true, count: count)) }
         return Sheet(tag: sheet.number("tag"), start: start, count: count, tiles: tiles)
      }
   }

   func bank(_ tag: Int) -> Int? { banks.first { $0.tag == tag }?.bank }

   static func hex(_ number: Int, digits: Int = ADDRESS_DIGITS) -> String
   {
      let text = String(number, radix: HEX, uppercase: true)
      return String(repeating: "0", count: max(0, digits - text.count)) + text
   }

   /// What lies where, a line for each part.
   var lines: [String]
   {
      let sorted = regions.enumerated().sorted { ($0.element.start, $0.element.end, $0.offset) <
                                                 ($1.element.start, $1.element.end, $1.offset) }
      let backgrounds = sorted.map { _, region -> String in
         let (first, last) = (region.start / PlanLayer.BLOCK_BYTES, (region.end - 1) / PlanLayer.BLOCK_BYTES)
         let blocks = region.is_map ? "screen blocks \(first)-\(last)"
                                    : "char block \(region.start / PlanLayer.TILE_BLOCK_BYTES)"
         let size = String(region.end - region.start)
         return "\(region.span)  " + String(repeating: " ", count: max(0, PlanMemory.SIZE_WIDTH - size.count)) +
                "\(size) B  \(blocks)" + String(repeating: " ", count: max(0, PlanMemory.BLOCK_WIDTH - blocks.count)) +
                " \(region.owner)"
      }
      let tiles = sheets.compactMap { sheet in
         sheet.start.map {
            "OBJ tiles \($0)-\($0 + sheet.count - 1)  sheet tag \(sheet.tag) " +
            "(\(sheet.tiles == nil ? "reserved" : "loaded"))"
         }
      }
      return backgrounds + tiles + banks.map { "OBJ bank \($0.bank)  palette tag \($0.tag)" }
   }
}
