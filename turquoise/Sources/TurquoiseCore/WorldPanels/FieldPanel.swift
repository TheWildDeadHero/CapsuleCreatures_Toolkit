/// The Field tab: the world's object kinds, map tags, map kinds, darkness levels, fade rules and flight points, and how
/// dark a map is, its tags, its kind and whether it is an escape point.
final class FieldPanel: WorldPanel
{
   /// The keys of the panel's controls. The lists of names go by the world's keys.
   enum Key
   {
      static let TAGS = "map's tags"
      static let LEVELS = "levels"
      static let FADES = "fades"
      static let ADD_FADE = "add fade rule"
      static let REMOVE_FADE = "remove fade rule"
      static let FLIGHTS = "flights"
      static let ADD_FLIGHT = "add flight point"
      static let REMOVE_FLIGHT = "remove flight point"
   }

   /// A list of names: its key in the world, its title and what one name is called.
   private typealias NameList = (key: String, title: String, what: String)

   private static let NAME_LISTS: [NameList] = [(FieldEdits.OBJECT_KINDS, "Object kinds", "object kind"),
                                                (FieldEdits.MAP_TAGS, "Map tags", "map tag"),
                                                (FieldEdits.MAP_KINDS, "Map kinds", "map kind")]
   private static let NAMES_HEIGHT = 130.0
   private static let TAGS_HEIGHT = 110.0
   private static let TABLE_HEIGHT = 170.0
   private static let ANY = "(any)"
   private static let NO_KIND = "(none)"

   /// What a new darkest level takes off the lit box of the one before it, in pixels.
   private static let NEW_LEVEL_STEP = 8

   private var chosen_names: [String: String] = [:]
   private var map_name: String?
   private var fade: Int?
   private var flight: String?
   private var level: Int?

   private var data: JsonObject { world.file.data }

   private var map: Document? { map_name.flatMap { try? world.map($0) } }

   override func appear(map: String?) { map_name = map_name ?? map }

   override func view() -> Node
   {
      map_name = map_name.flatMap { world.map_names.contains($0) ? $0 : nil } ?? world.map_names.first

      return .scroll(.column(
         .label("Field actions are used on what the player faces: a behavior (water), or an object of a kind (a " +
                "bush). Menu actions may need the map to carry a tag (a dark cave). A dark map draws a lit box " +
                "around the player. Leaving an escape point (outdoors) for a map that is not one records where " +
                "`escape` returns to. Flight points are the flight menu's places; `flight record NAME` marks one " +
                "visited. A warp's fade is black unless a fade rule matches its maps' kinds.", .muted),
         .row(FieldPanel.NAME_LISTS.map { names_box($0).with(fills: true) }),
         .row(map_box.with(fills: true), levels_box.with(fills: true)),
         .row(flights_box.with(fills: true), fades_box.with(fills: true)),
         FieldEdits.problem(data).map { .label($0, .error) })).with(fills: true)
   }

   // -- the lists of names -------------------------------------------------------------------------------------------

   private func names_box(_ list: NameList) -> Node
   {
      let names = FieldEdits.names(data, list.key)
      let chosen = chosen_names[list.key].flatMap { names.contains($0) ? $0 : nil }
      let entries = EntryList(names.map { ListEntry($0, $0) }, selected: chosen) { [weak self] in
         self?.chosen_names[list.key] = $0
         self?.refresh()
      }

      return .group(list.title, .column(
         Node(.list(entries)).with(key: list.key, height: FieldPanel.NAMES_HEIGHT),
         .row(.button("Add...") { [weak self] in self?.add_name(list) }.with(key: "add \(list.what)"),
              .button("Rename...") { [weak self] in self?.rename(list, chosen) }
                 .with(key: "rename \(list.what)", tip: "What uses it follows: maps and fade rules at once, the " +
                                                        "battle data's field actions when you save",
                       enabled: chosen != nil),
              .button("Remove") { [weak self] in self?.remove(list, chosen) }
                 .with(key: "remove \(list.what)", tip: "Only a name that no map, field action or fade rule uses",
                       enabled: chosen != nil))))
   }

   private func add_name(_ list: NameList)
   {
      if let name = host.ask_text("Add \(list.what)", "Name (lower case):", start: ""),
         change("Add \(list.what)", { try FieldEdits.add($0, list.key, name) })
      {
         chosen_names[list.key] = name.trimmed
         refresh()
      }
   }

   private func rename(_ list: NameList, _ old: String?)
   {
      if let old, let new = host.ask_text("Rename \(list.what)", "New name:", start: old),
         edit("Rename \(list.what)", { try FieldEdits.rename(world, list.key, old, to: new) })
      {
         chosen_names[list.key] = new.trimmed
         refresh()
      }
   }

   private func remove(_ list: NameList, _ name: String?)
   {
      if let name
      {
         change("Remove \(list.what)") { _ in try FieldEdits.remove(world, list.key, name) }
      }
   }

   // -- a map --------------------------------------------------------------------------------------------------------

   private var map_box: Node
   {
      let map = map
      let rules = map?.data ?? JsonObject()
      let now = FieldEdits.tags(rules)
      let offered = FieldEdits.names(data, FieldEdits.MAP_TAGS)
      let kinds = FieldEdits.names(data, FieldEdits.MAP_KINDS)
      let tags = EntryList(offered.map { ListEntry($0, $0, ticked: now.contains($0)) }, selected: nil,
                           tick: { [weak self] tag, is_ticked in
         let kept = offered.filter { $0 == tag ? is_ticked : now.contains($0) }
         self?.change_map("Map tags") { try FieldEdits.set_tags($0, $1, kept) }
      }) { _ in }
      let has_map = map != nil

      return .group("Map", .column(
         .choice("Map", world.map_names, map_name) { [weak self] in
            self?.map_name = $0
            self?.refresh()
         },
         .number("Darkness (0: lit)", FieldEdits.darkness(rules), 0...FieldEdits.levels(data).count) { [weak self] level in
            if level != FieldEdits.darkness(rules)
            {
               self?.change_map("Map darkness") { try FieldEdits.set_darkness($0, $1, level) }
            }
         }.with(key: "darkness", enabled: has_map),
         .label("Tags"),
         Node(.list(tags)).with(key: Key.TAGS, enabled: has_map, height: FieldPanel.TAGS_HEIGHT),
         .check("Escape point (outdoors: `escape` returns to where the player left it)",
                FieldEdits.is_escape_point(rules)) { [weak self] is_one in
            self?.change_map("Escape point") { try FieldEdits.set_escape_point($0, $1, is_one) }
         }.with(key: "escape point", enabled: has_map),
         .choice("Kind", [FieldPanel.NO_KIND] + kinds, FieldEdits.kind(rules) ?? FieldPanel.NO_KIND) { [weak self] kind in
            self?.change_map("Map kind") { try FieldEdits.set_kind($0, $1, kind == FieldPanel.NO_KIND ? nil : kind) }
         }.with(tip: "What the fade rules know the map by", enabled: has_map)))
   }

   /// Changes the map shown; the work gets the map and the world.
   private func change_map(_ label: String, _ work: (JsonObject, JsonObject) throws -> Void)
   {
      if let map
      {
         let world = data
         change(label, in: map) { try work($0, world) }
      }
   }

   // -- darkness levels ----------------------------------------------------------------------------------------------

   private var levels_box: Node
   {
      let levels = FieldEdits.levels(data)
      let count = levels.count
      let rows = levels.enumerated().map { [$0 + 1, $1.lit, $1.brightness].map { DataTable.Cell(String($0)) } }
      let brightness = "Brightness (0-\(WorldRules.MAX_BRIGHTNESS))"
      let table = DataTable([.init("Level"), .init("Lit half size (px)", .text), .init(brightness, .text)], rows,
                            selected: level.flatMap { $0 < count ? $0 : nil }, select: { [weak self] in
         self?.level = $0
         self?.refresh()
      }, commit: { [weak self] in self?.set_level($0, column: $1, $2) })

      return .group("Darkness levels", .column(
         Node(.table(table)).with(key: Key.LEVELS, height: FieldPanel.TABLE_HEIGHT),
         .label(data.has(FieldEdits.LEVELS)
                   ? "\(count) levels: a map's darkness and `darkness N;` go up to \(count); a level is kept across a " +
                     "save until the next map."
                   : "The engine's default levels (the world states none: an edit writes them out).", .muted),
         .row(.button("Add level") { [weak self] in self?.add_level(levels.last) }
                 .with(tip: "A darker level after the others"),
              .button("Remove darkest") { [weak self] in
                 guard let self else
                 {
                    return
                 }

                 self.change("Remove darkness level") { _ in try FieldEdits.remove_level(self.world) }
              }.with(tip: "Only when no map is that dark", enabled: count > 0))))
   }

   private func set_level(_ index: Int, column: Int, _ text: String)
   {
      let levels = FieldEdits.levels(data)

      guard column > 0, let value = Int(text.trimmed), levels.indices.contains(index),
            [levels[index].lit, levels[index].brightness][column - 1] != value else
      {
         refresh()
         return
      }

      change("Darkness level") { try FieldEdits.set_level($0, index + 1, FieldEdits.LEVEL_FIELDS[column - 1], value) }
   }

   private func add_level(_ last: WorldRules.DarknessLevel?)
   {
      let lit = max(0, (last?.lit ?? WorldRules.MAX_LIT_HALF) - FieldPanel.NEW_LEVEL_STEP)
      let brightness = last?.brightness ?? WorldRules.MAX_BRIGHTNESS
      change("Add darkness level") { try FieldEdits.add_level($0, lit: lit, brightness: brightness) }
   }

   // -- fade rules ---------------------------------------------------------------------------------------------------

   private var fades_box: Node
   {
      let rules = FieldEdits.fades(data)
      let kinds = [FieldPanel.ANY] + FieldEdits.names(data, FieldEdits.MAP_KINDS)
      fade = fade.flatMap { rules.indices.contains($0) ? $0 : nil }

      let rows = rules.map { rule in
         (FieldEdits.FADE_SIDES.map { rule.text($0) ?? FieldPanel.ANY } +
          FieldEdits.FADE_COLORS.map { rule.text($0) ?? FadeRule.COLORS[0] }).map { DataTable.Cell($0) }
      }

      let columns = ["From kind", "To kind"].map { DataTable.Column($0, .choice(kinds)) } +
                    ["Fade out", "Fade in"].map { DataTable.Column($0, .choice(FadeRule.COLORS)) }

      let table = DataTable(columns, rows, selected: fade, select: { [weak self] in
         self?.fade = $0
         self?.refresh()
      }, commit: { [weak self] in self?.set_fade($0, column: $1, $2) })

      return .group("Fade rules (the first that matches the kinds of a warp's maps)", .column(
         Node(.table(table)).with(key: Key.FADES, height: FieldPanel.TABLE_HEIGHT),
         .row(.button("Add") { [weak self] in self?.add_fade() }
                 .with(key: Key.ADD_FADE, tip: "Any map to any map, white both ways"),
              .button("Remove") { [weak self] in self?.remove_fade() }
                 .with(key: Key.REMOVE_FADE, enabled: fade != nil),
              .button("Up") { [weak self] in self?.move_fade(by: -1) }
                 .with(tip: "Try the chosen rule earlier", enabled: fade != nil),
              .button("Down") { [weak self] in self?.move_fade(by: 1) }
                 .with(tip: "Try the chosen rule later", enabled: fade != nil))))
   }

   private func set_fade(_ index: Int, column: Int, _ text: String)
   {
      let key = (FieldEdits.FADE_SIDES + FieldEdits.FADE_COLORS)[column]
      fade = index
      change("Fade rule") { try FieldEdits.set_fade($0, index, key, text == FieldPanel.ANY ? nil : text) }
   }

   private func add_fade()
   {
      if change("Add fade rule", { try FieldEdits.add_fade($0) })
      {
         fade = FieldEdits.fades(data).count - 1
         refresh()
      }
   }

   private func remove_fade()
   {
      if let fade
      {
         change("Remove fade rule") { try FieldEdits.remove_fade($0, fade) }
      }
   }

   private func move_fade(by step: Int)
   {
      if let fade
      {
         var place = fade
         change("Move fade rule") { place = try FieldEdits.move_fade($0, fade, by: step) }
         self.fade = place
         refresh()
      }
   }

   // -- flight points ------------------------------------------------------------------------------------------------

   private var flights_box: Node
   {
      let points = FieldEdits.flights(data)
      let chosen = points.first { $0.name == flight } ?? points.first
      flight = chosen?.name
      let list = EntryList(points.map { ListEntry($0.name, $0.name, detail: $0.map) }, selected: flight) { [weak self] in
         self?.flight = $0
         self?.refresh()
      }

      return .group("Flight points", .column(
         Node(.list(list)).with(key: Key.FLIGHTS, height: FieldPanel.NAMES_HEIGHT),
         .row(.button("Add...") { [weak self] in self?.add_flight() }
                 .with(key: Key.ADD_FLIGHT, tip: "A flight point on the map chosen above", enabled: map_name != nil),
              .button("Remove") { [weak self] in self?.remove_flight() }
                 .with(key: Key.REMOVE_FLIGHT, enabled: chosen != nil)),
         chosen.map(flight_form)))
   }

   private func flight_form(_ point: FlightPoint) -> Node
   {
      /// Changes a field to another value than it has.
      func set(_ field: String, _ value: Json, from now: Json)
      {
         if value != now
         {
            change("Flight point") { try FieldEdits.set_flight($0, point.name, field, value) }
         }
      }

      let facing = Direction.allCases.first { $0.number == point.facing }?.rawValue ?? ""

      return .column(
         .text("Label", point.label) { set("label", .string($0), from: .string(point.label)) }
            .with(tip: "What the flight menu shows"),
         .choice("Lands on", world.map_names, point.map) { set("map", .string($0), from: .string(point.map)) },
         .row(.number("x", point.cell.x, WorldStart.COORDINATES) { set("x", .int($0), from: .int(point.cell.x)) },
              .number("y", point.cell.y, WorldStart.COORDINATES) { set("y", .int($0), from: .int(point.cell.y)) }),
         .choice("Facing", Direction.allCases.map(\.rawValue), facing) {
            set("facing", .string($0), from: .string(facing))
         })
   }

   private func add_flight()
   {
      if let map_name, let name = host.ask_text("Add flight point", "Name (lower case):", start: "")?.trimmed,
         change("Add flight point", { try FieldEdits.add_flight($0, name, map: map_name, Cell(0, 0)) })
      {
         flight = name
         refresh()
      }
   }

   private func remove_flight()
   {
      if let flight
      {
         change("Remove flight point") { try FieldEdits.remove_flight($0, flight) }
      }
   }
}
