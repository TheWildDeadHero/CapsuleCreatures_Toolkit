/// The screen of a battle format with a presenter moving over it, as the engine moves it.
///
/// It is a panel of its own, so that playing shows only the screen anew.
final class PresenterStage: Panel
{
   /// The keys of its controls.
   enum Key
   {
      static let SCREEN = "presenter_screen"
      static let SIDE = "preview_side"
      static let CUE = "preview_cue"
   }

   /// A picture of the motion.
   struct Frame
   {
      let area: CellArea

      /// How much of the sprite shows, up to `PresenterPreview.OPAQUE`.
      let weight: Int
      let caption: String
   }

   /// What can be played.
   private static let PLAYS = [("Enter", ["enter"]), ("Exit", ["exit"]), ("Return", ["return"]),
                               ("Enter, then exit", ["enter", "exit"])]

   /// The frames the end of a motion stays.
   private static let HOLD_FRAMES = 30
   private static let ZOOM = 2

   /// Creature sprites are at most this large.
   private static let BATTLER_BOX = 64
   private static let HALF = 2
   private static let STAND_MARK = 4
   private static let MARGIN = 2

   /// The size drawn for a sprite the game's assets don't have.
   private static let UNKNOWN_SIZE = (width: 32, height: 32)

   private static let SCREEN = DrawColor(0x30, 0x38, 0x4A)
   private static let BATTLER = DrawColor(0x80, 0x90, 0xB0)
   private static let STAND = DrawColor(0xF0, 0xD0, 0x60)
   private static let SPRITE = DrawColor(0xE0, 0x70, 0x50)
   private static let TEXT = DrawColor(0xE0, 0xE8, 0xF0)

   private let project: BattleProject
   private let playback = Playback()

   /// The presenter shown, and the sizes of the game's sprites.
   private var presenter = ""
   private var sizes: OrderedMap<String, (width: Int, height: Int)> = OrderedMap()

   private var format: String?
   private var side = PresenterPreview.FOE_SIDE
   private var play_name = PLAYS[0].0

   /// The screen without the sprite, and the motion; made anew by `show`.
   private var back = PixelDrawing(w: PresenterPreview.SCREEN.width, h: PresenterPreview.SCREEN.height, SCREEN)
   private(set) var frames: [Frame] = []
   private var formats: [String] = []
   private var sides = 1
   private var problem: String?

   var is_running: Bool { playback.is_running }

   init(_ project: BattleProject)
   {
      self.project = project
      super.init()
   }

   /// Shows a presenter as the data has it now, standing.
   func show(_ presenter: String, _ sizes: OrderedMap<String, (width: Int, height: Int)>)
   {
      stop()
      (self.presenter, self.sizes) = (presenter, sizes)
      prepare()
   }

   func stop() { playback.stop() }

   private func prepare()
   {
      (frames, problem) = ([], nil)
      back = PixelDrawing(w: PresenterPreview.SCREEN.width, h: PresenterPreview.SCREEN.height, PresenterStage.SCREEN)

      do
      {
         let compiled = try project.compiled()
         formats = compiled.names["formats"]
         format = BattlePanel.kept(format, in: formats)

         if let place = format.flatMap(formats.firstIndex)
         {
            sides = compiled.formats[place].sides
            side = min(side, sides - 1)
            draw(compiled.formats[place])
            try read_motion(compiled)
         }
      }
      catch
      {
         problem = words(for: error)
      }
   }

   /// The places of the battlers and the sides' stands.
   private func draw(_ format: BattleTurn.Format)
   {
      let half = PresenterStage.BATTLER_BOX / PresenterStage.HALF

      for battler in 0..<format.positions
      {
         let (x, y) = (format.x[battler] - half, format.y[battler] - half)
         back.frame(CellArea(x, y, PresenterStage.BATTLER_BOX, PresenterStage.BATTLER_BOX), PresenterStage.BATTLER)
         back.write(x + PresenterStage.MARGIN, y + PresenterStage.MARGIN, String(battler), PresenterStage.BATTLER)
      }

      for (x, y) in zip(format.stand_x, format.stand_y)
      {
         let length = PresenterStage.STAND_MARK * PresenterStage.HALF + 1
         back.fill(CellArea(x - PresenterStage.STAND_MARK, y, length, 1), PresenterStage.STAND)
         back.fill(CellArea(x, y - PresenterStage.STAND_MARK, 1, length), PresenterStage.STAND)
      }
   }

   private func read_motion(_ compiled: CompiledBattle) throws
   {
      let sprite = try BattleEntries.entry(project, "presenters", presenter).text("sprite") ?? ""
      let known = sizes[sprite]
      let size = known ?? PresenterStage.UNKNOWN_SIZE
      let note = known != nil || sprite.isEmpty ? "" : " (size guessed)"
      let cues = PresenterStage.PLAYS.first { $0.0 == play_name }?.1 ?? []

      for cue in cues
      {
         let track = try PresenterPreview.track(compiled, presenter, format: format, side: side, cue: cue, size: size)
         let last = track.last?.frame ?? 0
         let moved = track.map { step in
            Frame(area: CellArea(step.x, step.y, size.width, size.height), weight: step.weight,
                  caption: "\(cue) \(step.frame)/\(last)\(note)")
         }
         let held = moved.last.map { Array(repeating: $0, count: PresenterStage.HOLD_FRAMES) } ?? []
         frames += moved + held
      }

      if known == nil, !sprite.isEmpty
      {
         problem = "\(sprite) is not in the game's assets: size guessed"
      }
   }

   /// The screen at the frame being played.
   private var screen: PixelImage
   {
      var drawing = back

      if let last = frames.indices.last
      {
         let frame = frames[min(playback.frame, last)]
         let alpha = Int(PixelImage.OPAQUE) * frame.weight / PresenterPreview.OPAQUE
         drawing.fill(frame.area, PresenterStage.SPRITE.covering(UInt8(clamping: alpha)))
         drawing.write(PresenterStage.MARGIN,
                       PresenterPreview.SCREEN.height - PixelDrawing.TEXT_HEIGHT - PresenterStage.MARGIN,
                       frame.caption, PresenterStage.TEXT)
      }

      return drawing.image
   }

   private func play()
   {
      prepare()

      if !frames.isEmpty
      {
         playback.start(host) { [weak self] in self?.show_frame() }
      }

      refresh()
   }

   private func show_frame()
   {
      if playback.frame >= frames.count
      {
         stop()
      }

      refresh()
   }

   /// Takes another format, side or cue, standing at its start.
   private func set(_ change: () -> Void)
   {
      stop()
      change()
      prepare()
      refresh()
   }

   override func view() -> Node
   {
      let word = (try? BattleWords.term(project, "format")) ?? "format"

      return .column(
         .label("Preview (as the engine's presenter_view plays it)"),
         .row(.choice(word, formats, format) { [weak self] name in self?.set { self?.format = name } }
                 .with(key: "preview_format"),
              .number("side", side, 0...max(0, sides - 1)) { [weak self] side in self?.set { self?.side = side } }
                 .with(key: Key.SIDE)),
         .row(.choice("", PresenterStage.PLAYS.map(\.0), play_name) { [weak self] name in
                 self?.set { self?.play_name = name }
              }.with(key: Key.CUE),
              .button("Play") { [weak self] in self?.play() }.with(enabled: !frames.isEmpty),
              .button("Stop") { [weak self] in
                 self?.stop()
                 self?.refresh()
              }.with(enabled: is_running)),
         Node(.picture(PixelPicture(screen, zoom: PresenterStage.ZOOM))).with(key: Key.SCREEN),
         problem.map { .label($0, .warning) })
   }
}
