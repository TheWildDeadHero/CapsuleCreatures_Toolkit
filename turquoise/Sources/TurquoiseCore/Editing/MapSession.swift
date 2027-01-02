/// The map tools, in toolbar order. The raw value is the name scripts use.
public enum MapTool: String, CaseIterable
{
   /// Paints cells along a drag.
   case paint

   /// Paints a rectangle.
   case rectangle

   /// Fills the area that shows the same thing.
   case fill

   /// Clears the current layer; the cells stay painted.
   case clear

   /// Unpaints cells on every layer.
   case erase

   /// Takes what a cell shows.
   case pick

   /// Whether the tool puts a stamp down.
   var uses_stamp: Bool { self == .paint || self == .rectangle || self == .fill }
}

/// The state and actions of the map editor without a window: the map and layer being edited, what is painted, and
/// every tool. The page shows it and passes input on; the command line and the tests drive the same code.
public final class MapSession
{
   /// Letters of a behavior shown on a cell.
   private static let SHORT_NAME_LENGTH = 4

   private static let HEX_RADIX = 16

   /// Called when the map, the layers or anything shown changed: read everything again.
   public var on_change: () -> Void = {}

   /// Called when only what is painted next changed.
   public var on_pick: () -> Void = {}

   /// Called with a line for the status bar.
   public var on_status: (String) -> Void = { _ in }

   /// The world.
   public let world: World

   /// The map being edited, or nil.
   public private(set) var map_name: String?

   /// The tool in use.
   public private(set) var tool = MapTool.paint

   /// Tools and marks for what lies on the map besides its tiles, such as events.
   public var extras: [MapExtra] = []

   /// The tool of `extras` in use instead of `tool`, or nil.
   public private(set) var extra: MapExtra?

   /// The one of `extras` whose marks are drawn over the cells instead of the attribute, or nil.
   public private(set) var marked: MapExtra?

   /// What Paint puts down, or nil when nothing is chosen.
   public private(set) var stamp: Stamp?

   /// The attribute painted and shown.
   public private(set) var field = AttributeField.collision

   /// The value painted for a numeric attribute (Encounter: 1 or 0).
   public private(set) var field_value = 1

   /// The behavior painted, or nil when the world has none.
   public private(set) var field_behavior: String?

   /// Whether the attribute is drawn over the cells.
   public private(set) var attributes_shown = true

   /// Whether the layers in front of the current one are drawn see-through.
   public private(set) var front_faded = false

   /// The map's resolved metatile dictionary.
   public private(set) var names: [String] = []

   /// The tilesets the palette shows, with their metatiles.
   public private(set) var palette: [PaletteSection] = []

   /// The metatiles' pictures.
   public private(set) var atlas = MetatileAtlas([])

   /// Grows whenever `atlas` was drawn again, so a view knows when to upload it.
   public private(set) var atlas_revision = 0

   /// Why the map does not compile, or nil.
   public private(set) var error: String?

   /// The map compiled, or nil when it does not compile.
   public private(set) var compiled: CompiledMap?

   private var hidden_bgs: Set<Int> = []

   /// The current tile layer's background, or nil for the attribute layer.
   private var current_bg: Int?

   /// False until a map with tile layers was shown: it starts on its back one, not the attributes.
   private var layer_chosen = false

   /// What `atlas` was drawn for.
   private var atlas_key: String?

   /// Whether the last edit changed the world file, which Undo then takes back first.
   private var world_edited_last = false

   /// Starts editing a world, on its first map.
   public init(world: World)
   {
      self.world = world
      select_map(first_map)
   }

   /// The map's document, or nil without a map.
   public var document: Document? { map_name.flatMap { try? world.map($0) } }

   /// The map's manifest, or nil without a map.
   public var map: JsonObject? { document?.data }

   /// The map's tile layers.
   public var layers: [JsonObject] { map.map(MapLayers.of) ?? [] }

   /// The current tile layer's index, or nil on the attribute layer.
   public var layer: Int?
   {
      return current_bg.flatMap { bg in layers.firstIndex { MapLayers.bg($0) == bg } }
   }

   // -- choosing -----------------------------------------------------------------------------------------------------

   /// Shows another map. One whose file cannot be read is not shown; the status line says why.
   public func select_map(_ name: String?)
   {
      if let name, let problem = world.map_problem(name)
      {
         on_status("\(name): \(problem)")
         return
      }

      map_name = name
      world_edited_last = false
      refresh()
   }

   /// Chooses a tool.
   public func select_tool(_ chosen: MapTool)
   {
      tool = chosen
      extra = nil
      on_pick()
   }

   /// Chooses a tool of `extras` by its id; its marks are shown too.
   public func select_extra(_ id: String)
   {
      extra = extras.first { $0.id == id }
      marked = extra ?? marked
      on_change()
   }

   /// Chooses whose marks are drawn, by the id; nil: the attribute.
   public func show_marks(of id: String?)
   {
      marked = extras.first { $0.id == id }
      on_change()
   }

   /// Whether the tool in use works on the cell clicked rather than along a drag.
   public var takes_clicks: Bool { extra.map { !$0.takes_drags } ?? (tool == .fill || tool == .pick) }

   /// Whether the tool in use covers the rectangle of a drag; with Shift held, tools that draw lines do.
   public func covers_rectangle(shift: Bool) -> Bool { extra.map { $0.takes_drags && shift } ?? (tool == .rectangle) }

   /// Chooses the layer painted on: a tile layer's index, or nil for the attribute layer.
   public func select_layer(_ index: Int?)
   {
      current_bg = index.flatMap { layers.indices.contains($0) ? MapLayers.bg(layers[$0]) : nil }
      on_change()
   }

   /// Chooses what Paint puts down.
   public func select_stamp(_ chosen: Stamp?)
   {
      stamp = chosen
      on_pick()
   }

   /// Chooses the attribute painted and shown.
   public func select_field(_ chosen: AttributeField)
   {
      field = chosen
      field_value = min(field_value, chosen.highest)
      on_pick()
   }

   /// Chooses the attribute value painted.
   public func select_value(_ value: Int)
   {
      field_value = min(max(value, 0), field.highest)
      on_pick()
   }

   /// Chooses the behavior painted.
   public func select_behavior(_ name: String?)
   {
      field_behavior = name
      on_pick()
   }

   /// Whether a tile layer is drawn.
   public func is_shown(_ index: Int) -> Bool { !hidden_bgs.contains(MapLayers.bg(layers[index])) }

   /// Shows or hides a tile layer.
   public func show_layer(_ index: Int, _ shown: Bool)
   {
      let bg = MapLayers.bg(layers[index])

      if shown
      {
         hidden_bgs.remove(bg)
      }
      else
      {
         hidden_bgs.insert(bg)
      }

      on_change()
   }

   /// Shows or hides the attribute drawn over the cells.
   public func show_attributes(_ shown: Bool)
   {
      attributes_shown = shown
      on_change()
   }

   /// Draws the layers in front of the current one see-through, or not.
   public func fade_front(_ faded: Bool)
   {
      front_faded = faded
      on_change()
   }

   /// Whether a tile layer is drawn see-through: it lies in front of the current one.
   public func is_faded(_ index: Int) -> Bool
   {
      guard front_faded, let map, let layer else
      {
         return false
      }

      let order = MapLayers.draw_order(map)
      return (order.firstIndex(of: index) ?? 0) > (order.firstIndex(of: layer) ?? 0)
   }

   // -- undo and files -----------------------------------------------------------------------------------------------

   /// The document Undo and Redo act on: the map, or the world right after a change to it.
   public var undo_target: Document?
   {
      let world_first = world_edited_last && (world.file.undo_label ?? world.file.redo_label) != nil
      return world_first ? world.file : document
   }

   /// Takes the last change back.
   public func undo()
   {
      if undo_target?.undo() == true
      {
         refresh()
      }
   }

   /// Applies the last change taken back again.
   public func redo()
   {
      if undo_target?.redo() == true
      {
         refresh()
      }
   }

   /// Reads the world again after a change: palette, pictures and compile result.
   public func refresh()
   {
      if map_name.map(world.map_names.contains) != true
      {
         map_name = first_map
      }

      if field_behavior.map(world.behavior_names.contains) != true
      {
         field_behavior = world.behavior_names.first
      }

      if let map, let map_name
      {
         names = MapDictionary.names(map, world.metatile_names)
         read_palette(map)
         let result = world.compiled_map(map_name)
         compiled = result.value
         error = result.error

         // A layer that is gone, or none chosen yet: the back tile layer.
         if layer == nil && (current_bg != nil || !layer_chosen)
         {
            let back = MapLayers.draw_order(map).first
            layer_chosen = back != nil
            current_bg = back.map { MapLayers.bg(layers[$0]) }
         }
      }
      else
      {
         names = []
         palette = []
         compiled = nil
         error = nil
      }

      on_change()
   }

   private func read_palette(_ map: JsonObject)
   {
      let uses = world.tilesets(of: map)
      palette = uses.map { use in
         PaletteSection(tileset: use, names: world.metatile_names(use).map { "\(use)/\($0)" })
      }

      // Painted metatiles always draw, also from a tileset the map no longer lists.
      let drawn = (uses + names.map(MapDictionary.tileset)).distinct().filter(world.tileset_names.contains)
      let key = (drawn.map(world.tileset_key) + ["\(world.file.revision)"]).joined(separator: "|")

      if key != atlas_key
      {
         let previews = drawn.map { world.compiled_preview($0, context: uses) }
         atlas = MetatileAtlas(previews.compactMap(\.value).flatMap { preview in
            preview.dictionary.enumerated().map { ($1, preview, $0) }
         })
         atlas_revision += 1
         atlas_key = previews.allSatisfy { $0.error == nil } ? key : nil
      }

      // What was picked may be gone.
      let offered = Set(palette.flatMap(\.names))

      if stamp.map({ $0.names.allSatisfy(offered.contains) }) != true
      {
         stamp = palette.lazy.flatMap(\.names).first.map(Stamp.init)
      }
   }

   // -- tools --------------------------------------------------------------------------------------------------------

   /// The stamp the current tool puts down on the current layer, or nil.
   public var active_stamp: Stamp? { extra == nil && layer != nil && tool.uses_stamp ? stamp : nil }

   /// The cells a stroke covers: with Paint, each cell gets the whole stamp.
   public func footprint(_ stroke: [Cell]) -> [Cell]
   {
      guard tool == .paint, let stamp = active_stamp, !stamp.is_single else
      {
         return stroke
      }

      return stroke.flatMap(stamp.cells(at:)).distinct()
   }

   /// Applies the current tool to cells, as one undo step.
   public func apply(_ cells: [Cell])
   {
      guard let document, let first = cells.first else
      {
         return
      }

      if let extra
      {
         extra.apply(cells, self)
         on_change()
      }
      else if tool == .pick
      {
         pick(first)
      }
      else if tool == .erase
      {
         run("Erase", document) { try MapSession.erase(document.data, cells) }
      }
      else if let layer
      {
         apply_tile_tool(document, layer, cells)
      }
      else
      {
         apply_attribute(document, cells)
      }
   }

   private func apply_tile_tool(_ target: Document, _ layer: Int, _ cells: [Cell])
   {
      if tool == .clear
      {
         run("Clear", target)
         {
            for cell in cells
            {
               try MapCells.paint(target.data, layer: layer, cell, nil)
            }

            try MapDictionary.compact(target.data)
         }

         return
      }

      guard let stamp else
      {
         on_status("Pick a metatile in the palette first (Tilesets... chooses what it shows)")
         return
      }

      let label = tool == .rectangle ? "Paint rectangle" : tool == .fill ? "Fill" : "Paint"
      run(label, target) { try paint(target.data, layer, cells, stamp) }
   }

   private static func erase(_ data: JsonObject, _ cells: [Cell]) throws
   {
      for cell in cells
      {
         try MapCells.erase(data, cell)
      }

      MapCells.trim(data)
      try MapDictionary.compact(data)
      try MapDictionary.compact_behaviors(data)
   }

   private func paint(_ data: JsonObject, _ layer: Int, _ cells: [Cell], _ stamp: Stamp) throws
   {
      // Every metatile of the stamp joins the dictionary first; the ones not used leave it again below.
      var index: [String: Int] = [:]

      for name in stamp.names
      {
         index[name] = try MapDictionary.index(of: name, in: data, world.metatile_names)
      }

      // The stamp repeats from the stroke's first cell (a rectangle's top-left).
      let anchor = cells[0]
      let tile = { (cell: Cell) -> Int? in stamp.at(anchor: anchor, cell).flatMap { index[$0] } }

      if tool == .fill
      {
         try MapCells.fill(data, layer: layer, from: anchor, tile, is_single: stamp.is_single)
      }
      else
      {
         try MapCells.paint_all(data, layer: layer, footprint(cells), tile)
      }

      try MapDictionary.compact(data)
   }

   private func apply_attribute(_ target: Document, _ cells: [Cell])
   {
      if tool == .clear
      {
         on_status("Clear removes metatiles; on the attribute layer, paint the value you want (Erase unpaints cells)")
         return
      }

      if field == .behavior && field_behavior == nil
      {
         on_status("The world has no behaviors")
         return
      }

      guard cells.contains(where: { MapCells.is_painted(target.data, $0) }) else
      {
         on_status("Attributes go on painted cells: paint a metatile there first (unpainted cells show the border " +
                   "and are always blocked)")
         return
      }

      run("Set \(field.rawValue)", target)
      {
         var value = field_value

         if field == .behavior, let field_behavior
         {
            value = try MapDictionary.behavior_index(of: field_behavior, in: target.data, world.behavior_names)
         }

         for cell in cells
         {
            if tool == .fill
            {
               try MapCells.fill_attribute(target.data, from: cell, field, value)
            }
            else
            {
               try MapCells.set_attribute(target.data, cell, field, value)
            }
         }

         try MapDictionary.compact_behaviors(target.data)
      }
   }

   /// Takes a cell's metatile on the current layer, or its attribute, as what is painted next.
   public func pick(_ cell: Cell)
   {
      guard let map, let found = MapCells.attribute(map, cell) else
      {
         return
      }

      if let layer
      {
         if let name = name(of: MapCells.tile(map, layer: layer, cell))
         {
            select_stamp(Stamp(name))
         }
      }
      else if field == .behavior
      {
         select_behavior(MapDictionary.behavior_name(map, cell: found, world.behavior_names))
      }
      else
      {
         select_value(AttributeCell.get(found, field))
      }
   }

   /// Takes a rectangle of the current layer as a stamp; its empty cells paint nothing.
   public func pick(_ area: CellArea)
   {
      guard let map, let layer, area.w * area.h > 1 else
      {
         pick(Cell(area.x, area.y))
         return
      }

      let rows = (area.y..<area.y + area.h).map { y in
         (area.x..<area.x + area.w).map { x in name(of: MapCells.tile(map, layer: layer, Cell(x, y))) }
      }

      guard let picked = Stamp(rows: rows), !picked.names.isEmpty else
      {
         on_status("Nothing on this layer there to pick")
         return
      }

      select_stamp(picked)
      on_status("Picked \(area.w)x\(area.h) metatiles from the map: paint with them")
   }

   /// A dictionary entry's name, or nil.
   public func name(of index: Int?) -> String?
   {
      return index.flatMap { names.indices.contains($0) ? names[$0] : nil }
   }

   // -- the map's settings -------------------------------------------------------------------------------------------

   /// Adds a tile layer on a free background and chooses it.
   public func add_layer(bg: Int)
   {
      edit_map("Add layer") { map in
         try MapLayers.add(map, bg: bg)
         current_bg = bg
      }
   }

   /// Removes the current tile layer with everything painted on it.
   public func remove_layer()
   {
      guard let layer else
      {
         on_status("Pick a tile layer (not Attributes) to remove")
         return
      }

      edit_map("Remove layer") { try MapLayers.remove($0, layer: layer) }
   }

   /// Changes the current tile layer; a hidden layer stays hidden on its new background.
   public func set_layer(bg: Int, priority: Int, purpose: String)
   {
      guard let layer else
      {
         return
      }

      let old_bg = MapLayers.bg(layers[layer])

      edit_map("Layer") { map in
         try MapLayers.set(map, layer: layer, bg: bg, priority: priority, purpose: purpose)
         current_bg = bg

         if bg != old_bg && hidden_bgs.remove(old_bg) != nil
         {
            hidden_bgs.insert(bg)
         }
      }
   }

   /// Paints border cells of the current tile layer, or clears them.
   public func paint_border(_ cells: [Cell])
   {
      guard let layer else
      {
         on_status("The border has no attributes (it is always blocked): pick a tile layer to paint it")
         return
      }

      if tool == .clear || tool == .erase
      {
         edit_map("Clear border") { try MapBorder.clear($0, layer: layer, cells) }
      }
      else if let stamp, let first = cells.first
      {
         let covered = footprint(cells)
         edit_map("Paint border") { map in
            try MapBorder.paint(map, layer: layer, covered, stamp, anchor: first, world.metatile_names)
         }
      }
      else
      {
         on_status("Pick a metatile in the palette first")
      }
   }

   /// Takes a border cell's metatile on the current layer as what is painted next.
   public func pick_border(_ cell: Cell)
   {
      guard let map, let layer else
      {
         return
      }

      let border = MapBorder(of: map)

      if border.area.contains(cell), let name = name(of: border.patterns[layer][cell.y * border.w + cell.x])
      {
         select_stamp(Stamp(name))
      }
   }

   /// Changes the border's size.
   public func resize_border(w: Int, h: Int) { edit_map("Border size") { try MapBorder.resize($0, w: w, h: h) } }

   /// Changes the color behind every layer ("#rrggbb").
   public func set_backdrop(_ color: String) { edit_map("Backdrop") { $0["backdrop"] = .string(color) } }

   /// Removes the chunks without a painted cell.
   public func trim() { edit_map("Remove empty chunks", MapCells.trim) }

   /// Sets the tilesets the map draws from.
   public func set_tilesets(_ tilesets: [String])
   {
      let known = world.tileset_names
      let ordered = known.filter(tilesets.contains) + tilesets.filter { !known.contains($0) }

      edit_map("Map tilesets") { map in
         try MapDictionary.set_tilesets(map, ordered, world_tilesets: known, world.metatile_names)
      }
   }

   /// Makes the map's dictionary every metatile of its tilesets, or the metatiles painted.
   public func set_uses_all(_ all: Bool)
   {
      edit_map("Dictionary") { try MapDictionary.set_uses_all($0, all, world.metatile_names) }
   }

   // -- the world's maps ---------------------------------------------------------------------------------------------

   /// Adds a blank map and shows it.
   /// - Parameter subregion: where it goes in the worlds tree; nil: with the start map.
   public func add_map(_ name: String, tilesets: [String], group: [String], subregion: String? = nil)
   {
      do
      {
         try world.add_map(name, tilesets: tilesets, group: group, subregion: subregion)
      }
      catch
      {
         on_status(words(for: error))
         return
      }

      select_map(name)
      world_edited_last = true
   }

   /// Changes the world's map groups or its worlds tree, as one undo step.
   public func edit_groups(_ label: String, _ change: (JsonObject) throws -> Void)
   {
      run(label, world.file) { try change(world.file.data) }
   }

   // -- text ---------------------------------------------------------------------------------------------------------

   /// What a cell holds, for the line under the map.
   public func describe(_ cell: Cell) -> String
   {
      guard let map else
      {
         return ""
      }

      let remarks = extras.compactMap { $0.describe(cell, self) }.map { "  |  \($0)" }.joined()

      guard let found = MapCells.attribute(map, cell) else
      {
         return "\(cell.x), \(cell.y): unpainted (border, blocked)\(remarks)"
      }

      // The front layer comes first, as in the layer list.
      let shown = MapLayers.draw_order(map).reversed().compactMap { on -> String? in
         guard let tile = MapCells.tile(map, layer: on, cell) else
         {
            return nil
         }

         return "BG\(MapLayers.bg(layers[on])) \(name(of: tile) ?? "?")"
      }

      let value = { AttributeCell.get(found, $0) }
      let encounters = value(.encounter) != 0 ? ", encounters (slot \(value(.slot)))" : ""
      let env = value(.env) != 0 ? ", env \(value(.env))" : ""
      let behavior = MapDictionary.behavior_name(map, cell: found, world.behavior_names)
      return "\(cell.x), \(cell.y): \(shown.isEmpty ? "no metatiles" : shown.joined(separator: ", "))  |  " +
             "\(behavior), collision \(value(.collision)), elevation \(value(.elevation))\(encounters)\(env)\(remarks)"
   }

   /// The map's size and what it uses of the GBA's limits.
   public var summary: String
   {
      guard let map, let map_name else
      {
         return "No map. Use New Map..."
      }

      let used = MapDictionary.uses_all(map) ? "every metatile of its tilesets" : "metatiles used"
      let limits = compiled.map { compiled in
         ", \(compiled.tiles.count)/\(MapFormat.MAX_TILES) tiles, " +
         "\(compiled.palettes.count)/\(MapFormat.MAX_PALETTES) palettes, " +
         "\(compiled.animations.count)/\(MapFormat.MAX_ANIMATIONS) animations"
      }

      return "\(map_name): \(MapCells.chunks(map).count) chunks, \(layers.count) tile layers, " +
             "\(names.count) \(used) (of \(MapFormat.MAX_METATILES))\(limits ?? "")"
   }

   /// The marks drawn over the cells instead of the attribute, or nil when that is shown.
   public var marks: [Cell: MapMark]? { marked?.marks(self) }

   /// The text drawn on a painted cell for the attribute shown, or nil for none.
   public func attribute_text(_ cell: Int) -> String?
   {
      let value = AttributeCell.get(cell, field)

      switch field
      {
         case .elevation:
            return String(value, radix: MapSession.HEX_RADIX, uppercase: true)

         case .slot:
            return AttributeCell.get(cell, .encounter) != 0 ? String(value) : nil

         case .env:
            return value != 0 ? String(value) : nil

         case .behavior:
            guard value != 0, let map else
            {
               return nil
            }

            let name = MapDictionary.behavior_name(map, cell: cell, world.behavior_names)
            return String(name.prefix(MapSession.SHORT_NAME_LENGTH))

         case .collision, .encounter:
            return nil
      }
   }

   // -- helpers ------------------------------------------------------------------------------------------------------

   /// The first map whose file can be read, or nil.
   private var first_map: String? { world.map_names.first { world.map_problem($0) == nil } }

   /// Changes the map as one undo step; a refusal is told in the status line.
   /// - Returns: whether it was made.
   @discardableResult
   func edit_map(_ label: String, _ change: (JsonObject) throws -> Void) -> Bool
   {
      guard let document else
      {
         on_status("There is no map yet: use New Map...")
         return false
      }

      return run(label, document) { try change(document.data) }
   }

   /// Runs an edit as one undo step; a refused one leaves everything as it was and says why.
   @discardableResult
   private func run(_ label: String, _ target: Document, _ change: () throws -> Void) -> Bool
   {
      let bg_before = current_bg
      var is_done = true

      do
      {
         try target.edit(label, change)
         world_edited_last = target === world.file
      }
      catch
      {
         current_bg = bg_before
         is_done = false
         on_status(words(for: error))
      }

      refresh()
      return is_done
   }
}
