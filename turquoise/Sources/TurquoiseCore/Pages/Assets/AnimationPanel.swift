import Foundation

/// The sprites: their frames, animations and playback. A direction grid is shown by a view of its own (`GridPanel`).
final class AnimationPanel: AssetPanel
{
   enum Key
   {
      static let SPRITES = "sprites"
      static let STEPS = "steps"
   }

   /// The columns of the steps.
   private enum Column
   {
      static let DURATION = 1
      static let FLIPS = 3
   }

   /// How a step is mirrored, by the engine's numbers.
   private static let FLIPS = ["none", "horizontal", "vertical", "both"]
   private static let LIST_WIDTH = 220.0
   private static let PLAYER_WIDTH = 320.0
   private static let ROW_HEIGHT = 52.0
   private static let NUMBER_WIDTH = 110.0
   private static let NEW_KEY = "sprite:NEW SPRITE"
   private static let NEW_GRID_KEY = "sprite:NEW NPC"
   private static let KEY_START = "sprite:"
   private static let NEW_SIZE = (w: 32, h: 32)
   private static let IMAGE_ENDINGS = ["png", "bmp", "gif", "jpg", "jpeg"]
   private static let SHEET_ENDINGS = ["png"]

   /// Entries of a step table.
   private static let TABLE_ENTRIES = ["First stand", "Second stand", "After the second", "After the first"]

   private var key: String?
   private var animation = 0
   private var picked: Set<Int> = []
   private var duration = SpriteEdits.DEFAULT_DURATION
   private let player = SpritePlayer()
   private lazy var grid = GridPanel(self)

   override init(_ workspace: AssetWorkspace)
   {
      super.init(workspace)
      grid.on_status = { [weak self] in self?.say($0) }
   }

   override var inner_panels: [Panel] { [player, grid] }

   /// The sprite being edited, or nil.
   var sprite: JsonObject? { key.flatMap(project.find) }

   /// Its key.
   var sprite_key: String { key ?? "" }

   private var rows: [Int] { picked.sorted() }

   override func leave()
   {
      player.stop()
      grid.stop()
   }

   // -- the sprites --------------------------------------------------------------------------------------------------

   private func pick(_ next: String?)
   {
      player.stop()
      grid.stop()
      (key, animation, picked) = (next, 0, [])
      refresh()
   }

   private func add()
   {
      var size = AnimationPanel.NEW_SIZE
      var new = AnimationPanel.NEW_KEY
      let names = SpriteEdits.SIZES.map(ImageImportForm.name)

      let form = FormPanel { form in
         .column(.text("Key", new) { new = $0.trimmed },
                 .choice("Size", names, ImageImportForm.name(size)) { [weak form] name in
                    size = SpriteEdits.SIZES.first { ImageImportForm.name($0) == name } ?? size
                    form?.refresh()
                 })
      }

      if host.show_form("New sprite", form, action: "Add"), !new.isEmpty,
         change("New sprite", { try SpriteEdits.add_sprite(project, new, size.w, size.h) })
      {
         pick(new)
      }
   }

   private func add_grid()
   {
      if let new = ask("New direction grid", start: AnimationPanel.NEW_GRID_KEY),
         change("New grid sprite", { try GridEdits.add_grid(project, new, GridEdits.NEW_SIZE.w, GridEdits.NEW_SIZE.h) })
      {
         pick(new)
      }
   }

   private func rename()
   {
      if let key, let new = ask("Rename sprite", start: key), new != key,
         change("Rename sprite", { try project.rename(key, to: new) })
      {
         self.key = new
         refresh()
      }
   }

   private func delete()
   {
      if let key, change("Delete sprite", { try project.remove(key) })
      {
         pick(nil)
      }
   }

   // -- images -------------------------------------------------------------------------------------------------------

   /// A file's name without its ending.
   private static func stem(_ path: String) -> String { SpriteEdits.without_ending(Files.name(of: path)) }

   /// Asks for images, in the order of the numbers in their names.
   private func ask_images(_ title: String) -> [(name: String, image: PixelImage)]
   {
      let paths = host.open_files(FileQuestion(title, AnimationPanel.IMAGE_ENDINGS)).sorted {
         Files.name(of: $0).localizedStandardCompare(Files.name(of: $1)) == .orderedAscending
      }
      var images: [(name: String, image: PixelImage)] = []

      let is_read = attempt(title)
      {
         images = try paths.map { (AnimationPanel.stem($0), try host.read_image($0)) }
      }

      return is_read ? images : []
   }

   private func add_from_images()
   {
      let images = ask_images("Images for a new sprite")

      guard let first = images.first else
      {
         return
      }

      // "walk_01" becomes "sprite:WALK".
      let numbered = first.name.replacingOccurrences(of: "[_\\-\\s]*[0-9]+$", with: "", options: .regularExpression)
      let name = numbered.isEmpty ? "NEW SPRITE" : numbered.replacingOccurrences(of: "_", with: " ").uppercased()
      let size = SpriteEdits.smallest_size(first.image.w, first.image.h)
      let form = ImageImportForm(new: ImageImportForm.NewSprite(key: AnimationPanel.KEY_START + name, size: size))

      guard host.show_form(AnimationPanel.title(images.count), form, action: "Import"), let new = form.new else
      {
         return
      }

      let is_done = change("New sprite from images")
      {
         try SpriteEdits.add_sprite(project, new.key, new.size.w, new.size.h)
         try SpriteEdits.add_images(project, new.key,
                                    images.map { form.steps.prepare($0.image, new.size.w, new.size.h) },
                                    at: nil, duration: form.duration, names: images.map(\.name))
      }

      if is_done
      {
         pick(new.key)
      }
   }

   private static func title(_ count: Int) -> String { "Import \(count) image\(count == 1 ? "" : "s")" }

   private func import_images()
   {
      guard let key, let size = size else
      {
         add_from_images()
         return
      }

      let images = ask_images("Import frames")
      let form = ImageImportForm()

      if !images.isEmpty, host.show_form(AnimationPanel.title(images.count), form, action: "Import")
      {
         change_steps("Import frames")
         {
            Set(try SpriteEdits.add_images(project, key, images.map { form.steps.prepare($0.image, size.w, size.h) },
                                           animation: animation, at: rows.last.map { $0 + 1 }, duration: form.duration,
                                           names: images.map(\.name)))
         }
      }
   }

   private func replace_image()
   {
      guard let key, let sprite, let size, let row = rows.first,
            let steps = try? SpriteEdits.steps(sprite, animation), steps.indices.contains(row),
            let new = ask_images("Replace frame image").first else
      {
         return
      }

      let form = ImageImportForm(has_duration: false)

      if host.show_form(AnimationPanel.title(1), form, action: "Import")
      {
         change("Replace image")
         {
            try SpriteEdits.replace_image(project, key, frame: steps[row].number,
                                          form.steps.prepare(new.image, size.w, size.h), name: new.name)
         }
      }
   }

   private func import_sheet()
   {
      if let key, let path = host.open_file(FileQuestion("Indexed sheet", AnimationPanel.SHEET_ENDINGS))
      {
         change_steps("Indexed sheet") { Set(try SpriteEdits.add_sheet(project, key, path, animation: animation)) }
      }
   }

   private var size: (w: Int, h: Int)?
   {
      guard let w = sprite?.integer("width"), let h = sprite?.integer("height") else
      {
         return nil
      }

      return (w, h)
   }

   // -- the steps ----------------------------------------------------------------------------------------------------

   /// Runs a change that says which steps are picked after it.
   private func change_steps(_ label: String, _ work: () throws -> Set<Int>)
   {
      var next = picked

      if change(label, { next = try work() })
      {
         picked = next
         refresh()
      }
   }

   private func change_picked(_ label: String, _ work: (String, [Int]) throws -> Set<Int>)
   {
      if let key, !picked.isEmpty
      {
         change_steps(label) { try work(key, rows) }
      }
   }

   private func pick_steps(_ next: Set<Int>)
   {
      picked = next

      if let sprite, let row = rows.first,
         let steps = try? SpriteEdits.steps(sprite, animation), steps.indices.contains(row)
      {
         duration = max(1, steps[row].ticks)
      }

      refresh()
   }

   private func commit(_ row: Int, _ column: Int, _ text: String)
   {
      if column == Column.DURATION
      {
         guard let frames = Int(text.trimmed), (1...SpriteEdits.MAX_DURATION).contains(frames) else
         {
            say("Durations are 1-\(SpriteEdits.MAX_DURATION) display frames")
            refresh()
            return
         }

         change_steps("Set duration")
         {
            try SpriteEdits.set_durations(project, sprite_key, [row], frames, animation: animation)
            return [row]
         }
      }
      else if column == Column.FLIPS, let flips = AnimationPanel.FLIPS.firstIndex(of: text)
      {
         // The picked steps follow when the row is one of them.
         let rows = picked.contains(row) ? rows : [row]
         change_steps("Mirror steps")
         {
            try SpriteEdits.set_flips(project, sprite_key, rows, flips, animation: animation)
            return Set(rows)
         }
      }
   }

   private func set_table(_ table: [Int]?)
   {
      if table != sprite.flatMap(SpriteEdits.step_table)?.compactMap(\.integer)
      {
         change("Step table") { try SpriteEdits.set_step_table(project, sprite_key, table) }
      }
   }

   private func pick_animation(_ next: Int)
   {
      (animation, picked) = (next, [])
      refresh()
   }

   private func add_animation()
   {
      var added = animation

      if change("Add animation", { added = try SpriteEdits.add_animation(project, sprite_key, copy_of: animation) })
      {
         pick_animation(added)
      }
   }

   private func remove_animation()
   {
      if change("Remove animation", { try SpriteEdits.remove_animation(project, sprite_key, animation) })
      {
         pick_animation(max(0, animation - 1))
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      let next = AssetPanel.kept(key, in: project.keys(SpriteEdits.KIND))

      if next != key
      {
         (key, animation, picked) = (next, 0, [])
      }

      let list = EntryList(entries(SpriteEdits.KIND), selected: key) { [weak self] in self?.pick($0) }
      let has = key != nil

      let left = Node.column(
         .label("Sprites"),
         Node(.list(list)).with(key: Key.SPRITES, fills: true),
         .row(.button("New...") { [weak self] in self?.add() }.with(key: "New sprite", tip: "Add an empty sprite"),
              .button("From images...") { [weak self] in self?.add_from_images() }
                 .with(tip: "Create a sprite from bitmap files")),
         .button("New direction grid...") { [weak self] in self?.add_grid() }
            .with(tip: "A sprite whose frames are a grid: columns down, up, left (right mirrors left), one row per " +
                       "named frame"),
         .row(.button("Rename...") { [weak self] in self?.rename() }.with(enabled: has),
              .button("Delete") { [weak self] in self?.delete() }.with(enabled: has)))

      return .split(is_horizontal: true, left.with(width: AnimationPanel.LIST_WIDTH), content().with(fills: true))
   }

   private func content() -> Node
   {
      guard let sprite else
      {
         return .label("No sprite. Use New... or From images...", .muted)
      }

      if GridEdits.is_grid(sprite)
      {
         player.stop()
         return Node(.embedded(grid)).with(key: "grid \(sprite_key)")
      }

      let animations = max(1, sprite.objects("animations").count)
      animation = min(animation, animations - 1)
      let report = workspace.reports[sprite_key]
      let images = images(sprite, report)

      // The panel shows what the step list can't say below the settings; the player gets the same steps.
      let steps = sprite.objects("frames").isEmpty ? [] : (try? SpriteEdits.steps(sprite, animation)) ?? []
      picked = picked.filter(steps.indices.contains)
      let settings = sprite.objects("animations").dropFirst(animation).first
      player.show(SpriteEdits.timeline(steps), images, loops: settings?["loop"].flag ?? true)
      player.rest(at: steps.prefix(rows.first ?? 0).reduce(0) { $0 + $1.ticks })

      let middle = Node.column(
         properties(sprite, animations: animations, loops: settings?["loop"].flag ?? true),
         colors(report),
         report?.error.map { .label($0, .error) },
         table(steps, images, sprite).with(key: Key.STEPS, fills: true),
         step_buttons())
      return .split(is_horizontal: true, middle.with(fills: true),
                    Node(.embedded(player)).with(width: AnimationPanel.PLAYER_WIDTH))
   }

   /// The frames as the game shows them while they compile, else the imported images.
   private func images(_ sprite: JsonObject, _ report: AssetReport?) -> [PixelImage?]
   {
      let frames = sprite.objects("frames")

      if let compiled = report?.sprite, compiled.frames.count == frames.count
      {
         return compiled.frames.map { $0.painted(compiled.colors.map(\.expanded)) }
      }

      return frames.map { $0.text("image").flatMap(project.image) }
   }

   /// The compiled palette.
   private func colors(_ report: AssetReport?) -> Node?
   {
      return report?.sprite.map { PaletteStrip.node($0.colors.map(\.expanded)) }
   }

   private func properties(_ sprite: JsonObject, animations: Int, loops: Bool) -> Node
   {
      let names = SpriteEdits.SIZES.map(ImageImportForm.name)
      let streams = sprite["stream"].flag == true
      let used = SpriteEdits.tiles_used(sprite)
      let frames = sprite.objects("frames").count

      let first = Node.row(
         .choice("Size", names, size.map(ImageImportForm.name)) { [weak self] name in self?.resize(name) },
         .choice("Animation", (0..<animations).map(String.init), String(animation)) { [weak self] in
            self?.pick_animation(Int($0) ?? 0)
         },
         .button("+") { [weak self] in self?.add_animation() }.with(tip: "Add an animation (copy of this one)"),
         .button("-") { [weak self] in self?.remove_animation() }.with(tip: "Remove this animation"),
         .check("Loop", loops) { [weak self] in self?.set_loop($0) })

      return .column(first, walk_settings(sprite, streams: streams),
                     .label("\(frames) frames, \(used)/\(project.slot_tiles) tiles" +
                            (streams ? " (streamed: one frame)" : "")))
   }

   private func set_loop(_ loops: Bool)
   {
      change("Loop") { try SpriteEdits.set_loop(project, sprite_key, loops, animation: animation) }
   }

   /// The settings of imported sprites: streaming, and the step table of the walk.
   private func walk_settings(_ sprite: JsonObject, streams: Bool) -> Node
   {
      let table = SpriteEdits.step_table(sprite)?.map { $0.integer ?? 0 }
      let values = AnimationPanel.TABLE_ENTRIES.indices.map { table?.dropFirst($0).first ?? 0 }

      let entries = zip(AnimationPanel.TABLE_ENTRIES, values).enumerated().map { index, entry in
         Node.number(entry.0, entry.1, 0...SpriteEdits.MAX_STEPS) { [weak self] value in
            var next = values
            next[index] = value
            self?.set_table(next)
         }
      }

      let stream = Node.check("Streamed", streams) { [weak self] is_on in
         self?.change("Stream") { try self.map { try SpriteEdits.set_stream($0.project, $0.sprite_key, is_on) } }
      }.with(tip: "Only the frame shown is in the sprite slot's tiles (uploaded when it changes), so the frames " +
                  "together may use more tiles than a slot holds; one frame must fit")

      let has_table = Node.check("Step table", table != nil) { [weak self] is_on in
         self?.set_table(is_on ? values : nil)
      }.with(tip: "The walk animations pause on one of two standing entries between steps and a new step starts " +
                  "after " +
                  "the other one, so the feet alternate")

      return .row([stream, has_table] + (table == nil ? [] : entries))
   }

   private func resize(_ name: String)
   {
      if let next = SpriteEdits.SIZES.first(where: { ImageImportForm.name($0) == name }),
         size.map({ $0 != next }) == true
      {
         change("Resize sprite") { try SpriteEdits.resize(project, sprite_key, next.w, next.h) }
      }
   }

   private func table(_ steps: [SpriteStep], _ images: [PixelImage?], _ sprite: JsonObject) -> Node
   {
      let columns = [DataTable.Column("Frame"), DataTable.Column("Duration (frames)", .text,
                                                                 width: AnimationPanel.NUMBER_WIDTH),
                     DataTable.Column("ms", width: AnimationPanel.NUMBER_WIDTH),
                     DataTable.Column("Mirrored", .choice(AnimationPanel.FLIPS), width: AnimationPanel.NUMBER_WIDTH)]
      let frames = sprite.objects("frames")

      let rows = steps.map { step -> [DataTable.Cell] in
         let number = step.number
         let source = frames.indices.contains(number) ? frames[number].text("image") ?? "shapes" : "?"
         let flips = (step.flips.integer ?? 0) & (AnimationPanel.FLIPS.count - 1)
         return [DataTable.Cell("frame \(number)  \(source)",
                                image: images.indices.contains(number) ? images[number] : nil),
                 DataTable.Cell(step.duration.words), DataTable.Cell(String(DisplayClock.milliseconds(step.ticks))),
                 DataTable.Cell(AnimationPanel.FLIPS[flips])]
      }

      var table = DataTable(columns, rows, selected: self.rows.first,
                            commit: { [weak self] in self?.commit($0, $1, $2) })
      table.picked = picked
      table.pick = { [weak self] in self?.pick_steps($0) }
      table.row_height = AnimationPanel.ROW_HEIGHT
      return Node(.table(table))
   }

   private func step_buttons() -> Node
   {
      let has = !picked.isEmpty

      return .column(
         .row(.button("Import images...") { [weak self] in self?.import_images() }
                 .with(tip: "Add bitmap files as new frames"),
              .button("Replace image...") { [weak self] in self?.replace_image() }
                 .with(tip: "New bitmap for the selected step's frame", enabled: has),
              .button("Indexed sheet...") { [weak self] in self?.import_sheet() }
                 .with(tip: "Add every frame of a palette PNG of frames of the sprite's size, its palette indices " +
                            "used " +
                            "as they are (imported sprites; the sprite needs a palette of its own)")),
         .row(.button("Duplicate") { [weak self] in
                 self?.change_picked("Duplicate steps") {
                    Set(try SpriteEdits.duplicate_steps(self!.project, $0, $1, animation: self!.animation))
                 }
              }.with(tip: "Repeat the selected steps (no new tiles)", enabled: has),
              .button("Remove") { [weak self] in
                 self?.change_picked("Remove steps") {
                    try SpriteEdits.remove_steps(self!.project, $0, $1, animation: self!.animation)
                    return [max(0, $1[0] - 1)]
                 }
              }.with(key: "Remove steps", enabled: has),
              .button("Up") { [weak self] in self?.move(by: -1) }.with(enabled: has),
              .button("Down") { [weak self] in self?.move(by: 1) }.with(enabled: has)),
         .row(.number("Selected steps show for", duration, 1...SpriteEdits.MAX_DURATION) { [weak self] frames in
                 self?.duration = frames
                 self?.refresh()
              },
              .label("frames"),
              .button("Apply") { [weak self] in self?.apply_duration() }.with(enabled: has)))
   }

   private func move(by step: Int)
   {
      change_picked("Move steps") { Set(try SpriteEdits.move_steps(project, $0, $1, by: step, animation: animation)) }
   }

   private func apply_duration()
   {
      change_picked("Set duration")
      {
         try SpriteEdits.set_durations(project, $0, $1, duration, animation: animation)
         return Set($1)
      }
   }
}
