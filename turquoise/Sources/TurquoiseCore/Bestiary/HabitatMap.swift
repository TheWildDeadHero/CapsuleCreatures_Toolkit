/// The pictures of the Habitat tab's map: the world's maps, tinted where an entry lives.
enum HabitatMap
{
   /// Colors of the tiers, the most common first; they repeat past the last.
   private static let TIER_COLORS = [Color8(40, 170, 70), Color8(230, 180, 30), Color8(220, 90, 40),
                                     Color8(170, 60, 190), Color8(60, 120, 230)]

   /// The color of a map in the habitat without a tier.
   static let LISTED_COLOR = Color8(80, 160, 220)

   private static let BACKGROUND = Color8(30, 30, 34)

   /// Side of a picture, and the width of the frame around a map of the habitat.
   static let SIDE = 96
   private static let FRAME = 4

   /// How much of a picture the tint covers, and of a map outside the habitat shows, of `FULL`.
   private static let TINT = 110
   private static let DIMMED = 89
   private static let FULL = 255

   /// The color of a tier; nil: in the habitat without one.
   static func color(_ tier: Int?) -> Color8
   {
      return tier.map { TIER_COLORS[$0 % TIER_COLORS.count] } ?? LISTED_COLOR
   }

   private static func mixed(_ below: Color8, _ over: Color8, _ share: Int) -> Color8
   {
      func channel(_ a: UInt8, _ b: UInt8) -> UInt8 { UInt8((Int(a) * (FULL - share) + Int(b) * share) / FULL) }

      return Color8(channel(below.r, over.r), channel(below.g, over.g), channel(below.b, over.b))
   }

   private static func image_color(_ image: PixelImage, _ pixel: Int) -> Color8
   {
      let at = pixel * PixelImage.RGBA_BYTES
      return Color8(image.rgba[at], image.rgba[at + PixelImage.GREEN], image.rgba[at + PixelImage.BLUE])
   }

   /// Draws a map's picture.
   /// - Parameters:
   ///   - map: the map at a pixel per cell, or nil while it is not drawn.
   ///   - is_listed: whether the map is in the habitat; the others are dimmed.
   static func picture(_ map: PixelImage?, is_listed: Bool, tier: Int?) -> PixelImage
   {
      var image = PixelImage(w: SIDE, h: SIDE, fill: BACKGROUND)

      if let map, map.w > 0, map.h > 0
      {
         // As large as fits inside the frame, in the map's own proportions.
         let room = SIDE - 2 * FRAME
         let longer = max(map.w, map.h)
         let (w, h) = (max(1, map.w * room / longer), max(1, map.h * room / longer))

         let small = map.scaled(w, h)

         for y in 0..<h
         {
            for x in 0..<w
            {
               let color = image_color(small, y * w + x)
               image.put((SIDE - w) / 2 + x, (SIDE - h) / 2 + y, is_listed ? color : mixed(BACKGROUND, color, DIMMED))
            }
         }
      }

      guard is_listed else
      {
         return image
      }

      let tint = color(tier)

      for pixel in 0..<image.count
      {
         image.set(pixel, mixed(image_color(image, pixel), tint, TINT))
      }

      let inside = SIDE - FRAME

      for side in [CellArea(0, 0, SIDE, FRAME), CellArea(0, inside, SIDE, FRAME), CellArea(0, 0, FRAME, SIDE),
                   CellArea(inside, 0, FRAME, SIDE)]
      {
         image.fill(side, tint)
      }

      return image
   }
}

/// Small pictures of a world's maps, drawn one at a time and kept until the world changes.
final class WorldMiniMaps
{
   private let world: () -> World?

   /// Per map, the world's state it was drawn in; no picture: the map does not compile.
   private var kept: [String: (state: [String], image: PixelImage?)] = [:]
   private var waiting: WaitingWork?

   /// The pictures as they were tinted last.
   private var tinted: [String: (is_listed: Bool, tier: Int?, image: PixelImage)] = [:]

   /// - Parameter world: the open world.
   init(_ world: @escaping () -> World?)
   {
      self.world = world
   }

   deinit { waiting?.cancel() }

   /// What the pictures depend on.
   private func state(_ world: World) -> [String]
   {
      return [world.file.path, "\(world.file.revision)"] + world.unsaved.map { "\($0.path):\($0.revision)" }
   }

   /// A map's picture with a tint. While the map is not drawn yet it is blank, or the picture of before.
   func picture(_ name: String, is_listed: Bool, tier: Int?) -> PixelImage
   {
      if let found = tinted[name], found.is_listed == is_listed, found.tier == tier
      {
         return found.image
      }

      let image = HabitatMap.picture(kept[name]?.image, is_listed: is_listed, tier: tier)
      tinted[name] = (is_listed, tier, image)
      return image
   }

   /// Draws the maps that have no picture of the world as it is now, one after another beside the user's work.
   /// - Parameter show: called after each.
   func draw(_ names: [String], _ host: PanelHost, _ show: @escaping () -> Void)
   {
      guard waiting == nil, let world = world() else
      {
         return
      }

      let now = state(world)

      guard let next = names.first(where: { kept[$0]?.state != now }) else
      {
         return
      }

      waiting = host.later(0)
      { [weak self] in
         guard let self else
         {
            return
         }

         waiting = nil
         tinted[next] = nil
         kept[next] = (now, world.compiled_map(next).value.map(MiniMap.draw))
         show()
      }
   }
}
