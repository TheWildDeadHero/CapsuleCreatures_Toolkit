import Foundation

/// The tile animations of a tileset: their frames, their timing, and the places that show them.
final class TileAnimationPanel: Panel
{
   enum Key
   {
      static let LIST = "animation list"
      static let TARGETS = "targets"
      static let PREVIEW = "animation preview"
   }

   private static let LIST_WIDTH = 180.0
   private static let LIST_HEIGHT = 120.0
   private static let TARGETS_HEIGHT = 120.0
   private static let NUMBER_WIDTH = 70.0
   private static let PREVIEW_ZOOM = 2
   private static let AUTO = "auto"

   /// The GBA's screen frames per second: its clock over the cycles of a frame.
   private static let FRAMES_PER_SECOND = 16_777_216.0 / 280_896.0

   private unowned let owner: TilesetPanel
   private var chosen = 0
   private var picked_target: Int?

   /// While it plays: when it started, and the next step.
   private var started: Double?
   private var waiting: WaitingWork?

   init(_ owner: TilesetPanel)
   {
      self.owner = owner
      super.init()
   }

   private var animations: [JsonObject] { owner.data.map(TileAnimationEdits.all) ?? [] }

   private var current: JsonObject? { animations.indices.contains(chosen) ? animations[chosen] : nil }

   private var compiled: TileAnimation?
   {
      let all = owner.pictures?.tileset.animations ?? []
      return all.indices.contains(chosen) ? all[chosen] : nil
   }

   // -- playing ------------------------------------------------------------------------------------------------------

   private var time: Int
   {
      return started.map { Int((ProcessInfo.processInfo.systemUptime - $0) * TileAnimationPanel.FRAMES_PER_SECOND) } ?? 0
   }

   private func play()
   {
      started = ProcessInfo.processInfo.systemUptime
      step()
   }

   private func step()
   {
      waiting = host.later(1 / TileAnimationPanel.FRAMES_PER_SECOND) { [weak self] in self?.step() }
      refresh()
   }

   func stop()
   {
      waiting?.cancel()
      (waiting, started) = (nil, nil)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private func add()
   {
      owner.change("Add animation") { document in
         let sheets = document.data.objects("sheets").compactMap { $0.text("name") }

         guard let first = sheets.first, let last = sheets.last else
         {
            throw DocumentError("the tileset needs a sheet first (its frames are another sheet's tiles)")
         }

         let names = TilesetEdits.names(document.data, "animations")
         try TileAnimationEdits.add(document.data, TilesetEdits.unique_name(names, "animation"), frames: last,
                                    first: "\(first):0")
         chosen = names.count
         picked_target = nil
      }
   }

   private func remove()
   {
      owner.change("Remove animation") { try TileAnimationEdits.remove($0.data, chosen) }
      chosen = max(0, min(chosen, animations.count - 1))
      refresh()
   }

   private func set(_ key: String, _ value: Json)
   {
      owner.change("Animation") { try TileAnimationEdits.set($0.data, chosen, [(key, value)]) }
   }

   /// A shorter period also shortens a phase that would lie past it.
   private func set_period(_ period: Int, _ animation: JsonObject)
   {
      let phase = animation.integer("phase").map { [("phase", Json.int(min($0, period - 1)))] } ?? []
      owner.change("Animation") { try TileAnimationEdits.set($0.data, chosen, [("period", .int(period))] + phase) }
   }

   private func set_first(_ text: String, _ key: String)
   {
      let typed = text.trimmingCharacters(in: .whitespaces)

      if key == "at"
      {
         guard let tile = Int(typed) else
         {
            say("The first tile is a number, counted from the placement's first tile")
            refresh()
            return
         }

         set(key, .int(tile))
      }
      else if !typed.isEmpty
      {
         set(key, .string(typed))
      }
   }

   private func set_phase(_ text: String, _ period: Int)
   {
      let typed = text.trimmingCharacters(in: .whitespaces)

      if typed.isEmpty || typed == TileAnimationPanel.AUTO
      {
         set("phase", .null)
      }
      else if let phase = Int(typed), phase >= 0
      {
         set("phase", .int(min(phase, period - 1)))
      }
      else
      {
         say("The phase is a number of frames, or auto")
         refresh()
      }
   }

   private func change_target(_ row: Int, _ column: Int, _ text: String, _ key: String, _ targets: [JsonObject])
   {
      let typed = text.trimmingCharacters(in: .whitespaces)
      let changed = targets.map { $0.copy() }
      let is_number = !typed.isEmpty && typed.allSatisfy { $0.isASCII && $0.isNumber }
      let field = [key, "offset", "phase"][column]
      let takes_text = field == "tiles" && !typed.isEmpty || field == "phase" && typed.isEmpty

      guard is_number && field != "tiles" || takes_text else
      {
         say("A target's first tile is a tile reference, its offset and phase numbers")
         refresh()
         return
      }

      changed[row][field] = is_number ? .optional(Int(typed)) : typed.isEmpty ? .null : .string(typed)
      owner.change("Animation target") { try TileAnimationEdits.set_targets($0.data, chosen, changed) }
   }

   private func add_target(_ animation: JsonObject)
   {
      owner.change("Add target") {
         try TileAnimationEdits.add_target($0.data, chosen, first: TileAnimationEdits.next_range($0.data, animation))
      }
   }

   private func remove_target()
   {
      if let picked_target
      {
         owner.change("Remove target") { try TileAnimationEdits.remove_target($0.data, chosen, picked_target) }
         self.picked_target = nil
         refresh()
      }
   }

   private func use_targets(_ on: Bool)
   {
      owner.change("Animation targets") {
         try on ? TileAnimationEdits.use_targets($0.data, chosen) : TileAnimationEdits.drop_targets($0.data, chosen)
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      chosen = max(0, min(chosen, animations.count - 1))
      let entries = animations.enumerated().map { ListEntry(String($0), $1.text("name") ?? "animation \($0)") }
      let list = EntryList(entries, selected: current == nil ? nil : String(chosen))
      { [weak self] in
         self?.chosen = Int($0) ?? 0
         self?.picked_target = nil
         self?.refresh()
      }

      return .row(.column(Node(.list(list)).with(key: Key.LIST, height: TileAnimationPanel.LIST_HEIGHT),
                          .row(.button("Add") { [weak self] in self?.add() }.with(enabled: owner.document != nil),
                               .button("Remove") { [weak self] in self?.remove() }.with(enabled: current != nil)))
                     .with(width: TileAnimationPanel.LIST_WIDTH),
                  current.map { form($0).with(key: "\(chosen)", fills: true) } ??
                     .label("The tileset has no animations: water and flowers that move are made here.", .muted))
   }

   private func form(_ animation: JsonObject) -> Node
   {
      guard let data = owner.data else
      {
         return .column()
      }

      let key = TileAnimationEdits.tile_key(data)
      let has_targets = !TileAnimationEdits.targets(animation).isEmpty
      let period = TileAnimationEdits.period(of: animation).integer ?? 1
      let sheets = data.objects("sheets").compactMap { $0.text("name") }
      let words = TilesetCompiler.ON_SHIFT.map(\.word)

      return .column(
         .text("Name", animation.text("name") ?? "") { [weak self] in
            self?.set("name", .string($0.trimmingCharacters(in: .whitespaces)))
         },
         .text("First tile", animation.text(key) ?? animation.integer(key).map(String.init) ?? "")
            { [weak self] in self?.set_first($0, key) }
            .with(tip: "First replaced tile: \"sheet:index\", or for a fixed tileset its number counted from the " +
                       "placement's first tile", enabled: !has_targets),
         .number("Tiles", animation.integer("count") ?? 1, 1...TilesetCompiler.MAX_ANIMATION_TILES)
            { [weak self] in self?.set("count", .int($0)) },
         .choice("Frame sheet", sheets, animation.text("frames")) { [weak self] in self?.set("frames", .string($0)) },
         .number("Period", period, 1...TilesetCompiler.MAX_ANIMATION_PERIOD)
            { [weak self] in self?.set_period($0, animation) }.with(tip: "Screen frames each frame is shown"),
         .text("Phase", animation.integer("phase").map(String.init) ?? "", placeholder: TileAnimationPanel.AUTO)
            { [weak self] in self?.set_phase($0, period) }
            .with(tip: "Frames into the period when a map is entered (auto: the compiler spreads the map's " +
                       "animations over their periods)", enabled: !has_targets),
         .check("Start from the sheet's own tiles", animation["from_sheet"].flag == true)
            { [weak self] in self?.set("from_sheet", .bool($0)) }
            .with(tip: "No frame is uploaded when a map is entered: the tileset's own tiles show until the first " +
                       "frame change"),
         .choice("On a map shift", words, animation.text("on_shift") ?? words[0])
            { [weak self] in self?.set("on_shift", .string($0)) }
            .with(tip: "When the walker steps onto a connected map that runs it too: keep (runs on), reload (its " +
                       "tiles are reloaded) or restart (reloaded and started over)"),
         targets_view(data, animation, key),
         preview(data, animation))
   }

   private func targets_view(_ data: JsonObject, _ animation: JsonObject, _ key: String) -> Node
   {
      let targets = TileAnimationEdits.targets(animation)
      let width = TileAnimationPanel.NUMBER_WIDTH
      let columns = [DataTable.Column("First tile", .text), DataTable.Column("Offset", .text, width: width),
                     DataTable.Column("Phase", .text, width: width)]
      let rows = targets.map { target in
         [target.text(key) ?? target.integer(key).map(String.init) ?? "", String(target.integer("offset") ?? 0),
          target.integer("phase").map(String.init) ?? ""].map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, rows, selected: picked_target, select: { [weak self] in
         self?.picked_target = $0
         self?.refresh()
      }, commit: { [weak self] in self?.change_target($0, $1, $2, key, targets) })

      return .column(
         .check("Several targets (the frames stored once)", !targets.isEmpty) { [weak self] in self?.use_targets($0) },
         targets.isEmpty ? nil : Node(.table(table)).with(
            key: Key.TARGETS, tip: "First tile: \"sheet:index\" (a fixed tileset: a tile of its placement); offset: " +
               "the frame it shows while target 0 shows frame 0; phase: frames into the period at map entry (empty: " +
               "the animation's)", height: TileAnimationPanel.TARGETS_HEIGHT),
         .row(.button("Add target") { [weak self] in self?.add_target(animation) }
                 .with(tip: "Another tile range showing the same frames"),
              .button("Remove target") { [weak self] in self?.remove_target() }.with(enabled: picked_target != nil)))
   }

   private func preview(_ data: JsonObject, _ animation: JsonObject) -> Node
   {
      guard let pictures = owner.pictures, let compiled else
      {
         return .label("The tileset does not compile", .muted)
      }

      let first = (TileAnimationEdits.targets(animation).first ?? animation).integer("at") ?? 0
      let bank = FixedTilesetEdits.place(data) == nil ? nil : FixedTilesetEdits.bank(data, of_tile: first)
      let now = time
      let count = compiled.frames.count
      let shown = TilesetPictures.frames(compiled, at: now).map(String.init).joined(separator: " ")
      let image = pictures.targets(compiled, frame_sheet: animation.text("frames") ?? "", bank: bank, at: now)

      return .column(
         .label("\(count) frames, offsets 0-\(count - 1); the targets of the tileset save " +
                "\(pictures.tileset.saved_by_targets) bytes of ROM", .muted),
         image.map { Node(.picture(PixelPicture($0, zoom: TileAnimationPanel.PREVIEW_ZOOM))).with(key: Key.PREVIEW) },
         .row(.button(started == nil ? "Play" : "Pause")
              { [weak self] in
                 if self?.started == nil
                 {
                    self?.play()
                 }
                 else
                 {
                    self?.stop()
                    self?.refresh()
                 }
              },
              .label("display frame \(now): frames \(shown)", .muted)))
   }
}
