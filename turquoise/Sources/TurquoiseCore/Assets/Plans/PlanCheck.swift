/// Finds what would go wrong with a screen plan on the GBA, or in the exported file.
struct PlanCheck
{
   struct Problem
   {
      let is_error: Bool

      /// The part it is about, such as "layers 1".
      let where_: String
      let message: String

      var text: String { "\(is_error ? "error" : "warning"): \(where_): \(message)" }
   }

   private static let PLAN = "plan"
   private static let EXIT = "exit"

   private let plan: JsonObject
   private let rules: PlanRules
   private var found: [Problem] = []

   private init(_ plan: JsonObject, _ rules: PlanRules) { (self.plan, self.rules) = (plan, rules) }

   /// The problems, errors first.
   /// - Parameters:
   ///   - project: the manifest the plan draws from; nil: only the plan itself is looked at.
   ///   - later: whether the layers applied later are in place.
   static func problems(_ plan: JsonObject, _ project: AssetProject?, later: Bool = false,
                        _ rules: PlanRules) -> [Problem]
   {
      var check = PlanCheck(plan, rules)
      check.run(project, later: later)
      return check.found.filter(\.is_error) + check.found.filter { !$0.is_error }
   }

   private mutating func error(_ where_: String, _ message: String)
   {
      found.append(Problem(is_error: true, where_: where_, message: message))
   }

   private mutating func warn(_ where_: String, _ message: String)
   {
      found.append(Problem(is_error: false, where_: where_, message: message))
   }

   private func items(_ section: PlanSection) -> [PlanItem] { ScreenPlans.items(plan, section) }

   private mutating func run(_ project: AssetProject?, later: Bool)
   {
      if plan["name"].text.map(PlanField.is_name) != true
      {
         error(PlanCheck.PLAN, "name \(JsonText.repr(plan["name"])) is not snake_case")
      }

      let mode = plan.get("mode", missing: 0)

      guard let number = mode.integer, ScreenPlans.LAYERS.indices.contains(number) else
      {
         error(PlanCheck.PLAN, "mode \(JsonText.repr(mode)): 0-\(ScreenPlans.LAYERS.count - 1)")
         return
      }

      check_values()
      check_names()
      check_layers(number)
      check_steps()
      check_transitions()
      check_exit(project)
      check_windows()

      if let project
      {
         let memory = PlanMemory(plan, PlanAssets(project), later: later)
         check_layer_assets(memory)
         check_places(memory)
         check_regions(memory.regions)
         check_sheets(memory)
         check_palettes(memory)
         check_sprites(memory)
      }
   }

   // -- the plan itself ----------------------------------------------------------------------------------------------

   private mutating func check_values()
   {
      for section in PlanSection.allCases
      {
         for (i, item) in items(section).enumerated()
         {
            for (key, value) in item.data.entries
            {
               do
               {
                  _ = try PlanField.find(section, key).checked(value, rules)
               }
               catch let refusal
               {
                  error("\(section.rawValue) \(i)", words(for: refusal))
               }
            }
         }
      }
   }

   private mutating func check_names()
   {
      for section in [PlanSection.windows, .sprites]
      {
         var seen: [String: Int] = [:]

         for (i, item) in items(section).enumerated()
         {
            let name = JsonText.repr(item[PlanField.NAME])

            if let first = seen[name]
            {
               error("\(section.rawValue) \(i)", "the name \(name) is \(section.rawValue) \(first)'s too " +
                                                 "(the export names a constant after it)")
            }

            seen[name] = seen[name] ?? i
         }
      }
   }

   private mutating func check_layers(_ mode: Int)
   {
      var seen: [Int: Int] = [:]

      for (i, item) in items(.layers).enumerated()
      {
         let (number, where_) = (item.number("bg"), "layers \(i)")

         if !item.flag("later")
         {
            if let first = seen[number]
            {
               error(where_, "BG\(number) is in the plan twice (layers \(first) and \(i))")
            }

            seen[number] = i
         }

         if !ScreenPlans.LAYERS[mode].contains(number)
         {
            let shown = ScreenPlans.LAYERS[mode].map(String.init).joined(separator: ", BG")
            error(where_, "mode \(mode) has no BG\(number) (it shows BG\(shown))")
         }

         if PlanLayer(item, mode: mode).turns && !item.flag("bpp8")
         {
            warn(where_, "BG\(number) is affine in mode \(mode): its tiles are 8bpp (bpp8 on)")
         }
      }
   }

   private mutating func check_steps()
   {
      let known = rules.steps.map(\.word)

      if plan.has("steps") && plan.array("steps") == nil
      {
         error("steps", "steps is a list of words")
      }
      else if case let steps = ScreenPlans.steps(plan, rules), steps.count > rules.most_steps ||
              !steps.allSatisfy(known.contains)
      {
         error("steps", "steps are at most \(rules.most_steps) of \(known.joined(separator: ", "))")
      }
   }

   private mutating func check_transitions()
   {
      for (which, _) in ScreenPlans.TRANSITIONS
      {
         do
         {
            _ = try ScreenFade.read(ScreenPlans.transition(plan, which))
         }
         catch let refusal
         {
            error("transition \(which)", words(for: refusal))
         }
      }
   }

   private mutating func check_exit(_ project: AssetProject?)
   {
      if ScreenExit.is_given(plan)
      {
         do
         {
            try ScreenExit.check(plan, rules)
         }
         catch let refusal
         {
            return error(PlanCheck.EXIT, words(for: refusal))
         }
      }

      let exit = ScreenExit(plan)

      // A transition that can't be read is told by itself.
      let calls = (try? ScreenPlans.levels(plan, "out", rules).count) ?? 0

      if exit.kind.is_now && calls > 0
      {
         warn(PlanCheck.EXIT, "\(exit.call)() never plays the out fade (\(calls) calls): the screen must fade itself " +
                              "first " +
                              "(or set out to none, or leave with close())")
      }

      if exit.kind.replaces && exit.next.isEmpty
      {
         warn(PlanCheck.EXIT, "\(exit.call)() names no next screen")
      }
      else if exit.kind.replaces, let project
      {
         let names = ScreenPlans.files(of: project.document.path).compactMap { try? JsonText.load($0).text("name") }

         if !names.contains(exit.next)
         {
            warn(PlanCheck.EXIT, "next screen \(JsonText.repr(.string(exit.next))) is no plan beside the manifest")
         }
      }
   }

   private mutating func check_windows()
   {
      for (i, window) in items(.windows).enumerated()
      {
         let tiles = window.number("w") * window.number("h")

         if tiles > rules.most_window_tiles
         {
            error("windows \(i)", "it covers \(tiles) cells; a window has at most \(rules.most_window_tiles) tiles " +
                                  "(window::kMaxTiles)")
         }
      }
   }

   // -- with the assets ----------------------------------------------------------------------------------------------

   private mutating func check_layer_assets(_ memory: PlanMemory)
   {
      for (i, item) in items(.layers).enumerated()
      {
         let layer = PlanLayer(item, mode: memory.mode)
         let (where_, number) = ("layers \(i)", layer.number)
         let (tiles_key, map_key) = (item.text("tiles"), item.text("tilemap"))
         let (tiles, map) = (memory.assets.tiles(tiles_key), memory.assets.map(map_key))

         if tiles == nil && !tiles_key.isEmpty
         {
            error(where_, "\(tiles_key): \(memory.assets.errors[tiles_key] ?? "None")")
         }

         if let tiles, tiles.bits != layer.bits
         {
            error(where_, "\(tiles_key) is \(tiles.bits)bpp; BG\(number) takes \(layer.bits)bpp tiles")
         }

         guard let map else
         {
            if !map_key.isEmpty
            {
               error(where_, "\(map_key): \(memory.assets.errors[map_key] ?? "None")")
            }

            continue
         }

         if map.is_affine != layer.turns
         {
            error(where_, "\(map_key) is \(map.is_affine ? "an affine" : "a text") map; BG\(number) is " +
                          "\(layer.turns ? "affine" : "a text") layer in mode \(memory.mode)")
         }

         let first = item.number("tilemap_offset")
         let room = layer.size.w * layer.size.h - first

         if map.cells.count > room
         {
            warn(where_, "\(map_key) has \(map.cells.count) entries; the map has room for \(max(0, room)) from entry " +
                         "\(first) (the rest is not copied)")
         }
      }
   }

   private mutating func check_places(_ memory: PlanMemory)
   {
      for (i, window) in items(.windows).enumerated()
      {
         let number = window.number("bg")

         guard let layer = memory.layers.first(where: { $0.number == number }) else
         {
            error("windows \(i)", "BG\(number) is not in the plan")
            continue
         }

         let (w, h) = layer.size

         if window.number("x") + window.number("w") > w || window.number("y") + window.number("h") > h
         {
            error("windows \(i)", "it goes past BG\(number)'s \(w) x \(h) map")
         }
      }
   }

   private mutating func check_regions(_ regions: [PlanMemory.Region])
   {
      for region in regions where region.end > PlanMemory.BACKGROUND_BYTES
      {
         error("BG\(region.layer)",
               "\(region.owner) ends at 0x\(PlanMemory.hex(region.end, digits: 1)), past background " +
                                    "video memory (0x\(PlanMemory.hex(PlanMemory.BACKGROUND_BYTES)))")
      }

      for (i, a) in regions.enumerated()
      {
         for b in regions[(i + 1)...] where a.start < b.end && b.start < a.end
         {
            let are_tiles = !a.is_map && !b.is_map

            if are_tiles && a.source == b.source && a.start == b.start
            {
               continue
            }

            if are_tiles
            {
               warn("BG\(b.layer)", "\(b.owner) overwrite \(a.owner)")
            }
            else
            {
               let how = b.is_map ? "is written over" : "overwrite"
               error("BG\(b.layer)", "\(b.owner) (\(b.span)) \(how) \(a.owner) (\(a.span))")
            }
         }
      }
   }

   private mutating func check_sheets(_ memory: PlanMemory)
   {
      var tags: [Int: Int] = [:]

      for (i, (item, sheet)) in zip(items(.sheets), memory.sheets).enumerated()
      {
         let (where_, key, reserve) = ("sheets \(i)", item.text("tiles"), item.number("reserve"))

         if let first = tags[sheet.tag]
         {
            error(where_, "tag \(sheet.tag) is sheets \(first)'s too")
         }

         tags[sheet.tag] = tags[sheet.tag] ?? i

         if key.isEmpty
         {
            if reserve == 0
            {
               error(where_, "neither tiles nor a reserve")
            }
         }
         else
         {
            if sheet.tiles == nil
            {
               error(where_, "\(key): \(memory.assets.errors[key] ?? "None")")
            }
            else if sheet.tiles?.bits != Tile.BITS_4BPP
            {
               error(where_, "\(key) is 8bpp; sprite sheets are 4bpp")
            }

            if reserve > 0
            {
               warn(where_, "it loads tiles and reserves some: the reserve is ignored")
            }
         }

         if sheet.count > 0 && sheet.start == nil
         {
            error(where_, "its \(sheet.count) tiles do not fit in sprite memory after the sheets before it " +
                          "(\(PlanField.SPRITE_TILES) tiles)")
         }
      }
   }

   private mutating func check_palettes(_ memory: PlanMemory)
   {
      for (i, item) in items(.palettes).enumerated()
      {
         let (where_, key) = ("palettes \(i)", item.text("palette"))

         guard let colors = memory.assets.palette(key) else
         {
            error(where_, "\(key.isEmpty ? "no palette" : key): \(memory.assets.errors[key] ?? "pick a palette asset")")
            continue
         }

         let is_sprites = item.text("target") == PlanField.SPRITE
         let (from, bank, tag) = (item.number("from_bank"), item.number("bank"), item.number("tag"))
         let have = (colors.count + ScreenGraphics.BANK_COLORS - 1) / ScreenGraphics.BANK_COLORS - from
         let want = is_sprites ? 1 : item.number("banks")

         if have < want
         {
            warn(where_, "\(key) has \(max(have, 0)) bank(s) from bank \(from); \(want) are loaded")
         }

         if !is_sprites && bank + want > PlanField.BANKS
         {
            error(where_, "banks \(bank)-\(bank + want - 1): BG memory has \(PlanField.BANKS)")
         }

         if is_sprites && memory.bank(tag) == nil
         {
            error(where_, "no OBJ bank is free for tag \(tag)")
         }
      }
   }

   private mutating func check_sprites(_ memory: PlanMemory)
   {
      let sprites = items(.sprites)

      if sprites.count > rules.most_sprites
      {
         error("sprites", "\(sprites.count) sprites; a screen has \(rules.most_sprites)")
      }

      for (i, sprite) in sprites.enumerated()
      {
         let (where_, tag, frame) = ("sprites \(i)", sprite.number("sheet"), sprite.number("frame"))

         if let sheet = memory.sheets.last(where: { $0.tag == tag })
         {
            let (w, h) = rules.size(sprite.text("shape"), sprite.number("size"))
            let need = frame + w / Tile.SIZE * (h / Tile.SIZE)

            if need > sheet.count
            {
               warn(where_, "its frame shows tiles \(frame)-\(need - 1) of sheet \(tag), which has \(sheet.count)")
            }
         }
         else
         {
            error(where_, "no sheet has tag \(tag)")
         }

         if memory.bank(sprite.number("palette_tag")) == nil
         {
            error(where_, "no OBJ palette has tag \(sprite.number("palette_tag"))")
         }
      }
   }
}
