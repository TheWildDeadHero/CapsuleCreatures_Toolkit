/// Door animations: how many cells a door has, what its frames draw, how it opens and closes, and how it looks on a
/// map.
final class DoorsPanel: AssetPanel
{
   enum Key
   {
      static let DOORS = "doors"
      static let ENTRIES = "door entries"
      static let PREVIEW = "door preview"

      /// The key of a movement's part, like "open steps" or "close play".
      static func steps(_ movement: String) -> String { movement + " steps" }
      static func add(_ movement: String) -> String { movement + " add" }
      static func remove(_ movement: String) -> String { movement + " remove" }
      static func play(_ movement: String) -> String { movement + " play" }
   }

   private static let LIST_WIDTH = 200.0
   private static let FORM_WIDTH = 560.0
   private static let STEPS_HEIGHT = 200.0
   private static let ZOOM = 4
   private static let MAX_CELL = 16383
   private static let NEW_KEY = "door:NEW DOOR"
   private static let ALONE = "(the door alone)"
   private static let PNG = ["png"]
   private static let JSON = ["json"]

   private var key: String?

   // What is being looked at.
   private var world: World?
   private var worlds: [String] = []
   private var wants_world = true
   private var map_name: String?
   private var cell = Cell(0, 0)
   private var place = ""

   /// The door and world the place was looked up for.
   private var located: (key: String?, world: String?) = (nil, nil)

   /// The frame shown: nil inside is the closed door; no value is the last frame.
   private var frame: Int??
   private var entry_frame = 0
   private var steps_picked: [String: Int] = [:]

   private let playback = Playback()
   private var played: [Int?] = []

   private var sounds: (state: String, found: DoorSounds)?

   private var asset: JsonObject? { key.flatMap(project.find) }

   private var compiled: Result<CompiledDoor, DocumentError>?
   {
      return asset.map { door in
         let report = project.compile(door)

         if report.error == nil, case .door(let made) = report.compiled
         {
            return .success(made)
         }

         return .failure(DocumentError(report.error ?? ""))
      }
   }

   private var made: CompiledDoor? { try? compiled?.get() }

   override func appear()
   {
      // Scripts and worlds may have changed since.
      sounds = nil
      worlds = GameFiles.worlds(for: project.document.path)
   }

   override func leave()
   {
      playback.stop()
      super.leave()
   }

   private func pick(_ next: String?)
   {
      playback.stop()
      key = next
      (frame, entry_frame, steps_picked) = (nil, 0, [:])
      refresh()
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   @discardableResult
   private func edit(_ label: String, _ work: (_ key: String) throws -> Void) -> Bool
   {
      return key.map { key in change(label) { try work(key) } } ?? false
   }

   private func set(_ name: String, _ value: Json)
   {
      if let asset, asset[name] != value
      {
         edit("Door") { try DoorEdits.set(project, $0, [(name, value)]) }
      }
   }

   private func add()
   {
      if let name = ask("New door", start: DoorsPanel.NEW_KEY), change("New door", { try DoorEdits.add(project, name) })
      {
         pick(name)
      }
   }

   private func rename()
   {
      if let key, let name = ask("Rename door", start: key), edit("Rename door", { try project.rename($0, to: name) })
      {
         pick(name)
      }
   }

   private func delete()
   {
      if edit("Delete door", { try project.remove($0) })
      {
         pick(nil)
      }
   }

   private func choose_sheet()
   {
      if let path = host.open_file(FileQuestion("Indexed door sheet", DoorsPanel.PNG))
      {
         edit("Door sheet") { try DoorEdits.set_sheet(project, $0, from: path) }
      }
   }

   private func set_sound(_ movement: String, _ text: String)
   {
      let sounds = asset?.child(DoorEdits.SOUNDS)?.copy() ?? JsonObject()
      sounds[movement] = .string(text.trimmed)
      set(DoorEdits.SOUNDS, .object(JsonObject(sounds.entries.filter { $1.is_truthy })))
   }

   private func set_entry(_ row: Int, _ slot: Int, _ text: String)
   {
      guard let layers = asset.map(DoorEdits.layers) else
      {
         return
      }

      edit("Door entry")
      {
         try DoorEdits.set_entry(project, $0, frame: entry_frame, cell: row / layers, layer: row % layers, slot: slot,
                                 DoorEntry.parse(text))
      }
   }

   // -- steps --------------------------------------------------------------------------------------------------------

   private func set_steps(_ movement: String, _ steps: [[Json]])
   {
      edit("Door steps")
      {
         try DoorEdits.set_steps(project, $0, movement, .array(JsonArray(steps.map { .array(JsonArray($0)) })))
      }
   }

   private func type_step(_ movement: String, _ row: Int, _ column: Int, _ text: String)
   {
      let word = text.trimmed
      let is_closed = column == 0 && word == DoorCompiler.CLOSED

      guard var steps = asset.map({ DoorEdits.steps($0, movement) }),
            let value = is_closed ? Json.string(word) : Int(word).flatMap({ $0 < 0 ? nil : .int($0) }) else
      {
         say("The frame of a step is a number or \(DoorCompiler.CLOSED); its ticks a number")
         refresh()
         return
      }

      steps[row][column] = value
      set_steps(movement, steps)
   }

   /// Adds the last step once more.
   private func add_step(_ movement: String)
   {
      let steps = asset.map { DoorEdits.steps($0, movement) } ?? []
      set_steps(movement, steps + [steps.last ?? DoorEdits.closed_step()])
   }

   private func remove_step(_ movement: String)
   {
      if var steps = asset.map({ DoorEdits.steps($0, movement) }), let row = steps_picked[movement],
         steps.indices.contains(row)
      {
         steps.remove(at: row)
         set_steps(movement, steps)
      }
   }

   private func set_reversed(_ is_on: Bool)
   {
      guard let steps = asset.map({ DoorEdits.steps($0, DoorEdits.CLOSE) }) else
      {
         return
      }

      let own = Json.array(JsonArray(steps.map { .array(JsonArray($0)) }))
      edit("Door close")
      {
         try DoorEdits.set_steps(project, $0, DoorEdits.CLOSE, is_on ? .string(DoorCompiler.REVERSED) : own)
      }
   }

   private func play(_ movement: String)
   {
      played = asset.map { DoorEdits.timeline($0, movement) } ?? []
      playback.start(host) { [weak self] in self?.follow() }
      follow()
   }

   /// Shows the frame whose time it is; the last one stays.
   private func follow()
   {
      let next = playback.frame

      if next >= played.count
      {
         playback.stop()
      }

      if let last = played.indices.last
      {
         frame = .some(played[min(next, last)])
      }

      refresh()
   }

   // -- where it is shown --------------------------------------------------------------------------------------------

   /// Opens the game's world and finds the door on it when either is another one than before.
   private func prepare()
   {
      key = AssetPanel.kept(key, in: project.keys(DoorEdits.KIND))

      if world == nil, wants_world, let path = worlds.first
      {
         open_world(path)
      }

      let path = world?.file.path

      if located.key != key || located.world != path
      {
         located = (key, path)
         locate()
      }
   }

   private func open_world(_ path: String?)
   {
      (world, map_name, place) = (nil, nil, "")
      wants_world = path != nil

      guard let path else
      {
         return
      }

      do
      {
         let opened = try World.open(path)
         (world, map_name) = (opened, opened.map_names.first)
         worlds += worlds.contains(path) ? [] : [path]
      }
      catch
      {
         wants_world = false
         place = "Can't open \(path): \(words(for: error))"
      }
   }

   private func locate()
   {
      guard let world, let key else
      {
         return
      }

      if let found = (try? DoorPlaces.first(world, key, on: map_name)) ?? nil
      {
         map_name = found.map
         show(found.place)
      }
      else
      {
         place = "No map of this world has \(key) (bind it on the World page, or give a warp the door): pick a map " +
                 "and " +
                 "a cell"
      }
   }

   private func show(_ found: DoorPlaces.Place)
   {
      cell = found.cell
      place = "\(map_name ?? "") \(cell.x), \(cell.y): \(found.reason)"
   }

   /// Moves to the first cell of the map with the door.
   private func find_cell(is_quiet: Bool)
   {
      guard let world, let map_name, let key else
      {
         return
      }

      if let found = (try? DoorPlaces.on(world, map_name, key))?.first
      {
         show(found)
      }
      else if !is_quiet
      {
         say("No cell of \(map_name) has \(key)")
      }

      refresh()
   }

   private func browse_world()
   {
      if let path = host.open_file(FileQuestion("Preview on a world", DoorsPanel.JSON))
      {
         open_world(path)
         refresh()
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   private func number(_ label: String, _ value: Int, _ range: ClosedRange<Int>, _ title: String,
                       _ work: @escaping (AssetProject, String, Int) throws -> Void) -> Node
   {
      return .number(label, value, range)
      { [weak self] next in
         if let self, next != value
         {
            self.edit(title) { try work(self.project, $0, next) }
         }
      }
   }

   private func tiles_form(_ door: JsonObject) -> Node
   {
      let has_tiles = DoorEdits.has_tiles(door)
      let sheet = door.child("sheet")
      let size = sheet?.array("size")?.integers ?? []
      let drawn = size.count > 1 ? "Shapes, \(size[0]) x \(size[1])" : "Shapes"
      let source = sheet?.text("image").map { "\($0) (its pixels are indices into the map's banks)" } ?? drawn
      let is_at_end = door.get(DoorEdits.LOAD_AT, missing: .string(DoorCompiler.AT_END)) == .string(DoorCompiler.AT_END)
      let load_at = door.integer(DoorEdits.LOAD_AT) ?? made?.look.load_at ?? 0

      return .column(
         .row(Node.label(has_tiles ? source : "A door of map entries has no sheet", .muted).with(fills: true),
              Node.button("Indexed sheet...") { [weak self] in self?.choose_sheet() }
                 .with(tip: "A palette PNG of the frames, one after another in reading order; its pixels are indices " +
                            "into the map's bank each entry names")),
         .row(Node.number("Tiles per frame", door.integer(DoorEdits.FRAME_TILES) ?? 1, 1...DoorCompiler.MAP_TILES)
              { [weak self] in
                 self?.set(DoorEdits.FRAME_TILES, .int($0))
              }.with(enabled: has_tiles),
              Node.check("Load at the end of the map's tiles", is_at_end) { [weak self] in
                 self?.set(DoorEdits.LOAD_AT, $0 ? .string(DoorCompiler.AT_END) : .int(load_at))
              }.with(enabled: has_tiles),
              Node.number("Load at", load_at, 0...DoorCompiler.MAP_TILES - 1) { [weak self] in
                 self?.set(DoorEdits.LOAD_AT, .int($0))
              }.with(tip: "The map tile the frames load at", enabled: has_tiles && !is_at_end)))
   }

   private func sound(_ label: String, _ door: JsonObject, _ movement: String, _ known: DoorSounds) -> Node
   {
      return .text(label, door.child(DoorEdits.SOUNDS)?.text(movement) ?? "", names: known.keys.sorted(),
                   placeholder: "none") { [weak self] in self?.set_sound(movement, $0) }
   }

   private func known_sounds() -> DoorSounds
   {
      let state = "\(project.document.path) \(project.document.revision)"

      if let sounds, sounds.state == state
      {
         return sounds.found
      }

      let found = DoorSounds(project)
      sounds = (state, found)
      return found
   }

   private func form(_ door: JsonObject) -> Node
   {
      let (w, h) = DoorEdits.size(door)
      let known = known_sounds()
      var error: String?

      if case .failure(let problem) = compiled
      {
         error = words(for: problem)
      }

      let show = Node.choice("Frames show as", DoorEdits.Show.ALL, DoorEdits.show(door))
      { [weak self] next in
         if let self
         {
            self.edit("Door frames") { try DoorEdits.set_show(self.project, $0, next) }
         }
      }

      return .column(
         .row(number("Cells across", w, 1...DoorCompiler.MAX_CELLS, "Door cells") {
                 try DoorEdits.set_size($0, $1, w: $2, h: h)
              },
              number("Cells down", h, 1...DoorCompiler.MAX_CELLS, "Door cells") {
                 try DoorEdits.set_size($0, $1, w: w, h: $2)
              },
              .label("The door stands on its bottom-left cell", .muted)),
         .row(number("Map layers", DoorEdits.layers(door), 1...DoorCompiler.MAX_LAYERS, "Door layers") {
                 try DoorEdits.set_layers($0, $1, $2)
              },
              show.with(tip: "tiles: the frames' tiles load into the map's tile area and the entries draw them; " +
                             "override: each frame is the cells' own map entries"),
              Node.choice("Exit", GridCompiler.DIRECTIONS, door.text(DoorEdits.EXIT) ?? GridCompiler.DIRECTIONS[0])
              { [weak self] in
                 self?.set(DoorEdits.EXIT, .string($0))
              }.with(tip: "The direction someone who arrives on the door walks out")),
         tiles_form(door),
         sound("Open sound", door, DoorEdits.OPEN, known),
         sound("Close sound", door, DoorEdits.CLOSE, known),
         .column(known.problems(door).map { .label($0, .warning) }),
         error.map { .label($0, .error) })
   }

   private func entries_view(_ door: JsonObject) -> Node
   {
      let ((w, h), layers) = (DoorEdits.size(door), DoorEdits.layers(door))
      let has_tiles = DoorEdits.has_tiles(door)
      let frames = max(1, made?.look.frames ?? 1)
      entry_frame = has_tiles ? 0 : min(entry_frame, frames - 1)

      let rows = (0..<max(0, w * h * layers)).map { row -> [DataTable.Cell] in
         let (cell, layer) = (row / layers, row % layers)
         let entries = DoorEdits.SLOTS.indices.map {
            DoorEdits.entry(door, frame: entry_frame, cell: cell, layer: layer, slot: $0).map(DoorEntry.text)
         }
         return [DataTable.Cell("cell \(cell % w), \(cell / w) layer \(layer)")] +
                entries.map { DataTable.Cell($0 ?? DoorEntry.UNREADABLE) }
      }

      let table = DataTable([.init("Cell")] + DoorEdits.SLOTS.map { .init($0, .text) }, rows, commit:
      { [weak self] row, column, text in
         self?.set_entry(row, column - 1, text)
      })

      return .column(
         .row(.label("Entries of each cell (top row first) and layer"),
              has_tiles ? nil : .number("Entries of frame", entry_frame, 0...frames - 1) { [weak self] in
                 self?.entry_frame = $0
                 self?.refresh()
              }),
         Node(.table(table)).with(key: Key.ENTRIES,
                                  tip: "tK: frame tile K; pB: palette bank B; h, v, hv: flipped; or a map entry " +
                                       "(0x...)",
                                  fills: true)).with(fills: true)
   }

   private func steps_view(_ door: JsonObject, _ movement: String) -> Node
   {
      let is_reversed = movement == DoorEdits.CLOSE && DoorEdits.is_reversed(door)
      let steps = DoorEdits.steps(door, movement)
      let rows = steps.map { step in [step.first, step.last].map { DataTable.Cell($0?.words ?? "") } }
      let input = is_reversed ? DataTable.Input.fixed : .text
      let picked = steps_picked[movement].flatMap { steps.indices.contains($0) ? $0 : nil }

      let table = DataTable([.init("Frame", input), .init("Ticks", input)], rows, selected: picked, select:
      { [weak self] in
         self?.steps_picked[movement] = $0
         self?.refresh()
      }, commit: { [weak self] in self?.type_step(movement, $0, $1, $2) })

      return Node.column(
         .label(movement == DoorEdits.OPEN ? "Open" : "Close"),
         Node(.table(table)).with(key: Key.steps(movement),
                                  tip: "Frame: a number, or \"\(DoorCompiler.CLOSED)\"; ticks: the display frames it " +
                                       "shows",
                                  fills: true),
         .row(Node.button("Add step") { [weak self] in self?.add_step(movement) }
                 .with(key: Key.add(movement), enabled: !is_reversed),
              Node.button("Remove step") { [weak self] in self?.remove_step(movement) }
                 .with(key: Key.remove(movement), enabled: !is_reversed && picked != nil),
              Node.button("Play") { [weak self] in self?.play(movement) }
                 .with(key: Key.play(movement), tip: "Play it at the console's speed")),
         movement == DoorEdits.OPEN ? nil : .check("Close: the open steps reversed", is_reversed) { [weak self] in
            self?.set_reversed($0)
         }).with(fills: true)
   }

   // -- the preview --------------------------------------------------------------------------------------------------

   private func world_name(_ path: String) -> String
   {
      return Files.name(of: Files.folder(of: path)) + "/" + Files.name(of: path)
   }

   private func picture(_ door: CompiledDoor) -> PixelImage
   {
      let shown = frame ?? (door.look.frames - 1)
      let map = map_name.flatMap { world?.compiled_map($0).value }
      return map.map { DoorPicture.on($0, at: cell, door, shown) } ?? DoorPicture.alone(door, shown)
   }

   private func number(_ label: String, _ value: Int, _ set: @escaping (DoorsPanel, Int) -> Void) -> Node
   {
      return .number(label, value, -DoorsPanel.MAX_CELL...DoorsPanel.MAX_CELL)
      { [weak self] next in
         self.map { set($0, next) }
         self?.refresh()
      }
   }

   private var preview_view: Node
   {
      let names = [DoorsPanel.ALONE] + worlds.map(world_name)
      let chosen = world.flatMap { worlds.firstIndex(of: $0.file.path) }.map { $0 + 1 } ?? 0
      let frames = [DoorCompiler.CLOSED] + (0..<(made?.look.frames ?? 1)).map(String.init)
      let shown = frame.map { $0.map(String.init) ?? DoorCompiler.CLOSED } ?? frames.last

      return Node.column(
         .row(Node(.choice(Choice(label: "World", options: names, selected: chosen) { [weak self] in
                 self?.open_world($0 == 0 ? nil : self?.worlds[$0 - 1])
                 self?.refresh()
              })).with(fills: true),
              Node.button("Browse...") { [weak self] in self?.browse_world() }.with(tip: "Preview on another world's " +
                                                                                         "map")),
         Node.choice("Map", world?.map_names ?? [], map_name) { [weak self] in
            self?.map_name = $0
            self?.find_cell(is_quiet: true)
         }.with(enabled: world != nil),
         .row(number("Cell x", cell.x) { $0.cell = Cell($1, $0.cell.y) },
              number("Cell y", cell.y) { $0.cell = Cell($0.cell.x, $1) },
              Node.button("Cell with the door") { [weak self] in self?.find_cell(is_quiet: false) }
                 .with(tip: "The map's first cell with this door: a warp's, or one showing its metatile",
                       enabled: world != nil)),
         .choice("Shown frame", frames, shown) { [weak self] in
            self?.playback.stop()
            self?.frame = .some(Int($0))
            self?.refresh()
         },
         made.map { .scroll(Node(.picture(PixelPicture(picture($0), zoom: DoorsPanel.ZOOM))).with(key: Key.PREVIEW)) },
         .label(place, .muted)).with(fills: true)
   }

   override func view() -> Node
   {
      prepare()

      let list = EntryList(entries(DoorEdits.KIND), selected: key) { [weak self] in self?.pick($0) }
      let left = Node.column(
         Node(.list(list)).with(key: Key.DOORS, fills: true),
         .row(Node.button("New...") { [weak self] in self?.add() }.with(tip: "A door of empty frames"),
              Node.button("Rename...") { [weak self] in self?.rename() }.with(enabled: key != nil),
              Node.button("Delete") { [weak self] in self?.delete() }.with(enabled: key != nil)))

      guard let asset else
      {
         return .split(is_horizontal: true, left.with(width: DoorsPanel.LIST_WIDTH),
                       Node.label("Doors open and close when someone walks through them.", .muted).with(fills: true))
      }

      let steps = Node.row(steps_view(asset, DoorEdits.OPEN), steps_view(asset, DoorEdits.CLOSE))
      let middle = Node.split(is_horizontal: false, .scroll(form(asset)), entries_view(asset),
                              steps.with(height: DoorsPanel.STEPS_HEIGHT))
      return Node.split(is_horizontal: true, left.with(width: DoorsPanel.LIST_WIDTH),
                        middle.with(width: DoorsPanel.FORM_WIDTH), preview_view).with(fills: true)
   }
}
