/// The Events tab: a map's warps, triggers and signs with a form for the chosen one, its area, and the world's scripts
/// manifest and step hooks.
final class EventsPanel: MapPanel
{
   /// The keys of the panel's controls.
   enum Key
   {
      static let EVENTS = "event list"
      static let REMOVE = "remove event"
      static let HOOKS = "hooks"
      static let ADD_HOOK = "add hook"
      static let REMOVE_HOOK = "remove hook"
   }

   private static let WORLD_WIDTH = 280.0
   private static let HOOKS_HEIGHT = 110.0
   private static let EVENT_WIDTH = 90.0
   private static let CELL_WIDTH = 80.0
   private static let FORM_HEIGHT = 300.0
   private static let OWN_AREA = "its own area"
   private static let WORLD_DEFAULT = "(world default)"
   private static let NEW_PERIOD = 16
   private static let SCRIPT_ENDINGS = ["json"]

   private let scripts: WorldScripts
   private let selection: EventSelection
   private let check: EventCheck
   private var hook: String?

   /// Where a new event goes: the cell chosen last.
   private var cell = Cell(0, 0)

   init(_ world: World, _ scripts: WorldScripts, _ selection: EventSelection, _ check: EventCheck)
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
      let chosen = selection.find(map_name, map?.data)
      cell = chosen.flatMap { EventEdits.cell(of: $0.event) } ?? cell

      let form = Node.scroll(.column(chosen.map { event_form($0, names) } ?? .label("No event is chosen.", .muted),
                                     problems(names)))

      return Node.split(is_horizontal: true,
                        Node.split(is_horizontal: false,
                                   Node.column(map_row, list(chosen), buttons(chosen)).with(fills: true),
                                   form.with(height: EventsPanel.FORM_HEIGHT)).with(fills: true),
                        .scroll(world_box(names)).with(width: EventsPanel.WORLD_WIDTH)).with(fills: true)
   }

   private func problems(_ names: WorldScripts.Names) -> Node
   {
      let shown = map_name.map { [$0] } ?? []
      let found = EventEdits.problems(world, error: check.error(), waiting: names.waiting, maps: shown)
      return MapPanel.problem_list(found, none: "No event problems.")
   }

   // -- the map ------------------------------------------------------------------------------------------------------

   private var map_row: Node
   {
      let data = map?.data ?? JsonObject()
      let name = map_name ?? ""
      let area = EventEdits.area(data, name)
      let others = world.map_names.filter { $0 != name }

      return .row(map_choice + [
         .choice("Area", [EventsPanel.OWN_AREA] + others, area == name ? EventsPanel.OWN_AREA : area) { [weak self] in
            let root = $0 == EventsPanel.OWN_AREA ? nil : $0
            self?.change_map("Set area") { EventEdits.set_area($0, name, root) }
         }.with(tip: "The outdoor map whose area this map is in: leaving the area clears its area flags and " +
                     "variables. Interiors name their town; outdoor maps are their own area.", enabled: map != nil),
         .check("Events on unpainted cells", data[EventEdits.UNPAINTED].flag == true) { [weak self] is_allowed in
            self?.change_map("Unpainted events") { EventEdits.set_unpainted($0, is_allowed) }
         }.with(tip: "Lets this map's warps, triggers and objects stand on unpainted cells, and warps land on them " +
                     "(for imported maps; the walker never steps onto such a cell by itself)", enabled: map != nil)])
   }

   // -- the events ---------------------------------------------------------------------------------------------------

   private func list(_ chosen: EventEdits.Row?) -> Node
   {
      let rows = map.map { EventEdits.rows($0.data) } ?? []
      let cells = rows.map { kind, index, event in
         ["\(kind.word) \(index)", EventEdits.cell(of: event).map { "\($0.x),\($0.y)" } ?? "?",
          EventEdits.describe(kind, event)].map { DataTable.Cell($0) }
      }
      let selected = chosen.flatMap { chosen in
         rows.firstIndex { ($0.kind, $0.index) == (chosen.kind, chosen.index) }
      }

      let columns = [DataTable.Column("Event", width: EventsPanel.EVENT_WIDTH),
                     DataTable.Column("Cell", width: EventsPanel.CELL_WIDTH), DataTable.Column("What")]
      return Node(.table(DataTable(columns, cells, selected: selected, select: { [weak self] in
         self?.choose(rows[$0].kind, rows[$0].index, EventEdits.cell(of: rows[$0].event))
      }))).with(key: Key.EVENTS, fills: true)
   }

   private func choose(_ kind: MapEventKind, _ index: Int, _ cell: Cell?)
   {
      if let map_name
      {
         selection.choose(map_name, kind, index, cell)
      }

      refresh()
   }

   private func buttons(_ chosen: EventEdits.Row?) -> Node
   {
      let adds = MapEventKind.allCases.map { kind in
         Node.button("Add \(kind.word)") { [weak self] in self?.add(kind) }
            .with(tip: "A new \(kind.word) at the chosen event's cell (the Events tool of the Map tab places one where " +
                       "you click)", enabled: map != nil)
      }

      return .row(adds + [.button("Remove") { [weak self] in self?.remove(chosen) }
         .with(key: Key.REMOVE, tip: "The warps after a removed one get new numbers, also where this map's warps " +
                                     "name them", enabled: chosen != nil)])
   }

   private func add(_ kind: MapEventKind)
   {
      let place = cell
      var index = 0

      if change_map("Add \(kind.word)", { index = try EventEdits.add($0, kind, at: place) })
      {
         choose(kind, index, place)
      }
   }

   private func remove(_ chosen: EventEdits.Row?)
   {
      if let chosen, let map_name
      {
         change_map("Remove \(chosen.kind.word)") { _ in
            try EventEdits.remove(world, map_name, chosen.kind, chosen.index)
         }
      }
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   private func event_form(_ chosen: EventEdits.Row, _ names: WorldScripts.Names) -> Node
   {
      let (kind, index, event) = chosen
      let place = cell

      /// Sets fields that differ from what the event has.
      func set(_ fields: [(String, Json)])
      {
         let missing: (String) -> Json = { $0 == "elevation" ? 0 : .null }

         if fields.contains(where: { event.get($0, missing: missing($0)) != $1 })
         {
            change_map("Change \(kind.word)") { try EventEdits.set($0, kind, index, JsonObject(fields)) }
         }
      }

      func move(_ to: Cell)
      {
         if to != place, change_map("Move \(kind.word)", { try EventEdits.move($0, kind, index, to: to) })
         {
            choose(kind, index, to)
         }
      }

      /// An optional name; an empty text takes it away.
      func name(_ label: String, _ key: String, _ offered: [String], placeholder: String = "none") -> Node
      {
         return .text(label, event.text(key) ?? "", names: offered, placeholder: placeholder) { text in
            set([(key, text.trimmed.isEmpty ? .null : .string(text.trimmed))])
         }
      }

      let common: [Node] = [
         .row(.number("x", place.x, EventCompiler.CELLS) { move(Cell($0, place.y)) },
              .number("y", place.y, EventCompiler.CELLS) { move(Cell(place.x, $0)) }),
         .number("Level (0: any)", event.integer("elevation") ?? 0, 0...EventCompiler.MAX_ELEVATION) {
            set([("elevation", .int($0))])
         }]
      let own: [Node]

      switch kind
      {
         case .warps:
            own = warp_fields(event, set, door: name("Door", "door", DoorBindingEdits.door_keys(world)))

         case .triggers:
            own = [name("Script", "script", names.scripts)] + condition_fields(event, names, set)

         case .signs:
            let facings = [EventEdits.ANY_FACING] + Direction.allCases.map(\.rawValue)
            own = [name("Script", "script", names.scripts),
                   .choice("Read facing", facings, event.text("facing") ?? EventEdits.ANY_FACING) {
                      set([("facing", $0 == EventEdits.ANY_FACING ? .null : .string($0))])
                   },
                   name("Gone once", "flag", names.flags)
                      .with(tip: "Once this flag is set the sign is gone (hidden items: the script sets it)")]
      }

      return .group("\(kind.word.capitalized) \(index)", .column(common + own))
   }

   private func warp_fields(_ event: JsonObject, _ set: @escaping ([(String, Json)]) -> Void, door: Node) -> [Node]
   {
      let trigger = EventEdits.trigger(event)
      let direction = event.text("direction") ?? Direction.down.rawValue
      let transition = event.text("transition") ?? EventsPanel.WORLD_DEFAULT

      return [
         .choice("To map", world.map_names + [EventCompiler.DYNAMIC_TO], event.text("to")) { set([("to", .string($0))]) }
            .with(tip: "The map it lands on; \(EventCompiler.DYNAMIC_TO): the game decides when the warp fires (the " +
                       "exit of a shared interior back to where the player came from)"),
         .number("Its warp", event.integer("warp") ?? 0, 0...EventCompiler.MAX_WARPS - 1) { set([("warp", .int($0))]) },
         .choice("Fires on", EventCompiler.WARP_TRIGGERS, trigger) { name in
            set([("trigger", name == EventCompiler.STEP ? .null : .string(name)),
                 ("direction", EventEdits.DIRECTED.contains(name) ? .string(direction) : .null)])
         }.with(tip: "step: arriving on the cell; press: pressing the direction while standing on it; arrow: the " +
                     "same, facing that way already (arrows at a map's edge); door: pressing the direction from the " +
                     "cell before it (the game opens the door); none: never (a landing other warps name)"),
         .choice("Direction", Direction.allCases.map(\.rawValue), direction) { set([("direction", .string($0))]) }
            .with(enabled: EventEdits.DIRECTED.contains(trigger)),
         .choice("Transition", [EventsPanel.WORLD_DEFAULT] + WorldTree.TRANSITIONS, transition) {
            set([("transition", $0 == EventsPanel.WORLD_DEFAULT ? .null : .string($0))])
         }.with(tip: "How the screen changes on this warp (the Locations tab sets the world's default)"),
         door.with(tip: "The door asset this warp's cell plays when the warp opens it; it wins over a binding by " +
                        "metatile (the Doors tab)")]
   }

   private func condition_fields(_ event: JsonObject, _ names: WorldScripts.Names,
                                 _ set: @escaping ([(String, Json)]) -> Void) -> [Node]
   {
      let value = event.integer("value") ?? 0
      let problem = EventEdits.immediate_problem(event, waiting: names.waiting)

      return [
         .text("While variable", event.text("var") ?? "", names: names.variables.map(\.name), placeholder: "always") {
            let name = $0.trimmed
            set(name.isEmpty ? [("var", .null), ("value", .null)] : [("var", .string(name)), ("value", .int(value))])
         },
         .number("Holds", value, EventCompiler.VALUES) { set([("value", .int($0))]) }.with(enabled: event.has("var")),
         .choice("Runs", EventEdits.RUNS, event.text("run") ?? EventCompiler.STEP) {
            set([("run", $0 == EventCompiler.STEP ? .null : .string($0))])
         }.with(tip: "step: the walker stops and the script runs; immediate: the script runs to its end at once " +
                     "while the walker keeps walking, and the cell's next events are still checked (it may not wait)")]
         + (problem.map { [.label($0, .error)] } ?? [])
   }

   // -- the world ----------------------------------------------------------------------------------------------------

   private func world_box(_ names: WorldScripts.Names) -> Node
   {
      let file = world.file.data.text(EventEdits.SCRIPTS)
      let found = names.problem ?? "\(names.scripts.count) scripts, \(names.flags.count) flags, " +
                                   "\(names.variables.count) variables"
      let hooks = EventEdits.hooks(world.file.data)
      hook = hook.flatMap { name in hooks.contains { $0.text("name") == name } ? name : nil }

      let entries = hooks.map { ListEntry($0.text("name") ?? "", EventEdits.describe(hook: $0)) }
      let list = EntryList(entries, selected: hook) { [weak self] in
         self?.hook = $0
         self?.refresh()
      }

      return .group("World", .column(
         .label("Scripts: \(file ?? names.file.map(Files.name) ?? "none (events that run scripts need one)")"),
         names.file == nil ? nil : .label(found, names.problem == nil ? .muted : .error),
         .button("Scripts manifest...") { [weak self] in self?.choose_scripts() }
            .with(tip: "The manifest events take scripts, flags and variables from; the game's project.json must " +
                       "name the same file"),
         .label("Step hooks (game code that runs every so many steps)"),
         Node(.list(list)).with(key: Key.HOOKS, height: EventsPanel.HOOKS_HEIGHT),
         .row(.button("Add...") { [weak self] in self?.add_hook() }.with(key: Key.ADD_HOOK),
              .button("Remove") { [weak self] in self?.remove_hook() }
                 .with(key: Key.REMOVE_HOOK, tip: "The numbers of the hooks after it change", enabled: hook != nil))))
   }

   private func choose_scripts()
   {
      let folder = Files.folder(of: world.file.path)

      if let path = host.open_file(FileQuestion("Scripts manifest", EventsPanel.SCRIPT_ENDINGS, folder: folder))
      {
         change("Set scripts manifest") { $0[EventEdits.SCRIPTS] = .string(Files.relative(path, to: folder)) }
      }
   }

   private func add_hook()
   {
      guard let name = host.ask_text("Step hook", "Name (an identifier, such as step_counter):", start: "")?.trimmed,
            !name.isEmpty,
            let period = host.ask_text("Step hook", "Every how many steps (a power of two)?",
                                       start: String(EventsPanel.NEW_PERIOD)) else
      {
         return
      }

      // What isn't a number is no power of two either, so it is refused with the same words.
      if change("Add step hook", { try EventEdits.add_hook($0, name, period: Int(period.trimmed) ?? 0) })
      {
         hook = name
         refresh()
      }
   }

   private func remove_hook()
   {
      if let hook
      {
         change("Remove step hook") { try EventEdits.remove_hook($0, hook) }
      }
   }
}
