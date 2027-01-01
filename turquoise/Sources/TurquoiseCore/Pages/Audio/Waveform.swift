/// A sample or what was heard as a wave, with its loop and the playhead.
final class Waveform: Panel
{
   /// Its width, pixels: a wave is drawn from so many parts.
   static let WIDTH = ZoomedView.FITTED_WIDTH

   /// The key of the picture.
   static let PICTURE = "wave"

   private static let HEIGHT = 150
   private static let MIDDLE = HEIGHT / 2
   private static let PLAYHEAD_WIDTH = 2

   /// The lowest and highest level of each part, and the highest there can be.
   private var parts: [(low: Int, high: Int)] = []
   private var peak = 1

   /// Where the loop starts, from 0 to 1, or nil.
   private var loop: Double?
   private var playhead: Int?
   private var empty_text: String

   /// The picture without the playhead, kept until what it shows changes.
   private var painted: PixelImage?

   /// - Parameter empty_text: What it says while there is nothing to show.
   init(_ empty_text: String)
   {
      self.empty_text = empty_text
   }

   /// Shows a sample's levels.
   /// - Parameters:
   ///   - levels: The levels, -128 to 127.
   ///   - loop_start: Where its loop starts, or nil.
   func show(levels: [Int], loop_start: Int?)
   {
      let count = levels.count
      let found = (0..<(count == 0 ? 0 : Waveform.WIDTH)).map { part in
         let first = part * count / Waveform.WIDTH
         let slice = levels[first..<max((part + 1) * count / Waveform.WIDTH, first + 1)]
         return (low: slice.min() ?? 0, high: slice.max() ?? 0)
      }
      let start = loop_start.flatMap { (0..<count).contains($0) ? $0 : nil }
      loop = start.map { Double($0) / Double(count) }
      show(found, peak: DpcmCode.LEVEL_MAX)
   }

   /// Shows what was heard.
   func show(_ heard: SoundRender)
   {
      loop = nil
      show(heard.peaks(Waveform.WIDTH), peak: Int(Int16.max))
   }

   /// Shows only a text.
   func clear(_ text: String)
   {
      empty_text = text
      loop = nil
      show([], peak: 1)
   }

   /// Moves the playhead to a place from 0 to 1, or takes it away.
   func move_playhead(_ part: Double?)
   {
      let x = part.map { Int($0 * Double(Waveform.WIDTH)) }

      if x != playhead
      {
         playhead = x
         refresh()
      }
   }

   override func view() -> Node
   {
      let image = painted ?? paint()
      painted = image
      var picture = PixelPicture(image)

      if let playhead
      {
         picture.frames = [CellArea(playhead, 0, Waveform.PLAYHEAD_WIDTH, Waveform.HEIGHT)]
      }

      return Node(.picture(picture)).with(key: Waveform.PICTURE)
   }

   private func show(_ parts: [(low: Int, high: Int)], peak: Int)
   {
      self.parts = parts
      self.peak = peak
      painted = nil
      playhead = nil
      refresh()
   }

   private func paint() -> PixelImage
   {
      let middle = Waveform.MIDDLE
      var drawing = PixelDrawing(w: Waveform.WIDTH, h: Waveform.HEIGHT, SoundColors.BACKGROUND)
      drawing.fill(CellArea(0, middle, Waveform.WIDTH, 1), SoundColors.GRID)

      if parts.isEmpty
      {
         drawing.write_in_middle(empty_text, SoundColors.TEXT)
      }

      for (x, part) in parts.enumerated()
      {
         let top = middle - part.high * (middle - 1) / peak
         let bottom = middle - part.low * (middle - 1) / peak
         drawing.fill(CellArea(x, top, 1, bottom - top + 1), SoundColors.track(0))
      }

      if let loop
      {
         drawing.upright(Int(loop * Double(Waveform.WIDTH)), SoundColors.LOOP, is_dashed: true)
      }

      return drawing.image
   }
}
