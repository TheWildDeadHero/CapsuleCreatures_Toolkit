import Foundation

/// Checks an audio manifest as the build does (tools/audio/format.py) and loads its songs. It finds every problem
/// rather than stopping at the first.
public final class AudioCheck
{
   private static let U32_MAX = Int(UInt32.max)
   private static let DUTY_MAX = 3
   private static let TONE_LENGTH_MAX = 63
   private static let NOISE_PERIOD_MAX = 1
   private static let TONE_ENVELOPE_MAX = 7
   private static let TONE_SUSTAIN_MAX = 15

   /// The kinds in the order the build checks them in, so the problems are listed as it lists them.
   private static let ORDER = ["sample", "wave", "keymap", "bank", "instruments", "song", "clip"]

   private static let SONG_FORMS = ["asm", "data", "midi"]

   /// Reads a file the manifest names.
   public typealias Reader = (_ relative: String) throws -> [UInt8]

   private typealias Entries = OrderedMap<String, JsonObject>

   /// What is wrong; empty when the build takes the manifest.
   public private(set) var problems: [String] = []

   /// The songs that could be loaded, by key.
   public private(set) var songs: [String: SongBytes] = [:]

   private var keys: [String: Set<String>]
   private let read: Reader

   /// The samples that are compressed, or nil when only a voice is checked.
   private var compressed_samples: Set<String>?

   private init(keys: [String: Set<String>] = [:], read: @escaping Reader)
   {
      self.keys = keys
      self.read = read
   }

   /// Checks a document, its unsaved files included.
   public static func run(_ document: Document) -> AudioCheck
   {
      return run(document.data) { try SoundFiles.read(document, $0) }
   }

   /// Checks a manifest.
   /// - Parameters:
   ///   - manifest: Its JSON.
   ///   - read: Reads a file it names, or says why it can't.
   public static func run(_ manifest: JsonObject, read: @escaping Reader) -> AudioCheck
   {
      let check = AudioCheck(read: read)
      check.check_manifest(manifest)
      return check
   }

   /// What is wrong with one voice.
   /// - Parameters:
   ///   - voice: The voice.
   ///   - place: Its place, for the messages.
   ///   - known: The manifest's keys by kind.
   public static func voice_problems(_ voice: Json, at place: String, known: [String: Set<String>]) -> [String]
   {
      let check = AudioCheck(keys: known) { _ in [] }
      check.check_voice(voice, place)
      return check.problems
   }

   /// One song's commands, from its file of bytes, its text or its MIDI file. Refused when it can't be loaded.
   public static func load_song(_ song: JsonObject, at place: String, _ read: Reader) throws -> SongBytes
   {
      guard let form = SONG_FORMS.first(where: song.has) else
      {
         throw DocumentError("\(place): a song needs 'data' + 'tracks', 'asm' or 'midi'")
      }

      guard let file = song.text(form) else
      {
         throw DocumentError("\(place): '\(form)' must name a file")
      }

      let bytes: [UInt8]

      do
      {
         bytes = try read(file)
      }
      catch
      {
         throw DocumentError("\(place): \(words(for: error))")
      }

      do
      {
         switch form
         {
            case "asm":
               let text = String(decoding: bytes, as: UTF8.self)

               // Bytes that are no text come back changed.
               guard text.utf8.elementsEqual(bytes) else
               {
                  throw DocumentError("\(place) \(file): the text is not UTF-8")
               }

               return try SongCode.assemble(text, name: "\(place) \(file)")

            case "midi":
               return try MidiSong(bytes, MidiOptions(entry: song)).code

            default:
               return SongBytes(bytes, tracks: try tracks(song, place))
         }
      }
      catch let error as AudioFormatError
      {
         throw DocumentError(form == "midi" ? "\(place) \(file): \(error.message)" : error.message)
      }
   }

   private static func tracks(_ song: JsonObject, _ place: String) throws -> [Int]
   {
      let listed = song.array("tracks")?.items
      let starts = listed?.compactMap(\.counted)

      guard let starts, starts.count == listed?.count else
      {
         throw DocumentError("\(place): 'tracks' must list each track's start offset")
      }

      return starts
   }

   private func report(_ place: String, _ problem: String) { problems.append("\(place): \(problem)") }

   /// A whole number of an object, reported when it is missing or outside its range. A wrong one counts as the lowest.
   @discardableResult
   private func number(_ entry: JsonObject, _ field: String, _ range: ClosedRange<Int>, _ place: String,
                       missing: Int? = nil) -> Int
   {
      let value = entry.get(field, missing: .optional(missing))

      if let number = value.integer, range.contains(number)
      {
         return number
      }

      report(place, "'\(field)' must be an integer \(range.lowerBound)-\(range.upperBound), "
             + "got \(JsonText.repr(value))")
      return range.lowerBound
   }

   private func check_manifest(_ manifest: JsonObject)
   {
      if manifest.text("schema") != AudioFormat.SCHEMA
      {
         problems.append("schema must be \(JsonText.repr(AudioFormat.SCHEMA))")
         return
      }

      check_mixer(manifest.get("mixer", missing: [:]).object)
      let players = check_players(manifest.get("players", missing: []).array)
      var entries: [String: Entries] = [:]

      for kind in AudioCheck.ORDER
      {
         let found = self.entries(manifest, AudioManifest.section(of: kind) ?? kind, kind)
         entries[kind] = found
         keys[kind] = Set(found.keys)
      }

      func each(_ kind: String, _ check: (JsonObject, String) -> Void)
      {
         for (key, entry) in entries[kind, default: Entries()].entries
         {
            check(entry, "\(AudioManifest.section(of: kind) ?? kind) \(key)")
         }
      }

      compressed_samples = Set(entries["sample", default: Entries()].entries.filter {
         $1.text("format") == AudioFormat.COMPRESSED_FORMAT
      }.map { $0.0 })
      each("sample", check_sample)
      each("wave", check_wave)
      each("keymap", check_keymap)
      each("bank") { bank, place in
         if let voices = bank.array("voices")
         {
            check_voices(voices, place)
         }
         else
         {
            report(place, "'voices' must be a list")
         }
      }
      each("instruments", check_set)
      each("song", check_song)
      each("clip") { check_clip($0, $1, entries["clip", default: Entries()]) }
      check_table(manifest.get("song_table", missing: []).array, players)
   }

   private func check_mixer(_ mixer: JsonObject?)
   {
      guard let mixer else
      {
         report("mixer", "an object is expected")
         return
      }

      let rate = mixer.get("rate", missing: .int(AudioFormat.DEFAULT_RATE)).integer

      if !AudioFormat.RATES.contains(where: { $0 == rate })
      {
         report("mixer", "'rate' must be one of (\(AudioFormat.RATES.map(String.init).joined(separator: ", ")))")
      }

      number(mixer, "channels", AudioFormat.CHANNELS, "mixer", missing: AudioFormat.DEFAULT_CHANNELS)
      number(mixer, "master_volume", 0...AudioFormat.MASTER_VOLUME_MAX, "mixer",
             missing: AudioFormat.DEFAULT_MASTER_VOLUME)
      number(mixer, "dac_bits", AudioFormat.DAC_BITS, "mixer", missing: AudioFormat.DEFAULT_DAC_BITS)
      let output = mixer.get("output", missing: .string(AudioFormat.DEFAULT_OUTPUT)).text

      if !AudioFormat.OUTPUTS.contains(where: { $0 == output })
      {
         report("mixer", "'output' must be stereo or mono")
      }
   }

   /// Checks the players and gives their names.
   private func check_players(_ players: JsonArray?) -> [String]
   {
      guard let players, players.count <= AudioFormat.PLAYERS_MAX else
      {
         report("players", "at most \(AudioFormat.PLAYERS_MAX)")
         return []
      }

      var names: [String] = []
      var total = AudioFormat.CLIP_TRACKS

      for (index, value) in players.items.enumerated()
      {
         let place = "players[\(index)]"

         guard let player = value.object, let name = player.text("name") else
         {
            report(place, "needs a 'name'")
            continue
         }

         names.append(name)
         total += number(player, "tracks", 1...AudioFormat.TRACKS_MAX, place)

         if player.get("start_check", missing: false).flag == nil
         {
            report(place, "'start_check' must be true or false")
         }
      }

      if total > AudioFormat.ALL_TRACKS_MAX
      {
         report("players", "\(total) tracks with the clip players' \(AudioFormat.CLIP_TRACKS) "
                + "(at most \(AudioFormat.ALL_TRACKS_MAX))")
      }

      return names
   }

   private func entries(_ manifest: JsonObject, _ section: String, _ kind: String) -> Entries
   {
      var entries = Entries()

      guard let list = manifest.get(section, missing: []).array else
      {
         report(section, "a list is expected")
         return entries
      }

      for (index, value) in list.items.enumerated()
      {
         let place = "\(section)[\(index)]"

         guard let entry = value.object, let key = entry.text("key") else
         {
            report(place, "an object with a 'key' is expected")
            continue
         }

         if !key.hasPrefix(kind + ":")
         {
            report(place, "key \(JsonText.repr(key)) must start with '\(kind):'")
         }

         if entries.contains(key)
         {
            report(place, "key \(JsonText.repr(key)) given twice")
         }

         entries[key] = entry
      }

      return entries
   }

   private func check_sample(_ sample: JsonObject, _ place: String)
   {
      let format = sample.get("format", missing: .string(AudioFormat.PLAIN_FORMAT)).text

      if !AudioFormat.SAMPLE_FORMATS.contains(where: { $0 == format })
      {
         let formats = AudioFormat.SAMPLE_FORMATS.map(JsonText.repr).joined(separator: ", ")
         report(place, "'format' must be one of (\(formats))")
      }

      number(sample, "pitch", 0...AudioCheck.U32_MAX, place)
      let length = number(sample, "length", 1...AudioCheck.U32_MAX, place)
      let loop = sample.get("loop", missing: false)

      if loop.flag == nil
      {
         report(place, "'loop' must be true or false")
      }

      let start = number(sample, "loop_start", 0...AudioCheck.U32_MAX, place, missing: 0)

      if loop.is_truthy && start >= length
      {
         report(place, "loop_start \(start) must be below length \(length)")
      }

      guard let file = sample.text("data") else
      {
         report(place, "'data' names the sample's bytes ('wav' sources go through tools/audio/wav_sample.py)")
         return
      }

      do
      {
         _ = try read(file)
      }
      catch
      {
         report(place, words(for: error))
      }
   }

   private func check_wave(_ wave: JsonObject, _ place: String)
   {
      let levels = wave.text("data") ?? ""

      if levels.unicodeScalars.count != AudioFormat.WAVE_LEVELS
            || !levels.unicodeScalars.allSatisfy({ $0.isASCII && $0.properties.isHexDigit })
      {
         report(place, "'data' must be \(AudioFormat.WAVE_LEVELS) hex nibbles")
      }
   }

   private func check_keymap(_ keymap: JsonObject, _ place: String)
   {
      let entries = (keymap.array("entries")?.items ?? []).map { $0.counted ?? -1 }

      if entries.count != AudioFormat.KEYS || !entries.allSatisfy({ 0...AudioFormat.BYTE_MAX ~= $0 })
      {
         report(place, "'entries' must be \(AudioFormat.KEYS) integers 0-\(AudioFormat.BYTE_MAX)")
      }
   }

   private func check_voices(_ voices: JsonArray, _ place: String)
   {
      for (index, voice) in voices.items.enumerated()
      {
         check_voice(voice, "\(place) voices[\(index)]")
      }
   }

   private func check_key(_ voice: JsonObject, _ field: String, _ kind: String, _ place: String)
   {
      if let key = voice.text(field), keys[kind]?.contains(key) == true
      {
         return
      }

      report(place, "'\(field)' must name a \(kind): key of the manifest, got \(JsonText.repr(voice[field]))")
   }

   private func check_voice(_ value: Json, _ place: String)
   {
      guard let voice = value.object, let kind = voice.text("kind"), AudioFormat.VOICE_KINDS.contains(kind) else
      {
         report(place, "a voice needs a 'kind' of \(AudioFormat.VOICE_KINDS.joined(separator: ", "))")
         return
      }

      switch kind
      {
         case "none":
            break

         case "split":
            check_key(voice, "instruments", "instruments", place)
            check_key(voice, "keymap", "keymap", place)

         case "drums":
            check_key(voice, "instruments", "instruments", place)

         case "sample":
            number(voice, "key", 0...AudioFormat.KEY_MAX, place, missing: AudioFormat.BASE_KEY)
            check_key(voice, "sample", "sample", place)

            for field in ["attack", "decay", "sustain", "release", "pan_sweep"]
            {
               number(voice, field, 0...AudioFormat.BYTE_MAX, place, missing: 0)
            }

            check_compressed(voice, place)

         default:
            check_tone(voice, kind, place)
      }
   }

   private func check_tone(_ voice: JsonObject, _ kind: String, _ place: String)
   {
      number(voice, "key", 0...AudioFormat.KEY_MAX, place, missing: AudioFormat.BASE_KEY)

      for field in ["attack", "decay", "release"]
      {
         number(voice, field, 0...AudioCheck.TONE_ENVELOPE_MAX, place, missing: 0)
      }

      number(voice, "sustain", 0...AudioCheck.TONE_SUSTAIN_MAX, place, missing: 0)
      number(voice, "length", 0...AudioCheck.TONE_LENGTH_MAX, place, missing: 0)
      number(voice, "pan_sweep", 0...AudioFormat.BYTE_MAX, place, missing: 0)

      switch kind
      {
         case "wave":
            check_key(voice, "wave", "wave", place)

         case "noise":
            number(voice, "period", 0...AudioCheck.NOISE_PERIOD_MAX, place, missing: 0)

         default:
            number(voice, "duty", 0...AudioCheck.DUTY_MAX, place, missing: 0)

            if kind == "square_sweep"
            {
               number(voice, "sweep", 0...AudioFormat.BYTE_MAX, place, missing: 0)
            }
      }
   }

   /// A voice may say whether its sample is compressed. Where that differs from the sample, the original driver plays
   /// something else than the engine, so it is refused.
   private func check_compressed(_ voice: JsonObject, _ place: String)
   {
      guard voice.has("compressed") else
      {
         return
      }

      guard let says_compressed = voice["compressed"].flag else
      {
         report(place, "'compressed' must be true or false")
         return
      }

      guard let compressed_samples else
      {
         return
      }

      let sample = JsonText.repr(voice["sample"])
      let is_compressed = voice.text("sample").map(compressed_samples.contains) ?? false

      if is_compressed && !says_compressed
      {
         report(place, "'compressed' false over the DPCM sample \(sample): the reference driver "
                + "would play its bytes as PCM, which the engine does not reproduce")
      }
      else if says_compressed && !is_compressed && voice["reverse"].flag != true
      {
         report(place, "'compressed' true over the PCM sample \(sample): the reference driver would leave it "
                + "silent (it mixes such a voice only reversed), which the engine does not reproduce")
      }
   }

   private func check_set(_ set: JsonObject, _ place: String)
   {
      if set.has("voices")
      {
         if let voices = set.array("voices"), voices.count <= AudioFormat.SET_VOICES
         {
            check_voices(voices, place)
         }
         else
         {
            report(place, "'voices' must be a list of at most \(AudioFormat.SET_VOICES)")
         }
      }
      else if let bank = set.text("bank"), keys["bank"]?.contains(bank) == true
      {
         number(set, "offset", 0...Int(UInt16.max), place, missing: 0)
      }
      else
      {
         report(place, "needs 'voices', or a 'bank' and an 'offset'")
      }
   }

   private func check_song(_ song: JsonObject, _ place: String)
   {
      if song.text("instruments").map({ keys["instruments"]?.contains($0) == true }) != true
      {
         report(place, "'instruments' must name an instruments: key")
      }

      number(song, "priority", 0...AudioFormat.PRIORITY_MAX, place, missing: 0)

      if !song["reverb"].is_null
      {
         number(song, "reverb", 0...AudioFormat.REVERB_MAX, place)
      }

      do
      {
         let code = try AudioCheck.load_song(song, at: place, read)
         problems += SongCode.problems(code, at: place)
         song.text("key").map { songs[$0] = code }
      }
      catch
      {
         problems.append(words(for: error))
      }
   }

   private func check_clip(_ clip: JsonObject, _ place: String, _ clips: Entries)
   {
      if clip.has("reverse_of")
      {
         if clip.text("reverse_of").flatMap({ clips[$0] })?.has("voice") != true
         {
            report(place, "'reverse_of' must name a clip with a 'voice'")
         }

         return
      }

      check_voice(clip["voice"], "\(place) voice")

      if let voice = clip.child("voice"), voice.text("kind") != "sample"
      {
         report(place, "a clip's voice is a sample voice")
      }
   }

   private func check_table(_ table: JsonArray?, _ players: [String])
   {
      guard let table, table.count <= AudioFormat.SOUNDS_MAX else
      {
         report("song_table", "a list of at most \(AudioFormat.SOUNDS_MAX) entries")
         return
      }

      for (index, value) in table.items.enumerated()
      {
         let place = "song_table[\(index)]"

         guard let row = value.object else
         {
            report(place, "an object is expected")
            continue
         }

         if !row["song"].is_null && row.text("song").map({ keys["song"]?.contains($0) == true }) != true
         {
            report(place, "'song' must name a song: key or be null")
         }

         if row.text("player").map(players.contains) != true
         {
            report(place, "'player' must name a player")
         }

         if row.has("name") && row.text("name")?.contains(":") != true
         {
            report(place, "'name' is an Asset Key 'kind:NAME'")
         }
      }
   }
}
