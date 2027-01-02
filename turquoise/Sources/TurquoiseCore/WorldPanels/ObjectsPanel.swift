/// The Objects tab: a map's people, spotters and pickups with a form for the chosen one and its event pages.
final class ObjectsPanel: MapPanel
{
   /// The keys of the panel's controls.
   enum Key
   {
      static let OBJECTS = "object list"
      static let REMOVE = "remove object"
      static let PAGES = "page list"
      static let ADD_PAGE = "add page"
      static let REMOVE_PAGE = "remove page"
      static let ROUTE = "route"
      static let PAGE_ROUTE = "page route"

      /// A page's controls are named like the object's: their keys start with this.
      static let PAGE = "page "
   }

   private static let FORM_WIDTH = 430.0
   private static let PAGES_HEIGHT = 100.0
   private static let ID_WIDTH = 40.0
   private static let NAME_WIDTH = 110.0
   private static let CELL_WIDTH = 70.0

   /// A page's choice that replaces nothing.
   private static let KEPT = "(the object's)"
   private static let NONE = "none"
   private static let OPTIONS_IN_A_ROW = 3

   /// The view the reference games use, for a map that gets one.
   private static let NEW_VIEW = [9, 10, 7, 9]

   /// The movement options as they are shown, and what they do.
   private static let OPTION_WORDS =
      ["walk_anim": ("Walk animation", "Its legs move while it walks"),
       "step_anim": ("Step animation", "Its legs move while it stands"),
       "direction_fix": ("Fixed facing", "It keeps its facing while it moves"),
       "through": ("Through", "It walks through everything and is walked through"),
       "on_top": ("On top", "It is drawn over everything")]

   private static let MOVEMENT_TIP =
      "static: stands; look_around: turns now and then; wander: random steps in its range; pace_...: walks to and " +
      "fro in its range; approach: steps towards the player; custom: follows its move route. The reference games' " +
      "own: turn, roam, rotate, patrol, circuit, mirror (copies the player), in_place, invisible"
   private static let TRIGGER_TIP =
      "action: the player faces it and presses A; player_touch: the player walks into it; event_touch: it walks into " +
      "the player, or the player into it; autorun: again and again while the player waits; parallel: alongside play"

   private let scripts: WorldScripts
   private let selection: ObjectSelection
   private let check: EventCheck
   private lazy var route_box = RouteBox(Key.ROUTE) { [weak self] in self?.refresh() }
   private lazy var page_route_box = RouteBox(Key.PAGE_ROUTE) { [weak self] in self?.refresh() }

   /// The chosen page.
   private var page = 0

   /// Where a new object goes: the cell chosen last.
   private var cell = Cell(0, 0)

   init(_ world: World, _ scripts: WorldScripts, _ selection: ObjectSelection, _ check: EventCheck)
   {
      self.scripts = scripts
      self.selection = selection
      self.check = check
      super.init(world)
   }

   override func view() -> Node
   {
      settle_map()
      let names = scripts.names
      let sprites = ObjectWords.sprites(world)
      let chosen = selection.find(map_name, map?.data)
      cell = chosen.flatMap { EventEdits.cell(of: $0.object) } ?? cell

      let found = ObjectWords.problems(world, error: check.error(), sprites: sprites, maps: map_name.map { [$0] } ?? [])
      let shown = chosen.map { row in
         Node.column(form(row, names, (sprites ?? []).sorted()), pages(row, names, (sprites ?? []).sorted()))
      }

      return Node.split(is_horizontal: true,
                        Node.column(.row(map_choice), view_row, list(chosen), buttons(chosen),
                                    MapPanel.problem_list(found, none: "No object problems.")).with(fills: true),
                        .scroll(shown ?? .label("No object is chosen.", .muted)).with(width: ObjectsPanel.FORM_WIDTH))
         .with(fills: true)
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   private var view_row: Node
   {
      let data = map?.data ?? JsonObject()
      let view = data.array(ObjectEdits.VIEW)?.integers
      let has_view = !data[ObjectEdits.VIEW].is_null

      let sides = ObjectEdits.VIEW_SIDES.enumerated().map { index, side in
         let cells = view.flatMap { $0.indices.contains(index) ? $0[index] : nil } ?? 0

         return Node.number(side.capitalized, cells, 0...MapCompiler.MAX_VIEW_CELLS) { [weak self] in
            var changed = view ?? []
            changed += Array(repeating: 0, count: max(0, ObjectEdits.VIEW_SIDES.count - changed.count))
            changed[index] = $0
            self?.change_map("Object view") { try ObjectEdits.set_view($0, changed) }
         }.with(enabled: has_view)
      }

      return .column(
         .row(.check("Object view", has_view) { [weak self] is_on in
            self?.change_map("Object view") { try ObjectEdits.set_view($0, is_on ? ObjectsPanel.NEW_VIEW : nil) }
         }.with(tip: "Objects appear when the player comes this close (in cells) and go when they and their start " +
                     "are both outside. A map with a view may have \(ObjectCompiler.MAX_VIEW_OBJECTS) objects, one without " +
                     "\(ObjectCompiler.MAX_OBJECTS)", enabled: map != nil),
         .check("Stacked objects", data[ObjectEdits.STACKED] == true) { [weak self] is_on in
            self?.change_map("Stacked objects") { ObjectEdits.set_stacked($0, is_on) }
         }.with(tip: "Objects may share a cell, for data whose flags keep one of them there at a time",
                enabled: map != nil)),
         has_view ? .row(sides) : nil)
   }

   private func list(_ chosen: ObjectEdits.Row?) -> Node
   {
      let rows = map.map { ObjectEdits.rows($0.data) } ?? []
      let cells = rows.map { index, object in
         [String(index), object["name"].words, EventEdits.cell(of: object).map { "\($0.x),\($0.y)" } ?? "?",
          ObjectWords.describe(object)].map { DataTable.Cell($0) }
      }

      let columns = [DataTable.Column("ID", width: ObjectsPanel.ID_WIDTH),
                     DataTable.Column("Name", width: ObjectsPanel.NAME_WIDTH),
                     DataTable.Column("Cell", width: ObjectsPanel.CELL_WIDTH), DataTable.Column("What")]
      let selected = chosen.flatMap { chosen in rows.firstIndex { $0.index == chosen.index } }
      return Node(.table(DataTable(columns, cells, selected: selected, select: { [weak self] in
         self?.choose(rows[$0].index)
         self?.page = 0
         self?.refresh()
      }))).with(key: Key.OBJECTS, fills: true)
   }

   private func choose(_ index: Int)
   {
      if let map_name, let row = map.flatMap({ ObjectEdits.rows($0.data).first { $0.index == index } })
      {
         selection.choose(map_name, row)
      }
   }

   private func buttons(_ chosen: ObjectEdits.Row?) -> Node
   {
      return .row(
         .button("Add object") { [weak self] in self?.add() }
            .with(tip: "A new object at the chosen one's cell (the Objects tool of the Map tab places one where you " +
                       "click)", enabled: map != nil),
         .button("Remove") { [weak self] in self?.remove(chosen) }
            .with(key: Key.REMOVE, tip: "The objects after it get new numbers", enabled: chosen != nil))
   }

   private func add()
   {
      let place = cell
      var index = 0

      if change_map("Add object", { index = try ObjectEdits.add($0, at: place) })
      {
         choose(index)
         page = 0
         refresh()
      }
   }

   private func remove(_ chosen: ObjectEdits.Row?)
   {
      var shifted: [String] = []

      if let chosen, change_map("Remove object", { shifted = try ObjectEdits.remove($0, chosen.index) })
      {
         ObjectTool.shifted(shifted).map(say)
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   /// The flags a route may name, or nil when the scripts don't tell.
   private func route_flags(_ names: WorldScripts.Names) -> [String]? { names.problem == nil ? names.flags : nil }

   private func form(_ row: ObjectEdits.Row, _ names: WorldScripts.Names, _ sprites: [String]) -> Node
   {
      let (index, object) = row
      let place = cell
      let value = { (key: String) in ObjectEdits.value(object, key) }
      let movement = value("movement").words
      let name = object["name"].words

      /// Sets fields that differ from what the object has.
      func set(_ fields: [(String, Json)])
      {
         if fields.contains(where: { value($0) != $1 && !($1.is_null && value($0) == 0) })
         {
            change_map("Change object") { try ObjectEdits.set($0, index, JsonObject(fields)) }
         }
      }

      func move(_ to: Cell)
      {
         if to != place
         {
            change_map("Move object") { try ObjectEdits.move($0, index, to: to) }
         }
      }

      /// An optional name; an empty text takes it away.
      func optional(_ label: String, _ key: String, _ offered: [String]) -> Node
      {
         return .text(label, value(key).text ?? "", names: offered, placeholder: ObjectsPanel.NONE) {
            set([(key, $0.trimmed.isEmpty ? .null : .string($0.trimmed))])
         }
      }

      func number(_ label: String, _ key: String, _ range: ClosedRange<Int>) -> Node
      {
         return .number(label, value(key).integer ?? range.lowerBound, range) { set([(key, .int($0))]) }
      }

      func choice(_ label: String, _ key: String, _ offered: [String]) -> Node
      {
         return .choice(label, offered, value(key).text) { set([(key, .string($0))]) }
      }

      let vehicles = WorldRules.vehicle_names(world.file.data)
      let kinds = [ObjectsPanel.NONE] + FieldEdits.names(world.file.data, FieldEdits.OBJECT_KINDS)

      let basics: [Node] = [
         .text("Name", name) { [weak self] in self?.rename(index, from: name, to: $0.trimmed) }
            .with(tip: "Scripts know the object by this name (OBJ_ with the map's and this name)"),
         .row(.number("x", place.x, EventCompiler.CELLS) { move(Cell($0, place.y)) },
              .number("y", place.y, EventCompiler.CELLS) { move(Cell(place.x, $0)) },
              number("Level (0: any)", "elevation", 0...EventCompiler.MAX_ELEVATION)),
         .text("Sprite", value("sprite").text ?? "", names: sprites) {
            if !$0.trimmed.isEmpty
            {
               set([("sprite", .string($0.trimmed))])
            }
         }.with(tip: "The sprite asset (sprite:NAME); one the game's assets lack is invisible in the game"),
         choice("Facing", "facing", Direction.allCases.map(\.rawValue)),
         .choice("Movement", ObjectEdits.MOVEMENTS, movement) {
            let settings = MovementSettings.initial($0)
            set([("movement", .string($0))] + (settings.is_null || $0 == movement ? [] : [("movement_args", settings)]))
         }.with(tip: ObjectsPanel.MOVEMENT_TIP)]

      let moves: [Node?] = MovementSettings.view(object, vehicles: vehicles) { set([("movement_args", $0)]) } + [
         ObjectEdits.RANGED.contains(movement) ? range(value("range")) { set([("range", $0)]) } : nil,
         .row(number("Speed (2: walking)", "speed", ObjectEdits.SPEEDS),
              number("Frequency", "frequency", ObjectEdits.FREQUENCIES)),
         options(object.child("options") ?? JsonObject()) { [weak self] option, is_on in
            self?.change_map("Change option") { try ObjectEdits.set_option($0, index, option, is_on) }
         },
         movement == ObjectCompiler.CUSTOM
            ? .group("Move route", route_box.view(object["route"], of: "\(map_name ?? "") \(name)",
                                                  flags: route_flags(names)) { [weak self] steps, repeats, skips in
               self?.change_map("Set route") {
                  try ObjectEdits.set_route($0, index, steps, repeats: repeats, skips: skips)
               }
            }) : nil]

      let acts: [Node] = [
         optional("Script", "script", names.scripts),
         choice("Trigger", "trigger", ObjectCompiler.TRIGGERS).with(tip: ObjectsPanel.TRIGGER_TIP),
         .choice("Kind", kinds, value("kind").text ?? ObjectsPanel.NONE) {
            set([("kind", $0 == ObjectsPanel.NONE ? .null : .string($0))])
         }.with(tip: "One of the world's object kinds (a bush, a boulder; see the Field tab): the battle data's " +
                     "field actions on that kind are offered when the player faces it and it has no script"),
         optional("Hidden while", "flag", names.flags)
            .with(tip: "It is hidden while this flag is set (items picked up, people who left)"),
         .check("Give it self switches A to D", value("self_switches") == true) { set([("self_switches", .bool($0))]) }
            .with(tip: "Objects whose pages or scripts use self switches get them anyway"),
         number("Spotter sight (0: none)", "sight", 0...ObjectCompiler.MAX_SIGHT)
            .with(tip: "A spotter that faces the player within this many cells walks up and runs its script"),
         optional("Sight off once", "until", names.flags)
            .with(tip: "Once this flag is set, the spotter no longer spots the player",
                  enabled: ObjectEdits.is_spotter(object))]

      return .group("Object \(index)", .column(basics + moves.compactMap { $0 } + acts))
   }

   private func rename(_ index: Int, from old: String, to name: String)
   {
      if name != old, change_map("Rename object", { try ObjectEdits.rename($0, index, to: name) })
      {
         choose(index)
         refresh()
      }
   }

   private func range(_ value: Json, prefix: String = "", _ set: @escaping (Json) -> Void) -> Node
   {
      let sides = value.array?.integers ?? []
      let (x, y) = sides.count == 2 ? (sides[0], sides[1]) : (1, 1)

      return .row(.number("Range x", x, ObjectEdits.RANGES) { set(.integers([$0, y])) }.with(key: "\(prefix)Range x"),
                  .number("Range y", y, ObjectEdits.RANGES) { set(.integers([x, $0])) }.with(key: "\(prefix)Range y"))
   }

   /// The movement options; the default is told as nil.
   private func options(_ given: JsonObject, prefix: String = "", _ set: @escaping (String, Bool?) -> Void) -> Node
   {
      let boxes = ObjectEdits.OPTIONS.map { option, normal in
         let (label, tip) = ObjectsPanel.OPTION_WORDS[option] ?? (option, "")
         return Node.check(label, given.get(option, missing: .bool(normal)) == true) {
            set(option, $0 == normal ? nil : $0)
         }.with(key: prefix + label, tip: tip)
      }

      return .column(.row(Array(boxes.prefix(ObjectsPanel.OPTIONS_IN_A_ROW))),
                     .row(Array(boxes.dropFirst(ObjectsPanel.OPTIONS_IN_A_ROW))))
   }

   // -- pages --------------------------------------------------------------------------------------------------------

   private func pages(_ row: ObjectEdits.Row, _ names: WorldScripts.Names, _ sprites: [String]) -> Node
   {
      let pages = ObjectEdits.pages(row.object)
      page = min(page, max(0, pages.count - 1))
      let shown = pages.indices.contains(page) ? pages[page].object : nil

      let entries = pages.enumerated().map { index, page in
         ListEntry(String(index), "\(index + 1). " + (page.object.map(ObjectWords.describe(page:)) ?? "?"))
      }
      let list = EntryList(entries, selected: String(page)) { [weak self] in
         self?.page = Int($0) ?? 0
         self?.refresh()
      }

      return .group("Pages (the last whose conditions all hold applies)", .column(
         Node(.list(list)).with(key: Key.PAGES, height: ObjectsPanel.PAGES_HEIGHT),
         .row(.button("Add") { [weak self] in self?.add_page(row, names) }
                 .with(key: Key.ADD_PAGE, tip: "A page that waits for a flag, or self switch A"),
              .button("Remove") { [weak self] in self?.remove_page(row) }.with(key: Key.REMOVE_PAGE, enabled: shown != nil),
              .button("Up") { [weak self] in self?.move_page(row, by: -1) }
                 .with(tip: "Later pages win over earlier ones", enabled: page > 0),
              .button("Down") { [weak self] in self?.move_page(row, by: 1) }.with(enabled: page + 1 < pages.count)),
         shown.map { conditions(row, $0, names) },
         shown.map { page_form(row, $0, names, sprites) }))
   }

   private func add_page(_ row: ObjectEdits.Row, _ names: WorldScripts.Names)
   {
      let when: (String, Json) = names.flags.first.map { ("flag", .string($0)) } ?? ("self", "A")
      let key = row.object.has("script") ? "script" : "facing"
      let fields = JsonObject([(key, ObjectEdits.value(row.object, key))])
      var added = 0

      if change_map("Add page", { added = try ObjectEdits.add_page($0, row.index, when: JsonObject([when]), fields) })
      {
         page = added
         refresh()
      }
   }

   private func remove_page(_ row: ObjectEdits.Row)
   {
      let removed = page
      change_map("Remove page") { try ObjectEdits.remove_page($0, row.index, removed) }
   }

   private func move_page(_ row: ObjectEdits.Row, by delta: Int)
   {
      let (from, to) = (page, page + delta)

      if change_map("Move page", { try ObjectEdits.move_page($0, row.index, from, to: to) })
      {
         page = to
         refresh()
      }
   }

   private func change_page(_ row: ObjectEdits.Row, when: JsonObject? = nil, _ fields: [(String, Json)] = [])
   {
      let changed = page
      change_map("Change page") { try ObjectEdits.set_page($0, row.index, changed, when: when, JsonObject(fields)) }
   }

   private func conditions(_ row: ObjectEdits.Row, _ page: JsonObject, _ names: WorldScripts.Names) -> Node
   {
      let when = page.child("when") ?? JsonObject()
      let switches = when.text("self").map { [$0] } ?? when.texts("self")

      let set = { [weak self] (key: String, value: Json) in
         if when[key] != value
         {
            self?.change_page(row, when: JsonObject([(key, value)]))
         }
      }

      let name = { (label: String, key: String, offered: [String]) in
         Node.text(label, when.text(key) ?? "", names: offered, placeholder: ObjectsPanel.NONE) {
            set(key, $0.trimmed.isEmpty ? .null : .string($0.trimmed))
         }
      }

      let boxes = ObjectCompiler.SELF_SWITCHES.map { letter in
         Node.check(letter, switches.contains(letter)) { is_on in
            set("self", .strings(is_on ? switches + [letter] : switches.filter { $0 != letter }))
         }
      }

      return .column(
         name("While flag", "flag", names.flags),
         name("While variable", "var", names.variables.map(\.name)),
         .row(.number("Is at least", when.integer("value") ?? 1, EventCompiler.VALUES) { set("value", .int($0)) }
                 .with(enabled: when.has("var")),
              .check("Exactly", when["equal"] == true) { set("equal", .bool($0)) }.with(enabled: when.has("var"))),
         .row([.label("While self switches")] + boxes))
   }

   private func page_form(_ row: ObjectEdits.Row, _ page: JsonObject, _ names: WorldScripts.Names,
                          _ sprites: [String]) -> Node
   {
      let set = { [weak self] (key: String, value: Json) in
         if page[key] != value
         {
            self?.change_page(row, [(key, value)])
         }
      }

      let hidden = Node.check("Absent while this page applies", page["hidden"] == true) { set("hidden", .bool($0)) }

      guard page["hidden"] != true else
      {
         return hidden
      }

      let choice = { (label: String, key: String, offered: [String]) in
         Node.choice(label, [ObjectsPanel.KEPT] + offered, page.text(key) ?? ObjectsPanel.KEPT) {
            set(key, $0 == ObjectsPanel.KEPT ? .null : .string($0))
         }.with(key: Key.PAGE + label)
      }

      let name = { (label: String, key: String, offered: [String]) in
         Node.text(label, page.text(key) ?? "", names: offered, placeholder: ObjectsPanel.KEPT) {
            set(key, $0.trimmed.isEmpty ? .null : .string($0.trimmed))
         }
      }

      let number = { (label: String, key: String, most: Int) in
         Node.number("\(label) (0: the object's)", page.integer(key) ?? 0, 0...most) { set(key, $0 == 0 ? .null : .int($0)) }
      }

      let movement = page.text("movement") ?? ObjectEdits.value(row.object, "movement").words
      let given = page.child("options")

      return .column(
         hidden,
         name("Sprite", "sprite", sprites),
         choice("Facing", "facing", Direction.allCases.map(\.rawValue)),
         choice("Movement", "movement", ObjectEdits.MOVEMENTS),
         page.has("movement") ? .column(MovementSettings.view(page, vehicles: WorldRules.vehicle_names(world.file.data)) {
            set("movement_args", $0)
         }) : nil,
         .check("Its own range", page.has("range")) { set("range", $0 ? [1, 1] : .null) }
            .with(enabled: ObjectEdits.RANGED.contains(movement)),
         page.has("range") ? range(page["range"], prefix: Key.PAGE) { set("range", $0) } : nil,
         .row(number("Speed", "speed", ObjectEdits.SPEEDS.upperBound),
              number("Frequency", "frequency", ObjectEdits.FREQUENCIES.upperBound)),
         .check("Its own options", given != nil) { set("options", $0 ? [:] : .null) },
         given.map { given in
            options(given, prefix: Key.PAGE) { [weak self] option, is_on in
               let changed = self?.page ?? 0
               self?.change_map("Change page") {
                  try ObjectEdits.set_option($0, row.index, page: changed, option, is_on)
               }
            }
         },
         page_route(row, page, names),
         name("Script", "script", names.scripts),
         choice("Trigger", "trigger", ObjectCompiler.TRIGGERS))
   }

   private func page_route(_ row: ObjectEdits.Row, _ page: JsonObject, _ names: WorldScripts.Names) -> Node
   {
      let number = self.page
      let set = { [weak self] (label: String, steps: [String]?, repeats: Bool?, skips: Bool?) -> Void in
         self?.change_map(label) {
            try ObjectEdits.set_route($0, row.index, page: number, steps, repeats: repeats, skips: skips)
         }
      }

      let place = "\(map_name ?? "") \(row.object["name"].words) \(number)"
      return .column(
         .check("Its own move route (movement custom)", page.has("route")) {
            set($0 ? "Set route" : "Remove route", $0 ? ObjectEdits.NEW_STEPS : nil, nil, nil)
         },
         page.has("route") ? page_route_box.view(page["route"], of: place, flags: route_flags(names)) {
            set("Set route", $0, $1, $2)
         } : nil)
   }
}
