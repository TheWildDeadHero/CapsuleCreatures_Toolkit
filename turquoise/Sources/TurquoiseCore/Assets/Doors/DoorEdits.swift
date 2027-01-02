import Foundation

/// Changes the door animations of an asset manifest. Every change is made on a copy and compiled before it is kept. Run
/// the changes inside an edit of the manifest.
enum DoorEdits
{
   typealias Show = DoorCompiler.Show

   /// What a door asset is called in a manifest.
   static let KIND = AssetCompiler.Kind.DOOR
   static let PREFIX = KIND + ":"

   /// The two movements of a door.
   static let OPEN = "open"
   static let CLOSE = "close"

   /// Display frames of a new step.
   static let NEW_TICKS = 4

   /// What a cell's four entries draw, in order.
   static let SLOTS = ["top-left", "top-right", "bottom-left", "bottom-right"]

   static let EXIT = "exit"
   static let LOAD_AT = "load_at"
   static let FRAME_TILES = "frame_tiles"
   static let SOUNDS = "sounds"

   private static let NEW_FRAMES = 3
   private static let SHEET_FOLDER = "doors"
   private static let CELLS = "cells"
   private static let LAYERS = "layers"
   private static let SHOW = "show"
   private static let SHEET = "sheet"
   private static let ENTRIES = "entries"
   private static let FRAMES = "frames"

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A door's size in metatiles.
   static func size(_ door: JsonObject) -> (w: Int, h: Int)
   {
      let size = door.array(CELLS)?.integers ?? []
      return size.count == 2 && door.array(CELLS)?.count == 2 ? (size[0], size[1]) : (1, 1)
   }

   /// How many of the map's layers a door draws.
   static func layers(_ door: JsonObject) -> Int { door.integer(LAYERS) ?? 1 }

   /// Whether a door's frames are tiles, not map entries of their own.
   static func has_tiles(_ door: JsonObject) -> Bool { show(door) == Show.TILES }

   /// How a door's frames show.
   static func show(_ door: JsonObject) -> String { door.get(SHOW, missing: .string(Show.TILES)).words }

   /// Whether a door closes with its opening steps backwards.
   static func is_reversed(_ door: JsonObject) -> Bool
   {
      return door.get(CLOSE, missing: .string(DoorCompiler.REVERSED)) == .string(DoorCompiler.REVERSED)
   }

   /// The steps of a movement, each a frame (or "closed") and its display frames.
   static func steps(_ door: JsonObject, _ movement: String) -> [[Json]]
   {
      let is_reversed = movement == CLOSE && is_reversed(door)
      let steps = (door.array(is_reversed ? OPEN : movement)?.items ?? []).map { $0.array?.items ?? [] }
      return is_reversed ? steps.reversed() : steps
   }

   /// A step's frame, or nil for the closed door.
   static func frame(_ step: [Json]) -> Int? { step.first?.integer }

   /// What each display frame of a movement shows; nil is the closed door. The last one stays.
   static func timeline(_ door: JsonObject, _ movement: String) -> [Int?]
   {
      return steps(door, movement).flatMap { step in
         Array(repeating: frame(step), count: max(0, step.last?.integer ?? 0))
      }
   }

   /// Where the cells of a frame are: tiles are placed once for all frames.
   private static func cells(_ door: JsonObject, frame: Int) -> JsonArray?
   {
      if has_tiles(door)
      {
         return door.array(ENTRIES)
      }

      let frames = door.array(FRAMES)?.items ?? []
      return frames.indices.contains(frame) ? frames[frame].array : nil
   }

   private static func slots(_ door: JsonObject, frame: Int, cell: Int, layer: Int) -> JsonArray?
   {
      let cells = cells(door, frame: frame)?.items ?? []
      let layers = cells.indices.contains(cell) ? cells[cell].array?.items ?? [] : []
      return layers.indices.contains(layer) ? layers[layer].array : nil
   }

   /// An entry of a door, or nil where it has none.
   static func entry(_ door: JsonObject, frame: Int = 0, cell: Int, layer: Int, slot: Int) -> Json?
   {
      let slots = slots(door, frame: frame, cell: cell, layer: layer)?.items ?? []
      return slots.indices.contains(slot) ? slots[slot] : nil
   }

   /// A door in one line, with its sounds the game doesn't have below.
   static func describe(_ project: AssetProject, _ door: JsonObject, _ known: DoorSounds) -> [String]
   {
      let (w, h) = size(door)
      let report = project.compile(door)
      var state = "error: \(report.error ?? "")"

      if report.error == nil, case .door(let made) = report.compiled
      {
         state = "\(made.look.frames) frames"
      }

      let line = "\(door["key"].words): \(w)x\(h) cells, \(show(door)), \(layers(door)) layer(s), \(state)"
      return [line] + known.problems(door).map { "  " + $0 }
   }

   // -- making -------------------------------------------------------------------------------------------------------

   private static func blank_layer() -> Json { .integers(SLOTS.map { _ in 0 }) }

   private static func blank_cell(_ layers: Int) -> Json
   {
      return .array(JsonArray((0..<max(0, layers)).map { _ in blank_layer() }))
   }

   /// A cell that shows its own tiles of a frame, as long as the frame has them.
   private static func tile_cell(_ cell: Int, _ layers: Int, _ frame_tiles: Int) -> Json
   {
      let first = cell * SLOTS.count
      let own = (first..<first + SLOTS.count).map
      {
         $0 < frame_tiles ? Json.object(JsonObject([("tile", .int($0))])) : 0
      }
      let layer_values = [Json.array(JsonArray(own))] + (1..<max(1, layers)).map { _ in blank_layer() }
      return .array(JsonArray(Array(layer_values.prefix(max(0, layers)))))
   }

   /// Gives a door new frames, empty ones.
   private static func add_frames(_ door: JsonObject, _ show: String, w: Int, h: Int, layers: Int)
   {
      let cells = 0..<max(0, w * h)

      if show == Show.TILES
      {
         let tiles = w * h * SLOTS.count
         let size = [w * MetatileAtlas.METATILE, h * MetatileAtlas.METATILE * NEW_FRAMES]
         door[SHEET] = .object(JsonObject([("size", .integers(size)), ("shapes", [])]))
         door[FRAME_TILES] = .int(tiles)
         door[ENTRIES] = .array(JsonArray(cells.map { tile_cell($0, layers, tiles) }))
      }
      else
      {
         door[SHOW] = .string(show)
         door[FRAMES] = .array(JsonArray((0..<NEW_FRAMES).map { _ in
            .array(JsonArray(cells.map { _ in blank_cell(layers) }))
         }))
      }
   }

   /// The step of a closed door.
   static func closed_step() -> [Json] { [.string(DoorCompiler.CLOSED), .int(NEW_TICKS)] }

   private static func list(_ steps: [[Json]]) -> Json { .array(JsonArray(steps.map { .array(JsonArray($0)) })) }

   /// Adds a door of empty frames that opens through them and closes the same way back.
   static func add(_ project: AssetProject, _ key: String, w: Int = 1, h: Int = 1, show: String = Show.TILES) throws
   {
      guard key.hasPrefix(PREFIX) else
      {
         throw DocumentError("a door's key is \(PREFIX)NAME")
      }

      guard Show.ALL.contains(show) else
      {
         throw DocumentError("a door shows as \(Show.ALL.joined(separator: " or "))")
      }

      let door = JsonObject([("key", .string(key)), ("kind", .string(KIND)), (CELLS, .integers([w, h]))])
      add_frames(door, show, w: w, h: h, layers: 1)
      door[OPEN] = list([closed_step()] + (0..<NEW_FRAMES).map { [.int($0), .int(NEW_TICKS)] })
      try ScreenGraphics.check(project, door)
      _ = try project.add(door)
   }

   /// Changes a door, if it still compiles then.
   private static func edit(_ project: AssetProject, _ key: String, _ change: (JsonObject) throws -> Void) throws
   {
      let door = try project.get(key)
      let changed = door.copy()
      try change(changed)
      try ScreenGraphics.check(project, changed)
      door.keys.forEach(door.remove)
      changed.entries.forEach { door[$0] = $1 }
   }

   private static func list(_ value: Json, _ name: String) throws -> [Json]
   {
      guard let items = value.array?.items else
      {
         throw DocumentError("a door's \(name) are a list")
      }

      return items
   }

   /// Changes the cells of a door, or of each of its frames.
   private static func change_cells(_ door: JsonObject, _ change: ([Json]) throws -> [Json]) throws
   {
      if has_tiles(door)
      {
         door[ENTRIES] = .array(JsonArray(try change(list(door.get(ENTRIES, missing: []), ENTRIES))))
      }
      else
      {
         door[FRAMES] = .array(JsonArray(try list(door.get(FRAMES, missing: []), FRAMES).map {
            .array(JsonArray(try change(list($0, CELLS))))
         }))
      }
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Sets a door's size. Cells keep their place above and right of the bottom-left one, where the door stands.
   static func set_size(_ project: AssetProject, _ key: String, w: Int, h: Int) throws
   {
      try edit(project, key)
      { door in
         let (old, layers) = (size(door), layers(door))
         let new_cell = has_tiles(door) ? { tile_cell($0, layers, door.integer(FRAME_TILES) ?? 0) }
                                        : { _ in blank_cell(layers) }
         door[CELLS] = .integers([w, h])

         try change_cells(door)
         { cells in
            CellArea(0, 0, max(0, w), max(0, h)).cells.map { cell in
               let row = old.h - h + cell.y
               let index = row * old.w + cell.x
               let is_kept = (0..<max(0, old.h)).contains(row) && cell.x < old.w && cells.indices.contains(index)
               return is_kept ? cells[index].copy() : new_cell(cell.y * w + cell.x)
            }
         }
      }
   }

   /// Sets how many of the map's layers a door draws, from the first one on.
   static func set_layers(_ project: AssetProject, _ key: String, _ count: Int) throws
   {
      try edit(project, key)
      { door in
         door[LAYERS] = count == 1 ? .null : .int(count)

         if count == 1
         {
            door.remove(LAYERS)
         }

         try change_cells(door)
         { cells in
            try cells.map { cell in
               let layers = try list(cell, LAYERS)
               return .array(JsonArray((0..<max(0, count)).map {
                  layers.indices.contains($0) ? layers[$0].copy() : blank_layer()
               }))
            }
         }
      }
   }

   /// Sets how a door's frames show. It gets new, empty frames; steps with a frame it no longer has are left out.
   static func set_show(_ project: AssetProject, _ key: String, _ next: String) throws
   {
      try edit(project, key)
      { door in
         guard show(door) != next else
         {
            return
         }

         let ((w, h), layers) = (size(door), layers(door))
         [SHEET, FRAME_TILES, LOAD_AT, ENTRIES, FRAMES, SHOW].forEach(door.remove)
         add_frames(door, next, w: w, h: h, layers: layers)

         for movement in [OPEN, CLOSE] where door.array(movement) != nil
         {
            let kept = steps(door, movement).filter { frame($0).map { $0 < NEW_FRAMES } ?? true }
            door[movement] = list(kept.isEmpty ? [closed_step()] : kept)
         }
      }
   }

   /// Sets the exit, the tiles of a frame, where they load or the sounds; null and the engine's own value take a field
   /// out.
   static func set(_ project: AssetProject, _ key: String, _ fields: [(String, Json)]) throws
   {
      let defaults: [String: Json] = [EXIT: .string(GridCompiler.DIRECTIONS[0]), LOAD_AT: .string(DoorCompiler.AT_END)]

      try edit(project, key)
      { door in
         for (name, given) in fields
         {
            var value = given

            if name == SOUNDS, let sounds = given.object
            {
               value = .object(JsonObject(sounds.entries.filter { $1.is_truthy }))
            }

            if value.is_null || value.object?.count == 0 || value == defaults[name]
            {
               door.remove(name)
            }
            else
            {
               door[name] = value
            }
         }
      }
   }

   /// Sets an entry of a cell.
   static func set_entry(_ project: AssetProject, _ key: String, frame: Int = 0, cell: Int, layer: Int, slot: Int,
                         _ entry: Json) throws
   {
      try edit(project, key)
      { door in
         guard let slots = slots(door, frame: frame, cell: cell, layer: layer), (0..<slots.count).contains(slot) else
         {
            throw DocumentError("the door has no such entry")
         }

         slots[slot] = DoorEntry.stored(entry)
      }
   }

   /// Sets the steps of a movement; `DoorCompiler.REVERSED` closes the door with its opening steps backwards.
   static func set_steps(_ project: AssetProject, _ key: String, _ movement: String, _ steps: Json) throws
   {
      guard [OPEN, CLOSE].contains(movement) else
      {
         throw DocumentError("a door's steps are its open or its close")
      }

      try edit(project, key)
      { door in
         guard steps == .string(DoorCompiler.REVERSED) else
         {
            door[movement] = list(try list(steps, "steps").map { try list($0, "steps") })
            return
         }

         guard movement == CLOSE else
         {
            throw DocumentError("only the close may be the open reversed")
         }

         door.remove(CLOSE)
      }
   }

   /// Makes a palette PNG the sheet of a door's frames. It is copied beside the manifest at once, as it is: its indices
   /// are the data.
   static func set_sheet(_ project: AssetProject, _ key: String, from path: String) throws
   {
      let name = key.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false).last.map(String.init) ?? key
      let stem = name.trimmed.lowercased().replacingOccurrences(of: " ", with: "_")
      let relative = project.unique_image_path(SHEET_FOLDER, stem.isEmpty ? KIND : stem)
      try Files.write(Files.join(project.folder, relative), Files.read(path))

      try edit(project, key)
      { door in
         door[SHEET] = .object(JsonObject([("image", .string(relative)), ("indexed", true)]))
      }
   }
}
