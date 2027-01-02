/// Draws a screen plan as the GBA shows it once the screen is set up: video memory is filled as the engine fills it, so
/// what lies over something else is seen to.
struct PlanPicture
{
   /// How the plan is looked at.
   struct Look
   {
      /// The layers applied later are in place.
      var later = false

      /// Outlines of windows and sprites are drawn.
      var guides = false

      /// The transition shown, and after which of its calls; nil: none.
      var fade: (which: String, call: Int)?
   }

   private static let W = ScreenText.WIDTH
   private static let H = ScreenText.HEIGHT
   private static let GUIDE = Color8(255, 224, 0)
   private static let CLEAR = -1
   private static let DOUBLE = "double"
   private static let OFF = "off"
   private static let WINDOW = "window"

   /// Sprites below the screen wrap to its top at this row.
   private static let SPRITE_ROWS = 256
   private static let BYTE_MASK = 0xFF
   private static let BYTE_BITS = 8

   private let plan: JsonObject
   private let rules: PlanRules
   private let memory: PlanMemory
   private var video = [UInt8](repeating: 0, count: PlanMemory.BACKGROUND_BYTES)

   /// Draws the screen.
   static func draw(_ plan: JsonObject, _ project: AssetProject, _ look: Look = Look(), _ rules: PlanRules) throws
      -> PixelImage
   {
      var picture = PlanPicture(plan, rules, PlanMemory(plan, PlanAssets(project), later: look.later))
      picture.fill_video()
      return try picture.screen(look)
   }

   /// The levels a transition has after one of its calls, or after its last one; nil: no fade.
   static func level(_ plan: JsonObject, _ which: String, _ call: Int, _ rules: PlanRules) throws -> ScreenFade.Level?
   {
      let levels = try ScreenPlans.levels(plan, which, rules)
      return levels.isEmpty ? nil : levels[min(call, levels.count - 1)]
   }

   private init(_ plan: JsonObject, _ rules: PlanRules, _ memory: PlanMemory)
   {
      (self.plan, self.rules, self.memory) = (plan, rules, memory)
   }

   // -- video memory -------------------------------------------------------------------------------------------------

   /// Writes bytes; what lies past the end is dropped.
   private mutating func write(_ at: Int, _ bytes: some Collection<UInt8>)
   {
      if (0..<video.count).contains(at)
      {
         let part = bytes.prefix(video.count - at)
         video.replaceSubrange(at..<at + part.count, with: part)
      }
   }

   private static func bytes(_ entry: Int) -> [UInt8]
   {
      return [UInt8(entry & BYTE_MASK), UInt8(entry >> BYTE_BITS & BYTE_MASK)]
   }

   /// Tiles of all layers come first, then their maps, as the engine loads them.
   private mutating func fill_video()
   {
      let windows = ScreenPlans.items(plan, .windows)

      for layer in memory.layers
      {
         if let tiles = memory.assets.tiles(layer.item.text("tiles"))
         {
            let first = layer.item.number("first_tile") + layer.item.number("tiles_offset")
            write(layer.tiles_at + first * layer.tile_bytes, tiles.data)
         }

         for window in windows where window.number("bg") == layer.number
         {
            let color = window.number("fill")
            let pixels = layer.bits == Tile.BITS_8BPP ? color : color | color << Tile.BITS_4BPP
            let count = window.number("w") * window.number("h") * layer.tile_bytes
            write(layer.tiles_at + window.number("first_tile") * layer.tile_bytes,
                  repeatElement(UInt8(pixels), count: count))
         }
      }

      for layer in memory.layers
      {
         write_map(layer)
         windows.filter { $0.number("bg") == layer.number }.forEach { write_window($0, layer) }
      }
   }

   private mutating func write_map(_ layer: PlanLayer)
   {
      guard let map = memory.assets.map(layer.item.text("tilemap")) else
      {
         return
      }

      let first = layer.item.number("tilemap_offset")
      let entry_bytes = layer.turns ? 1 : PlanLayer.ENTRY_BYTES
      let cells = map.cells.prefix(max(0, layer.size.w * layer.size.h - first))
      write(layer.map_at + first * entry_bytes,
            layer.turns ? cells.map { UInt8($0 & PlanPicture.BYTE_MASK) } : cells.flatMap(PlanPicture.bytes))
   }

   private mutating func write_window(_ window: PlanItem, _ layer: PlanLayer)
   {
      let area = CellArea(window.number("x"), window.number("y"), window.number("w"), window.number("h"))
      let first = window.number("first_tile")
      let bank = window.number("palette") << ScreenEntry.BANK_SHIFT

      for (i, cell) in area.cells.enumerated()
      {
         let entry = layer.entry(cell.x, cell.y)

         if layer.turns
         {
            write(layer.map_at + entry, [UInt8((first + i) & PlanPicture.BYTE_MASK)])
         }
         else
         {
            write(layer.map_at + entry * PlanLayer.ENTRY_BYTES,
                  PlanPicture.bytes((first + i) & ScreenEntry.TILE_MASK | bank))
         }
      }
   }

   /// The colors of backgrounds and of sprites after the plan's loads.
   private func colors() -> (backgrounds: [Int], sprites: [Int])
   {
      let bank_colors = ScreenGraphics.BANK_COLORS
      let empty = Array(repeating: 0, count: PlanField.BANKS * bank_colors)
      var (backgrounds, sprites) = (empty, empty)

      func load(_ colors: some Sequence<Int>, _ bank: Int, in memory: inout [Int])
      {
         for (i, color) in colors.enumerated() where bank * bank_colors + i < memory.count
         {
            memory[bank * bank_colors + i] = color
         }
      }

      for item in ScreenPlans.items(plan, .palettes)
      {
         let colors = (memory.assets.palette(item.text("palette"))
                       ?? []).dropFirst(item.number("from_bank") * bank_colors)

         if item.text("target") != PlanField.SPRITE
         {
            load(colors.prefix(item.number("banks") * bank_colors), item.number("bank"), in: &backgrounds)
         }
         else if let bank = memory.bank(item.number("tag"))
         {
            load(colors.prefix(bank_colors), bank, in: &sprites)
         }
      }

      return (backgrounds, sprites)
   }

   // -- layers and sprites -------------------------------------------------------------------------------------------

   /// The tile's pixels at a place of video memory; nothing past its end.
   private static func tile(_ memory: [UInt8], _ at: Int, bits: Int) -> Tile
   {
      let size = Tile.PIXELS * bits / Tile.BITS_8BPP
      return at + size <= memory.count ? ScreenPictures.tiles(memory[at..<at + size], bits: bits)[0] : Tile.BLANK
   }

   /// The palette index each pixel of the screen gets of a layer; below 0: none.
   private func pixels(_ layer: PlanLayer) -> [Int]
   {
      var pixels = Array(repeating: PlanPicture.CLEAR, count: PlanPicture.W * PlanPicture.H)
      var tiles: [Int: Tile] = [:]

      // A layer that turns is shown unturned, from its corner.
      let scroll_x = layer.turns ? 0 : layer.item.number("scroll_x")
      let scroll_y = layer.turns ? 0 : layer.item.number("scroll_y")
      let (across, down) = (PlanLayer.wrap(scroll_x, Tile.SIZE), PlanLayer.wrap(scroll_y, Tile.SIZE))
      let (left, top) = ((scroll_x - across) / Tile.SIZE, (scroll_y - down) / Tile.SIZE)

      for cell in CellArea(0, 0, PlanPicture.W / Tile.SIZE + 1, PlanPicture.H / Tile.SIZE + 1).cells
      {
         let (x, y) = (left + cell.x, top + cell.y)

         if layer.turns && !(x < layer.size.w && y < layer.size.h)
         {
            continue
         }

         let entry = stored(layer, layer.entry(x, y))
         let number = layer.turns ? entry : ScreenEntry.tile(entry)
         let tile = tiles[number] ?? PlanPicture.tile(video, layer.tiles_at + number * layer.tile_bytes,
                                                      bits: layer.bits)
         tiles[number] = tile
         PlanPicture.put(tile, flips: layer.turns ? 0 : ScreenEntry.flips(entry),
                         first: layer.bits == Tile.BITS_8BPP ? 0 : ScreenEntry.bank(entry) * ScreenGraphics.BANK_COLORS,
                         cell.x * Tile.SIZE - across, cell.y * Tile.SIZE - down, in: &pixels)
      }

      return pixels
   }

   private func stored(_ layer: PlanLayer, _ entry: Int) -> Int
   {
      if layer.turns
      {
         let at = layer.map_at + entry
         return at < video.count ? Int(video[at]) : 0
      }

      let at = layer.map_at + entry * PlanLayer.ENTRY_BYTES
      return at + 1 < video.count ? Int(video[at]) | Int(video[at + 1]) << PlanPicture.BYTE_BITS : 0
   }

   private static func put(_ tile: Tile, flips: Int, first: Int, _ x: Int, _ y: Int, in pixels: inout [Int])
   {
      for row in max(0, -y)..<max(0, -y, min(Tile.SIZE, H - y))
      {
         for column in max(0, -x)..<max(0, -x, min(Tile.SIZE, W - x))
         {
            let index = tile.pixel(column, row, flips: flips)

            if index > 0
            {
               pixels[(y + row) * W + x + column] = first + index
            }
         }
      }
   }

   /// The sprites from the back to the front: by priority, order, the lower one on the screen, and which was made
   /// first.
   private var sorted_sprites: [PlanItem]
   {
      func order(_ sprite: PlanItem) -> (Int, Int, Int)
      {
         let half = box(sprite).h / 2
         let row = PlanLayer.wrap(sprite.number("y") - half, PlanPicture.SPRITE_ROWS)
         return (sprite.number("priority"), sprite.number("subpriority"),
                 -(row >= PlanPicture.H ? row - PlanPicture.SPRITE_ROWS : row))
      }

      let sprites: [PlanItem] = ScreenPlans.items(plan, .sprites)
      let places = sprites.map(order)
      let sorted = sprites.indices.sorted { places[$0] == places[$1] ? $0 > $1 : places[$0] > places[$1] }
      return sorted.map { sprites[$0] }
   }

   /// The box a sprite is drawn in: twice its size when it says so.
   private func box(_ sprite: PlanItem) -> (w: Int, h: Int)
   {
      let (w, h) = rules.size(sprite.text("shape"), sprite.number("size"))
      let factor = sprite.text("affine") == PlanPicture.DOUBLE ? 2 : 1
      return (w * factor, h * factor)
   }

   /// The palette index each pixel gets of the sprites of each priority; below 0: none.
   private func sprite_pixels() -> [[Int]]
   {
      let empty = Array(repeating: PlanPicture.CLEAR, count: PlanPicture.W * PlanPicture.H)
      var pixels = Array(repeating: empty, count: PlanField.PRIORITIES)
      let tile_bytes = Tile.PIXELS * Tile.BITS_4BPP / Tile.BITS_8BPP
      var tiles = [UInt8](repeating: 0, count: PlanField.SPRITE_TILES * tile_bytes)

      for sheet in memory.sheets
      {
         if let start = sheet.start, let loaded = sheet.tiles, loaded.bits == Tile.BITS_4BPP
         {
            tiles.replaceSubrange(start * tile_bytes..<start * tile_bytes + loaded.data.count, with: loaded.data)
         }
      }

      for sprite in sorted_sprites where sprite.text("mode") != PlanPicture.WINDOW
      {
         guard let start = memory.sheets.first(where: { $0.tag == sprite.number("sheet") &&
                                                       $0.start != nil })?.start else
         {
            continue
         }

         let (w, h) = rules.size(sprite.text("shape"), sprite.number("size"))
         let (across, down) = (w / Tile.SIZE, h / Tile.SIZE)
         let first = start + sprite.number("frame")
         let bank = memory.bank(sprite.number("palette_tag")) ?? 0

         // Only a sprite that can't turn is flipped by its flags.
         let flips = sprite.text("affine") != PlanPicture.OFF ? 0
            : (sprite.flag("hflip") ? Tile.FLIP_H : 0) | (sprite.flag("vflip") ? Tile.FLIP_V : 0)

         for cell in CellArea(0, 0, across, down).cells where first + cell.y * across + cell.x < PlanField.SPRITE_TILES
         {
            let column = flips & Tile.FLIP_H != 0 ? across - 1 - cell.x : cell.x
            let row = flips & Tile.FLIP_V != 0 ? down - 1 - cell.y : cell.y
            let number = first + cell.y * across + cell.x
            PlanPicture.put(PlanPicture.tile(tiles, number * tile_bytes, bits: Tile.BITS_4BPP), flips: flips,
                            first: bank * ScreenGraphics.BANK_COLORS,
                            sprite.number("x") - w / 2 + column * Tile.SIZE,
                            sprite.number("y") - h / 2 + row * Tile.SIZE, in: &pixels[sprite.number("priority")])
         }
      }

      return pixels
   }

   // -- the screen ---------------------------------------------------------------------------------------------------

   private func screen(_ look: Look) throws -> PixelImage
   {
      var (backgrounds, sprites) = colors()

      if let (which, call) = look.fade, let level = try PlanPicture.level(plan, which, call, rules),
         let fade = try ScreenFade.read(ScreenPlans.transition(plan, which))
      {
         let style = ScreenPlans.style(plan, rules)
         backgrounds = fade.faded(backgrounds, level, style, are_sprites: false)
         sprites = fade.faded(sprites, level, style, are_sprites: true)
      }

      let shown_layers = ScreenPlans.LAYERS.indices.contains(memory.mode) ? ScreenPlans.LAYERS[memory.mode] : []
      let layers = memory.layers.filter { shown_layers.contains($0.number) && $0.item.flag("shown") }
         .map { (priority: $0.item.number("priority"), pixels: pixels($0)) }
      let over = sprite_pixels()

      // From the front to the back: the sprites of a priority, then its layers.
      let sheets = (0..<PlanField.PRIORITIES).flatMap { priority in
         [(over[priority], sprites)] + layers.filter { $0.priority == priority }.map { ($0.pixels, backgrounds) }
      }
      var image = PixelImage(w: PlanPicture.W, h: PlanPicture.H, fill: ScreenPictures.shown(backgrounds, 0))

      for pixel in 0..<image.count
      {
         if let (pixels, colors) = sheets.first(where: { $0.0[pixel] > PlanPicture.CLEAR })
         {
            image.set(pixel, ScreenPictures.shown(colors, pixels[pixel]))
         }
      }

      if look.guides
      {
         draw_guides(on: &image)
      }

      return image
   }

   private static func outline(_ area: CellArea, on image: inout PixelImage)
   {
      for row in [area.y, area.y + area.h - 1]
      {
         image.fill(CellArea(area.x, row, area.w, 1), GUIDE)
      }

      for column in [area.x, area.x + area.w - 1]
      {
         image.fill(CellArea(column, area.y, 1, area.h), GUIDE)
      }
   }

   private func draw_guides(on image: inout PixelImage)
   {
      for window in ScreenPlans.items(plan, .windows)
      {
         let layer = memory.layers.first { $0.number == window.number("bg") }?.item
         PlanPicture.outline(CellArea(window.number("x") * Tile.SIZE - (layer?.number("scroll_x") ?? 0),
                                      window.number("y") * Tile.SIZE - (layer?.number("scroll_y") ?? 0),
                                      window.number("w") * Tile.SIZE, window.number("h") * Tile.SIZE), on: &image)
      }

      for sprite in ScreenPlans.items(plan, .sprites)
      {
         let (w, h) = box(sprite)
         PlanPicture.outline(CellArea(sprite.number("x") - w / 2, sprite.number("y") - h / 2, w, h), on: &image)
      }
   }
}
