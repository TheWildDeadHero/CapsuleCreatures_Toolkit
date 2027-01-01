import Foundation

/// Changes of a tileset's sheets and metatiles. Call them inside the document's `edit`.
enum TilesetEdits
{
   /// Metatiles are 2 x 2 tiles; their slots count row by row.
   static let SIDE = 2
   static let SLOTS = SIDE * SIDE

   /// The number of a name's second copy: "name_2".
   private static let SECOND_COPY = 2

   /// A whole number inside a range, or an error that names it.
   @discardableResult
   static func whole(_ value: Json, _ range: ClosedRange<Int>, _ what: String) throws -> Int
   {
      guard let number = value.integer, range.contains(number) else
      {
         throw DocumentError("\(what) is \(range.lowerBound)-\(range.upperBound)")
      }

      return number
   }

   static func unique_name(_ existing: [String?], _ base: String) -> String
   {
      var name = base
      var number = SECOND_COPY

      while existing.contains(name)
      {
         name = "\(base)_\(number)"
         number += 1
      }

      return name
   }

   static func names(_ data: JsonObject, _ list: String) -> [String?] { data.objects(list).map { $0.text("name") } }

   static func sheet(_ data: JsonObject, _ name: String) throws -> JsonObject
   {
      guard let found = data.objects("sheets").first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no sheet \(JsonText.repr(name))")
      }

      return found
   }

   static func metatile(_ data: JsonObject, _ name: String) throws -> JsonObject
   {
      guard let found = data.objects("metatiles").first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no metatile \(JsonText.repr(name))")
      }

      return found
   }

   // -- sheets -------------------------------------------------------------------------------------------------------

   private static func check_size(_ w: Int, _ h: Int) throws
   {
      guard w > 0, h > 0, w % Tile.SIZE == 0, h % Tile.SIZE == 0 else
      {
         throw DocumentError("sheet images are multiples of \(Tile.SIZE) pixels, this one is \(w)x\(h)")
      }
   }

   /// Adds an imported image as a sheet with a palette of its own.
   /// - Returns: the sheet's name.
   static func add_image_sheet(_ document: Document, _ wanted: String, _ image: PixelImage) throws -> String
   {
      try check_size(image.w, image.h)
      let name = unique_name(names(document.data, "sheets"), wanted)
      let path = DocumentImages.unique_path(document, folder: "sheets", stem: name)
      document.add_image(path, image)
      document.data.array_or_new("sheets").append(["name": .string(name), "palette": "auto", "image": .string(path)])
      return name
   }

   /// Copies a palette PNG next to the tileset, as it is: its indices are the data.
   /// - Returns: the sheet's name.
   static func add_indexed_sheet(_ document: Document, _ wanted: String, from source: String) throws -> String
   {
      let image = try PngFile.read_indices(source)
      try check_size(image.w, image.h)

      if let highest = image.indices.max(), highest > TilesetCompiler.MAX_PIXEL_4BPP
      {
         throw DocumentError("the image uses palette index \(highest); 4bpp tiles use " +
                             "0-\(TilesetCompiler.MAX_PIXEL_4BPP)")
      }

      let name = unique_name(names(document.data, "sheets"), wanted)
      let path = DocumentImages.unique_path(document, folder: "sheets", stem: name)
      try Files.write(Files.join(Files.folder(of: document.path), path), Files.read(source))
      document.data.array_or_new("sheets").append(["name": .string(name), "image": .string(path), "indexed": true])
      return name
   }

   /// Makes a color of an image sheet transparent, or none.
   static func set_transparent(_ data: JsonObject, _ sheet_name: String, _ color: String?) throws
   {
      let found = try sheet(data, sheet_name)

      guard found.has("image") else
      {
         throw DocumentError("only image sheets take a transparent color (shape sheets use palette entry 0)")
      }

      guard let color else
      {
         found.remove("transparent")
         return
      }

      guard Color8(manifest: .string(color.lowercased())) != nil else
      {
         throw DocumentError("a transparent color looks like #ff00ff, not \(JsonText.repr(color))")
      }

      found["transparent"] = .string(color.lowercased())
   }

   /// The color of a pixel of a sheet's own image, or nil.
   static func source_color(_ document: Document, _ sheet_name: String, x: Int, y: Int) -> String?
   {
      guard let path = (try? sheet(document.data, sheet_name))?.text("image"),
            let image = DocumentImages.read(document, path), 0..<image.w ~= x, 0..<image.h ~= y else
      {
         return nil
      }

      let at = (y * image.w + x) * PixelImage.RGBA_BYTES
      return Color8(image.rgba[at], image.rgba[at + PixelImage.GREEN], image.rgba[at + PixelImage.BLUE]).manifest_text
   }

   // -- tile references ----------------------------------------------------------------------------------------------

   /// A reference as the manifest writes it: "sheet:index" with "h" and "v" for mirrored tiles.
   static func text(_ ref: TileRef) -> String
   {
      return "\(ref.sheet):\(ref.index)" + (ref.flips & Tile.FLIP_H != 0 ? "h" : "") +
         (ref.flips & Tile.FLIP_V != 0 ? "v" : "")
   }

   /// Reads a reference; nil when it is empty or none.
   static func parse(_ value: Json) -> TileRef?
   {
      guard let text = value.text, let colon = text.firstIndex(of: ":") else
      {
         return nil
      }

      let rest = text[text.index(after: colon)...]
      let digits = rest.prefix { $0.isASCII && $0.isNumber }
      let marks = rest.dropFirst(digits.count)

      guard let index = Int(digits), marks.allSatisfy({ $0 == "h" || $0 == "v" }) else
      {
         return nil
      }

      let flips = (marks.contains("h") ? Tile.FLIP_H : 0) | (marks.contains("v") ? Tile.FLIP_V : 0)
      return TileRef(sheet: String(text[..<colon]), index: index, flips: flips)
   }

   /// The references of a block of a sheet, mirrored as a whole.
   static func block(_ picked: SheetPick, columns: Int, flips: Int) -> [[TileRef?]]
   {
      var rows: [[TileRef?]] = (0..<picked.h).map { y in
         (0..<picked.w).map { TileRef(sheet: picked.sheet, index: picked.index + y * columns + $0, flips: flips) }
      }

      if flips & Tile.FLIP_H != 0
      {
         rows = rows.map { $0.reversed() }
      }

      return flips & Tile.FLIP_V != 0 ? rows.reversed() : rows
   }

   /// The metatile slots a block covers when its top-left tile lands on one, each with the tile it gets. Tiles past the
   /// metatile's edge are left out.
   static func landing<Item>(_ rows: [[Item]], on slot: Int) -> [(slot: Int, item: Item)]
   {
      return rows.enumerated().flatMap { dy, row in
         row.enumerated().compactMap { dx, item in
            let (x, y) = (slot % SIDE + dx, slot / SIDE + dy)
            return x < SIDE && y < SIDE ? (y * SIDE + x, item) : nil
         }
      }
   }

   // -- metatiles ----------------------------------------------------------------------------------------------------

   /// Adds an empty metatile, or one with given tiles.
   /// - Returns: its name.
   static func add_metatile(_ data: JsonObject, _ wanted: String, _ tiles: [TileRef?]? = nil) -> String
   {
      let name = unique_name(names(data, "metatiles"), wanted)
      let shown = tiles ?? Array(repeating: nil, count: SLOTS)
      data.array_or_new("metatiles").append(["name": .string(name),
                                             "tiles": .array(JsonArray(shown.map { .optional($0.map(text)) }))])
      return name
   }

   /// Puts a block into a metatile, its top-left tile on a slot.
   static func place(_ data: JsonObject, _ name: String, slot: Int, _ rows: [[TileRef?]]) throws
   {
      let tiles = try tiles(of: metatile(data, name))

      for (at, ref) in landing(rows, on: slot)
      {
         tiles[at] = .optional(ref.map(text))
      }
   }

   private static func tiles(of metatile: JsonObject) -> JsonArray
   {
      if let found = metatile.array("tiles")
      {
         return found
      }

      let made = JsonArray(repeating: .null, count: SLOTS)
      metatile["tiles"] = .array(made)
      return made
   }

   /// Mirrors the tile of a slot; an empty one stays.
   static func toggle_flip(_ data: JsonObject, _ name: String, slot: Int, _ flip: Int) throws
   {
      let tiles = try tiles(of: metatile(data, name))

      if let ref = parse(tiles[slot])
      {
         tiles[slot] = .string(text(TileRef(sheet: ref.sheet, index: ref.index, flips: ref.flips ^ flip)))
      }
   }

   static func rename_metatile(_ data: JsonObject, _ old: String, to new: String) throws
   {
      guard !new.isEmpty, !new.contains("/") else
      {
         throw DocumentError("metatile names have no '/'")
      }

      guard !names(data, "metatiles").contains(new) else
      {
         throw DocumentError("metatile \(JsonText.repr(new)) exists")
      }

      try metatile(data, old)["name"] = .string(new)
   }

   static func remove_metatile(_ data: JsonObject, _ name: String) throws
   {
      let found = try metatile(data, name)

      if let list = data.array("metatiles"), let index = list.position(of: found)
      {
         list.items.remove(at: index)
      }
   }

   /// Adds a metatile for every 2 x 2 block of a sheet that isn't empty.
   /// - Returns: their names.
   static func add_metatiles(_ data: JsonObject, from sheet: Sheet) throws -> [String]
   {
      var added: [String] = []

      for y in 0..<sheet.tile_count / sheet.w / SIDE
      {
         for x in 0..<sheet.w / SIDE
         {
            let picked = SheetPick(sheet: sheet.name, index: (y * sheet.w + x) * SIDE, w: SIDE, h: SIDE)
            let refs = block(picked, columns: sheet.w, flips: 0).flatMap { $0 }

            if try refs.compactMap({ $0 }).contains(where: { try sheet.tile($0.index, sheet.name) != .BLANK })
            {
               added.append(add_metatile(data, "\(sheet.name)_\(x)_\(y)", refs))
            }
         }
      }

      return added
   }
}

/// Tiles picked on a sheet: a block of at most 2 x 2.
struct SheetPick: Equatable
{
   let sheet: String

   /// Its top-left tile's number.
   let index: Int
   var w = 1
   var h = 1
}
