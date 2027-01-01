/// The world's door bindings by metatile, and the rule by which objects cover each other.
final class WorldDoorsPanel: WorldPanel
{
   static let BINDINGS = "bindings"
   static let PREVIEW = "preview"

   private static let BINDINGS_WIDTH = 440.0
   private static let BASES_PER_ROW = 4
   private static let START_ELEVATION = 3

   /// The screen of the preview and its sprites, in pixels.
   private enum Screen
   {
      static let WIDTH = 240
      static let HEIGHT = 160
      static let CELL = 16
      static let ZOOM = 2
      static let SPRITE = (w: 16, h: 32)
      static let SPRITES_LEFT = 104
      static let SPRITE_GAP = 8
      static let GROUND = Color8(88, 168, 56)
      static let GRID = Color8(104, 184, 72)
      static let OUTLINE = Color8(32, 32, 32)
   }

   /// A sprite of the preview: the row it stands on and its level.
   private struct Actor
   {
      let name: String
      let color_name: String
      let color: Color8
      var row: Int
      var elevation = WorldDoorsPanel.START_ELEVATION
   }

   private var selected: Int?

   /// The form's tileset, metatile and door.
   private var form = [DoorBinding.ANY_TILESET, "", ""]
   private var actors = [Actor(name: "A", color_name: "blue", color: Color8(64, 104, 224), row: 6),
                         Actor(name: "B", color_name: "orange", color: Color8(232, 144, 48), row: 5)]

   private var data: JsonObject { world.file.data }

   override func view() -> Node
   {
      return Node.split(is_horizontal: true, bindings_view.with(width: WorldDoorsPanel.BINDINGS_WIDTH),
                        .scroll(.column(rule_view, preview_view)).with(fills: true)).with(fills: true)
   }

   // -- door bindings ------------------------------------------------------------------------------------------------

   private var bindings_view: Node
   {
      let bindings = DoorBindingEdits.bindings(data).map { $0.object ?? JsonObject() }
      selected = selected.flatMap { bindings.indices.contains($0) ? $0 : nil }
      let rows = bindings.map { binding in DoorBindingEdits.FIELDS.map { DataTable.Cell(binding.text($0) ?? "") } }

      let table = DataTable(["Tileset", "Metatile", "Door"].map { .init($0) }, rows, selected: selected, select:
      { [weak self] in
         self?.selected = $0
         self?.form = rows[$0].map(\.text)
         self?.refresh()
      })

      let tilesets = form[0] == DoorBinding.ANY_TILESET ? world.tileset_names : [form[0]]
      let metatiles = tilesets.flatMap(world.metatile_names).distinct()

      return .group("Door bindings by metatile", Node.column(
         .label("Every cell showing the metatile (on any layer) is the anchor (bottom-left cell) of the door. A " +
                "warp's own door wins on its cell.", .muted),
         Node(.table(table)).with(key: WorldDoorsPanel.BINDINGS, fills: true),
         .choice("Tileset", [DoorBinding.ANY_TILESET] + world.tileset_names, form[0]) { [weak self] in
            self?.fill(0, $0)
         }.with(tip: "\(DoorBinding.ANY_TILESET): any of a map's tilesets"),
         .text("Metatile", form[1], names: metatiles) { [weak self] in self?.fill(1, $0) },
         .text("Door", form[2], names: DoorBindingEdits.door_keys(world), placeholder: "door:NAME") { [weak self] in
            self?.fill(2, $0)
         },
         .row(.button("Add") { [weak self] in self?.add() }
                 .with(tip: "Bind the door to every cell showing the metatile"),
              .button("Apply") { [weak self] in self?.apply() }
                 .with(tip: "Change the chosen binding to the form's", enabled: selected != nil),
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: selected != nil)))
         .with(fills: true)).with(fills: true)
   }

   private func fill(_ field: Int, _ text: String)
   {
      form[field] = text.trimmed
      refresh()
   }

   private func add()
   {
      let values = form

      if change("Add door binding", { try DoorBindingEdits.add($0, values) })
      {
         selected = DoorBindingEdits.bindings(data).count - 1
         refresh()
      }
   }

   private func apply()
   {
      if let selected
      {
         let values = form
         change("Door binding") { try DoorBindingEdits.set($0, selected, values) }
      }
   }

   private func remove()
   {
      if let selected
      {
         change("Remove door binding") { try DoorBindingEdits.remove($0, selected) }
      }
   }

   // -- draw order ---------------------------------------------------------------------------------------------------

   private func set(_ field: String, _ value: Int?)
   {
      if value != DrawOrderEdits.number(data, field)
      {
         change("Draw order") { try DrawOrderEdits.set($0, field, .optional(value)) }
      }
   }

   private var rule_view: Node
   {
      let is_set = DrawOrderEdits.is_set(data)

      let numbers = DrawOrderEdits.NUMBERS.map { number in
         Node.number(number.field, DrawOrderEdits.number(data, number.field), number.range) { [weak self] in
            self?.set(number.field, $0)
         }.with(tip: number.tip)
      }

      let powers = DrawOrderEdits.POWERS.map { field in
         let options = (0...DrawOrder.MAX_WRAP.trailingZeroBitCount).map { String(1 << $0) }
         return Node.choice(field, options, String(DrawOrderEdits.number(data, field))) { [weak self] in
            self?.set(field, Int($0))
         }.with(tip: "A power of two up to \(DrawOrder.MAX_WRAP)")
      }

      let bases = DrawOrderEdits.bases(data)
      let base_rows = stride(from: 0, to: bases.count, by: WorldDoorsPanel.BASES_PER_ROW).map { first in
         Node(.row((first..<min(first + WorldDoorsPanel.BASES_PER_ROW, bases.count)).map { level in
            .number(String(level), bases[level], 0...DrawOrder.MAX_BYTE) { [weak self] value in
               self?.change("Draw order") { try DrawOrderEdits.set_base($0, level, value) }
            }.with(key: "base \(level)")
         }))
      }

      return .group("Object draw order", .column(
         [.label(is_set ? "The world states its rule."
                        : "The world states no rule: the engine's default (lower on screen in front).", .muted)]
         + numbers + powers + [.label("Base per elevation (added first; higher draws behind)")] + base_rows
         + [.button("Reset to the default rule") { [weak self] in
               self?.change("Draw order") { $0.remove(DrawOrderEdits.KEY) }
            }.with(tip: "Remove the world's rule: lower on screen in front", enabled: is_set)]))
   }

   // -- preview ------------------------------------------------------------------------------------------------------

   private var preview_view: Node
   {
      let forms = actors.indices.map { index -> Node in
         let actor = actors[index]
         return .row(.label("\(actor.name) (\(actor.color_name))"),
                     .number("Row", actor.row, 0...Screen.HEIGHT / Screen.CELL - 1) { [weak self] in
                        self?.actors[index].row = $0
                        self?.refresh()
                     }.with(key: "row \(actor.name)"),
                     .number("Elevation", actor.elevation, 0...Elevation.COUNT - 1) { [weak self] in
                        self?.actors[index].elevation = $0
                        self?.refresh()
                     }.with(key: "elevation \(actor.name)"))
      }

      return .group("Preview: two objects", .column(forms + [result]))
   }

   private var result: Node
   {
      do
      {
         let ordered = try DrawOrderEdits.order(data, actors.map {
            .init(name: $0.name, bottom: ($0.row + 1) * Screen.CELL, elevation: $0.elevation)
         })
         let (front, back) = (ordered[0], ordered[1])
         let picture = PixelPicture(draw(ordered), zoom: Screen.ZOOM)

         return .column(
            Node(.picture(picture)).with(key: WorldDoorsPanel.PREVIEW),
            .label("\(front.name) is in front: sort key \(front.key) (priority \(front.priority), sub-priority " +
                   "\(front.sub_priority)) against \(back.key) of \(back.name) (priority \(back.priority), sub-priority " +
                   "\(back.sub_priority)); lower draws in front, a tie goes to the lower edge."))
      }
      catch
      {
         return .label(words(for: error), .error)
      }
   }

   /// The screen with both sprites, the back one first.
   private func draw(_ ordered: [DrawOrderEdits.Sprite]) -> PixelImage
   {
      var image = PixelImage(w: Screen.WIDTH, h: Screen.HEIGHT)

      for pixel in 0..<image.count
      {
         image.set(pixel, (pixel / Screen.WIDTH).isMultiple(of: Screen.CELL) ? Screen.GRID : Screen.GROUND)
      }

      for sprite in ordered.reversed()
      {
         let index = actors.firstIndex { $0.name == sprite.name } ?? 0
         let left = Screen.SPRITES_LEFT + index * Screen.SPRITE_GAP
         let top = sprite.bottom - Screen.SPRITE.h

         for y in max(top, 0)..<min(sprite.bottom, Screen.HEIGHT)
         {
            for x in left..<left + Screen.SPRITE.w
            {
               let is_edge = x == left || x == left + Screen.SPRITE.w - 1 || y == top || y == sprite.bottom - 1
               image.set(y * Screen.WIDTH + x, is_edge ? Screen.OUTLINE : actors[index].color)
            }
         }
      }

      return image
   }
}
