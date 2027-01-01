/// An indexed image that a manifest's shapes are drawn into, each over the ones before. A pixel is inside a curved
/// shape when its centre is.
public struct ShapeCanvas
{
   private static let DEFAULT_STRIPE_PERIOD = 8
   private static let DEFAULT_CHECKER_CELL = 8
   private static let DEFAULT_DOT_COUNT = 32
   private static let MIN_POLYGON_POINTS = 3
   private static let MIN_PATTERN_COLORS = 2

   /// Pixels looked at beyond a curved shape's radius. A radius of 0 fills exactly this box: 3 x 3 pixels.
   private static let BOUNDS_MARGIN = 1

   /// Coordinates are doubled, so pixel centres (x + 0.5) are whole numbers.
   private static let SCALE = 2.0

   /// The scale of squared, doubled distances.
   private static let SCALE_SQUARED = SCALE * SCALE

   /// The random numbers of "dots": the engine's generator, so every build draws the same ones.
   private static let RANDOM_MULTIPLIER: UInt32 = 747_796_405

   /// Added after each multiplication of the generator.
   private static let RANDOM_INCREMENT: UInt32 = 2_891_336_453

   /// The generator's low bits are too regular to use.
   private static let RANDOM_SHIFT: UInt32 = 16

   private static let AREA_KEYS = ["shape", "x", "y", "w", "h"]

   /// The shapes with their keys, in the order messages list them.
   private static let KEYS: [(kind: String, keys: Set<String>)] =
   [
      ("rect", Set(AREA_KEYS + ["color"])),
      ("frame", Set(AREA_KEYS + ["color", "width"])),
      ("circle", ["shape", "cx", "cy", "r", "color"]),
      ("ring", ["shape", "cx", "cy", "r", "width", "color"]),
      ("ellipse", ["shape", "cx", "cy", "rx", "ry", "color"]),
      ("polygon", ["shape", "points", "color"]),
      ("vgradient", Set(AREA_KEYS + ["colors"])),
      ("hgradient", Set(AREA_KEYS + ["colors"])),
      ("stripes", Set(AREA_KEYS + ["colors", "period", "dir"])),
      ("checker", Set(AREA_KEYS + ["colors", "cell"])),
      ("dots", Set(AREA_KEYS + ["color", "count", "seed", "size"])),
   ]

   /// The picture so far.
   public private(set) var image: IndexedImage

   public init(w: Int, h: Int, fill: UInt8 = 0)
   {
      image = IndexedImage(w: w, h: h, indices: Array(repeating: fill, count: w * h))
   }

   /// Draws one shape.
   /// - Parameters:
   ///   - value: The shape object.
   ///   - color_count: Colors of the palette, for checks.
   ///   - where_: Location for messages.
   public mutating func draw(_ value: Json, color_count: Int, _ where_: String) throws
   {
      guard let given = value.object else
      {
         throw ManifestError("\(where_): expected an object")
      }

      guard let known = ShapeCanvas.KEYS.first(where: { $0.kind == given.text("shape") }) else
      {
         let kinds = ShapeCanvas.KEYS.map(\.kind).joined(separator: ", ")
         throw ManifestError("\(where_): unknown shape \(JsonText.repr(given["shape"])) (known: \(kinds))")
      }

      try Manifests.check_keys(value, known.keys, where_)
      let shape = Shape(given: given, kind: known.kind, color_count: color_count, place: where_)

      switch known.kind
      {
         case "circle", "ring", "ellipse":
            try draw_ellipse(shape)

         case "polygon":
            try draw_polygon(shape)

         case "dots":
            try draw_dots(shape)

         default:
            try draw_area(shape)
      }
   }

   private mutating func put(_ x: Int, _ y: Int, _ color: UInt8)
   {
      if x >= 0 && x < image.w && y >= 0 && y < image.h
      {
         image.indices[y * image.w + x] = color
      }
   }

   private func area(_ shape: Shape) throws -> CellArea
   {
      return CellArea(try shape.number("x", missing: 0), try shape.number("y", missing: 0),
                      try shape.number("w", missing: image.w), try shape.number("h", missing: image.h))
   }

   private mutating func draw_area(_ shape: Shape) throws
   {
      let area = try area(shape)
      let color_at = try ShapeCanvas.area_colors(shape, area.w, area.h)

      // Pixels off the canvas are never drawn, so only the visible part is visited.
      let columns = max(0, -area.x)..<max(0, -area.x, min(area.w, image.w - area.x))
      let rows = max(0, -area.y)..<max(0, -area.y, min(area.h, image.h - area.y))

      for y in rows
      {
         for x in columns
         {
            if let color = color_at(x, y)
            {
               put(area.x + x, area.y + y, color)
            }
         }
      }
   }

   /// What a rectangular shape shows at a position inside it (nil: nothing).
   private static func area_colors(_ shape: Shape, _ width: Int, _ height: Int) throws -> (Int, Int) -> UInt8?
   {
      switch shape.kind
      {
         case "rect":
            let color = try shape.color()
            return { _, _ in color }

         case "frame":
            let color = try shape.color()
            let thick = try shape.number("width", missing: 1)
            return { x, y in
               x < thick || x >= width - thick || y < thick || y >= height - thick ? color : nil
            }

         case "vgradient":
            let colors = try shape.colors()
            return { _, y in colors[min(colors.count - 1, y * colors.count / max(1, height))] }

         case "hgradient":
            let colors = try shape.colors()
            return { x, _ in colors[min(colors.count - 1, x * colors.count / max(1, width))] }

         case "stripes":
            let colors = try shape.colors()
            let period = max(1, try shape.number("period", missing: DEFAULT_STRIPE_PERIOD))
            let is_vertical = shape.given.text("dir") == "v"
            return { x, y in colors[(is_vertical ? x : y) / period % colors.count] }

         default:
            let colors = try shape.colors()
            let cell = try shape.number("cell", missing: DEFAULT_CHECKER_CELL)

            guard cell >= 1 else
            {
               throw ManifestError("\(shape.place): checker.cell must be 1 or more")
            }

            return { x, y in colors[(x / cell + y / cell) % colors.count] }
      }
   }

   private mutating func draw_dots(_ shape: Shape) throws
   {
      let area = try area(shape)
      let color = try shape.color()
      let count = try shape.number("count", missing: ShapeCanvas.DEFAULT_DOT_COUNT)
      let size = try shape.number("size", missing: 1)
      var state = UInt32(truncatingIfNeeded: try shape.number("seed", missing: 1))

      func random(_ range: Int) -> Int
      {
         state = ShapeCanvas.RANDOM_MULTIPLIER &* state &+ ShapeCanvas.RANDOM_INCREMENT
         return Int(state >> ShapeCanvas.RANDOM_SHIFT) % max(1, range)
      }

      for _ in 0..<max(0, count)
      {
         let x = area.x + random(area.w)
         let y = area.y + random(area.h)

         for pixel in CellArea(x, y, max(0, size), max(0, size)).cells
         {
            put(pixel.x, pixel.y, color)
         }
      }
   }

   private mutating func draw_ellipse(_ shape: Shape) throws
   {
      let is_round = shape.kind != "ellipse"
      let (cx, cy) = (try shape.number("cx"), try shape.number("cy"))
      let rx = try shape.number(is_round ? "r" : "rx")
      let ry = try shape.number(is_round ? "r" : "ry")
      let (rx2, ry2) = (Double(rx) * Double(rx), Double(ry) * Double(ry))

      // A ring leaves out the circle inside its width.
      let hole = Double(shape.kind == "ring" ? max(0, rx - (try shape.number("width"))) : 0)
      let color = try shape.color()
      let margin = ShapeCanvas.BOUNDS_MARGIN

      for y in 0..<image.h where y >= cy - ry - margin && y <= cy + ry + margin
      {
         for x in 0..<image.w where x >= cx - rx - margin && x <= cx + rx + margin
         {
            let dx = ShapeCanvas.SCALE * Double(x - cx) + 1
            let dy = ShapeCanvas.SCALE * Double(y - cy) + 1

            // (dx / 2rx)^2 + (dy / 2ry)^2 <= 1, multiplied out to stay in whole numbers.
            let inside = dx * dx * ry2 + dy * dy * rx2 <= ShapeCanvas.SCALE_SQUARED * rx2 * ry2
            let in_hole = hole > 0 && dx * dx + dy * dy < ShapeCanvas.SCALE_SQUARED * hole * hole

            if inside && !in_hole
            {
               put(x, y, color)
            }
         }
      }
   }

   private mutating func draw_polygon(_ shape: Shape) throws
   {
      let points = try shape.points(fewest: ShapeCanvas.MIN_POLYGON_POINTS)
         .map { (x: ShapeCanvas.SCALE * Double($0.x), y: ShapeCanvas.SCALE * Double($0.y)) }
      let color = try shape.color()

      for pixel in CellArea(0, 0, image.w, image.h).cells
      {
         let px = ShapeCanvas.SCALE * Double(pixel.x) + 1
         let py = ShapeCanvas.SCALE * Double(pixel.y) + 1
         var inside = false
         var b = points[points.count - 1]

         // Even-odd rule: count the edges a ray to the right of the centre crosses.
         for a in points
         {
            if (a.y > py) != (b.y > py)
            {
               let is_left = (px - a.x) * (b.y - a.y) < (b.x - a.x) * (py - a.y)
               inside = is_left == (b.y > a.y) ? !inside : inside
            }

            b = a
         }

         if inside
         {
            put(pixel.x, pixel.y, color)
         }
      }
   }

   /// A shape object's fields, checked.
   private struct Shape
   {
      /// Numbers beyond this are refused, so sums and products stay in range.
      private static let HIGHEST = Int(Int32.max)

      let given: JsonObject
      let kind: String
      let color_count: Int
      let place: String

      func number(_ key: String, missing: Int? = nil) throws -> Int
      {
         let value = given.get(key, missing: .optional(missing))

         guard let found = value.integer, found.magnitude <= Shape.HIGHEST else
         {
            throw ManifestError("\(place): \(kind).\(key) must be an integer, got \(JsonText.repr(value))")
         }

         return found
      }

      func color() throws -> UInt8 { try check_color(given["color"]) }

      func colors() throws -> [UInt8]
      {
         guard let listed = given.array("colors"), listed.count >= MIN_PATTERN_COLORS else
         {
            throw ManifestError("\(place): \(kind).colors needs at least \(MIN_PATTERN_COLORS) color indices")
         }

         return try listed.items.map(check_color)
      }

      func points(fewest: Int) throws -> [Cell]
      {
         guard let listed = given.array("points"), listed.count >= fewest else
         {
            throw ManifestError("\(place): polygon needs at least \(fewest) points")
         }

         // The compiler names a wrong color before it looks at the points themselves.
         _ = try color()

         return try listed.items.map { point in
            guard let items = point.array?.items, items.count >= 2,
                  let x = ManifestValues.whole(items[0]), let y = ManifestValues.whole(items[1]) else
            {
               throw ManifestError("\(place): polygon points are [x, y]")
            }

            return Cell(x, y)
         }
      }

      private func check_color(_ value: Json) throws -> UInt8
      {
         guard let index = value.integer, (0...color_count).contains(index) else
         {
            throw ManifestError("\(place): color must be 0 (transparent) or 1-\(color_count), got " +
                                JsonText.repr(value))
         }

         return UInt8(index)
      }
   }
}
