/// A sound file, song text or MIDI file that cannot be used; the message says why.
public struct AudioFormatError: MessageError
{
   public let message: String

   public init(_ message: String)
   {
      self.message = message
   }
}

/// What an audio manifest may hold: its sections and the limits of its values (the engine's tools/audio/format.py).
public enum AudioFormat
{
   /// The manifest's schema.
   public static let SCHEMA = "capsule.audio/1"

   /// The most players.
   public static let PLAYERS_MAX = 8

   /// The most tracks of one player.
   public static let TRACKS_MAX = 16

   /// The most tracks of all players with those of the clips.
   public static let ALL_TRACKS_MAX = 40

   /// Tracks the clips' players have.
   public static let CLIP_TRACKS = 4

   /// The most entries of the song table.
   public static let SOUNDS_MAX = Int(UInt16.max)

   /// Voices of an instrument set.
   public static let SET_VOICES = 128

   /// Keys, and so entries of a keymap.
   public static let KEYS = 128

   /// The highest key.
   public static let KEY_MAX = KEYS - 1

   /// The key a sample sounds at as it was recorded.
   public static let BASE_KEY = 60

   /// Levels of a wave.
   public static let WAVE_LEVELS = 32

   /// The highest level of a wave.
   public static let WAVE_LEVEL_MAX = 15

   /// The highest priority of a song.
   public static let PRIORITY_MAX = 255

   /// The highest reverb.
   public static let REVERB_MAX = 127

   /// The loudest master volume.
   public static let MASTER_VOLUME_MAX = 15

   /// The highest value of a byte.
   public static let BYTE_MAX = Int(UInt8.max)

   /// The fewest and most channels for samples.
   public static let CHANNELS = 1...12

   /// The fewest and most bits of the output.
   public static let DAC_BITS = 6...9

   /// The mixing rates.
   public static let RATES = [5734, 7884, 10512, 13379, 15768, 18157, 21024, 26758, 31536, 36314, 40137, 42048]

   /// The mixer's values where a manifest gives none.
   public static let DEFAULT_RATE = 13379
   public static let DEFAULT_CHANNELS = 5
   public static let DEFAULT_MASTER_VOLUME = 12
   public static let DEFAULT_DAC_BITS = 8
   public static let DEFAULT_OUTPUT = "stereo"

   /// The outputs.
   public static let OUTPUTS = [DEFAULT_OUTPUT, "mono"]

   /// The kinds of voices.
   public static let VOICE_KINDS = ["none", "sample", "square_sweep", "square", "wave", "noise", "split", "drums"]

   /// The kinds the tone channels play.
   public static let TONE_KINDS = ["square_sweep", "square", "wave", "noise"]

   /// The format of samples as plain levels.
   public static let PLAIN_FORMAT = "pcm8"

   /// The format of compressed samples.
   public static let COMPRESSED_FORMAT = "dpcm4"

   /// The formats of samples.
   public static let SAMPLE_FORMATS = [PLAIN_FORMAT, COMPRESSED_FORMAT]

   /// The manifest's lists of entries, with the kind their keys start with.
   public static let SECTIONS: [(section: String, kind: String)] = [
      ("samples", "sample"), ("waves", "wave"), ("keymaps", "keymap"), ("voice_banks", "bank"),
      ("instrument_sets", "instruments"), ("songs", "song"), ("clips", "clip")]
}

extension Json
{
   /// A whole number as the engine's audio tools take it (true counts as 1), or nil for anything else.
   var counted: Int? { flag.map { $0 ? 1 : 0 } ?? integer }
}

extension [UInt8]
{
   /// Bits of a byte.
   private static let BITS = 8

   /// A number of some bytes, the lowest first; bytes past the end count as 0.
   func number(at position: Int, bytes: Int) -> Int
   {
      var value = 0

      for index in 0..<bytes where position + index < count
      {
         value |= Int(self[position + index]) << (index * [UInt8].BITS)
      }

      return value
   }

   /// Writes a number into two bytes, the lowest first.
   mutating func put_u16(_ value: Int, at position: Int)
   {
      self[position] = UInt8(truncatingIfNeeded: value)
      self[position + 1] = UInt8(truncatingIfNeeded: value >> [UInt8].BITS)
   }
}
