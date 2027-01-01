/// Plays what an audio manifest holds, unsaved edits included, as the console does. It needs neither the engine nor a
/// compiler: the Python editor builds the engine's renderer for this.
public enum Listening
{
   /// Ticks a note is held.
   public static let NOTE_TICKS = 60

   private static let NOTE_VOLUME = 127

   /// Plays one sound. Refused when it can't be played; the message says why.
   public static func play(_ document: Document, _ sound: PreviewSound, _ options: RenderOptions) throws -> SoundRender
   {
      let tracks = sound.muted.sorted().map { String($0) }.joined(separator: ", ")
      let muted = sound.muted.isEmpty ? "" : ", tracks [\(tracks)] muted"
      return try render(PreviewTable.bank(document, [sound]), options,
                        "\(sound.song ?? "the empty song") on \(sound.player)\(muted)", start)
   }

   /// Plays a song on the player it belongs to.
   public static func song(_ document: Document, _ key: String, _ options: RenderOptions) throws -> SoundRender
   {
      return try play(document, PreviewSound(song: key, player: player(of: key, document)), options)
   }

   /// Plays a sound of the song table.
   public static func sound(_ document: Document, _ number: Int, _ options: RenderOptions) throws -> SoundRender
   {
      let row = try row(document, number)
      return try render(PreviewTable.bank(document, [PreviewSound(song: row.song, player: row.player)]), options,
                        "sound \(number) (\(row.song ?? "None")) on \(row.player)", start)
   }

   /// Plays one note of a voice.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - voice: The voice.
   ///   - key: The key.
   ///   - held: Ticks it is held.
   ///   - options: How it is mixed.
   public static func note(_ document: Document, _ voice: JsonObject, key: Int, held: Int,
                           _ options: RenderOptions) throws -> SoundRender
   {
      var text = "TRACK\nPROGRAM 0\nVOLUME \(NOTE_VOLUME)\nNOTE 0 \(key) v\(NOTE_VOLUME)\n"
      var left = max(held, 1)

      while left > 0
      {
         let wait = SongCommands.LENGTHS.last { $0 <= left } ?? 1
         text += "WAIT \(wait)\n"
         left -= wait
      }

      text += "NOTE_OFF\nEND\n"
      let name = "song:\(voice.text("kind") ?? "")_note_\(SongCommands.key_name(key))"
      var sound = PreviewSound(song: name, player: try first_player(document))
      sound.code = try SongCode.assemble(text, name: "note preview")
      sound.instruments = PreviewTable.NOTE_SET
      return try render(PreviewTable.bank(document, [sound], own_voice: voice), options,
                        "\(name) on \(sound.player)", start)
   }

   /// Plays a clip.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - number: Its number.
   ///   - clip: How it is played.
   ///   - options: How it is mixed.
   public static func clip(_ document: Document, _ number: Int, _ clip: ClipOptions,
                           _ options: RenderOptions) throws -> SoundRender
   {
      let clips = document.data.objects("clips")

      guard clips.indices.contains(number) else
      {
         throw DocumentError("clip \(number): the manifest has \(clips.count)")
      }

      return try render(PreviewTable.bank(document, clip: clips[number]), options,
                        "clip \(number) (\(clips[number].text("key") ?? "None"))") { $0.play(clip: 0, clip) }
   }

   /// Plays two sounds of the song table, one some frames after the other.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - first: The first sound's number.
   ///   - second: The second one's.
   ///   - delay: Frames between them.
   ///   - frames: Frames to play.
   public static func pair(_ document: Document, _ first: Int, _ second: Int, delay: Int,
                           frames: Int = SoundPair.DEFAULT_FRAMES) throws -> SoundPair
   {
      let (one, other) = (try row(document, first), try row(document, second))
      let bank = try PreviewTable.bank(document, [PreviewSound(song: one.song, player: one.player),
                                                  PreviewSound(song: other.song, player: other.player)])
      let core = SoundCore(bank, is_mono: false, is_fine: false)
      let recorder = Recorder(core)
      try recorder.run_frame()

      for frame in 0..<max(frames, 0)
      {
         if frame == 0
         {
            core.play(sound: 0)
         }

         if frame == delay
         {
            core.play(sound: 1)
         }

         try recorder.run_frame()
      }

      let what = "sound \(first) (\(one.song ?? "None")), then sound \(second) (\(other.song ?? "None")) \(delay) later"
      return SoundPair((first, second), players: (core.player(of: 0), core.player(of: 1)), delay: delay,
                       recorder.finish(what, SoundEnd()))
   }

   /// The player a song plays on: that of its first sound number, else the first one.
   public static func player(of song: String, _ document: Document) throws -> String
   {
      let row = SoundTable.sounds(document).first { $0.song == song && $0.player_index != nil }
      return try row?.player ?? first_player(document)
   }

   private static func first_player(_ document: Document) throws -> String
   {
      guard let name = SoundTable.players(document).first?.text("name") else
      {
         throw DocumentError("the manifest has no players")
      }

      return name
   }

   private static func row(_ document: Document, _ number: Int) throws -> SoundRow
   {
      let rows = SoundTable.sounds(document)

      guard rows.indices.contains(number) else
      {
         throw DocumentError("sound \(number): the table has \(rows.count) entries")
      }

      return rows[number]
   }

   /// Starts the only sound. Gives its player.
   private static func start(_ core: SoundCore) -> Int
   {
      core.play(sound: 0)
      return core.player(of: 0)
   }

   /// Plays until the sound has ended and faded, or for the most frames.
   private static func render(_ bank: SoundBank, _ options: RenderOptions, _ what: String,
                              _ start: (SoundCore) -> Int) throws -> SoundRender
   {
      let core = SoundCore(bank, is_mono: options.is_mono, is_fine: options.is_fine)
      let recorder = Recorder(core)

      // The console's first frame comes before a game can start anything.
      try recorder.run_frame()
      let player = start(core)
      var end = SoundEnd()

      while recorder.count < options.frames
      {
         try recorder.run_frame()

         if end.frame == nil && !core.has_tracks(player)
         {
            end.frame = recorder.count
         }

         if end.status_frame == nil && core.has_ended(player)
         {
            end.status_frame = recorder.count
         }

         if let last = end.status_frame, recorder.count >= last + options.tail
         {
            break
         }
      }

      return recorder.finish(what, end)
   }

   /// Keeps what a core plays.
   private final class Recorder
   {
      private let core: SoundCore
      private let output: UnsafeMutableBufferPointer<Int16>
      private var frames: [SoundFrame] = []
      private var samples: [Int16] = []

      init(_ core: SoundCore)
      {
         self.core = core
         output = .allocate(capacity: core.mixer.output_samples * SoundRender.SIDES)
         output.initialize(repeating: 0)
      }

      deinit
      {
         output.deallocate()
      }

      var count: Int { frames.count }

      func run_frame() throws
      {
         try core.run_frame(output)
         samples.append(contentsOf: output)
         frames.append(core.state())
      }

      func finish(_ what: String, _ end: SoundEnd) -> SoundRender
      {
         return SoundRender(what: what, rate: core.mixer.output_rate, samples_per_frame: core.mixer.output_samples,
                            samples: samples, frames: frames, owners: core.owners(), end: end)
      }
   }
}
