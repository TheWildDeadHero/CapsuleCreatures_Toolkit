import Foundation

/// The tiles, tile maps and palettes full-screen scenes load: made, imported, painted and shown as video memory holds
/// them.
final class ScreenGraphicsPanel: AssetPanel
{
   enum Key
   {
      static let ASSETS = "screen assets"
      static let PREVIEW = "screen preview"
      static let TILES = "tile strip"
      static let SHAPES = "tile shapes"
      static let COLORS = "palette colors"
   }

   private typealias Kind = AssetCompiler.Kind

   private static let LIST_WIDTH = 240.0
   private static let FORM_WIDTH = 360.0
   private static let ZOOM = 3
   private static let MAX_ZOOM = 9
   private static let STRIP_ZOOM = 2
   private static let STRIP_HEIGHT = 180.0
   private static let SWATCH_ZOOM = 2
   private static let MAX_CANVAS = 512
   private static let MAX_ROWS = 256
   private static let MAX_FILL = 255
   private static let MAX_PAINTED = ScreenGraphics.ROW_CELLS * 2
   private static let GRAYS = "(grays)"
   private static let NO_TILES = "(none)"
   private static let PNG = ["png"]
   private static let NEW_NAME = "NEW"
   private static let DEPTHS = [(Tile.BITS_4BPP, "16 colors (a bank)"), (Tile.BITS_8BPP, "256 colors")]

   /// What the pointer paints on a map.
   private struct Brush
   {
      var tile = 0
      var bank = 0
      var flips = 0
      var w = 1
      var h = 1

      /// How much higher each next cell's tile is.
      var step = 0
   }

   private var key: String?
   private var look = ScreenPictures.Look()
   private var has_picked = (palette: false, tiles: false)
   private var zoom = ScreenGraphicsPanel.ZOOM
   private var brush = Brush()
   private var color = 0
   private let shapes = JsonEditor()

   private var asset: JsonObject? { key.flatMap(project.find) }
   private var kind: String { asset?.text("kind") ?? "" }

   private var compiled: CompiledAsset? { asset.flatMap { try? ScreenGraphics.check(project, $0) } }

   private func pick(_ next: String?)
   {
      key = next
      color = 0
      shapes.drop()
      refresh()
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   @discardableResult
   private func edit(_ label: String, _ work: (_ key: String) throws -> Void) -> Bool
   {
      return key.map { key in change(label) { try work(key) } } ?? false
   }

   private func set(_ label: String, _ fields: (String, Json)...)
   {
      if let asset, fields.contains(where: { asset[$0] != $1 })
      {
         edit(label) { try ScreenGraphics.set(project, $0, fields) }
      }
   }

   private func add(_ kind: String)
   {
      let title = "New \(kind)"

      guard let name = ask(title, "Name:", start: ScreenGraphicsPanel.NEW_NAME) else
      {
         return
      }

      let is_done = change(title)
      {
         switch kind
         {
            case Kind.TILES: try ScreenGraphics.add_tiles(project, name)
            case Kind.TILEMAP: try ScreenGraphics.add_tilemap(project, name)
            default: try ScreenGraphics.add_palette(project, name)
         }
      }

      if is_done
      {
         pick(ScreenGraphics.full_key(kind, name))
      }
   }

   private func import_png()
   {
      let title = "Import palette PNG"

      guard let path = host.open_file(FileQuestion(title, ScreenGraphicsPanel.PNG)) else
      {
         return
      }

      let ways = ["A screen background: tiles, a tilemap and a palette",
                  "Sprite frames: tiles in reading order, a palette"]
      var name = Files.name(of: path).split(separator: ".").first.map { $0.uppercased() }
         ?? ScreenGraphicsPanel.NEW_NAME
      var options = ScreenImport.Options()

      let form = FormPanel { form in
         .column(.text("Name", name) { name = $0.trimmed },
                 .choice("Import as", ways, options.has_map ? ways[0] : ways[1]) { way in
                    options.has_map = way == ways[0]
                    form.refresh()
                 },
                 .choice("Colors", ScreenGraphicsPanel.DEPTHS.map(\.1),
                         ScreenGraphicsPanel.DEPTHS.first { $0.0 == options.bits }?.1) { word in
                    options.bits = ScreenGraphicsPanel.DEPTHS.first { $0.1 == word }?.0 ?? options.bits
                    form.refresh()
                 },
                 .check("Make a palette of its colors", options.has_palette) { options.has_palette = $0 },
                 .check("Use equal tiles once", options.shares) { options.shares = $0 }
                    .with(enabled: options.has_map),
                 .check("Also flipped ones", options.flips) { options.flips = $0 }.with(enabled: options.has_map))
      }

      guard host.show_form(title, form, action: "Import"), !name.isEmpty else
      {
         return
      }

      var added: [String] = []

      if change("Import screen graphics", { added = try ScreenImport.run(project, name, path, options) })
      {
         pick(added.first)
         say("Imported \(added.joined(separator: ", "))")
      }
   }

   private func export_png()
   {
      guard let key else
      {
         return
      }

      let name = (key.split(separator: ":").last.map { $0.lowercased() } ?? ScreenGraphicsPanel.NEW_NAME) + ".png"
      let question = FileQuestion("Export tiles", ScreenGraphicsPanel.PNG, name: name)

      if let path = host.save_file(question),
         attempt("Export tiles", { try ScreenImport.export(project, key, to: path, look) })
      {
         say("Wrote \(path)")
      }
   }

   private func rename()
   {
      if let key, let name = ask("Rename", start: key), edit("Rename asset", { try project.rename($0, to: name) })
      {
         pick(name)
      }
   }

   private func delete()
   {
      if edit("Delete asset", { try project.remove($0) })
      {
         pick(nil)
      }
   }

   private func paint(_ x: Int, _ y: Int)
   {
      guard let asset, asset.has("cells") else
      {
         say("This tilemap reads a data file: turn it into cells first to paint it")
         return
      }

      let columns = ScreenGraphics.columns(asset)
      let rows = ((asset.array("cells")?.count ?? 0) + columns - 1) / columns
      let area = CellArea(x, y, min(brush.w, columns - x), min(brush.h, rows - y))
      edit("Paint tilemap") { try ScreenGraphics.paint(project, $0, area, entry(asset), step: brush.step) }
   }

   private func entry(_ map: JsonObject) throws -> Int
   {
      return map["affine"].is_truthy ? brush.tile & ScreenEntry.MAX_AFFINE
                                     : try ScreenEntry.make(brush.tile, bank: brush.bank, flips: brush.flips)
   }

   private func set_color(_ text: String)
   {
      let word = text.trimmed
      let value: Json = word.hasPrefix("#") ? .string(word) : PythonNumber.parse(word).map { .int($0) } ?? .string(word)
      edit("Set colour") { try ScreenGraphics.set_color(project, $0, color, value) }
   }

   private func ask_color(_ start: Color8)
   {
      if let picked = host.ask_color("Palette colour", start: start)
      {
         set_color(picked.manifest_text)
      }
   }

   // -- the forms ----------------------------------------------------------------------------------------------------

   private func source(_ asset: JsonObject, _ drawn: String) -> Node
   {
      return .label(asset.text("data").map { "Data file \($0)" } ?? drawn, .muted)
   }

   private func tiles_form(_ asset: JsonObject) -> Node
   {
      let is_stored = ScreenGraphics.is_stored(asset)
      let bits = asset.integer("bpp") ?? Tile.BITS_4BPP
      let depths = ScreenGraphicsPanel.DEPTHS
      let block = asset.array("block")?.integers ?? []
      let (w, h) = (block.first ?? 1, block.last ?? 1)
      let most_cells = ScreenGraphicsPanel.MAX_CANVAS / Tile.SIZE

      func size(_ label: String, _ key: String) -> Node
      {
         let value = asset.integer(key) ?? Tile.SIZE
         return Node.number(label, value, 1...max(value, ScreenGraphicsPanel.MAX_CANVAS)) { [weak self] in
            self?.set("Canvas size", (key, .int($0)))
         }.with(tip: "Pixels, a multiple of 8", enabled: !is_stored)
      }

      return .column(
         source(asset, "Shapes drawn on a canvas"),
         .choice("Colors", depths.map(\.1), depths.first { $0.0 == bits }?.1) { [weak self] word in
            self?.set("Tile colors", ("bpp", .int(depths.first { $0.1 == word }?.0 ?? bits)))
         },
         StylePanel.optional_number("Sheet columns", asset.integer("columns"), 1...ScreenCompiler.MAX_COLUMNS,
                                    tip: "Tiles across the picture; the engine doesn't use it") { [weak self] in
            self?.set("Sheet columns", ("columns", .optional($0)))
         },
         .row(size("Width", "width"), size("Height", "height"),
              Node.number("Fill", asset.integer("fill") ?? 0, 0...ScreenGraphicsPanel.MAX_FILL) { [weak self] in
                 self?.set("Fill", ("fill", .int($0)))
              }.with(tip: "The palette index of the empty canvas", enabled: !is_stored)),
         .row(Node.check("Cut by blocks", !block.isEmpty) { [weak self] is_on in
                 self?.set("Blocks", ("block", is_on ? [.int(w), .int(h)] : .null))
              }.with(tip: "Sprite frames: the tiles of one block follow each other", enabled: !is_stored),
              Node.number("Tiles across", w, 1...most_cells) { [weak self] in
                 self?.set("Blocks", ("block", [.int($0), .int(h)]))
              }.with(enabled: !is_stored && !block.isEmpty),
              Node.number("Tiles down", h, 1...most_cells) { [weak self] in
                 self?.set("Blocks", ("block", [.int(w), .int($0)]))
              }.with(enabled: !is_stored && !block.isEmpty)),
         .label("Shapes, drawn in order with palette indices"),
         shapes.node(asset.get("shapes", missing: []), key: Key.SHAPES,
                     note: is_stored ? "A data file's tiles have no shapes." : nil,
                     refresh: { [weak self] in self?.refresh() })
         { [weak self] value in
            guard let self else
            {
               return
            }

            self.edit("Tile shapes") { try ScreenGraphics.set_shapes(self.project, $0, value) }
         },
         Node.button("Export PNG...") { [weak self] in self?.export_png() }
            .with(tip: "The sheet as a palette PNG in the preview's colors; import it again after painting"))
   }

   private func flip(_ label: String, _ bit: Int) -> Node
   {
      return .check(label, brush.flips & bit != 0)
      { [weak self] is_on in
         self.map { $0.brush.flips = is_on ? $0.brush.flips | bit : $0.brush.flips & ~bit }
         self?.refresh()
      }
   }

   private func tilemap_form(_ asset: JsonObject) -> Node
   {
      let is_stored = ScreenGraphics.is_stored(asset)
      let is_affine = asset["affine"].is_truthy
      let columns = ScreenGraphics.columns(asset)
      var count = asset.array("cells")?.count ?? 0

      if is_stored, case .tilemap(let map) = compiled
      {
         count = map.cells.count
      }

      let rows = max(1, (count + columns - 1) / max(1, columns))
      let words = (try? entry(asset)).map { "Paints \(ScreenEntry.text($0, is_affine: is_affine)), entry \($0)." } ?? ""

      func number(_ label: String, _ path: WritableKeyPath<Brush, Int>, _ range: ClosedRange<Int>,
                  tip: String? = nil) -> Node
      {
         return Node.number(label, brush[keyPath: path], range)
         { [weak self] in
            self?.brush[keyPath: path] = $0
            self?.refresh()
         }.with(tip: tip)
      }

      return .column(
         source(asset, "Cells in the manifest"),
         Node.button("Turn into cells") { [weak self] in
            guard let self else
            {
               return
            }

            self.edit("Tilemap to cells") { try ScreenGraphics.to_cells(self.project, $0) }
         }.with(tip: "Copies the file's entries into the manifest, so they can be painted; the file stays",
                enabled: is_stored),
         .row(.number("Columns", columns, 1...ScreenCompiler.MAX_COLUMNS) { [weak self] in
                 self?.set("Tilemap columns", ("columns", $0 == ScreenGraphics.ROW_CELLS ? .null : .int($0)))
              },
              Node.number("Rows", rows, 1...max(rows, ScreenGraphicsPanel.MAX_ROWS)) { [weak self] count in
                 guard let self else
                 {
                    return
                 }

                 self.edit("Tilemap rows") { try ScreenGraphics.set_rows(self.project, $0, count) }
              }.with(enabled: !is_stored)),
         Node.check("Turns and scales",
                    is_affine) { [weak self] in self?.set("Tilemap", ("affine", $0 ? true : .null)) }
            .with(tip: "For an affine layer: an entry is only a tile, of 256 colors"),
         .group("Paint", .column(
            .row(number("Tile", \.tile, 0...ScreenEntry.MAX_TILE), number("Bank", \.bank, 0...ScreenEntry.MAX_BANK),
                 flip("Flip H", Tile.FLIP_H), flip("Flip V", Tile.FLIP_V)),
            .row(number("Cells across", \.w, 1...ScreenGraphicsPanel.MAX_PAINTED),
                 number("Cells down", \.h, 1...ScreenGraphicsPanel.MAX_PAINTED),
                 number("Tile step", \.step, 0...ScreenEntry.MAX_TILE,
                        tip: "0: the same tile everywhere; 1: tiles that follow each other, row by row")),
            .label(words),
            .label("Click a cell of the preview to paint there, or a tile below it to pick it.", .muted))))
   }

   private func palette_form() -> Node
   {
      var colors: [Int] = []

      if case .palette(let found) = compiled
      {
         colors = found
      }

      let banks = max(1, (colors.count + ScreenGraphics.BANK_COLORS - 1) / ScreenGraphics.BANK_COLORS)
      let shown = colors.indices.contains(color) ? ScreenGraphics.hex(colors[color]) : ""
      let start = colors.indices.contains(color) ? ScreenPictures.shown(colors, color) : Color8(0, 0, 0)

      return .column(
         .number("Banks", banks, 1...ScreenGraphics.MOST_BANKS) { [weak self] count in
            guard let self else
            {
               return
            }

            self.edit("Palette banks") { try ScreenGraphics.set_banks(self.project, $0, count) }
         },
         swatches(colors),
         .label("Bank \(color / ScreenGraphics.BANK_COLORS), color \(color % ScreenGraphics.BANK_COLORS)"),
         .row(Node.text("Color", shown, placeholder: "#rrggbb") { [weak self] in self?.set_color($0) }
                 .with(tip: "#rrggbb, or a number as the GBA holds it"),
              Node.button("Pick...") { [weak self] in self?.ask_color(start) }
                 .with(tip: "5 bits of each channel are kept")),
         .label("The first color of a bank is transparent for tiles and sprites; that of the first background bank " +
                "is the backdrop.", .muted))
   }

   private func swatches(_ colors: [Int]) -> Node
   {
      let side = ScreenPictures.SWATCH
      let across = ScreenPictures.SWATCHES_ACROSS
      var picture = PixelPicture(ScreenPictures.swatches(colors), zoom: ScreenGraphicsPanel.SWATCH_ZOOM)
      picture.frames = [CellArea(color % across * side, color / across * side, side, side)]
      picture.on_event = { [weak self] event in
         if case .press(_, let x, let y) = event
         {
            self?.color = y / side * across + x / side
            self?.refresh()
         }
      }
      return Node(.picture(picture)).with(key: Key.COLORS)
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   /// A chooser of an asset the preview uses; the first one until another is picked.
   private func chooser(_ label: String, _ kind: String, _ none: String, _ chosen: String?,
                        _ set: @escaping (ScreenGraphicsPanel, String?) -> Void) -> Node
   {
      return .choice(label, [none] + project.keys(kind), chosen ?? none)
      { [weak self] name in
         self.map { set($0, name == none ? nil : name) }
         self?.refresh()
      }
   }

   private func choose_first()
   {
      let (palettes, tiles) = (project.keys(Kind.PALETTE), project.keys(Kind.TILES))
      look.palette = look.palette.flatMap { palettes.contains($0) ? $0 : nil } ?? (has_picked.palette
                                                                                   ? nil : palettes.first)
      look.tiles = look.tiles.flatMap { tiles.contains($0) ? $0 : nil } ?? (has_picked.tiles ? nil : tiles.first)
   }

   private func picture() -> [Node]
   {
      guard let key else
      {
         return []
      }

      do
      {
         var picture = PixelPicture(try ScreenPictures.picture(project, key, look), zoom: zoom)
         picture.is_checkered = kind != Kind.PALETTE
         picture.line_step = kind == Kind.PALETTE ? 0 : Tile.SIZE

         if kind == Kind.TILEMAP
         {
            picture.on_event = { [weak self] event in
               if case .press(_, let x, let y) = event
               {
                  self?.paint(x / Tile.SIZE, y / Tile.SIZE)
               }
            }
         }

         return [.scroll(Node(.picture(picture)).with(key: Key.PREVIEW)).with(fills: true)] + strip()
      }
      catch
      {
         return [.label(words(for: error), .error)]
      }
   }

   /// The tiles of a map in the order of their numbers.
   private func strip() -> [Node]
   {
      guard kind == Kind.TILEMAP, let tiles = look.tiles,
            let image = ScreenPictures.strip(project, tiles, palette: look.palette, bank: brush.bank) else
      {
         return []
      }

      let across = ScreenPictures.SHEET_COLUMNS
      let at = brush.tile - look.first_tile
      var picture = PixelPicture(image, zoom: ScreenGraphicsPanel.STRIP_ZOOM)
      picture.is_checkered = true
      picture.frames = at < 0 ? [] : [CellArea(at % across * Tile.SIZE, at / across * Tile.SIZE, Tile.SIZE, Tile.SIZE)]
      picture.on_event = { [weak self] event in
         if case .press(_, let x, let y) = event, let self
         {
            let tile = self.look.first_tile + y / Tile.SIZE * across + x / Tile.SIZE
            self.brush.tile = min(tile, ScreenEntry.MAX_TILE)
            self.refresh()
         }
      }
      return [Node.scroll(Node(.picture(picture)).with(key: Key.TILES)).with(height: ScreenGraphicsPanel.STRIP_HEIGHT)]
   }

   private func options() -> Node
   {
      let is_map = kind == Kind.TILEMAP

      return .column(
         .row(chooser("Palette", Kind.PALETTE, ScreenGraphicsPanel.GRAYS, look.palette) {
                 $0.look.palette = $1
                 $0.has_picked.palette = true
              },
              Node.number("Palette bank", look.bank, 0...ScreenEntry.MAX_BANK) { [weak self] in
                 self?.look.bank = $0
                 self?.refresh()
              }.with(enabled: kind == Kind.TILES)),
         .row(chooser("Tiles", Kind.TILES, ScreenGraphicsPanel.NO_TILES, look.tiles) {
                 $0.look.tiles = $1
                 $0.has_picked.tiles = true
              }.with(enabled: is_map),
              Node.number("First tile", look.first_tile, 0...ScreenEntry.MAX_TILE) { [weak self] in
                 self?.look.first_tile = $0
                 self?.refresh()
              }.with(tip: "The number the first of these tiles has, where a layer loads them", enabled: is_map),
              .number("Zoom", zoom, 1...ScreenGraphicsPanel.MAX_ZOOM) { [weak self] in
                 self?.zoom = $0
                 self?.refresh()
              }))
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private func list() -> Node
   {
      let rows = ScreenGraphics.all(project).map { asset -> ListEntry in
         let key = asset["key"].words
         let error = workspace.reports[key]?.error
         return ListEntry(key, key, style: error == nil ? .normal : .error, tip: error)
      }

      return Node.column(
         .label("Tiles, tilemaps and palettes"),
         Node(.list(EntryList(rows, selected: key) { [weak self] in self?.pick($0) })).with(key: Key.ASSETS,
                                                                                            fills: true),
         .row(Node.button("New tiles...") { [weak self] in self?.add(Kind.TILES) }
                 .with(tip: "An empty canvas to draw shapes on"),
              Node.button("New tilemap...") { [weak self] in self?.add(Kind.TILEMAP) }
                 .with(tip: "32 x 32 cells of the first tile")),
         .row(Node.button("New palette...") { [weak self] in self?.add(Kind.PALETTE) }.with(tip: "A bank of grays"),
              Node.button("Import PNG...") { [weak self] in self?.import_png() }
                 .with(tip: "Makes tiles, a tilemap and a palette of a palette PNG")),
         .row(.button("Rename...") { [weak self] in self?.rename() }.with(enabled: key != nil),
              .button("Delete") { [weak self] in self?.delete() }.with(enabled: key != nil)))
         .with(width: ScreenGraphicsPanel.LIST_WIDTH)
   }

   override func view() -> Node
   {
      key = AssetPanel.kept(key, in: ScreenGraphics.all(project).map { $0["key"].words })
      choose_first()

      guard let asset else
      {
         let hint = "A full-screen scene loads tiles, tilemaps and palettes. Import a palette PNG to begin."
         return .split(is_horizontal: true, list(), Node.label(hint, .muted).with(fills: true)).with(fills: true)
      }

      let form = kind == Kind.TILES ? tiles_form(asset) :
                 .scroll(kind == Kind.TILEMAP ? tilemap_form(asset) : palette_form())
      let error = project.compile(asset).error

      return .split(is_horizontal: true, list(),
                    Node.column(form.with(fills: true), error.map { .label($0, .error) } ??
                                                        .label(ScreenGraphics.describe(project, asset), .muted))
                       .with(width: ScreenGraphicsPanel.FORM_WIDTH),
                    Node.column([options()] + picture()).with(fills: true)).with(fills: true)
   }
}
