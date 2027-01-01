/// Draws the screen with a table applied to a register: stripes with a ring and a bar in front, checks behind them.
enum ScanlinePicture
{
   /// The size of a layer's picture; it repeats after that.
   private static let LAYER_MASK = 0xFF

   private static let STRIPE_WIDTH = 8
   private static let CHECK_SIDE = 8
   private static let RING = 28 * 28 ..< 40 * 40
   private static let BAR_HALF_HEIGHT = 6

   private static let STRIPES = [Color8(24, 176, 72), Color8(40, 160, 80), Color8(56, 144, 88), Color8(72, 128, 96)]
   private static let RING_COLOR = Color8(248, 216, 64)
   private static let BAR_COLOR = Color8(240, 96, 64)
   private static let CHECKS = [Color8(48, 48, 112), Color8(80, 80, 160)]

   private static let PLOT_WIDTH = 96
   private static let PLOT_PAPER = Color8(255, 255, 255)
   private static let PLOT_AXIS = Color8(160, 160, 160)
   private static let PLOT_LINE = Color8(32, 96, 200)

   private static func front(_ x: Int, _ y: Int, _ rules: ScanlineRules) -> Color8?
   {
      let (x, y) = (x & LAYER_MASK, y & LAYER_MASK)
      let (dx, dy) = (x - rules.width / 2, y - rules.height / 2)

      if RING.contains(dx * dx + dy * dy)
      {
         return RING_COLOR
      }

      if abs(dy) < BAR_HALF_HEIGHT
      {
         return BAR_COLOR
      }

      let stripe = x / STRIPE_WIDTH
      return stripe.isMultiple(of: 2) ? STRIPES[stripe % STRIPES.count] : nil
   }

   private static func mixed(_ front: Color8, _ back: Color8, _ entry: Int, _ rules: ScanlineRules) -> Color8
   {
      let most = rules.most_weight
      let weights = (min(entry & ScanlineEffect.BYTE, most), min(entry >> rules.upper_shift, most))

      func channel(_ a: UInt8, _ b: UInt8) -> UInt8
      {
         return UInt8(clamping: (Int(a) * weights.0 + Int(b) * weights.1) / most)
      }

      return Color8(channel(front.r, back.r), channel(front.g, back.g), channel(front.b, back.b))
   }

   /// The screen of a frame.
   static func screen(_ register: ScanlineEffect.Register, _ table: [Int], _ rules: ScanlineRules) -> PixelImage
   {
      var image = PixelImage(w: rules.width, h: rules.height)

      for y in 0..<rules.height
      {
         let entry = table[y]
         let scroll = register.is_scroll ? AffineNumbers.word(entry) : 0
         let window = (entry >> rules.upper_shift, entry & ScanlineEffect.BYTE)

         for x in 0..<rules.width
         {
            let back = CHECKS[(x / CHECK_SIDE + y / CHECK_SIDE) % CHECKS.count]
            var color = register == .x_scroll ? front(x + scroll, y, rules) : front(x, y + scroll, rules)

            if register == .window && !(window.0 <= x && x < window.1)
            {
               color = nil
            }
            else if register == .blend
            {
               color = color.map { mixed($0, back, entry, rules) }
            }

            image.put(x, y, color ?? back)
         }
      }

      return image
   }

   /// A plot of a table's values: a line of it for each line of the screen, larger values further right.
   static func plot(_ values: [Int]) -> PixelImage
   {
      var image = PixelImage(w: PLOT_WIDTH, h: max(1, values.count), fill: PLOT_PAPER)
      let (low, high) = (min(0, values.min() ?? 0), max(0, values.max() ?? 0))

      func place(_ value: Int) -> Int { (value - low) * (PLOT_WIDTH - 1) / max(1, high - low) }

      image.fill(CellArea(place(0), 0, 1, image.h), PLOT_AXIS)

      for (y, value) in values.enumerated()
      {
         // From where the line above ended, so the points hang together.
         let (from, to) = (place(values[max(0, y - 1)]), place(value))
         image.fill(CellArea(min(from, to), y, abs(to - from) + 1, 1), PLOT_LINE)
      }

      return image
   }
}
