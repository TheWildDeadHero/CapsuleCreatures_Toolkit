/// The tileset editor: sheets on the left and in the middle, metatiles on the right. Metatiles are graphics only; what
/// a cell does is painted on the map's attribute layer.
public final class TilesetPanel: WorldPanel
{
   /// The keys of the panel's controls.
   public enum Key
   {
      public static let TILESETS = "tilesets"
      public static let SHEETS = "sheets"
      public static let SHEET = "sheet"
      public static let METATILES = "metatiles"
      public static let MAKER = "maker"
      static let PLACE = "place"
      static let ANIMATIONS = "animations"
   }

   private static let LISTS_WIDTH = 220.0
   private static let METATILES_WIDTH = 340.0
   private static let FORMATS_HEIGHT = 340.0
   private static let SHEET_ZOOM = 3
   private static let MAKER_ZOOM = 8
   private static let PREVIEW_ZOOM = 2
   private static let SWATCH_ZOOM = 22
   private static let NEW_NAME = "metatile"
   private static let IMAGE_ENDINGS = ["png"]
   private static let DEFAULT_KEY = Color8(.max, 0, .max)

   /// A stroke on the metatile maker: the slots it went over.
   private struct Stroke
   {
      let stamps: Bool
      var slots: [Int]
   }

   private(set) var tileset_name: String?
   private(set) var metatile_name: String?

   /// The palette bank a fixed tileset's sheet is shown in; tiles picked from it take it too.
   private(set) var bank = 0

   private var sheet_name: String?
   private var picked: SheetPick?
   private var anchor: (x: Int, y: Int)?
   private var flips = 0
   private var picks_color = false
   private var stroke: Stroke?
   private var hovered: Int?
   private var formats = Key.PLACE
   private lazy var place = FixedPlacePanel(self)
   private lazy var animations = TileAnimationPanel(self)

   /// The tileset compiled, and what that was made from.
   private(set) var pictures: TilesetPictures?
   private(set) var error: String?
   private var gallery: [PixelImage] = []
   private var sheet_image: PixelImage?
   private var made_from = ""

   override init(_ world: World)
   {
      super.init(world)
      tileset_name = world.tileset_names.first

      for panel in inner_panels
      {
         panel.on_status = { [weak self] in self?.say($0) }
      }
   }

   public override var inner_panels: [Panel] { [place, animations] }

   /// The tileset's document, or nil.
   var document: Document? { tileset_name.flatMap { try? world.tileset($0) } }

   var data: JsonObject? { document?.data }

   private var is_fixed: Bool { data.map(FixedTilesetEdits.place) != nil && data?.has("place") == true }

   private var sheet_names: [String] { data?.objects("sheets").compactMap { $0.text("name") } ?? [] }

   var metatile: JsonObject?
   {
      guard let data, let metatile_name else
      {
         return nil
      }

      return try? TilesetEdits.metatile(data, metatile_name)
   }

   override var undo_target: Document? { document }

   override func leave() { animations.stop() }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// Compiles the tileset again if it has changed, and drops choices that are gone.
   private func update()
   {
      if tileset_name.map(world.tileset_names.contains) != true
      {
         tileset_name = world.tileset_names.first
      }

      guard let name = tileset_name, let data else
      {
         (pictures, error, gallery, sheet_image, sheet_name, metatile_name, made_from) = (nil, nil, [], nil, nil, nil, "")
         return
      }

      let names = data.objects("metatiles").compactMap { $0.text("name") }
      sheet_name = sheet_name.flatMap { sheet_names.contains($0) ? $0 : nil } ?? sheet_names.first
      metatile_name = metatile_name.flatMap { names.contains($0) ? $0 : nil } ?? names.first

      if let place = FixedTilesetEdits.place(data)
      {
         let first = place.integer("palette") ?? 0
         bank = min(max(bank, first), first + max(0, (place.integer("palettes") ?? 1) - 1))
      }

      let key = "\(world.tileset_key(name))|\(world.file.revision)|\(bank)|\(sheet_name ?? "")"

      if key != made_from
      {
         made_from = key
         compile(name)
      }
   }

   private func compile(_ name: String)
   {
      let compiled = world.compiled_tileset(name)
      error = compiled.error
      pictures = nil

      if let tileset = compiled.value
      {
         var preview: CompiledMap?

         if !tileset.metatiles.keys.isEmpty
         {
            let made = world.compiled_preview(name, context: world.companions(of: name))
            preview = made.value
            error = made.error
         }

         pictures = TilesetPictures(tileset: tileset, preview: preview, bank: bank)
      }

      gallery = pictures?.metatiles() ?? []
      sheet_image = sheet_name.flatMap { pictures?.sheet($0) }
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Runs a change of the tileset as one undo step.
   @discardableResult
   func change(_ label: String, _ work: (Document) throws -> Void) -> Bool
   {
      guard let tileset_name else
      {
         say("\(label): make or choose a tileset first")
         return false
      }

      return edit(label)
      {
         let followed = try world.edit_tileset(label, tileset_name, work)

         if !followed.isEmpty
         {
            say("Renumbered \(followed.count) map(s) that use every metatile")
         }
      }
   }

   private func choose_tileset(_ name: String)
   {
      (tileset_name, sheet_name, metatile_name, picked) = (name, nil, nil, nil)
      animations.stop()
      refresh()
   }

   private func new_tileset()
   {
      if let name = host.ask_text("New tileset", "Name:", start: "")
      {
         edit("New tileset")
         {
            try world.add_tileset(name)
            choose_tileset(name)
         }
      }
   }

   private static func stem(_ path: String) -> String
   {
      let name = Files.name(of: path)
      return name.lastIndex(of: ".").map { String(name[..<$0]) } ?? name
   }

   private func import_sheet()
   {
      if let path = host.open_file(FileQuestion("Import a sheet of 8 x 8 tiles", TilesetPanel.IMAGE_ENDINGS))
      {
         change("Import sheet") {
            sheet_name = try TilesetEdits.add_image_sheet($0, TilesetPanel.stem(path), PngFile.read(path))
            picked = nil
         }
      }
   }

   func import_indexed_sheet()
   {
      if let path = host.open_file(FileQuestion("Import an indexed sheet", TilesetPanel.IMAGE_ENDINGS))
      {
         change("Import indexed sheet") {
            sheet_name = try TilesetEdits.add_indexed_sheet($0, TilesetPanel.stem(path), from: path)
            picked = nil
         }
      }
   }

   private func add_from_blocks()
   {
      guard let sheet = sheet_name.flatMap({ pictures?.tileset.sheets[$0] }) else
      {
         say("Metatiles from sheet blocks: choose a sheet that compiles first")
         return
      }

      guard !is_fixed else
      {
         say("A fixed tileset's metatiles are raw entries: make them in the maker")
         return
      }

      change("Metatiles from sheet") {
         let added = try TilesetEdits.add_metatiles($0.data, from: sheet)
         say("\(added.count) metatiles added")
      }
   }

   private func set_transparent(_ color: String?)
   {
      if let sheet_name
      {
         change("Transparent color") {
            try TilesetEdits.set_transparent($0.data, sheet_name, color)
            say("Transparent color of \(sheet_name): \(color ?? "none")")
         }
      }
   }

   private func choose_transparent(_ now: String?)
   {
      let start = Color8(manifest: .optional(now)) ?? TilesetPanel.DEFAULT_KEY

      if let color = host.ask_color("Transparent color", start: start)
      {
         set_transparent(color.manifest_text)
      }
   }

   private func new_metatile() { change("New metatile") { metatile_name = try add_metatile($0.data) } }

   private func add_metatile(_ data: JsonObject) throws -> String
   {
      return try is_fixed ? FixedTilesetEdits.add_metatile(data, TilesetPanel.NEW_NAME)
                          : TilesetEdits.add_metatile(data, TilesetPanel.NEW_NAME)
   }

   private func rename_metatile()
   {
      guard let tileset_name, let old = metatile_name,
            let new = host.ask_text("Rename metatile", "Name:", start: old), new != old else
      {
         return
      }

      edit("Rename metatile")
      {
         let changed = try world.rename_metatile(tileset_name, old, to: new)
         metatile_name = new
         say("Renamed; maps updated: \(changed.isEmpty ? "none" : changed.joined(separator: ", "))")
      }
   }

   private func delete_metatile()
   {
      if let name = metatile_name
      {
         change("Delete metatile") {
            try TilesetEdits.remove_metatile($0.data, name)
            metatile_name = nil
         }
      }
   }

   // -- the sheet ----------------------------------------------------------------------------------------------------

   private func use_sheet(_ event: PixelPicture.Event)
   {
      guard let sheet_name, let image = sheet_image else
      {
         return
      }

      switch event
      {
         case .press(.left, let x, let y) where picks_color:
            pick_color(x, y)

         case .press(.left, let x, let y):
            anchor = (x / Tile.SIZE, y / Tile.SIZE)
            pick(sheet_name, image, to: (x, y))

         case .drag(let x, let y):
            pick(sheet_name, image, to: (x, y))

         case .release:
            anchor = nil

         default:
            break
      }
   }

   /// Picks the tiles from where the drag began, at most two each way.
   private func pick(_ sheet: String, _ image: PixelImage, to pixel: (x: Int, y: Int))
   {
      guard let anchor else
      {
         return
      }

      let (columns, rows) = (image.w / Tile.SIZE, image.h / Tile.SIZE)
      let x = min(max(pixel.x / Tile.SIZE, 0), columns - 1)
      let y = min(max(pixel.y / Tile.SIZE, 0), rows - 1)
      let (left, top) = (x < anchor.x ? anchor.x - 1 : anchor.x, y < anchor.y ? anchor.y - 1 : anchor.y)
      let next = SheetPick(sheet: sheet, index: top * columns + left, w: min(abs(x - anchor.x) + 1, TilesetEdits.SIDE),
                           h: min(abs(y - anchor.y) + 1, TilesetEdits.SIDE))

      if next != picked
      {
         picked = next
         refresh()
      }
   }

   private func pick_color(_ x: Int, _ y: Int)
   {
      picks_color = false

      if let document, let sheet_name, let color = TilesetEdits.source_color(document, sheet_name, x: x, y: y)
      {
         set_transparent(color)
      }
      else
      {
         say("Could not read that pixel of the source image")
         refresh()
      }
   }

   /// What a drag of the picked tiles carries: the tileset and the pick.
   private func carried() -> (text: String, image: PixelImage)?
   {
      guard let picked, let tileset_name, let pictures, let rows = rows(of: picked, flips: 0) else
      {
         return nil
      }

      anchor = nil
      let text = JsonObject([("tileset", .string(tileset_name)), ("sheet", .string(picked.sheet)),
                             ("index", .int(picked.index)), ("w", .int(picked.w)), ("h", .int(picked.h))])
      return (PlainJson.format(.object(text)), pictures.block(rows))
   }

   private func dropped(_ text: String) -> SheetPick?
   {
      guard let carried = try? JsonText.parse(text).object, carried.text("tileset") == tileset_name,
            let sheet = carried.text("sheet"), let index = carried.integer("index"), let w = carried.integer("w"),
            let h = carried.integer("h"), pictures?.tileset.sheets[sheet] != nil else
      {
         return nil
      }

      return SheetPick(sheet: sheet, index: index, w: w, h: h)
   }

   private func rows(of pick: SheetPick, flips: Int) -> [[TileRef?]]?
   {
      return pictures?.tileset.sheets[pick.sheet].map { TilesetEdits.block(pick, columns: $0.w, flips: flips) }
   }

   // -- the metatile maker -------------------------------------------------------------------------------------------

   private static func slot(_ x: Int, _ y: Int) -> Int?
   {
      let side = MetatileAtlas.METATILE
      return 0..<side ~= x && 0..<side ~= y ? y / Tile.SIZE * TilesetEdits.SIDE + x / Tile.SIZE : nil
   }

   private func use_maker(_ event: PixelPicture.Event)
   {
      switch event
      {
         case .press(let button, let x, let y):
            guard button == .right || picked != nil else
            {
               say("Pick a tile on the sheet first (or drag tiles here from it)")
               return
            }

            stroke = TilesetPanel.slot(x, y).map { Stroke(stamps: button == .left, slots: [$0]) }
            refresh()

         case .drag(let x, let y):
            if let slot = TilesetPanel.slot(x, y), stroke?.slots.contains(slot) == false
            {
               stroke?.slots.append(slot)
               refresh()
            }

         case .release:
            if let done = stroke
            {
               stroke = nil
               finish(done)
            }

         case .hover(let x, let y):
            hover(TilesetPanel.slot(x, y))

         case .leave:
            hover(nil)

         case .key(let key):
            if let hovered, let flip = ["h": Tile.FLIP_H, "v": Tile.FLIP_V][key]
            {
               self.flip(slot: hovered, flip)
            }
      }
   }

   private func hover(_ slot: Int?)
   {
      if slot != hovered
      {
         hovered = slot
         refresh()
      }
   }

   private func finish(_ stroke: Stroke)
   {
      if stroke.stamps, let picked, let rows = rows(of: picked, flips: flips)
      {
         put("Set tile", stroke.slots.map { ($0, rows) })
      }
      else if !stroke.stamps, metatile_name != nil
      {
         put("Clear tile", stroke.slots.map { ($0, [[nil]]) })
      }
      else
      {
         refresh()
      }
   }

   /// Puts tiles into the chosen metatile, or into a new one when none is chosen.
   @discardableResult
   private func put(_ label: String, _ blocks: [(slot: Int, rows: [[TileRef?]])]) -> Bool
   {
      let chosen = metatile_name
      let is_done = change(chosen == nil ? "New metatile" : label) { document in
         let name = try chosen ?? add_metatile(document.data)

         for block in blocks
         {
            if let place = FixedTilesetEdits.place(document.data)
            {
               try put_entries(document.data, name, block.slot, block.rows, place)
            }
            else
            {
               try TilesetEdits.place(document.data, name, slot: block.slot, block.rows)
            }
         }

         metatile_name = name
      }

      if !is_done
      {
         metatile_name = chosen
         refresh()
      }

      return is_done
   }

   private func put_entries(_ data: JsonObject, _ name: String, _ slot: Int, _ rows: [[TileRef?]], _ place: JsonObject)
      throws
   {
      for (at, ref) in TilesetEdits.landing(rows, on: slot)
      {
         guard let ref else
         {
            try FixedTilesetEdits.set_entry(data, name, slot: at, nil)
            continue
         }

         guard ref.sheet == place.text("sheet") else
         {
            throw DocumentError("raw entries name VRAM tiles: pick tiles of the placement's sheet " +
                                "(\(place.text("sheet") ?? "none")), not \(ref.sheet)")
         }

         let entry = FixedTilesetEdits.Entry(tile: (place.integer("tile") ?? 0) + ref.index, flips: ref.flips, bank: bank)
         try FixedTilesetEdits.set_entry(data, name, slot: at, entry)
      }
   }

   private func drop(_ text: String, x: Int, y: Int) -> Bool
   {
      guard let slot = TilesetPanel.slot(x, y), let pick = dropped(text), let rows = rows(of: pick, flips: flips) else
      {
         return false
      }

      return put("Drop tiles", [(slot, rows)])
   }

   /// Tiles dropped on the list make a new metatile.
   private func drop_on_list(_ text: String) -> Bool
   {
      let kept = metatile_name
      metatile_name = nil

      if drop(text, x: 0, y: 0)
      {
         return true
      }

      metatile_name = kept
      return false
   }

   private func flip(slot: Int, _ flip: Int)
   {
      guard let name = metatile_name, let metatile else
      {
         return
      }

      change("Flip tile") {
         if let entries = metatile.array("entries")
         {
            var entry = FixedTilesetEdits.Entry(entries[slot].integer ?? 0)
            entry.flips ^= flip
            try FixedTilesetEdits.set_entry($0.data, name, slot: slot, entry)
         }
         else
         {
            try TilesetEdits.toggle_flip($0.data, name, slot: slot, flip)
         }
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   public override func view() -> Node
   {
      update()
      return .split(is_horizontal: true, lists.with(width: TilesetPanel.LISTS_WIDTH),
                    .split(is_horizontal: false, sheet_view.with(fills: true),
                           formats_view.with(height: TilesetPanel.FORMATS_HEIGHT)).with(fills: true),
                    metatiles_view.with(width: TilesetPanel.METATILES_WIDTH))
   }

   private var lists: Node
   {
      let tilesets = EntryList(world.tileset_names.map { ListEntry($0, $0) }, selected: tileset_name)
      { [weak self] in
         self?.choose_tileset($0)
      }
      let sheets = EntryList(sheet_names.map { ListEntry($0, $0) }, selected: sheet_name)
      { [weak self] in
         self?.sheet_name = $0
         self?.picked = nil
         self?.refresh()
      }
      let has_tileset = document != nil

      return .column(
         .label("Tilesets", .heading), Node(.list(tilesets)).with(key: Key.TILESETS, fills: true),
         .button("New tileset...") { [weak self] in self?.new_tileset() },
         .label("Sheets", .heading), Node(.list(sheets)).with(key: Key.SHEETS, fills: true),
         .button("Import sheet image...") { [weak self] in self?.import_sheet() }
            .with(tip: "A PNG of 8x8 tiles; its colors become the palette (up to 15)", enabled: has_tileset),
         .button("Metatiles from sheet blocks") { [weak self] in self?.add_from_blocks() }
            .with(tip: "One metatile per non-empty 16x16 block of the shown sheet", enabled: sheet_name != nil))
   }

   private var sheet_view: Node
   {
      let shown = sheet_name.flatMap { name in data.flatMap { try? TilesetEdits.sheet($0, name) } }
      let takes_color = shown?.has("image") == true && !is_fixed
      let color = shown?.text("transparent")
      let color_text = shown == nil ? "" : color ?? (takes_color ? "none" : "palette entry 0")
      var picture = PixelPicture(sheet_image ?? PixelImage(w: Tile.SIZE, h: Tile.SIZE), zoom: TilesetPanel.SHEET_ZOOM)
      picture.line_step = Tile.SIZE
      picture.strong_line_step = MetatileAtlas.METATILE
      picture.picks_pixel = picks_color
      picture.on_event = { [weak self] in self?.use_sheet($0) }
      picture.carry = { [weak self] in self?.carried() }

      if let picked, let columns = sheet_image.map({ $0.w / Tile.SIZE })
      {
         picture.frames = [CellArea(picked.index % columns * Tile.SIZE, picked.index / columns * Tile.SIZE,
                                    picked.w * Tile.SIZE, picked.h * Tile.SIZE)]
      }

      return .column(
         Node(.scroll(Node(.picture(picture)).with(
            key: Key.SHEET, tip: "Click a tile, or drag across up to 2x2 tiles, then drag them out onto the metatile"))
         ).with(fills: true),
         .row(.label("Transparent color:"), color.flatMap { Color8(manifest: .string($0)) }.map(TilesetPanel.swatch),
              .label(color_text),
              .check("Pick from sheet", picks_color) { [weak self] in self?.set_picking($0) }
                 .with(tip: "Click a pixel of the sheet: every pixel of that color becomes transparent",
                       enabled: takes_color),
              .button("Choose...") { [weak self] in self?.choose_transparent(color) }.with(enabled: takes_color),
              .button("None") { [weak self] in self?.set_transparent(nil) }
                 .with(tip: "No transparent color", enabled: takes_color)),
         is_fixed ? bank_row : nil,
         .row(.label(picked_text).with(fills: true),
              flip_check("Flip H", Tile.FLIP_H, "left to right"), flip_check("Flip V", Tile.FLIP_V, "top to bottom")))
   }

   static func swatch(_ color: Color8) -> Node
   {
      var image = PixelImage(w: 1, h: 1)
      image.set(0, color)
      return Node(.picture(PixelPicture(image, zoom: SWATCH_ZOOM)))
   }

   private func set_picking(_ on: Bool)
   {
      picks_color = on

      if on
      {
         say("Click the color on the sheet that should become transparent")
      }

      refresh()
   }

   private var picked_text: String
   {
      guard let picked else
      {
         return "Pick tiles (click, or drag across up to 2x2), then drag them onto the metatile."
      }

      let size = picked.w * picked.h > 1 ? " (\(picked.w)x\(picked.h) tiles)" : ""
      return "Picked \(picked.sheet):\(picked.index)\(size): drag it onto the metatile, or click a tile there"
   }

   private func flip_check(_ label: String, _ flip: Int, _ direction: String) -> Node
   {
      return .check(label, flips & flip != 0)
      { [weak self] on in
         self?.flips = (self?.flips ?? 0) & ~flip | (on ? flip : 0)
         self?.refresh()
      }
      .with(tip: "Place the picked tiles mirrored \(direction) (a 2x2 block mirrors as a whole)")
   }

   private var bank_row: Node
   {
      let companions = tileset_name.map(world.companions) ?? []
      return .row(.number("Bank", bank, 0...MapFormat.MAX_PALETTES - 1)
                  { [weak self] in
                     self?.bank = $0
                     self?.refresh()
                  }
                  .with(tip: "The palette bank the sheet is shown in, and the bank of the entries picked tiles make"),
                  .label("Pictures drawn with: \(companions.joined(separator: ", "))", .muted))
   }

   private var formats_view: Node
   {
      let shown = formats == Key.PLACE ? place : animations as Panel
      return Node(.tabs(Tabs([Tabs.Tab(Key.PLACE, "Fixed placement"), Tabs.Tab(Key.ANIMATIONS, "Animations")],
                             selected: formats, content: Node(.scroll(Node(.embedded(shown)))).with(key: formats))
      { [weak self] in
         self?.animations.stop()
         self?.formats = $0
         self?.refresh()
      }))
   }

   private var metatiles_view: Node
   {
      let names = data?.objects("metatiles").compactMap { $0.text("name") } ?? []
      let items = names.enumerated().map { Gallery.Item(id: $1, image: gallery.indices.contains($0) ? gallery[$0] : nil) }
      let list = Gallery(items: items, selected: metatile_name,
                         select: { [weak self] in
                            self?.metatile_name = $0
                            self?.refresh()
                         },
                         drop: { [weak self] in self?.drop_on_list($0) == true })
      let has_one = metatile_name != nil

      return .column(
         .label("Metatiles", .heading), Node(.gallery(list)).with(key: Key.METATILES, fills: true),
         .label(metatile_name.map { "Metatile: \($0)" } ?? "No metatile chosen: drop tiles on the maker below, or New"),
         .row(.button("New") { [weak self] in self?.new_metatile() }.with(enabled: document != nil),
              .button("Rename...") { [weak self] in self?.rename_metatile() }.with(enabled: has_one),
              .button("Delete") { [weak self] in self?.delete_metatile() }.with(enabled: has_one)),
         .row(maker, preview),
         .label("Drag tiles from the sheet onto the metatile (or onto the list above for a new one). Click stamps " +
                "the picked tiles, right click clears, H / V mirror the tile under the mouse.", .muted),
         .label("Metatiles are graphics only. Behavior, collision, elevation, encounters and environment tags are " +
                "painted on the map's attribute layer (Map tab).", .muted),
         error.map { .label("Not compiling: \($0)", .error) })
   }

   private var shown_metatile: PixelImage?
   {
      guard let metatile, let pictures else
      {
         return nil
      }

      return pictures.metatile(metatile)
   }

   private var preview: Node?
   {
      return shown_metatile.map { Node(.picture(PixelPicture($0, zoom: TilesetPanel.PREVIEW_ZOOM))) }
   }

   private var maker: Node
   {
      let side = MetatileAtlas.METATILE
      var picture = PixelPicture(shown_metatile ?? PixelImage(w: side, h: side), zoom: TilesetPanel.MAKER_ZOOM)
      picture.line_step = Tile.SIZE
      picture.is_checkered = true
      picture.hint = metatile == nil ? "Drop tiles for a new metatile" : ""
      picture.on_event = { [weak self] in self?.use_maker($0) }
      picture.drop = { [weak self] in self?.drop($0, x: $1, y: $2) == true }

      let marked = stroke?.slots ?? hovered.map { slot in
         let size = Array(repeating: Array(repeating: 0, count: picked?.w ?? 1), count: picked?.h ?? 1)
         return TilesetEdits.landing(size, on: slot).map(\.slot)
      } ?? []
      picture.frames = marked.map {
         CellArea($0 % TilesetEdits.SIDE * Tile.SIZE, $0 / TilesetEdits.SIDE * Tile.SIZE, Tile.SIZE, Tile.SIZE)
      }
      picture.shaded = stroke?.stamps == false ? picture.frames : []
      return Node(.picture(picture)).with(
         key: Key.MAKER, tip: "Drag tiles here from the sheet, or click to stamp the picked tiles. Right click " +
            "clears a tile; H / V mirror the tile under the mouse.")
   }
}
