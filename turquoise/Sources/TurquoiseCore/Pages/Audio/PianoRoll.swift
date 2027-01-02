/// A song's notes: a row for each key, a color for each track, the loops and the playhead.
final class PianoRoll: ZoomedView
{
   private static let TICK_PIXELS = 2.0
   private static let KEY_PIXELS = 5
   private static let MARGIN = 34
   private static let LABEL_INSET = 2
   private static let LEAST_KEYS = 24
   private static let BEATS_PER_BAR = 4
   private static let HALF = 2
   private static let MUTED_ALPHA: UInt8 = 60

   private var keys = AudioFormat.BASE_KEY - LEAST_KEYS / HALF...AudioFormat.BASE_KEY + LEAST_KEYS / HALF
   private var song: SongView?
   private var muted: Set<Int> = []

   init()
   {
      super.init(point_pixels: PianoRoll.TICK_PIXELS, margin: PianoRoll.MARGIN)
   }

   override var points: Double { Double((song?.length ?? 0) + SongView.TICKS_PER_BEAT) }

   override var height: Int { keys.count * PianoRoll.KEY_PIXELS }

   /// Shows a song, or nothing.
   func show(_ view: SongView?)
   {
      song = view
      let played = notes.map(\.played)

      if let lowest = played.min(), let highest = played.max()
      {
         let padding = max(0, PianoRoll.LEAST_KEYS - (highest - lowest)) / PianoRoll.HALF + 1
         keys = max(0, lowest - padding)...min(AudioFormat.KEY_MAX, highest + padding)
      }

      mark(nil)
      fit()
   }

   /// Shows some tracks as silent.
   func mute(_ tracks: Set<Int>)
   {
      if muted != tracks
      {
         muted = tracks
         repaint()
      }
   }

   override func draw(_ drawing: inout PixelDrawing)
   {
      for key in keys where key % SongCommands.KEYS_PER_OCTAVE == 0
      {
         let bottom = top(of: key) + PianoRoll.KEY_PIXELS
         drawing.fill(CellArea(margin, bottom, drawing.image.w, 1), SoundColors.GRID)
         drawing.write(PianoRoll.LABEL_INSET, bottom - PixelDrawing.TEXT_HEIGHT, SongCommands.key_name(key),
                       SoundColors.TEXT)
      }

      guard let song else
      {
         return
      }

      for (beat, tick) in stride(from: 0, through: song.length, by: SongView.TICKS_PER_BEAT).enumerated()
      {
         let is_bar = beat % PianoRoll.BEATS_PER_BAR == 0
         drawing.upright(Int(x(of: tick)), is_bar ? SoundColors.TEXT : SoundColors.GRID)
      }

      for note in notes
      {
         let left = x(of: note.tick)
         let width = max(x(of: note.tick + max(note.length, 1)) - left - 1, 1)
         let color = SoundColors.track(note.track)
         drawing.fill(left, Double(top(of: note.played) + 1), width, Double(PianoRoll.KEY_PIXELS - 1),
                      muted.contains(note.track) ? color.covering(PianoRoll.MUTED_ALPHA) : color)
      }

      for loop in song.tracks.compactMap(\.loop_tick)
      {
         drawing.upright(Int(x(of: loop)), SoundColors.LOOP, is_dashed: true)
      }
   }

   private var notes: [SongNote] { song?.tracks.flatMap(\.notes) ?? [] }

   private func top(of key: Int) -> Int { (keys.upperBound - key) * PianoRoll.KEY_PIXELS }
}
