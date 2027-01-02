import Foundation

/// Screen plans: a full-screen scene's layers, palettes, windows and sprites as data, shown as the GBA shows them and
/// written as the C++ tables the engine's screens take.
final class PlansPanel: AssetPanel
{
   enum Key
   {
      static let ITEMS = "plan items"
      static let PREVIEW = "plan preview"
      static let PROBLEMS = "plan problems"
      static let FRAMES = "fade calls"
   }

   private static let ITEMS_WIDTH = 330.0
   private static let FORM_WIDTH = 300.0
   private static let PROBLEMS_HEIGHT = 200.0
   private static let ZOOM = 2
   private static let NO_FADE = "(no transition)"
   private static let NO_ASSET = "(none)"
   private static let OWN_FADE = "A fade of its own"
   private static let NEW_NAME = "menu"
   private static let PLAN_ENDINGS = ["json"]
   private static let HEADER_ENDINGS = ["h"]
   private static let MISSING = " (missing)"
   private static let SEPARATOR: Character = " "
   private static let DELAY = -128...127

   /// How each transition is called.
   private static let NAMES = ["open": "Before it is set up", "in": "Coming in", "out": "Going out"]
   private static let FADES = ["none": "None", "to_black": "To black", "from_black": "From black",
                               "to_white": "To white",
                               "from_white": "From white"]

   /// What the right side tells below the preview.
   private enum Info: String, CaseIterable
   {
      case problems = "Problems"
      case memory = "Video memory"
      case exit = "How it leaves"
   }

   /// What the preview showed last, with what it was drawn from.
   private struct Shown
   {
      let state: String
      let image: PixelImage?
      let problems: [PlanCheck.Problem]
      let memory: [String]
   }

   private var rules: PlanRules?
   private var rules_problem: String?

   /// The plans found beside the manifest, once they were looked for.
   private var files: [String]?

   /// The plans opened so far, by file.
   private var opened: [String: Document] = [:]
   private var path: String?
   private var section = PlanSection.layers
   private var index: Int?
   private var look = PlanPicture.Look()
   private var info = Info.problems
   private var shown: Shown?

   /// The manifest another folder's plan draws from.
   private var other: AssetProject?
   private lazy var bar = FrameBar { [weak self] in self?.show_call($0) }

   override var inner_panels: [Panel] { [bar] }
   override var own_documents: [Document] { opened.sorted { $0.key < $1.key }.map(\.value) }
   override var document: Document { plan ?? project.document }

   private var plan: Document? { path.flatMap { opened[$0] } }

   override func appear()
   {
      files = nil
      shown = nil
   }

   override func leave() { bar.stop() }

   // -- the files ----------------------------------------------------------------------------------------------------

   private func open(_ next: String) throws
   {
      opened[next] = try opened[next] ?? ScreenPlans.open(next)
      (path, section, index, shown, other) = (next, .layers, nil, nil, nil)
      bar.stop()
   }

   /// Reads the engine's words and finds the plans, when that is still to be done.
   private func prepare()
   {
      if rules == nil && rules_problem == nil
      {
         do
         {
            rules = try PlanRules(project.engine)
         }
         catch
         {
            rules_problem = words(for: error)
         }
      }

      let found = files ?? ScreenPlans.files(of: project.document.path)
      files = found

      if path == nil, let first = found.first
      {
         try? open(first)
      }
   }

   private func choose(_ next: String)
   {
      attempt("Open screen plan") { try open(next) }
   }

   private func create()
   {
      if let rules, let name = ask("New screen plan", "Name (small letters, digits and _):", start: PlansPanel.NEW_NAME)
      {
         attempt("New screen plan")
         {
            let made = try ScreenPlans.create(for: project.document.path, name, rules)
            files = nil
            opened[made.path] = made
            try open(made.path)
         }
      }
   }

   private func open_other()
   {
      if let next = host.open_file(FileQuestion("Open screen plan", PlansPanel.PLAN_ENDINGS, folder: project.folder))
      {
         choose(Files.full_path(next))
      }
   }

   private func export()
   {
      guard let plan, let rules else
      {
         return
      }

      let question = FileQuestion("Export screen plan", PlansPanel.HEADER_ENDINGS, folder: Files.folder(of: plan.path),
                                  name: "\(ScreenPlans.name(plan.data))_screen.h")

      guard let to = host.save_file(question) else
      {
         return
      }

      let is_done = attempt("Export screen plan")
      {
         let text = try PlanExport.header(plan.data, source: Files.name(of: plan.path), rules)
         try Files.write(to, Array(text.utf8))
      }

      if is_done
      {
         let left = PlanCheck.problems(plan.data, source_project, rules).count
         say("Wrote \(to)" + (left > 0 ? " (\(left) problem(s) remain: see Problems)" : ""))
      }
   }

   /// The manifest the plan draws from: this one, or that of the plan's own game.
   private var source_project: AssetProject?
   {
      guard let plan, case let wanted = ScreenPlans.manifest(of: plan),
            wanted != Files.full_path(project.document.path) else
      {
         return project
      }

      if other?.document.path != wanted
      {
         other = (try? Document.open(wanted, schema: AssetCompiler.SCHEMA)).map {
            AssetProject($0, engine: project.engine, page: project.page)
         }
      }

      return other
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   @discardableResult
   private func edit(_ label: String, _ work: (Document, PlanRules) throws -> Void) -> Bool
   {
      guard let plan, let rules else
      {
         return false
      }

      return change(label, in: plan) { try work(plan, rules) }
   }

   private func add()
   {
      var at: Int?

      if edit("Add \(section.title.lowercased())", { at = try ScreenPlans.add($0, section, [], $1) })
      {
         index = at
         refresh()
      }
   }

   private func remove()
   {
      if let index, edit("Remove \(section.title.lowercased())",
                         { plan, _ in try ScreenPlans.remove(plan, section, index) })
      {
         self.index = nil
         refresh()
      }
   }

   private func move(by step: Int)
   {
      var to = index

      if let index, edit("Move \(section.title.lowercased())", { plan, _ in
         to = try ScreenPlans.move(plan, section, index, by: step)
      })
      {
         self.index = to
         refresh()
      }
   }

   private func set(_ field: PlanField, _ value: Json)
   {
      if let index, let item, item[field.key] != value
      {
         edit(field.label) { try ScreenPlans.set($0, section, index, [(field.key, value)], $1) }
      }
   }

   private var item: PlanItem?
   {
      let items = plan.map { ScreenPlans.items($0.data, section) } ?? []
      return index.flatMap { items.indices.contains($0) ? items[$0] : nil }
   }

   private func set_steps(_ text: String)
   {
      let steps = text.split { $0 == "," || $0.isWhitespace }.map(String.init)

      if let plan, let rules, steps != ScreenPlans.steps(plan.data, rules)
      {
         edit("Frame steps") { try ScreenPlans.set_steps($0, steps, $1) }
      }
   }

   private func set_transition(_ which: String, _ value: Json)
   {
      if let plan, ScreenPlans.transition(plan.data, which) != value
      {
         edit("Transition") { plan, _ in try ScreenPlans.set_transition(plan, which, value) }
      }
   }

   private func set_exit(_ call: String, _ next: String)
   {
      if let plan, case let exit = ScreenExit(plan.data), exit.call != call || exit.next != next
      {
         edit("How it leaves") { try ScreenExit.set($0, call, next: next, $1) }
      }
   }

   private func pick(_ id: String)
   {
      let parts = id.split(separator: PlansPanel.SEPARATOR)
      section = parts.first.flatMap { PlanSection(rawValue: String($0)) } ?? section
      index = parts.count > 1 ? Int(parts[1]) : nil
      refresh()
   }

   // -- the left side ------------------------------------------------------------------------------------------------

   /// An item in a line of the list.
   private static func title(_ item: PlanItem, _ rules: PlanRules) -> String
   {
      func asset(_ key: String) -> String { item.text(key).isEmpty ? NO_ASSET : item.text(key) }

      switch item.section
      {
         case .layers:
            let loads = [item.text("tiles"), item.text("tilemap")].filter { !$0.isEmpty }.joined(separator: " ")
            return "Layer \(item.number("bg"))\(item.flag("later") ? " (later)" : ""): tile block " +
                   "\(item.number("char_block")), map block \(item.number("screen_block"))  \(loads)"

         case .palettes:
            let is_sprites = item.text("target") == PlanField.SPRITE
            let place = is_sprites ? "sprites, tag \(item.number("tag"))" : "bank \(item.number("bank"))"
            return "\(asset("palette")) → \(place)"

         case .windows:
            let tiles = item.number("w") * item.number("h")
            return "\(item.text("name")): layer \(item.number("bg")), \(item.number("w")) x \(item.number("h")) at " +
                   "\(item.number("x")),\(item.number("y")), \(tiles) tiles \(tiles * rules.window_tile_bytes) bytes"

         case .sheets:
            let tiles = item.text("tiles")
            return "Tag \(item.number("tag")): \(tiles.isEmpty ? "\(item.number("reserve")) reserved tiles" : tiles)"

         case .sprites:
            return "\(item.text("name")): sheet \(item.number("sheet")) at \(item.number("x")),\(item.number("y"))"
      }
   }

   private func items(_ plan: Document, _ rules: PlanRules) -> Node
   {
      let entries = PlanSection.allCases.map { section in
         ListEntry(section.rawValue, section.title,
                   entries: ScreenPlans.items(plan.data, section).enumerated().map {
                      ListEntry("\(section.rawValue)\(PlansPanel.SEPARATOR)\($0)", PlansPanel.title($1, rules))
                   })
      }
      let picked = section.rawValue + (index.map { "\(PlansPanel.SEPARATOR)\($0)" } ?? "")
      let has_item = item != nil

      return .column(
         Node(.list(EntryList(entries, selected: picked) { [weak self] in self?.pick($0) }))
            .with(key: Key.ITEMS, fills: true),
         .row(Node.button("Add") { [weak self] in self?.add() }.with(tip: "Adds one to the list that is picked"),
              .button("Remove") { [weak self] in self?.remove() }.with(enabled: has_item),
              .button("Up") { [weak self] in self?.move(by: -1) }.with(enabled: has_item),
              .button("Down") { [weak self] in self?.move(by: 1) }.with(enabled: has_item)))
   }

   private func transition(_ which: String, _ plan: Document) -> [Node]
   {
      let value = ScreenPlans.transition(plan.data, which)
      let names = ScreenFade.WORDS.compactMap { PlansPanel.FADES[$0] } + [PlansPanel.OWN_FADE]
      let chosen = value.text.flatMap { PlansPanel.FADES[$0] } ?? PlansPanel.OWN_FADE
      let title = PlansPanel.NAMES[which] ?? which

      let choice = Node.choice(title, names, chosen)
      { [weak self] name in
         let word = PlansPanel.FADES.first { $0.value == name }?.key
         self?.set_transition(which, word.map { .string($0) } ??
                                     (value.object == nil ? .object(PlansPanel.new_fade()) : value))
      }

      guard let fade = value.object else
      {
         return [choice]
      }

      func set(_ key: String, _ value: Json)
      {
         let changed = fade.copy()
         changed[key] = value
         set_transition(which, .object(changed))
      }

      func level(_ label: String, _ key: String, _ missing: Int) -> Node
      {
         return Node.number(label, fade.integer(key) ?? missing,
                            ScreenFade.CLEAR...ScreenFade.FULL) { set(key, .int($0)) }
            .with(key: "\(which) \(key)", tip: "0: the loaded colors, 16: only the fade's color")
      }

      let color = Color8(manifest: fade["color"]) ?? Color8(0, 0, 0)
      return [
         choice,
         .row(level("From", "from", ScreenFade.CLEAR), level("to", "to", ScreenFade.FULL),
              Node.number("Delay", fade.integer("delay") ?? 0, PlansPanel.DELAY) { set("delay", .int($0)) }
                 .with(key: "\(which) delay", tip: "Display frames between steps; below 0: larger steps")),
         .row(Node.text("Banks", fade.get("mask", missing: "all").words) {
                 set("mask", PythonNumber.parse($0).map { .int($0) } ?? .string($0.trimmed))
              }.with(key: "\(which) banks",
                     tip: "all, bg (backgrounds), obj (sprites), or a number with a bit for each bank"),
              Node.button("Color \(color.manifest_text)...") { [weak self] in
                 if let picked = self?.host.ask_color("Fade color", start: color)
                 {
                    set("color", .string(picked.manifest_text))
                 }
              }.with(key: "\(which) color"))]
   }

   private static func new_fade() -> JsonObject
   {
      return JsonObject([("mask", "all"), ("delay", 0), ("from", .int(ScreenFade.CLEAR)), ("to", .int(ScreenFade.FULL)),
                         ("color", "#000000")])
   }

   private func exit(_ plan: Document) -> Node
   {
      let exit = ScreenExit(plan.data)
      let own = ScreenPlans.name(plan.data)
      let others = (files ?? []).compactMap { try? JsonText.load($0).text("name") }.filter { $0 != own }

      return .column(
         .choice("Leaves", ScreenExit.CALLS.map(\.label), exit.kind.label) { [weak self] label in
            let call = ScreenExit.CALLS.first { $0.label == label } ?? exit.kind
            self?.set_exit(call.name, call.replaces ? exit.next : "")
         },
         Node.text("Next screen", exit.next, names: others) { [weak self] in self?.set_exit(exit.call, $0.trimmed) }
            .with(tip: "The name of the plan of the screen that takes its place", enabled: exit.kind.replaces))
   }

   private func left_side(_ plan: Document, _ rules: PlanRules) -> Node
   {
      let mode = ScreenPlans.mode(plan.data)
      let storage = PlanExport.window_storage(plan.data, rules)
      let windows = ScreenPlans.items(plan.data, .windows).count
      let known = rules.steps.map(\.word).joined(separator: ", ")

      let settings = Node.column(
         [.label("Windows: \(windows), with \(storage.tiles) tiles, \(storage.bytes) bytes of the screen's own memory",
                 .muted),
          Node.text("Each frame", ScreenPlans.steps(plan.data, rules).joined(separator: ", ")) { [weak self] in
             self?.set_steps($0)
          }.with(tip: "What the screen does in each frame, in order: \(known)")] +
         ScreenPlans.TRANSITIONS.flatMap { transition($0.key, plan) } + [exit(plan)])

      return Node.split(is_horizontal: false,
         Node.column(
            .row(Node.text("Name", ScreenPlans.name(plan.data)) { [weak self] name in
                    self?.edit("Plan name") { plan, _ in try ScreenPlans.set_name(plan, name.trimmed) }
                 }.with(tip: "Small letters, digits and _: the exported names begin with it"),
                 Node.number("Mode", mode, 0...max(mode, ScreenPlans.LAYERS.count - 1)) { [weak self] mode in
                    self?.edit("Display mode") { plan, _ in try ScreenPlans.set_mode(plan, mode) }
                 }.with(tip: "0: four plain layers; 1: layers 0 and 1, and 2 that turns; 2: layers 2 and 3 that turn")),
            items(plan, rules)).with(fills: true),
         .scroll(settings)).with(width: PlansPanel.ITEMS_WIDTH)
   }

   // -- the form -----------------------------------------------------------------------------------------------------

   private func control(_ field: PlanField, _ item: PlanItem, _ rules: PlanRules) -> Node
   {
      let value = item[field.key]

      switch field.content
      {
         case .number(let range):
            let number = value.integer ?? 0
            let shown = min(range.lowerBound, number)...max(range.upperBound, number)
            return .number(field.label, number, shown) { [weak self] in self?.set(field, .int($0)) }

         case .flag:
            return .check(field.label, value.is_truthy) { [weak self] in self?.set(field, .bool($0)) }

         case .words, .engine_words:
            return .choice(field.label, field.words(rules), value.text) { [weak self] in self?.set(field, .string($0)) }

         case .asset(let kind):
            let keys = source_project?.keys(kind) ?? []
            let chosen = value.text ?? ""
            let missing = chosen.isEmpty || keys.contains(chosen) ? [] : [chosen + PlansPanel.MISSING]
            return .choice(field.label, [PlansPanel.NO_ASSET] + keys + missing,
                           chosen.isEmpty ? PlansPanel.NO_ASSET : missing.first ?? chosen) { [weak self] name in
               self?.set(field, .string(name == PlansPanel.NO_ASSET ? "" : name == missing.first ? chosen : name))
            }

         case .name:
            return .text(field.label, value.text ?? "") { [weak self] in self?.set(field, .string($0.trimmed)) }
      }
   }

   private func form(_ rules: PlanRules) -> Node
   {
      guard let item, let index else
      {
         let hint = Node.label("Pick one in the list, or add one.", .muted)
         return Node.column(.label(section.title, .heading), hint).with(width: PlansPanel.FORM_WIDTH)
      }

      let controls = (PlanField.ALL[section] ?? []).map { control($0, item, rules).with(tip: $0.tip) }
      return Node.column(.label("\(section.title) \(index + 1)", .heading),
                         .scroll(.column(controls)).with(fills: true))
         .with(width: PlansPanel.FORM_WIDTH)
   }

   // -- the right side -----------------------------------------------------------------------------------------------

   private func show_call(_ call: Int)
   {
      look.fade?.call = call
      refresh()
   }

   private func show_fade(_ name: String)
   {
      bar.stop()
      look.fade = PlansPanel.NAMES.first { $0.value == name }.map { ($0.key, bar.frame) }
      refresh()
   }

   /// The preview and what is told of the plan; drawn again only when something changed.
   private func current(_ plan: Document, _ rules: PlanRules) -> Shown
   {
      let source = source_project
      let fade = look.fade.map { "\($0.which) \($0.call)" } ?? ""
      let state = "\(plan.path) \(plan.revision) \(source?.document.revision ?? 0) \(look.later) \(look.guides) \(fade)"

      if let shown, shown.state == state
      {
         return shown
      }

      let made: Shown

      if let source
      {
         let problems = PlanCheck.problems(plan.data, source, later: look.later, rules)
         let memory = PlanMemory(plan.data, PlanAssets(source), later: look.later).lines
         made = Shown(state: state, image: try? PlanPicture.draw(plan.data, source, look, rules), problems: problems,
                      memory: memory)
      }
      else
      {
         let reason = "the asset manifest \(ScreenPlans.manifest(of: plan)) can't be read"
         let problem = PlanCheck.Problem(is_error: true, where_: "plan", message: reason)
         made = Shown(state: state, image: nil, problems: [problem], memory: [])
      }

      shown = made
      return made
   }

   private func fade_row(_ plan: Document, _ rules: PlanRules) -> [Node]
   {
      let names = [PlansPanel.NO_FADE] + ScreenPlans.TRANSITIONS.compactMap { PlansPanel.NAMES[$0.key] }
      let chosen = look.fade.flatMap { PlansPanel.NAMES[$0.which] } ?? PlansPanel.NO_FADE
      let choice = Node.choice("Transition", names, chosen) { [weak self] in self?.show_fade($0) }

      guard let (which, _) = look.fade,
            let levels = try? ScreenPlans.levels(plan.data, which, rules), !levels.isEmpty else
      {
         return [choice, .label(look.fade == nil ? "" : "No fade", .muted)]
      }

      bar.set_range(0...levels.count - 1)
      look.fade?.call = bar.frame
      let level = levels[bar.frame]
      return [choice, Node(.embedded(bar)).with(key: Key.FRAMES),
              .label("Call \(bar.frame + 1) of \(levels.count): backgrounds \(level.background), sprites " +
                     "\(level.sprites) " +
                     "of \(ScreenFade.FULL)", .muted)]
   }

   private func told(_ plan: Document, _ shown: Shown, _ rules: PlanRules) -> Node
   {
      let lines: [ListEntry]

      switch info
      {
         case .problems:
            lines = shown.problems.isEmpty ? [ListEntry("0", "No problems")] : shown.problems.enumerated().map {
               ListEntry("\($0)", "\($1.where_): \($1.message)", style: $1.is_error ? .error : .warning,
                         tip: $1.message)
            }

         case .memory:
            lines = shown.memory.enumerated().map { ListEntry("\($0)", $1, style: .mono) }

         case .exit:
            let frames = (try? ScreenExit.frames(plan.data, rules)) ?? []
            lines = frames.enumerated().map { ListEntry("\($0)", "Frame \($1.frame): \($1.what)", tip: $1.what) }
      }

      let tabs = Tabs(Info.allCases.map { Tabs.Tab($0.rawValue, $0.rawValue) }, selected: info.rawValue,
                      content: Node(.list(EntryList(lines, selected: nil) { _ in })).with(key: Key.PROBLEMS,
                                                                                          fills: true))
      { [weak self] in
         self?.info = Info(rawValue: $0) ?? .problems
         self?.refresh()
      }
      return Node(.tabs(tabs)).with(height: PlansPanel.PROBLEMS_HEIGHT)
   }

   private func right_side(_ plan: Document, _ rules: PlanRules) -> Node
   {
      let fade = fade_row(plan, rules)
      let shown = current(plan, rules)
      let picture = shown.image.map { image in
         Node.scroll(Node(.picture(PixelPicture(image, zoom: PlansPanel.ZOOM))).with(key: Key.PREVIEW))
            .with(fills: true)
      }

      return Node.column(
         [.row(Node.check("With later layers", look.later) { [weak self] in
                  self?.look.later = $0
                  self?.refresh()
               }.with(tip: "Layers the screen sets up later take the place of the first ones"),
               Node.check("Outlines", look.guides) { [weak self] in
                  self?.look.guides = $0
                  self?.refresh()
               }.with(tip: "Frames around windows and sprites"))] +
         fade + [picture ?? .label("There is no picture of this plan.", .muted).with(fills: true),
                 told(plan, shown, rules)])
         .with(fills: true)
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   override func view() -> Node
   {
      prepare()

      guard let rules else
      {
         return .label("The engine of this game has no full-screen scenes: \(rules_problem ?? "")", .error)
      }

      let paths = ((files ?? []) + (path.map { [$0] } ?? [])).distinct()
      let names = paths.map { Files.relative($0, to: project.folder) }
      let top = Node.row(
         .choice("Plan", names, path.map { Files.relative($0, to: project.folder) }) { [weak self] name in
            names.firstIndex(of: name).map { self?.choose(paths[$0]) }
         }.with(fills: true),
         Node.button("New plan...") { [weak self] in self?.create() }.with(tip: "Makes a plan in the folder for " +
                                                                                "screens"),
         Node.button("Open...") { [weak self] in self?.open_other() }.with(tip: "Opens a plan of another folder"),
         Node.button("Export C++...") { [weak self] in self?.export() }
            .with(tip: "Writes a header with the plan's tables", enabled: plan != nil))

      guard let plan else
      {
         let hint = "A screen plan says which layers, palettes, windows and sprites a full-screen scene has."
         return .column(top, .label(hint, .muted))
      }

      return Node.column(top, Node.split(is_horizontal: true, left_side(plan, rules), form(rules),
                                         right_side(plan, rules))
         .with(fills: true)).with(fills: true)
   }
}
