/// A sprite whose frames are a grid: a row per named frame, a column per direction. Its animations are lists of rows.
final class GridPanel: Panel
{
   enum Key
   {
      static let CELLS = "grid cells"
      static let ANIMATIONS = "grid animations"
      static let WALK = "walk "
   }

   private static let ALL_DIRECTIONS = "all four directions"
   private static let MIRRORED_HEADER = "right = left mirrored"
   private static let SEPARATOR = ", "
   private static let ROW_HEIGHT = 72.0
   private static let NAME_WIDTH = 100.0
   private static let ANIMATIONS_WIDTH = 340.0
   private static let WALKS_HEIGHT = 170.0

   private unowned let owner: AnimationPanel
   private var row: Int?
   private var picked = 0
   private let walks = GridWalks()

   init(_ owner: AnimationPanel)
   {
      self.owner = owner
      super.init()
   }

   override var inner_panels: [Panel] { [walks] }

   private var project: AssetProject { owner.project }
   private var key: String { owner.sprite_key }
   private var grid: JsonObject? { owner.sprite.flatMap { GridEdits.is_grid($0) ? $0 : nil } }

   func stop() { walks.stop() }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// The picked row's name, else the last one's.
   private var row_name: String?
   {
      let names = grid.map { GridEdits.rows($0) } ?? []
      return row.flatMap { names.indices.contains($0) ? names[$0] : nil } ?? names.last
   }

   private func set_mirrors(_ is_on: Bool)
   {
      var lost = 0

      if owner.change("Right mirrors left",
                      { lost = try GridEdits.set_right_mirrors_left(project, key, is_on) }), lost > 0
      {
         say("\(lost) right frame(s) differed from the left ones mirrored; undo to keep them")
      }
   }

   private func add_row()
   {
      if let name = owner.ask("Add row", "Row name:")
      {
         owner.change("Grid row") { try GridEdits.add_row(project, key, name, copy_of: row_name) }
      }
   }

   private func rename_row()
   {
      if let old = row_name, let name = owner.ask("Rename row", "Row name:", start: old)
      {
         owner.change("Grid row") { try GridEdits.rename_row(project, key, old, to: name) }
      }
   }

   private func remove_row()
   {
      if let name = row_name
      {
         owner.change("Grid row") { try GridEdits.remove_row(project, key, name) }
      }
   }

   private func move_row(by step: Int)
   {
      if let name = row_name, owner.change("Grid row", { try GridEdits.move_row(project, key, name, by: step) })
      {
         let count = grid.map { GridEdits.rows($0).count } ?? 0
         row = max(0, min(count - 1, (row ?? count - 1) + step))
         owner.refresh()
      }
   }

   /// Sets fields of the picked animation; null takes one out.
   private func set(_ fields: (String, Json)...)
   {
      let changed = JsonObject(fields)

      if let grid, GridEdits.animations(grid).indices.contains(picked)
      {
         let old = GridEdits.animations(grid)[picked]
         let is_same = fields.allSatisfy { $1.is_null ? !old.has($0) : old[$0] == $1 }

         if !is_same
         {
            owner.change("Grid animation") { try GridEdits.set_animation(project, key, picked, changed) }
         }
      }
   }

   private static func parts(_ text: String) -> [String]
   {
      return text.split(separator: ",").map { String($0).trimmed }.filter { !$0.isEmpty }
   }

   /// Durations for so many rows: the ones that aren't typed take the period's.
   private static func filled(_ durations: [Int], _ count: Int, _ period: Int) -> Json
   {
      return .integers((durations + Array(repeating: period, count: count)).prefix(count))
   }

   private func set_rows(_ text: String, _ animation: JsonObject)
   {
      let names = GridPanel.parts(text)

      if let durations = animation.array("durations")?.integers
      {
         set(("rows", .strings(names)), ("durations", GridPanel.filled(durations, names.count, durations.first ?? 1)))
      }
      else
      {
         set(("rows", .strings(names)))
      }
   }

   private func set_durations(_ text: String, _ animation: JsonObject)
   {
      let parts = GridPanel.parts(text)
      let numbers = parts.compactMap { Int($0) }

      guard numbers.count == parts.count else
      {
         say("Durations are numbers, comma separated")
         refresh()
         return
      }

      let old = animation.array("durations")?.integers.first ?? 1
      set(("durations", GridPanel.filled(numbers, GridEdits.rows(of: animation).count, old)))
   }

   private func add_animation()
   {
      guard let grid else
      {
         return
      }

      let all = GridEdits.animations(grid)
      let copied = all.indices.contains(picked) ? all[picked]
         : JsonObject([("rows", .strings(GridEdits.rows(grid).prefix(1))), ("period", .int(GridEdits.NEW_PERIOD))])

      if owner.change("Grid animation", { try GridEdits.add_animation(project, key, copied.copy()) })
      {
         picked = all.count
         owner.refresh()
      }
   }

   private func remove_animation()
   {
      owner.change("Remove grid animation") { try GridEdits.remove_animation(project, key, picked) }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      guard let grid else
      {
         return .column()
      }

      let animations = GridEdits.animations(grid)
      picked = max(0, min(picked, animations.count - 1))
      let report = project.compile(grid)
      let compiled = report.error == nil ? report.sprite : nil
      let saved = compiled.map { "ROM saved: \($0.saved_bytes) bytes (\($0.frames.count) frames stored)" }

      walks.show(GridCompiler.DIRECTIONS.map { direction in
         (direction, compiled.map { GridWalks.images($0, GridEdits.compiled_index(grid, picked, direction)) } ?? [])
      })

      let head = Node.row(
         .check("Right mirrors left (3 columns, no right pixels stored)", GridEdits.right_mirrors_left(grid))
         { [weak self] in self?.set_mirrors($0) },
         .label(saved ?? "error: \(report.error ?? "the grid does not compile")", saved == nil ? .error : .muted))

      let left = Node.column(
         cells(grid).with(key: Key.CELLS, fills: true),
         .row(.button("Add row...") { [weak self] in self?.add_row() }.with(tip: "A copy of the chosen row at the " +
                                                                                 "bottom"),
              .button("Rename row...") { [weak self] in self?.rename_row() }.with(tip: "Animations naming it follow"),
              .button("Remove row") { [weak self] in self?.remove_row() },
              .button("Up") { [weak self] in self?.move_row(by: -1) },
              .button("Down") { [weak self] in self?.move_row(by: 1) }))

      return .column(head,
                     Node.split(is_horizontal: true, left.with(fills: true),
                                self.animations(animations).with(width: GridPanel.ANIMATIONS_WIDTH)).with(fills: true),
                     Node(.embedded(walks)).with(height: GridPanel.WALKS_HEIGHT))
   }

   private func cells(_ grid: JsonObject) -> Node
   {
      let columns = GridEdits.columns(grid)
      let mirrors = GridEdits.right_mirrors_left(grid)
      let titles = GridCompiler.DIRECTIONS.enumerated().map { $0 < columns ? $1 : mirrors
                                                             ? GridPanel.MIRRORED_HEADER : $1 }
      let drawn = try? GridEdits.cell_frames(project, grid)
      let colors = drawn?.colors.map(\.expanded) ?? []

      let rows = GridEdits.rows(grid).enumerated().map { row, name in
         [DataTable.Cell(name)] + GridCompiler.DIRECTIONS.indices.map { column in
            let is_mirrored = column >= columns
            let source = row * columns + (is_mirrored ? GridCompiler.MIRRORED_FROM : column)
            let frame = drawn.flatMap { $0.frames.indices.contains(source) ? $0.frames[source] : nil }
            let image = frame.map { is_mirrored ? $0.painted(colors).mirrored() : $0.painted(colors) }
            return DataTable.Cell(is_mirrored ? "mirrored" : "", is_mirrored ? .muted : .normal, image: image)
         }
      }

      var table = DataTable([DataTable.Column("Row", width: GridPanel.NAME_WIDTH)] +
                            titles.map { DataTable.Column($0) },
                            rows, selected: row, select: { [weak self] in
         self?.row = $0
         self?.refresh()
      })
      table.row_height = GridPanel.ROW_HEIGHT
      return Node(.table(table))
   }

   private func animations(_ all: [JsonObject]) -> Node
   {
      let rows = all.enumerated().map { index, animation in
         let durations = animation.has("durations") ? "durations \(animation["durations"].words)"
                                                    : "period \(animation.integer("period") ?? 1)"
         let direction = animation.text("direction") ?? "all"
         let names = GridEdits.rows(of: animation).joined(separator: " ")
         return ListEntry(String(index), "\(index): \(names) (\(durations), \(direction))")
      }

      let list = EntryList(rows, selected: all.isEmpty ? nil : String(picked))
      { [weak self] in
         self?.picked = Int($0) ?? 0
         self?.refresh()
      }

      return .column(
         .label("Animations (by rows; each plays in the four directions)"),
         Node(.list(list)).with(key: Key.ANIMATIONS, fills: true),
         .row(.button("Add") { [weak self] in self?.add_animation() }.with(tip: "A copy of the chosen animation"),
              .button("Remove") { [weak self] in self?.remove_animation() }.with(enabled: !all.isEmpty)),
         all.indices.contains(picked) ? form(all[picked]).with(key: "animation \(picked)") : nil)
   }

   private func form(_ animation: JsonObject) -> Node
   {
      let durations = animation.array("durations")?.integers
      let names = GridEdits.rows(of: animation)
      let period = animation.integer("period") ?? durations?.first ?? 1

      return .column(
         .text("Rows", names.joined(separator: GridPanel.SEPARATOR)) { [weak self] in self?.set_rows($0, animation) }
            .with(tip: "Row names in order, comma separated (e.g. step_a, stand, step_b, stand)"),
         .number("Period", period, 1...SpriteEdits.MAX_DURATION) { [weak self] in self?.set(("period", .int($0))) }
            .with(enabled: durations == nil),
         .check("A duration per row", durations != nil) { [weak self] is_on in
            self?.set(is_on ? ("durations", GridPanel.filled([], names.count, period)) : ("period", .int(period)))
         },
         .text("Durations", (durations ?? []).map(String.init).joined(separator: GridPanel.SEPARATOR))
         { [weak self] in self?.set_durations($0, animation) }
            .with(tip: "Display frames per row step, comma separated", enabled: durations != nil),
         .check("Loop", animation["loop"].flag ?? true) { [weak self] loops in
            self?.set(("loop", loops && !animation.has("loop") ? .null : .bool(loops)))
         },
         .choice("Plays", [GridPanel.ALL_DIRECTIONS] + GridCompiler.DIRECTIONS,
                 animation.text("direction") ?? GridPanel.ALL_DIRECTIONS)
         { [weak self] in
            self?.set(("direction", $0 == GridPanel.ALL_DIRECTIONS ? .null : .string($0)))
         })
   }
}

/// The walks of a direction grid, played side by side.
final class GridWalks: Panel
{
   private static let ZOOM = 3

   /// For each direction the picture of each display frame.
   private var walks: [(direction: String, images: [PixelImage])] = []
   private let playback = Playback()

   func show(_ walks: [(String, [PixelImage])]) { self.walks = walks.map { ($0, $1) } }

   /// The pictures of an animation of a compiled grid, one per display frame.
   static func images(_ sprite: CompiledSprite, _ index: Int?) -> [PixelImage]
   {
      guard let index, sprite.animations.indices.contains(index) else
      {
         return []
      }

      let animation = sprite.animations[index]
      let colors = sprite.colors.map(\.expanded)

      return animation.frames.enumerated().flatMap { step, frame in
         let is_mirrored = (animation.flips?[step] ?? 0) & SpriteStep.ACROSS != 0
         let image = sprite.frames[frame].painted(colors)
         let count = animation.durations?[step] ?? animation.period
         return Array(repeating: is_mirrored ? image.mirrored() : image, count: max(1, count))
      }
   }

   func stop()
   {
      if playback.is_running
      {
         playback.stop()
         refresh()
      }
   }

   private func toggle()
   {
      playback.is_running ? playback.stop() : playback.start(host) { [weak self] in self?.refresh() }
      refresh()
   }

   override func view() -> Node
   {
      let frame = playback.frame

      return .column(
         .row(walks.map { direction, images in
            .column(.label(direction, .muted),
                    images.isEmpty ? .label("-") : Node(.picture(PixelPicture(images[frame % images.count],
                                                                         zoom: GridWalks.ZOOM)))
                       .with(key: GridPanel.Key.WALK + direction))
         }),
         .button(playback.is_running ? "Pause" : "Play") { [weak self] in self?.toggle() })
   }
}
