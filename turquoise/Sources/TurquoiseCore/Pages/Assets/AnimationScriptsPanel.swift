/// Animation scripts of a bank, run frame by frame as the engine's player does: their commands, a timeline of what is
/// there on which frame, and the settings the player leaves to the game.
final class AnimationScriptsPanel: AssetPanel
{
   enum Key
   {
      static let SCRIPTS = "animation scripts"
      static let COMMANDS = "commands"
      static let TIMELINE = "timeline"
      static let LIFETIMES = "lifetimes"
   }

   private static let LIST_WIDTH = 220.0
   private static let RUN_WIDTH = 620.0
   private static let TIMELINE_HEIGHT = 240.0
   private static let ENDINGS = ["canim", "canm", "bin"]
   private static let SAMPLE = "apps/sandbox_anim/data/shapes.canim"
   private static let NEXT_MARK = "▶ "
   private static let MAX_FRAMES = 10000

   /// The symbols that become something on the screen or a sound, by their kinds.
   private static let VISUAL_KINDS = ["sprite", "visual task", "sound task"]

   private struct Opened
   {
      let path: String
      let bank: AnimationBank
      let commands: [AnimationBank.Command]
      let problems: [String]
   }

   private struct Run
   {
      let stepper: AnimationStepper
      let timeline: TimelinePicture
   }

   private var opened: Opened?
   private var has_tried_sample = false
   private var script = 0
   private var settings = AnimationStepper.Settings()
   private var run: Run?

   private lazy var frames = FrameBar { [weak self] _ in self?.refresh() }

   override var inner_panels: [Panel] { [frames] }

   override func appear()
   {
      if opened == nil, !has_tried_sample
      {
         has_tried_sample = true
         try? open_sample()
      }
   }

   override func leave()
   {
      frames.stop()
      super.leave()
   }

   // -- the bank -----------------------------------------------------------------------------------------------------

   private func open(_ path: String) throws
   {
      let bank = try AnimationBank.open(path)
      opened = Opened(path: path, bank: bank, commands: try bank.commands(), problems: bank.problems())
      (script, settings.lifetimes) = (0, [:])
      run_again()
   }

   private func open_sample() throws
   {
      try open(Files.join(project.engine, AnimationScriptsPanel.SAMPLE))
      settings.lifetimes = AnimationLifetime.SAMPLE
      run_again()
   }

   private func choose_bank()
   {
      let title = "Open animation bank"

      if let path = host.open_file(FileQuestion(title, AnimationScriptsPanel.ENDINGS))
      {
         attempt(title) { try open(path) }
      }
   }

   private func run_again()
   {
      frames.stop()

      guard let opened else
      {
         return
      }

      let stepper = AnimationStepper(opened.bank, script: script, settings)
      let font = try? workspace.printed_font()
      let page = project.page

      let timeline = TimelinePicture(stepper) { character in
         page.codes(of: String(character))?.first.flatMap { font?.cells[$0] }
      }

      run = Run(stepper: stepper, timeline: timeline)
      frames.set_range(0...max(0, stepper.states.count - 1), showing: 0)

      if let last = stepper.states.last
      {
         let name = opened.bank.scripts.indices.contains(script) ? opened.bank.scripts[script].name : "The script"
         say(last.error.isEmpty ? "\(name) ends on frame \(last.frame)"
                                : "\(name) stops on frame \(last.frame): \(last.error)")
      }
   }

   private func pick(_ next: Int)
   {
      script = next
      run_again()
      refresh()
   }

   private func change_setting(_ change: (inout AnimationStepper.Settings) -> Void)
   {
      change(&settings)
      run_again()
      refresh()
   }

   // -- lifetimes ----------------------------------------------------------------------------------------------------

   /// The names whose lifetime can be set, with their kinds.
   private var visual_symbols: [AnimationBank.Symbol]
   {
      return opened?.bank.symbols.filter { AnimationScriptsPanel.VISUAL_KINDS.indices.contains($0.kind) } ?? []
   }

   private func lifetime_words(_ name: String) -> [String]
   {
      guard let life = settings.lifetimes[name] else
      {
         return ["", "", ""]
      }

      return [life.argument == nil ? "\(life.frames)" : "", life.argument.map { "\($0)" } ?? "",
              life.offset == 0 ? "" : "\(life.offset)"]
   }

   private func type_lifetime(_ row: Int, _ column: Int, _ text: String)
   {
      let name = visual_symbols[row].name

      attempt("Lifetime of \(name)")
      {
         var words = lifetime_words(name)
         words[column] = text.trimmed

         let numbers = try words.map { word -> Int? in
            guard !word.isEmpty else
            {
               return nil
            }

            guard let number = Int(word) else
            {
               throw DocumentError("\(JsonText.repr(word)) is no number")
            }

            return number
         }

         if let argument = numbers[1], !(0..<AnimationOperation.MAX_ARGUMENTS).contains(argument)
         {
            throw DocumentError("argument \(argument) is outside 0 to \(AnimationOperation.MAX_ARGUMENTS - 1)")
         }

         let is_default = numbers[0] == nil && numbers[1] == nil
         let frames = numbers[0].flatMap { $0 == 0 ? nil : $0 } ?? AnimationLifetime.DEFAULT_FRAMES
         settings.lifetimes[name] = is_default ? nil : AnimationLifetime(frames: frames, argument: numbers[1],
                                                                         offset: numbers[2] ?? 0)
         run_again()
      }
   }

   private var settings_view: Node
   {
      let rows = visual_symbols.map { symbol in
         ([symbol.name, AnimationScriptsPanel.VISUAL_KINDS[symbol.kind]] + lifetime_words(symbol.name))
            .map { DataTable.Cell($0) }
      }

      let columns = ["Symbol", "Kind"].map { DataTable.Column($0) } +
                    ["Frames", "From argument", "Offset"].map { DataTable.Column($0, .text) }
      let table = DataTable(columns, rows, commit: { [weak self] in self?.type_lifetime($0, $1 - 2, $2) })
      let most = AnimationScriptsPanel.MAX_FRAMES

      return Node.column(
         .label("How long sprites and tasks stay (the game's code decides)"),
         Node(.table(table)).with(key: Key.LIFETIMES, tip: "Empty: the default lifetime", fills: true),
         Node.number("Default lifetime", settings.default_lifetime.frames, 1...most) { [weak self] value in
            self?.change_setting { $0.default_lifetime.frames = value }
         }.with(tip: "Frames for those whose row is empty"),
         Node.number("Sound plays (frames)", settings.sound_frames, 0...most) { [weak self] value in
            self?.change_setting { $0.sound_frames = value }
         }.with(tip: "How long a sound keeps a script waiting for it"),
         Node.number("Frame limit", settings.limit, 1...most) { [weak self] value in
            self?.change_setting { $0.limit = value }
         }.with(tip: "The most frames that are run")).with(fills: true)
   }

   // -- the run ------------------------------------------------------------------------------------------------------

   private func commands_view(_ opened: Opened, _ state: AnimationStepper.State) -> Node
   {
      let names = Dictionary(grouping: opened.bank.scripts, by: \.address).mapValues { $0.map(\.name) }
      let ran = Set(state.ran)

      let rows = opened.commands.map { command in
         let mark = state.is_active && command.address == state.next ? AnimationScriptsPanel.NEXT_MARK : ""
         let label = mark + (names[command.address] ?? []).joined(separator: ", ")
         return [label, HexText.of(command.address), command.name, opened.bank.operand_words(command),
                 AnimationStepper.lane(command).rawValue]
            .map { DataTable.Cell($0, ran.contains(command.address) ? .heading : .normal) }
      }

      let columns = ["Script", "Address", "Command", "Operands", "Lane"].map { DataTable.Column($0) }
      let shown = state.is_active ? opened.commands.firstIndex { $0.address == state.next } : nil
      return Node(.table(DataTable(columns, rows, selected: shown)))
         .with(key: Key.COMMANDS, tip: "Bold: run on this frame; \(AnimationScriptsPanel.NEXT_MARK): the next one",
               fills: true)
   }

   private func timeline_view(_ timeline: TimelinePicture) -> Node
   {
      var picture = PixelPicture(timeline.shown(at: frames.frame))

      picture.on_event = { [weak self] event in
         switch event
         {
            case .press(_, let x, _), .drag(let x, _):
               self?.frames.stop()
               timeline.frame(at: x).map { self?.frames.show($0) }

            default:
               break
         }
      }

      return .scroll(Node(.picture(picture)).with(key: Key.TIMELINE, tip: "Click a frame to show it"))
   }

   private func state_view(_ stepper: AnimationStepper, _ state: AnimationStepper.State) -> Node
   {
      let mode = !state.is_active ? "stopped" : state.is_waiting ? "waiting" : "running commands"
      let alive = stepper.alive(at: state.frame).map(\.name)
      let calls = state.calls.map { HexText.of($0) }

      let lines = ["Player: \(mode)", "Next command: \(HexText.of(state.next))",
                   "Frames to wait: \(state.frames_to_wait)",
                   "Sprites and tasks: \(state.visuals), sound tasks: \(state.sound_tasks)",
                   "Arguments: " + state.arguments.map(String.init).joined(separator: ", "),
                   "Calls: " + (calls.isEmpty ? "none" : calls.joined(separator: ", ")),
                   "There now: " + (alive.isEmpty ? "nothing" : alive.joined(separator: ", "))]

      return .column(lines.map { .label($0) } + (state.error.isEmpty ? [] : [.label("Error: \(state.error)", .error)]))
   }

   private var bank_view: Node
   {
      let scripts = (opened?.bank.scripts ?? []).enumerated().map { i, script in
         ListEntry("\(i)", script.name.isEmpty ? "(unnamed)" : script.name, detail: HexText.of(script.address))
      }

      let problems = opened?.problems ?? []

      return Node.column(
         .label(opened.map { Files.name(of: $0.path) } ?? "No bank"),
         .row(Node.button("Open bank...") { [weak self] in self?.choose_bank() }
                 .with(tip: "Animation scripts as text (.canim) or as a bank"),
              Node.button("Sample") { [weak self] in
                 self?.attempt("Open the sample") { try self?.open_sample() }
              }.with(tip: "The engine's own example with simple shapes")),
         Node(.list(EntryList(scripts, selected: "\(script)") { [weak self] in self?.pick(Int($0) ?? 0) }))
            .with(key: Key.SCRIPTS, fills: true),
         opened == nil ? nil : problems.isEmpty ? .label("The engine's check finds no problem.", .muted)
                                                : .column(problems.map { .label($0, .error) }))
   }

   override func view() -> Node
   {
      let left = bank_view.with(width: AnimationScriptsPanel.LIST_WIDTH)

      guard let opened, let run, run.stepper.states.indices.contains(frames.frame) else
      {
         return .split(is_horizontal: true, left, Node.label("Open a bank to run its scripts.",
                                                             .muted).with(fills: true))
      }

      let state = run.stepper.states[frames.frame]
      let middle = Node.column(
         Node(.embedded(frames)),
         Node.split(is_horizontal: false, commands_view(opened, state),
                    timeline_view(run.timeline).with(height: AnimationScriptsPanel.TIMELINE_HEIGHT)).with(fills: true))

      return Node.split(is_horizontal: true, left, middle.with(width: AnimationScriptsPanel.RUN_WIDTH),
                        Node.column(state_view(run.stepper, state), settings_view)).with(fills: true)
   }
}
