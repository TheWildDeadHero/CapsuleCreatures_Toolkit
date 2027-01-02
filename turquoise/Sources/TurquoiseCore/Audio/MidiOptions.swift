/// How a MIDI file becomes a song (the engine's tools/audio/midi_song.py describes each choice).
public struct MidiOptions
{
   /// Ticks in a beat.
   public static let CLOCKS_PER_BEAT = 24

   /// The factor of finer ticks.
   public static let FINE_FACTOR = 2

   /// The loudest volume, and the one used when nothing is said.
   public static let VOLUME_MAX = 127

   private static let INSTRUMENTS = "instruments:"
   private static let VOLUME_WIDTH = 3

   /// Volume of the whole song.
   public var volume = VOLUME_MAX

   /// The key of its instrument set.
   public var instruments = INSTRUMENTS + "dummy"

   /// The song's priority.
   public var priority = 0

   /// Its reverb, or nil to leave it as it is.
   public var reverb: Int?

   /// 1, or 2 for finer ticks.
   public var factor = 1

   /// Whether notes keep their exact length.
   public var is_exact = false

   /// Whether repeated parts are written once.
   public var is_compressed = true

   /// The song's name, or nil.
   public var name: String?

   public init()
   {
   }

   /// Reads options as text, such as "-E -R50 -G_set -V080".
   public init(_ text: String) throws
   {
      var words = SongText.words(text)[...]

      while let word = words.popFirst()
      {
         let letters = word.unicodeScalars.dropFirst()

         // Anything else is a file's name.
         guard word.unicodeScalars.first == "-", let mark = letters.first else
         {
            continue
         }

         switch String(mark).uppercased()
         {
            case "E":
               is_exact = true

            case "X":
               factor = MidiOptions.FINE_FACTOR

            case "N":
               is_compressed = false

            case let letter where ["G", "L", "P", "R", "V"].contains(letter):
               // The value follows the letter at once, or is the next word.
               guard let value = letters.count > 1 ? String(letters.dropFirst()) : words.popFirst() else
               {
                  throw AudioFormatError("\(word): missing value")
               }

               try set(letter, value)

            default:
               throw AudioFormatError("unknown option \(JsonText.repr(word))")
         }
      }
   }

   /// The options of a song in the manifest: its text, then the fields that go over it.
   public init(entry: JsonObject) throws
   {
      try self.init(entry.get("options", missing: "").words)
      volume = try MidiOptions.number(entry, "volume", missing: volume)
      priority = try MidiOptions.number(entry, "priority", missing: priority)

      if entry.has("reverb")
      {
         let value = entry["reverb"]
         reverb = value.counted

         if reverb == nil && !value.is_null
         {
            throw AudioFormatError("'reverb' must be an integer or null")
         }
      }

      if entry.has("instruments")
      {
         instruments = entry["instruments"].words
      }

      if entry.has("clocks_per_beat")
      {
         let fine = MidiOptions.CLOCKS_PER_BEAT * MidiOptions.FINE_FACTOR

         switch entry["clocks_per_beat"].whole
         {
            case MidiOptions.CLOCKS_PER_BEAT:
               factor = 1

            case fine:
               factor = MidiOptions.FINE_FACTOR

            default:
               throw AudioFormatError("'clocks_per_beat' must be \(MidiOptions.CLOCKS_PER_BEAT) or \(fine)")
         }
      }

      is_exact = entry.has("exact_gate") ? entry["exact_gate"].is_truthy : is_exact
      is_compressed = entry.has("compress") ? entry["compress"].is_truthy : is_compressed
   }

   /// The options as text, for the manifest.
   public var text: String
   {
      let digits = String(abs(volume)).padded(MidiOptions.VOLUME_WIDTH - (volume < 0 ? 1 : 0), with: "0")
      let parts = [
         "-V\(volume < 0 ? "-" : "")\(digits)", "-G\(AudioManifest.name(of: instruments))", "-P\(priority)",
         reverb.map { "-R\($0)" }, factor == 1 ? nil : "-X", is_exact ? "-E" : nil, is_compressed ? nil : "-N"]
      return parts.compactMap { $0 }.joined(separator: " ")
   }

   private static func number(_ entry: JsonObject, _ field: String, missing: Int) throws -> Int
   {
      guard let value = entry.get(field, missing: .int(missing)).counted else
      {
         throw AudioFormatError("'\(field)' must be an integer")
      }

      return value
   }

   /// The number a value starts with; what follows it does not matter.
   private static func leading_number(_ text: String, _ letter: String) throws -> Int
   {
      let scalars = text.unicodeScalars.drop { $0.properties.isWhitespace }
      let is_negative = scalars.first == "-"
      let digits = scalars.dropFirst(is_negative || scalars.first == "+" ? 1 : 0).prefix { "0"..."9" ~= $0 }

      guard !digits.isEmpty else
      {
         throw AudioFormatError("-\(letter): not a number: \(JsonText.repr(text))")
      }

      // A number too large to count with is out of every range all the same.
      let size = Int(String(digits)) ?? Int.max
      return is_negative ? -size : size
   }

   private mutating func set(_ letter: String, _ value: String) throws
   {
      switch letter
      {
         case "G":
            instruments = MidiOptions.INSTRUMENTS + (value.hasPrefix("_") ? String(value.dropFirst()) : value)

         case "L":
            name = value

         case "P":
            priority = try MidiOptions.leading_number(value, letter)

         case "R":
            reverb = try MidiOptions.leading_number(value, letter)

         default:
            volume = try MidiOptions.leading_number(value, letter)
      }
   }
}
