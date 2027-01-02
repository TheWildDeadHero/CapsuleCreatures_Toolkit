/// Draws what an animation script runs on which frame: a row or more for each lane, sprites and tasks as bars from the
/// frame that makes them to the one they end in, other commands as marks.
struct TimelinePicture
{
   private typealias Stepper = AnimationStepper

   private static let LABEL_WIDTH = 72
   private static let ROW_HEIGHT = 14
   private static let RULER_HEIGHT = 16
   private static let RULER_STEP = 10
   private static let TEXT_TOP = 3
   private static let TEXT_LEFT = 3

   /// The width of a frame, and that of long runs, so the picture stays small enough.
   private static let FRAME_WIDTH = 6
   private static let NARROW_FRAME = 2
   private static let LONG_RUN = 1500

   private static let PAPER = Color8(250, 250, 250)
   private static let TEXT = Color8(32, 32, 32)
   private static let LINE = Color8(208, 208, 208)
   private static let CURSOR = Color8(220, 0, 0)
   private static let ERROR = Color8(192, 48, 48)

   /// The colors of the lanes: of bars, and of marks and edges.
   private static let COLORS: [AnimationStepper.Lane: (bar: Color8, mark: Color8)] = [
      .sprites: (Color8(160, 196, 250), Color8(64, 128, 224)), .tasks: (Color8(150, 222, 178), Color8(48, 168, 96)),
      .sound: (Color8(244, 196, 140), Color8(200, 120, 32)), .bg: (Color8(210, 172, 236), Color8(144, 80, 192)),
      .control: (Color8(190, 190, 190), Color8(110, 110, 110)), .game: (Color8(244, 160, 160), Color8(200, 56, 56)),
   ]

   private let frame_width: Int
   private let frame_count: Int

   /// The first row of each lane.
   private var first_rows: [AnimationStepper.Lane: Int] = [:]

   /// The rows of the bars, in the order they were made.
   private var bar_rows: [Int] = []
   private var row_count = 0
   private var image: PixelImage

   /// Draws a run.
   /// - Parameter glyph: a character's 8 x 8 pixels, nil when the font lacks it.
   init(_ stepper: AnimationStepper, glyph: (Character) -> [UInt8]?)
   {
      frame_count = stepper.states.count
      frame_width = frame_count > TimelinePicture.LONG_RUN ? TimelinePicture.NARROW_FRAME : TimelinePicture.FRAME_WIDTH
      image = PixelImage(w: 0, h: 0)
      place(stepper)
      image = PixelImage(w: left(of: frame_count + 1),
                         h: TimelinePicture.RULER_HEIGHT + row_count * TimelinePicture.ROW_HEIGHT + 1,
                         fill: TimelinePicture.PAPER)
      draw_rows(glyph)
      draw_run(stepper, glyph)
   }

   /// Bars that overlap get rows of their own.
   private mutating func place(_ stepper: AnimationStepper)
   {
      bar_rows = Array(repeating: 0, count: stepper.visuals.count)

      for lane in Stepper.Lane.allCases
      {
         var ends: [Int] = []

         for (i, visual) in stepper.visuals.enumerated() where visual.lane == lane
         {
            let end = visual.finished ?? frame_count
            let row = ends.firstIndex { $0 <= visual.made } ?? ends.count
            ends = row < ends.count ? ends : ends + [end]
            ends[row] = end
            bar_rows[i] = row_count + row
         }

         first_rows[lane] = row_count
         row_count += max(1, ends.count)
      }
   }

   private func left(of frame: Int) -> Int { TimelinePicture.LABEL_WIDTH + frame * frame_width }
   private func top(of row: Int) -> Int { TimelinePicture.RULER_HEIGHT + row * TimelinePicture.ROW_HEIGHT }

   /// The frame at a place, or nil beside them.
   func frame(at x: Int) -> Int?
   {
      let place = x - TimelinePicture.LABEL_WIDTH
      return place < 0 ? nil : min(frame_count - 1, place / frame_width)
   }

   /// The picture with a line at a frame.
   func shown(at frame: Int) -> PixelImage
   {
      var shown = image
      shown.fill(CellArea(left(of: frame) + frame_width / 2, 0, 1, shown.h), TimelinePicture.CURSOR)
      return shown
   }

   // -- drawing ------------------------------------------------------------------------------------------------------

   private mutating func write(_ text: String, _ x: Int, _ y: Int, until right: Int, _ glyph: (Character) -> [UInt8]?)
   {
      let size = ScreenFont.CELL

      for (i, character) in text.enumerated() where x + (i + 1) * size <= right
      {
         for (at, value) in (glyph(character) ?? []).enumerated() where value == ScreenFont.INK
         {
            image.put(x + i * size + at % size, y + at / size, TimelinePicture.TEXT)
         }
      }
   }

   private mutating func draw_rows(_ glyph: (Character) -> [UInt8]?)
   {
      for frame in stride(from: 0, to: frame_count, by: TimelinePicture.RULER_STEP)
      {
         write("\(frame)", left(of: frame), TimelinePicture.TEXT_TOP, until: image.w, glyph)
         image.fill(CellArea(left(of: frame), 0, 1, TimelinePicture.TEXT_TOP), TimelinePicture.TEXT)
      }

      for row in 0..<row_count
      {
         image.fill(CellArea(0, top(of: row), image.w, 1), TimelinePicture.LINE)
      }

      for (lane, row) in first_rows
      {
         write(lane.rawValue, TimelinePicture.TEXT_LEFT, top(of: row) + TimelinePicture.TEXT_TOP,
               until: TimelinePicture.LABEL_WIDTH, glyph)
      }
   }

   private mutating func draw_run(_ stepper: AnimationStepper, _ glyph: (Character) -> [UInt8]?)
   {
      for (visual, row) in zip(stepper.visuals, bar_rows)
      {
         let (start, end) = (left(of: visual.made), left(of: (visual.finished ?? frame_count) + 1))
         let area = CellArea(start, top(of: row) + 1, end - start, TimelinePicture.ROW_HEIGHT - 1)
         let colors = TimelinePicture.COLORS[visual.lane] ?? (TimelinePicture.LINE, TimelinePicture.TEXT)
         image.fill(area, colors.mark)
         image.fill(CellArea(area.x + 1, area.y + 1, area.w - 2, area.h - 2), colors.bar)
         write(visual.name, start + TimelinePicture.TEXT_LEFT, area.y + TimelinePicture.TEXT_TOP - 1, until: end, glyph)
      }

      // Sprites and tasks have bars, and a wait's marks on every frame would hide the others.
      for event in stepper.events where ![.sprites, .tasks].contains(event.lane) && event.name != "wait_visual"
      {
         image.fill(CellArea(left(of: event.frame) + 1, top(of: first_rows[event.lane] ?? 0) + 2,
                             max(1, frame_width - 2),
                             TimelinePicture.ROW_HEIGHT - 2), TimelinePicture.COLORS[event.lane]?.mark
                                ?? TimelinePicture.TEXT)
      }

      for state in stepper.states where !state.error.isEmpty
      {
         image.fill(CellArea(left(of: state.frame), 0, frame_width, TimelinePicture.RULER_HEIGHT),
                    TimelinePicture.ERROR)
      }
   }
}
