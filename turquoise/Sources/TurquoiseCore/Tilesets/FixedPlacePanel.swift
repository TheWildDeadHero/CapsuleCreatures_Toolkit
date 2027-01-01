/// Where a fixed tileset loads, its palette banks, and the raw entries of the chosen metatile.
final class FixedPlacePanel: Panel
{
   static let BANKS = "banks"
   private static let SWATCH_ZOOM = 18
   private static let SLOTS = ["top-left", "top-right", "bottom-left", "bottom-right"]

   private unowned let owner: TilesetPanel

   init(_ owner: TilesetPanel)
   {
      self.owner = owner
      super.init()
   }

   /// The key of a control of a raw entry.
   static func key(_ slot: Int, _ part: String) -> String { "entry \(slot) \(part)" }

   override func view() -> Node
   {
      guard let data = owner.data else
      {
         return .label("Make or choose a tileset first.", .muted)
      }

      guard let place = FixedTilesetEdits.place(data) else
      {
         return .column(
            .label("A fixed tileset's sheet, palette banks and map entries are used as they are, at a place of its " +
                   "own in video memory. Imported maps need it; others are packed for each map.", .muted),
            .row(.button("Make fixed placement") { [weak self] in self?.make_fixed() }
                    .with(tip: "Turn this (empty) tileset into a fixed-placement one: indexed sheets used as they " +
                               "are, raw tilemap entries, its own palette banks"),
                 import_button.with(enabled: data.objects("sheets").isEmpty)))
      }

      return .column(.row(place_form(data, place).with(fills: true), banks(data, place)),
                     .row(import_button,
                          .button("Remove last bank") { [weak self] in
                             self?.owner.change("Remove bank") { try FixedTilesetEdits.remove_last_bank($0.data) }
                          }),
                     entries)
   }

   private var import_button: Node
   {
      return .button("Import indexed sheet...") { [weak self] in self?.owner.import_indexed_sheet() }
         .with(tip: "A palette PNG whose pixels are palette indices 0-15 (copied next to the tileset)")
   }

   private func make_fixed()
   {
      owner.change("Make fixed") {
         try FixedTilesetEdits.set_place($0.data, [("sheet", .optional($0.data.objects("sheets").first?.text("name")))])
      }
   }

   private func place_form(_ data: JsonObject, _ place: JsonObject) -> Node
   {
      let (tiles, banks) = (MapFormat.MAX_TILES, MapFormat.MAX_PALETTES)
      let sheets = data.objects("sheets").compactMap { $0.text("name") }

      func number(_ label: String, _ key: String, _ range: ClosedRange<Int>, _ tip: String) -> Node
      {
         return .number(label, place.integer(key) ?? range.lowerBound, range) { [weak self] in self?.set(key, .int($0)) }
            .with(tip: tip)
      }

      return .column(
         .choice("Sheet", sheets, place.text("sheet")) { [weak self] in self?.set("sheet", .string($0)) }
            .with(tip: "The indexed sheet loaded at the first tile (the tileset's VRAM tiles)"),
         number("First tile", "tile", 0...tiles - 1, "First VRAM tile the tileset's sheet is loaded at"),
         number("Tiles owned", "tiles", 1...tiles, "VRAM tiles the tileset owns (no other tileset of a map may place " +
                                                   "them)"),
         number("First bank", "palette", 0...banks - 1, "First palette bank the tileset's banks load to"),
         number("Banks owned", "palettes", 0...banks, "Palette banks the tileset owns"))
   }

   private func set(_ key: String, _ value: Json)
   {
      owner.change("Placement") { try FixedTilesetEdits.set_place($0.data, [(key, value)]) }
   }

   private func banks(_ data: JsonObject, _ place: JsonObject) -> Node
   {
      let listed = FixedTilesetEdits.banks(data)
      let count = TilesetCompiler.BANK_COLORS
      let rows = max(listed.count, place.integer("palettes") ?? 0)

      guard rows > 0 else
      {
         return .label("No banks owned", .muted)
      }

      var image = PixelImage(w: count, h: rows)

      for (row, colors) in listed.enumerated()
      {
         for (entry, color) in colors.prefix(count).enumerated()
         {
            image.set(row * count + entry, Color8(manifest: .string(color)) ?? Color8(0, 0, 0))
         }
      }

      var picture = PixelPicture(image, zoom: FixedPlacePanel.SWATCH_ZOOM)
      picture.line_step = 1
      picture.is_checkered = true
      picture.on_event = { [weak self] in
         if case .press(.left, let x, let y) = $0
         {
            self?.change_color(bank: y, entry: x, listed)
         }
      }

      let first = place.integer("palette") ?? 0
      return .column(.label("Palette banks \(first)-\(first + rows - 1)"),
                     Node(.picture(picture)).with(
                        key: FixedPlacePanel.BANKS, tip: "One row per bank, 16 colors each, entry 0 included: click " +
                           "a color to change it. A bank without colors yet is empty; clicking adds it."))
   }

   private func change_color(bank: Int, entry: Int, _ listed: [[String]])
   {
      let now = listed.indices.contains(bank) && listed[bank].indices.contains(entry) ? listed[bank][entry]
                                                                                      : FixedTilesetEdits.BLACK
      let start = Color8(manifest: .string(now)) ?? Color8(0, 0, 0)

      if let color = host.ask_color("Bank \(bank) entry \(entry)", start: start)
      {
         owner.change("Bank color") {
            try FixedTilesetEdits.set_color($0.data, bank: bank, entry: entry, color.manifest_text)
         }
      }
   }

   private var entries: Node
   {
      guard let name = owner.metatile_name, let numbers = owner.metatile?.array("entries")?.integers else
      {
         return .label("Choose a metatile with raw entries to change them here.", .muted)
      }

      let rows = zip(FixedPlacePanel.SLOTS, numbers).enumerated().map { slot, item in
         entry_row(name, slot, item.0, FixedTilesetEdits.Entry(item.1))
      }
      return .group("Raw entries of \(name)", .column(rows))
         .with(tip: "The metatile's tilemap entries: VRAM tile, mirrors and palette bank (any tile of any fixed " +
                    "tileset the map loads)")
   }

   private func entry_row(_ name: String, _ slot: Int, _ label: String, _ entry: FixedTilesetEdits.Entry) -> Node
   {
      func set(_ change: (inout FixedTilesetEdits.Entry) -> Void)
      {
         var next = entry
         change(&next)
         owner.change("Set entry") { try FixedTilesetEdits.set_entry($0.data, name, slot: slot, next) }
      }

      func flip(_ label: String, _ bit: Int) -> Node
      {
         return .check(label, entry.flips & bit != 0) { _ in set { $0.flips ^= bit } }
            .with(key: FixedPlacePanel.key(slot, label))
      }

      return .row(.label(label).with(fills: true),
                  .number("Tile", entry.tile, 0...CompiledMap.ENTRY_TILE_MASK) { tile in set { $0.tile = tile } }
                     .with(key: FixedPlacePanel.key(slot, "Tile")),
                  flip("H", Tile.FLIP_H), flip("V", Tile.FLIP_V),
                  .number("Bank", entry.bank, 0...FixedTilesetEdits.MAX_BANK) { bank in set { $0.bank = bank } }
                     .with(key: FixedPlacePanel.key(slot, "Bank")))
   }
}
