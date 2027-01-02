/// The colors of the Audio page's pictures: light on dark in every theme.
enum SoundColors
{
   static let BACKGROUND = DrawColor(28, 30, 36)
   static let GRID = DrawColor(58, 62, 72)
   static let TEXT = DrawColor(200, 204, 212)
   static let PICKED = DrawColor(255, 255, 255)
   static let LOOP = DrawColor(255, 180, 60)

   /// Tracks of players other than the one listened to.
   static let OTHER = DrawColor(150, 150, 150)

   /// A channel that one sound took from another.
   static let THEFT = DrawColor(255, 60, 60)

   private static let TRACKS = [
      DrawColor(90, 170, 255), DrawColor(255, 150, 70), DrawColor(120, 210, 120), DrawColor(230, 110, 200),
      DrawColor(240, 220, 90), DrawColor(120, 220, 220), DrawColor(200, 140, 255), DrawColor(255, 110, 110),
      DrawColor(170, 190, 120), DrawColor(150, 150, 255), DrawColor(255, 190, 160), DrawColor(140, 255, 180),
      DrawColor(210, 170, 120), DrawColor(180, 120, 160), DrawColor(120, 160, 200), DrawColor(220, 220, 220)]

   /// A track's color; also that of a keymap's entry.
   static func track(_ index: Int) -> DrawColor { TRACKS[index % TRACKS.count] }
}

/// The smaller pictures of the Instruments tab.
enum SoundPictures
{
   /// Width of a key on the strip, pixels.
   static let KEY_WIDTH = 7

   private static let KEYS_HEIGHT = 34
   private static let ENVELOPE_WIDTH = 400
   private static let ENVELOPE_HEIGHT = 120
   private static let BANKS_WIDTH = 600
   private static let LINE_WIDTH = 2
   private static let INSET = 2
   private static let EDGE = 4
   private static let HALF = 2
   private static let OCTAVE_LABEL_HEIGHT = 12
   private static let BANK_ROW = 18
   private static let VOICE_PIXELS = 4.0
   private static let BLACK_KEY_SHADE = 2.0
   private static let OTHER_ALPHA: UInt8 = 120
   private static let BLACK_KEYS: Set<Int> = [1, 3, 6, 8, 10]

   /// An envelope: its level for each frame. The end of the note is marked.
   /// - Parameters:
   ///   - envelope: The envelope, or nil for a voice without one.
   ///   - held: Frames the note is held.
   static func envelope(_ envelope: Envelope?, held: Int) -> PixelImage
   {
      var drawing = PixelDrawing(w: ENVELOPE_WIDTH, h: ENVELOPE_HEIGHT, SoundColors.BACKGROUND)

      guard let envelope, !envelope.levels.isEmpty else
      {
         drawing.write_in_middle("This voice has no envelope", SoundColors.TEXT)
         return drawing.image
      }

      let levels = envelope.levels
      let frame_width = Double(ENVELOPE_WIDTH - 1) / Double(max(levels.count, held + 1))
      let level_height = Double(ENVELOPE_HEIGHT - EDGE) / Double(envelope.full)
      let points = levels.enumerated().map {
         (x: Double($0) * frame_width, y: Double(ENVELOPE_HEIGHT - INSET) - Double($1) * level_height)
      }
      drawing.upright(Int(Double(held) * frame_width), SoundColors.LOOP, is_dashed: true)

      for (a, b) in zip(points, points.dropFirst())
      {
         drawing.line(from: a, to: b, SoundColors.track(0), width: LINE_WIDTH)
      }

      drawing.write(EDGE, ENVELOPE_HEIGHT - EDGE - PixelDrawing.TEXT_HEIGHT,
                    "\(levels.count) frames, note held \(held), full \(envelope.full)", SoundColors.TEXT)
      return drawing.image
   }

   /// The 128 keys, each in the color of its keymap entry.
   /// - Parameters:
   ///   - entries: The keymap's entries, or nil.
   ///   - picked: The keys that are picked, or nil.
   static func keys(_ entries: JsonArray?, picked: ClosedRange<Int>?) -> PixelImage
   {
      let octave = SongCommands.KEYS_PER_OCTAVE
      var drawing = PixelDrawing(w: KEY_WIDTH * AudioFormat.KEYS + 1, h: KEYS_HEIGHT, SoundColors.BACKGROUND)

      for key in 0..<AudioFormat.KEYS
      {
         let area = CellArea(key * KEY_WIDTH, 0, KEY_WIDTH - 1, KEYS_HEIGHT)
         let entry = entries.flatMap { $0.items.indices.contains(key) ? $0[key].integer : nil } ?? -1
         let color = entry >= 0 ? SoundColors.track(entry) : SoundColors.GRID
         drawing.fill(area, BLACK_KEYS.contains(key % octave) ? color.darker(BLACK_KEY_SHADE) : color)

         if picked?.contains(key) == true
         {
            drawing.frame(area, SoundColors.PICKED)
         }
      }

      for key in stride(from: 0, to: AudioFormat.KEYS, by: octave)
      {
         let x = key * KEY_WIDTH
         drawing.fill(CellArea(x, KEYS_HEIGHT - OCTAVE_LABEL_HEIGHT, KEY_WIDTH * HALF, OCTAVE_LABEL_HEIGHT),
                      SoundColors.BACKGROUND)
         drawing.write(x + 1, KEYS_HEIGHT - PixelDrawing.TEXT_HEIGHT - INSET, "\(key / octave - 1)", SoundColors.TEXT)
      }

      return drawing.image
   }

   /// The banks with the windows that sets read from them, one below the other where they overlap.
   /// - Parameters:
   ///   - banks: The banks.
   ///   - current: The set that is picked, or nil.
   static func banks(_ banks: [BankWindows], current: String?) -> PixelImage
   {
      let rows = max(banks.reduce(0) { $0 + $1.windows.count + 1 }, 1) + 1
      let names = banks.flatMap { [name(of: $0)] + $0.windows.map(\.set) }
      let label = (names.map(PixelDrawing.width).max() ?? 0) + EDGE + INSET
      var drawing = PixelDrawing(w: BANKS_WIDTH, h: rows * BANK_ROW, SoundColors.BACKGROUND)
      var y = 0

      for bank in banks
      {
         let span = max(bank.windows.map { $0.first + AudioFormat.SET_VOICES }.max() ?? 1, bank.length, 1)
         let scale = min(VOICE_PIXELS, Double(max(BANKS_WIDTH - label - INSET, 1)) / Double(span))
         let windows = bank.windows.enumerated().map { index, window in
            let color = SoundColors.track(index)
            return (window.set, window.first, AudioFormat.SET_VOICES,
                    window.set == current ? color : color.covering(OTHER_ALPHA))
         }

         for (text, first, count, color) in [(name(of: bank), 0, bank.length, SoundColors.GRID)] + windows
         {
            drawing.write(INSET, y + (BANK_ROW - PixelDrawing.TEXT_HEIGHT) / HALF, text, SoundColors.TEXT)
            drawing.fill(Double(label) + Double(first) * scale, Double(y + INSET), Double(count) * scale,
                         Double(BANK_ROW - EDGE), color)
            y += BANK_ROW
         }
      }

      return drawing.image
   }

   private static func name(of bank: BankWindows) -> String { "\(bank.key) (\(bank.length))" }
}
