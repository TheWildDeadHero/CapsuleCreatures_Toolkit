/// What a voice plays; the order is the engine's and that of `AudioFormat.VOICE_KINDS`.
enum VoiceKind: Int
{
   case none
   case sample
   case square_sweep
   case square
   case wave
   case noise
   case split
   case drums

   /// Whether a tone channel plays it.
   var is_tone: Bool { rawValue >= VoiceKind.square_sweep.rawValue && rawValue <= VoiceKind.noise.rawValue }

   /// Whether it picks another voice by the key.
   var is_choice: Bool { self == .split || self == .drums }

   /// The place of its channel among the tones.
   var tone_channel: Int { rawValue - VoiceKind.square_sweep.rawValue }
}

/// A sample ready to play.
final class PlayedSample
{
   private static let LENGTH_TOP_SHIFT = 24

   /// The byte before the first level, the levels, and the one that follows the last. Playback looks one level ahead,
   /// and backwards also reads the byte before the first one, which is the top byte of the length.
   let levels: [Int8]

   /// Its levels without those two.
   let length: Int

   /// Where its loop starts.
   let loop_start: Int

   /// Whether it loops.
   let is_looped: Bool

   /// Whether it is stored compressed.
   let is_compressed: Bool

   /// Its pitch, as the manifest has it.
   let pitch: UInt64

   /// - Parameters:
   ///   - levels: The levels, with the one that follows the last.
   ///   - entry: The sample in the manifest.
   init(levels: [Int8], _ entry: JsonObject)
   {
      length = levels.count - 1
      self.levels = [Int8(truncatingIfNeeded: length >> PlayedSample.LENGTH_TOP_SHIFT)] + levels
      loop_start = min(entry["loop_start"].counted ?? 0, length)
      is_looped = entry["loop"].is_truthy
      is_compressed = entry.text("format") == AudioFormat.COMPRESSED_FORMAT
      pitch = UInt64(entry["pitch"].counted ?? 0)
   }
}

/// A wave ready to play. Voices with the same wave share it: the core loads a wave only when another one was there.
final class PlayedWave
{
   let levels: [Int]

   init(_ levels: [Int])
   {
      self.levels = levels
   }
}

/// A voice ready to play.
struct PlayedVoice
{
   var kind = VoiceKind.none
   var is_fixed_rate = false
   var is_reversed = false
   var has_even_pitch = false
   var key = 0
   var length = 0

   /// The sweep of the first square channel, or the panning of a drum.
   var pan_sweep = 0

   /// The duty of a square, or the period of the noise.
   var shape = 0

   var attack = 0
   var decay = 0
   var sustain = 0
   var release = 0
   var sample: PlayedSample?
   var wave: PlayedWave?

   /// The set that a split or drum voice picks from.
   var set = ""

   /// The voice of that set for each key, of a split voice.
   var keymap: [Int] = []
}

/// A song ready to play.
final class PlayedSong
{
   /// Its commands.
   let data: [UInt8]

   /// Where its tracks start.
   let tracks: [Int]

   /// Its priority.
   let priority: Int

   /// The reverb it sets, or nil.
   let reverb: Int?

   /// Gives the voice of a program.
   let voice: (_ program: Int) -> PlayedVoice

   init(_ code: SongBytes = SongBytes([], tracks: []), priority: Int = 0, reverb: Int? = nil,
        voice: @escaping (_ program: Int) -> PlayedVoice = { _ in PlayedVoice() })
   {
      data = code.data
      tracks = code.tracks
      self.priority = priority
      self.reverb = reverb
      self.voice = voice
   }
}

/// A manifest without problems, made ready to play.
final class SoundBank
{
   private static let LEVELS_MAX = 1 << 27

   /// A place of an instrument set.
   private struct Place: Hashable
   {
      let set: String
      let index: Int
   }

   /// Which of the rates the mixer runs at.
   let rate_index: Int

   /// The channels for samples.
   let channels: Int

   /// The master volume.
   let master_volume: Int

   /// Whether the output is stereo.
   let is_stereo: Bool

   /// The players: their tracks, and whether they refuse lower priorities.
   let players: [(tracks: Int, has_start_check: Bool)]

   /// The song table: each sound's song and player.
   private(set) var sounds: [(song: PlayedSong, player: Int)] = []

   /// The clips' voices.
   private(set) var clips: [PlayedVoice] = []

   private var entries: [String: JsonObject] = [:]
   private var samples: [String: PlayedSample] = [:]
   private var waves: [String: PlayedWave] = [:]
   private var voices: [Place: PlayedVoice] = [:]
   private let read: AudioCheck.Reader

   /// Checks a manifest and makes it ready. Refused when the build would not take it.
   /// - Parameters:
   ///   - manifest: The manifest.
   ///   - read: Reads a file it names.
   init(_ manifest: JsonObject, read: @escaping AudioCheck.Reader) throws
   {
      let check = AudioCheck.run(manifest, read: read)

      if !check.problems.isEmpty
      {
         throw DocumentError(check.problems.joined(separator: "\n"))
      }

      let mixer = manifest.child("mixer") ?? JsonObject()
      let rate = mixer["rate"].counted ?? AudioFormat.DEFAULT_RATE
      let players = manifest.objects("players")
      self.read = read
      rate_index = AudioFormat.RATES.firstIndex(of: rate) ?? 0
      channels = mixer["channels"].counted ?? AudioFormat.DEFAULT_CHANNELS
      master_volume = mixer["master_volume"].counted ?? AudioFormat.DEFAULT_MASTER_VOLUME
      is_stereo = mixer.text("output") ?? AudioFormat.DEFAULT_OUTPUT == AudioFormat.DEFAULT_OUTPUT
      self.players = players.map { ($0["tracks"].counted ?? 1, $0["start_check"].flag == true) }

      for entry in AudioFormat.SECTIONS.flatMap({ manifest.objects($0.section) })
      {
         entries[entry.text("key") ?? ""] = entry
      }

      // The voices are made now, so that what can't be played is refused before anything plays.
      for set in manifest.objects("instrument_sets").compactMap({ $0.text("key") })
      {
         for index in 0...AudioFormat.BYTE_MAX
         {
            voices[Place(set: set, index: index)] = try voice(set, index)
         }
      }

      let songs = check.songs.reduce(into: [String: PlayedSong]()) { $0[$1.key] = song($1.key, $1.value) }
      let silence = PlayedSong()
      sounds = manifest.objects("song_table").map { row in
         (row.text("song").flatMap { songs[$0] } ?? silence,
          players.firstIndex { $0.text("name") == row.text("player") } ?? 0)
      }
      clips = try manifest.objects("clips").map(clip)
   }

   /// The voice at a place of a set, which every key and program has; places after its last voice are silent.
   func voice_at(_ set: String, _ index: Int) -> PlayedVoice
   {
      return voices[Place(set: set, index: index)] ?? PlayedVoice()
   }

   private func voice(_ set: String, _ index: Int) throws -> PlayedVoice
   {
      let entry = entries[set] ?? JsonObject()
      let holder = entry.has("voices") ? entry : entry.text("bank").flatMap { entries[$0] }
      let list = holder?.array("voices")?.items ?? []
      let place = (entry["offset"].counted ?? 0) + index
      return try list.indices.contains(place) ? voice(list[place].object ?? JsonObject()) : PlayedVoice()
   }

   private func song(_ key: String, _ code: SongBytes) -> PlayedSong
   {
      let entry = entries[key] ?? JsonObject()
      let set = entry.text("instruments") ?? ""
      return PlayedSong(code, priority: entry["priority"].counted ?? 0, reverb: entry["reverb"].counted) {
         [unowned self] in voice_at(set, $0)
      }
   }

   private func clip(_ entry: JsonObject) throws -> PlayedVoice
   {
      let other = entry.text("reverse_of")
      let source = other.map { entries[$0] ?? JsonObject() } ?? entry
      var voice = try voice(source.child("voice") ?? JsonObject())
      voice.is_reversed = voice.is_reversed || other != nil
      return voice
   }

   private func voice(_ entry: JsonObject) throws -> PlayedVoice
   {
      func value(_ field: String, _ missing: Int = 0) -> Int { entry[field].counted ?? missing }

      let place = AudioFormat.VOICE_KINDS.firstIndex { $0 == entry.text("kind") } ?? 0
      let kind = VoiceKind(rawValue: place) ?? .none
      var voice = PlayedVoice()

      if kind == .none
      {
         return voice
      }

      voice.kind = kind
      voice.pan_sweep = value("pan_sweep")

      if kind.is_choice
      {
         voice.key = value("key")
         voice.set = entry.text("instruments") ?? ""
         voice.keymap = kind == .split
            ? (entries[entry.text("keymap") ?? ""]?.array("entries")?.items ?? []).map { $0.counted ?? 0 } : []
         return voice
      }

      voice.key = value("key", AudioFormat.BASE_KEY)
      voice.attack = value("attack")
      voice.decay = value("decay")
      voice.sustain = value("sustain")
      voice.release = value("release")

      if kind == .sample
      {
         voice.sample = try sample(entry.text("sample") ?? "")
         voice.is_fixed_rate = entry["fixed_rate"].is_truthy
         voice.is_reversed = entry["reverse"].is_truthy
         return voice
      }

      voice.length = value("length")
      voice.has_even_pitch = entry["even_pitch"].is_truthy

      switch kind
      {
         case .square_sweep:
            voice.shape = value("duty")
            voice.pan_sweep = value("sweep", voice.pan_sweep)

         case .wave:
            voice.wave = wave(entry.text("wave") ?? "")

         case .noise:
            voice.shape = value("period")

         default:
            voice.shape = value("duty")
      }

      return voice
   }

   private func wave(_ key: String) -> PlayedWave
   {
      let wave = waves[key] ?? PlayedWave(Keymaps.levels(entries[key]?.text("data") ?? ""))
      waves[key] = wave
      return wave
   }

   private func sample(_ key: String) throws -> PlayedSample
   {
      if let known = samples[key]
      {
         return known
      }

      let entry = entries[key] ?? JsonObject()
      let length = entry["length"].counted ?? 0

      if length > SoundBank.LEVELS_MAX
      {
         throw DocumentError("\(key): \(length) levels are too many to play here")
      }

      let is_compressed = entry.text("format") == AudioFormat.COMPRESSED_FORMAT
      let blocks = length / DpcmCode.BLOCK_SAMPLES + 1
      let needed = is_compressed ? blocks * DpcmCode.BLOCK_BYTES : length + 1
      var data = try read(entry.text("data") ?? "")

      // Playback reads up to one level too many; the build fills those with zeros.
      data += Array(repeating: 0, count: max(0, needed - data.count))
      let levels = is_compressed ? try DpcmCode.decode(data, count: length + 1).map { Int8(truncatingIfNeeded: $0) }
         : data.prefix(length + 1).map { Int8(bitPattern: $0) }
      let sample = PlayedSample(levels: levels, entry)
      samples[key] = sample
      return sample
   }
}
