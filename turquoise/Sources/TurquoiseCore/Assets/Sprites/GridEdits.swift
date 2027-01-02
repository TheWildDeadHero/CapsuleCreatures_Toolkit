/// Changes of direction grids: sprites of named rows with a frame for each direction. Every change is checked with the
/// compiler. Call them inside an edit.
enum GridEdits
{
   static let KEYS = ["rows", "period", "durations", "loop", "direction"]
   static let NEW_PERIOD = 8
   static let NEW_SIZE = (w: 16, h: 32)
   static let NEW_ROWS = ["stand", "step_a", "step_b"]

   /// Skin, cloth, dark cloth and outline of a new grid.
   private static let NEW_PALETTE = ["#f0c8a0", "#3060c0", "#203070", "#202020"]
   private static let BOXES: Set = ["rect", "frame", "vgradient", "stripes", "checker", "dots"]
   private static let ROUNDS: Set = ["circle", "ring", "ellipse"]
   private static let HORIZONTAL_GRADIENT = "hgradient"
   private static let SHEET_FOLDER = "frames"
   private static let RIGHT = GridCompiler.DIRECTIONS.count - 1

   // -- reading ------------------------------------------------------------------------------------------------------

   static func is_grid(_ asset: JsonObject?) -> Bool { asset?.text("layout") == GridCompiler.LAYOUT }

   /// Whether the frames are an indexed sheet; else each is an object.
   static func is_sheet(_ grid: JsonObject) -> Bool { grid.child("grid") != nil }

   /// The stored columns.
   static func columns(_ grid: JsonObject) -> Int
   {
      if is_sheet(grid)
      {
         return grid.integer("columns") ?? GridCompiler.MIRRORED_COLUMNS
      }

      return grid.array("grid")?.items.first?.array?.count ?? GridCompiler.MIRRORED_COLUMNS
   }

   /// Whether no right column is stored: the left one is shown mirrored.
   static func right_mirrors_left(_ grid: JsonObject) -> Bool { columns(grid) == GridCompiler.MIRRORED_COLUMNS }

   static func rows(_ grid: JsonObject) -> [String] { grid.array("rows")?.items.map(\.words) ?? [] }

   static func animations(_ grid: JsonObject) -> [JsonObject] { grid.objects("animations") }

   /// The row names an animation lists.
   static func rows(of animation: JsonObject) -> [String] { animation.array("rows")?.items.map(\.words) ?? [] }

   /// The place of the compiled animation that plays an animation in a direction, or nil.
   static func compiled_index(_ grid: JsonObject, _ index: Int, _ direction: String) -> Int?
   {
      var place = 0

      for (i, animation) in animations(grid).enumerated()
      {
         let directions = animation.has("direction") ? [animation["direction"].words] : GridCompiler.DIRECTIONS

         if i == index
         {
            return directions.firstIndex(of: direction).map { place + $0 }
         }

         place += directions.count
      }

      return nil
   }

   /// Every cell's frame, before equal ones are merged: row by row.
   static func cell_frames(_ project: AssetProject, _ grid: JsonObject) throws -> CompiledSprite
   {
      let key = grid["key"].words
      return try SpriteCompiler.compile(GridCompiler.expand(Manifests.strip(grid), key).plain, project.source, key)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Changes a copy of a grid, and stores it when it compiles.
   private static func change(_ project: AssetProject, _ key: String, _ change: (JsonObject) throws -> Void) throws
   {
      let grid = try project.get(key)

      guard is_grid(grid) else
      {
         throw DocumentError("\(key) is not a direction grid")
      }

      let changed = grid.copy()
      try change(changed)
      try check(project, changed)
      grid.keys.forEach(grid.remove)

      for (key, value) in changed.entries
      {
         grid[key] = value
      }
   }

   private static func check(_ project: AssetProject, _ grid: JsonObject) throws
   {
      if let error = project.compile(grid).error
      {
         throw DocumentError(error)
      }
   }

   /// Adds a grid of empty frames, with an animation that stands on the first row and one that walks through the
   /// others.
   static func add_grid(_ project: AssetProject, _ key: String, _ w: Int, _ h: Int, rows: [String] = NEW_ROWS,
                        mirrors: Bool = true) throws
   {
      let columns = mirrors ? GridCompiler.MIRRORED_COLUMNS : GridCompiler.DIRECTIONS.count
      let frames = rows.map { _ in Json.array(JsonArray((0..<columns).map { _ in ["shapes": []] })) }
      var animations: [Json] = [["rows": .strings(rows.prefix(1)), "period": 1]]

      if rows.count > 1
      {
         animations.append(["rows": .strings(rows.dropFirst() + rows.prefix(1)), "period": .int(NEW_PERIOD)])
      }

      let grid = JsonObject([("key", .string(key)), ("kind", .string(SpriteEdits.KIND)), ("width", .int(w)),
                             ("height", .int(h)), ("palette", .strings(NEW_PALETTE)),
                             ("layout", .string(GridCompiler.LAYOUT)), ("rows", .strings(rows)),
                             ("grid", .array(JsonArray(frames))), ("animations", .array(JsonArray(animations)))])
      try check(project, grid)
      try project.add(grid)
   }

   // -- columns ------------------------------------------------------------------------------------------------------

   /// Shows the left frames mirrored for right, or stores a right column made from them.
   /// - Returns: how many right frames were lost that are not the left ones mirrored.
   @discardableResult
   static func set_right_mirrors_left(_ project: AssetProject, _ key: String, _ mirrors: Bool) throws -> Int
   {
      var lost = 0

      try change(project, key) { grid in
         if right_mirrors_left(grid) == mirrors
         {
            return
         }

         if is_sheet(grid)
         {
            lost = try mirror_sheet(project, grid, mirrors)
         }
         else
         {
            let rows = grid.array("grid")?.arrays ?? []
            lost = mirrors ? rows.count : 0

            for row in rows
            {
               row.items = mirrors ? Array(row.items.prefix(GridCompiler.MIRRORED_COLUMNS))
                                   : row.items + [mirrored(project, row[GridCompiler.MIRRORED_FROM],
                                                           width: grid.integer("width") ?? 0)]
            }
         }
      }

      return lost
   }

   private static func mirror_sheet(_ project: AssetProject, _ grid: JsonObject, _ mirrors: Bool) throws -> Int
   {
      let sheet = try GridSheet(project, grid)
      var cells = sheet.cells
      var lost = 0

      for i in cells.indices
      {
         let left = cells[i][GridCompiler.MIRRORED_FROM].mirrored

         if mirrors
         {
            lost += cells[i][RIGHT].indices == left.indices ? 0 : 1
            cells[i].removeLast()
         }
         else
         {
            cells[i].append(left)
         }
      }

      grid["columns"] = .int(GridCompiler.DIRECTIONS.count)

      if mirrors
      {
         grid.remove("columns")
      }

      try sheet.write(project, grid, cells)
      return lost
   }

   /// A right frame made from a left one. A frame of an indexed sheet stays as it is.
   private static func mirrored(_ project: AssetProject, _ frame: Json, width: Int) -> Json
   {
      let made = frame.copy()

      guard let object = made.object else
      {
         return made
      }

      if let shapes = object.array("shapes")
      {
         shapes.objects.forEach { mirror($0, width: width) }
      }
      else if let path = object.text("image"), !object["indexed"].is_truthy, let image = project.image(path)
      {
         let name = SpriteEdits.without_ending(Files.name(of: path)) + "_right"
         let new_path = project.unique_image_path(SHEET_FOLDER, name)
         project.document.add_image(new_path, image.mirrored())
         object["image"] = .string(new_path)
      }

      return made
   }

   /// Mirrors a shape inside a frame. Polygons and unknown shapes stay.
   private static func mirror(_ shape: JsonObject, width: Int)
   {
      let kind = shape.text("shape") ?? ""

      if BOXES.contains(kind), let x = shape.integer("x"), let w = shape.integer("w")
      {
         shape["x"] = .int(width - x - w)
      }
      else if ROUNDS.contains(kind), let x = shape.integer("cx")
      {
         shape["cx"] = .int(width - 1 - x)
      }
      else if kind == HORIZONTAL_GRADIENT, let colors = shape.array("colors")
      {
         shape["x"] = .int(width - (shape.integer("x") ?? 0) - (shape.integer("w") ?? width))
         shape["colors"] = .array(JsonArray(colors.items.reversed()))
      }
   }

   // -- rows ---------------------------------------------------------------------------------------------------------

   private static func place(_ name: String, in names: [String], _ message: String) throws -> Int
   {
      guard let place = names.firstIndex(of: name) else
      {
         throw DocumentError(message)
      }

      return place
   }

   private static func quoted(_ name: String) -> String { JsonText.repr(.string(name)) }

   /// Renames a row, also in the animations.
   static func rename_row(_ project: AssetProject, _ key: String, _ old: String, to new: String) throws
   {
      try change(project, key) { grid in
         let names = rows(grid)
         _ = try place(old, in: names, "no row \(quoted(old)) (rows: \(names.joined(separator: ", ")))")

         guard !names.contains(new) || new == old else
         {
            throw DocumentError("the grid has a row \(quoted(new)) already")
         }

         grid["rows"] = .strings(names.map { $0 == old ? new : $0 })

         for animation in animations(grid)
         {
            animation["rows"] = .strings(rows(of: animation).map { $0 == old ? new : $0 })
         }
      }
   }

   /// Puts the rows in another order; a row may be repeated or left out.
   private static func arrange(_ project: AssetProject, _ grid: JsonObject, _ order: [Int]) throws
   {
      if is_sheet(grid)
      {
         let sheet = try GridSheet(project, grid)
         try sheet.write(project, grid, order.map { sheet.cells[$0] })
      }
      else if let frames = grid.array("grid")
      {
         frames.items = order.map { frames[$0].copy() }
      }
   }

   /// Adds a row below the others, a copy of one of them (or of the last).
   static func add_row(_ project: AssetProject, _ key: String, _ name: String, copy_of source: String? = nil) throws
   {
      try change(project, key) { grid in
         let names = rows(grid)

         guard !names.contains(name) else
         {
            throw DocumentError("the grid has a row \(quoted(name)) already")
         }

         let copied = try source.map { try place($0, in: names, "no row \(quoted($0))") } ?? names.count - 1
         try arrange(project, grid, Array(names.indices) + [copied])
         grid["rows"] = .strings(names + [name])
      }
   }

   /// Removes a row, also from the animations. An animation that shows only this row forbids it.
   static func remove_row(_ project: AssetProject, _ key: String, _ name: String) throws
   {
      try change(project, key) { grid in
         var names = rows(grid)
         let removed = try place(name, in: names, "no row \(quoted(name))")

         for (i, animation) in animations(grid).enumerated()
         {
            let shown = rows(of: animation)

            guard shown.contains(where: { $0 != name }) else
            {
               throw DocumentError("animation \(i) shows only row \(quoted(name)); change it first")
            }

            if let durations = animation.array("durations")?.items
            {
               animation["durations"] = .array(JsonArray(zip(shown, durations).filter { $0.0 != name }.map(\.1)))
            }

            animation["rows"] = .strings(shown.filter { $0 != name })
         }

         try arrange(project, grid, names.indices.filter { $0 != removed })
         names.remove(at: removed)
         grid["rows"] = .strings(names)
      }
   }

   /// Moves a row up or down.
   static func move_row(_ project: AssetProject, _ key: String, _ name: String, by step: Int) throws
   {
      try change(project, key) { grid in
         let names = rows(grid)
         let from = try place(name, in: names, "no row \(quoted(name))")

         guard names.indices.contains(from + step) else
         {
            return
         }

         var order = Array(names.indices)
         order.swapAt(from, from + step)
         try arrange(project, grid, order)
         grid["rows"] = .strings(order.map { names[$0] })
      }
   }

   // -- animations ---------------------------------------------------------------------------------------------------

   /// Adds an animation with the given settings; a null one is left out.
   static func add_animation(_ project: AssetProject, _ key: String, _ settings: JsonObject) throws
   {
      try change(project, key) { grid in
         let made = JsonObject(KEYS.filter { !settings[$0].is_null }.map { ($0, settings[$0].copy()) })

         if !made["durations"].is_null
         {
            made.remove("period")
         }

         grid.array_or_new("animations").append(.object(made))
      }
   }

   /// Changes settings of an animation; null removes one. A period takes the place of durations and the other way
   /// round.
   static func set_animation(_ project: AssetProject, _ key: String, _ index: Int, _ settings: JsonObject) throws
   {
      try change(project, key) { grid in
         let animation = try animation(grid, index)

         for (key, value) in settings.entries
         {
            animation[key] = value

            if value.is_null
            {
               animation.remove(key)
            }
         }

         if !settings["durations"].is_null
         {
            animation.remove("period")
         }

         if !settings["period"].is_null
         {
            animation.remove("durations")
         }
      }
   }

   private static func animation(_ grid: JsonObject, _ index: Int) throws -> JsonObject
   {
      let found = animations(grid)

      guard found.indices.contains(index) else
      {
         throw DocumentError("the sprite has no animation \(index)")
      }

      return found[index]
   }

   /// Removes an animation. A sprite keeps one.
   static func remove_animation(_ project: AssetProject, _ key: String, _ index: Int) throws
   {
      try change(project, key) { grid in
         guard animations(grid).count > 1 else
         {
            throw DocumentError("a sprite keeps one animation")
         }

         _ = try animation(grid, index)
         grid.array("animations")?.items.remove(at: index)
      }
   }
}

/// The indexed sheet of a direction grid, cut into its frames.
struct GridSheet
{
   /// The frames, by row and column.
   let cells: [[IndexedImage]]

   private let path: String

   init(_ project: AssetProject, _ grid: JsonObject) throws
   {
      let name = grid.child("grid")?["image"].words ?? ""
      path = Files.join(project.folder, name)
      let sheet = try PngFile.read_indices(path)
      let (w, h) = (grid.integer("width") ?? Tile.SIZE, grid.integer("height") ?? Tile.SIZE)
      let (columns, rows) = (GridEdits.columns(grid), GridEdits.rows(grid).count)

      guard sheet.w >= w * columns, sheet.h >= h * rows else
      {
         throw DocumentError("the grid sheet is \(sheet.w)x\(sheet.h), smaller than \(columns) x \(rows) frames of " +
                             "\(w)x\(h)")
      }

      cells = (0..<rows).map { row in (0..<columns).map { sheet.part($0 * w, row * h, w, h) } }
   }

   /// Writes frames as a new sheet with the palette of this one, and gives the grid that sheet.
   func write(_ project: AssetProject, _ grid: JsonObject, _ rows: [[IndexedImage]]) throws
   {
      let indices = rows.flatMap { row in
         (0..<(row.first?.h ?? 0)).flatMap { y in row.flatMap { $0.indices[y * $0.w..<(y + 1) * $0.w] } }
      }

      let (w, h) = (rows.first?.reduce(0) { $0 + $1.w } ?? 0, rows.reduce(0) { $0 + ($1.first?.h ?? 0) })
      let old = grid.child("grid")?["image"].words ?? ""
      let folder = old.contains("/") ? Files.relative(Files.folder(of: path), to: project.folder) : "."
      let name = SpriteEdits.without_ending(Files.name(of: old)) + "_grid"
      let new_path = project.unique_image_path(folder, name)
      try PngFile.write_indices(Files.join(project.folder, new_path), IndexedImage(w: w, h: h, indices: indices),
                                PngFile.read_palette(path))
      grid.child("grid")?["image"] = .string(new_path)
   }
}

extension IndexedImage
{
   /// The image mirrored left to right.
   var mirrored: IndexedImage
   {
      return IndexedImage(w: w, h: h, indices: (0..<h).flatMap { indices[$0 * w..<($0 + 1) * w].reversed() })
   }
}
