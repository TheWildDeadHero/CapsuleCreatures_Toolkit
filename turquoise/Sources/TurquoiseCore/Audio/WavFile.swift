import Foundation

/// What a conversion of a WAV file changes; a nil leaves what the file says.
public struct WavChoices
{
   /// Whether the sample is compressed.
   public var is_compressed = false

   /// How many samples the compression looks ahead.
   public var lookahead = DpcmCode.LOOKAHEADS.lowerBound

   /// Whether compression fills up its last block.
   public var is_padded = true

   /// Where the loop starts; it also turns the loop on.
   public var loop_start: Int?

   /// Where the loop, and so the sample, ends.
   public var loop_end: Int?

   /// Tuning, in hundredths of a semitone.
   public var tune: Double?

   /// The key at which the recording sounds as it is.
   public var key: Int?

   /// Samples per second.
   public var rate: Int?

   public init(is_compressed: Bool = false)
   {
      self.is_compressed = is_compressed
   }
}

/// A sample as the engine plays it.
public struct ConvertedSample
{
   /// "pcm8" or "dpcm4".
   public let format: String

   /// Its rate at the base key, times 1024.
   public let pitch: Int

   /// Whether it loops.
   public let loop: Bool

   /// Where the loop starts.
   public let loop_start: Int

   /// Samples played.
   public let length: Int

   /// Its bytes.
   public let data: [UInt8]

   /// Samples the bytes hold.
   public let samples: Int
}

/// A recording read from a WAV file (the engine's tools/audio/wav_sample.py): one channel, whole numbers of 8 to 32
/// bits or floating point, with the loop and pitch its extra chunks give.
public struct WavFile
{
   private static let ID_BYTES = 4
   private static let CHUNK_HEAD = 8
   private static let U16_BYTES = 2
   private static let U32_BYTES = 4
   private static let BYTE_BITS = 8
   private static let U8_ZERO = 128.0

   /// Uncompressed data is a multiple of this many bytes.
   private static let PCM_ALIGN = 4

   // Where the format chunk holds what is read here.
   private static let FORMAT_TAG = 0
   private static let FORMAT_CHANNELS = 2
   private static let FORMAT_RATE = 4
   private static let FORMAT_ALIGN = 12
   private static let FORMAT_BITS = 14

   // Where the sampler chunk holds what is read here.
   private static let SAMPLER_KEY = 12
   private static let SAMPLER_FRACTION = 16
   private static let SAMPLER_LOOPS = 28
   private static let SAMPLER_LOOP_TYPE = 40
   private static let SAMPLER_LOOP_START = 44
   private static let SAMPLER_LOOP_END = 48

   /// The unit of the sampler chunk's fraction of a semitone.
   private static let FRACTION_SCALE = 4294967296.0 * 100.0

   private static let U32_SPAN = 4294967296.0
   private static let OCTAVE = 2.0
   private static let SEMITONES = 12.0
   private static let CENTS_PER_OCTAVE = 1200.0
   private static let PITCH_SCALE = 1024.0

   /// How the samples are stored.
   private enum SampleKind
   {
      case unsigned_8
      case signed
      case single
      case double
   }

   private var values: [Double] = []
   private var rate = 0
   private var loop_start = 0
   private var loop_end = Int(UInt32.max)
   private var is_looping = false
   private var key = AudioFormat.BASE_KEY
   private var tune = 0.0

   /// The exact pitch and length the file names, or 0.
   private var exact_pitch = 0
   private var exact_length = 0

   /// Samples in the file.
   public var count: Int { values.count }

   /// Reads a file.
   public init(_ data: [UInt8]) throws
   {
      let head = WavFile.CHUNK_HEAD

      if !WavFile.has_id(data, 0, "RIFF") || data.count < head + WavFile.ID_BYTES
      {
         throw AudioFormatError("not a RIFF file")
      }

      if try WavFile.u32(data, WavFile.ID_BYTES) + head != data.count
      {
         throw AudioFormatError("the RIFF length does not match the file")
      }

      if !WavFile.has_id(data, head, "WAVE")
      {
         throw AudioFormatError("not a WAVE file")
      }

      var format: (kind: SampleKind, width: Int)?
      var samples: [UInt8]?
      var sampler: [UInt8]?
      var at = head + WavFile.ID_BYTES

      while at + head <= data.count
      {
         let size = try WavFile.u32(data, at + WavFile.ID_BYTES)

         if at + head + size > data.count
         {
            throw AudioFormatError("a chunk runs past the end of the file (offset \(at))")
         }

         let body = Array(data[at + head..<at + head + size])

         switch String(decoding: data[at..<at + WavFile.ID_BYTES], as: UTF8.self)
         {
            case "fmt ":
               format = try read_format(body)

            case "data":
               samples = body

            case "smpl":
               sampler = body

            case "agbp" where size >= WavFile.U32_BYTES:
               exact_pitch = try WavFile.u32(body, 0)

            case "agbl" where size >= WavFile.U32_BYTES:
               exact_length = try WavFile.u32(body, 0)

            default:
               break
         }

         // A chunk of odd length is followed by a byte that fills it up.
         at += head + size + size % WavFile.U16_BYTES
      }

      guard let format else
      {
         throw AudioFormatError("no fmt chunk")
      }

      guard let samples else
      {
         throw AudioFormatError("no data chunk")
      }

      values = WavFile.values(samples, format.kind, width: format.width)
      try sampler.map { try read_sampler($0) }
      loop_end = min(loop_end, values.count)
   }

   /// Turns the recording into a sample of the engine.
   public func convert(_ choices: WavChoices) throws -> ConvertedSample
   {
      let start = choices.loop_start.map { min($0, loop_end) } ?? loop_start
      let end = choices.loop_end.map { min($0, loop_end) } ?? loop_end
      let cents = choices.tune ?? tune
      let base_key = choices.key.map { min(max($0, 0), AudioFormat.KEY_MAX) } ?? key
      let hertz = Double(choices.rate ?? rate)
      let keys_up = Double(AudioFormat.BASE_KEY - base_key)
      let frequency = keys_up == 0 && cents == 0 ? hertz
         : hertz * pow(WavFile.OCTAVE, keys_up / WavFile.SEMITONES + cents / WavFile.CENTS_PER_OCTAVE)

      if !frequency.isFinite
      {
         throw AudioFormatError("the tuning is out of range")
      }

      // The fraction is dropped and the value kept to 32 bits.
      let wrapped = (frequency * WavFile.PITCH_SCALE).rounded(.towardZero)
                       .truncatingRemainder(dividingBy: WavFile.U32_SPAN)
      let pitch = exact_pitch != 0 ? exact_pitch : Int(wrapped < 0 ? wrapped + WavFile.U32_SPAN : wrapped)
      let levels = try (0..<max(0, end)).map { try $0 < values.count ? DpcmCode.quantize(values[$0]) : 0 }
      let data = choices.is_compressed
         ? DpcmCode.encode(levels, lookahead: choices.lookahead, is_padded: choices.is_padded)
         : WavFile.bytes(levels)
      return ConvertedSample(
         format: choices.is_compressed ? AudioFormat.COMPRESSED_FORMAT : AudioFormat.PLAIN_FORMAT, pitch: pitch,
         loop: choices.loop_start != nil || is_looping, loop_start: start,
         length: exact_length != 0 ? exact_length : end, data: data, samples: end)
   }

   private static func bytes(_ levels: [Int]) -> [UInt8]
   {
      let missing = (PCM_ALIGN - levels.count % PCM_ALIGN) % PCM_ALIGN
      return levels.map { UInt8(truncatingIfNeeded: $0) } + Array(repeating: 0, count: missing)
   }

   private static func values(_ samples: [UInt8], _ kind: SampleKind, width: Int) -> [Double]
   {
      let bits = width * BYTE_BITS
      let scale = Double(1 << (bits - 1))

      return (0..<samples.count / width).map { index in
         let at = index * width

         switch kind
         {
            case .unsigned_8:
               return (Double(samples[at]) - U8_ZERO) / U8_ZERO

            case .single:
               return Double(Float(bitPattern: UInt32(samples.number(at: at, bytes: width))))

            case .double:
               return Double(bitPattern: UInt64(bitPattern: Int64(samples.number(at: at, bytes: width))))

            case .signed:
               // Moving the sign to the top bit and back spreads it.
               let unused = Int.bitWidth - bits
               return Double((samples.number(at: at, bytes: width) << unused) >> unused) / scale
         }
      }
   }

   private static func has_id(_ data: [UInt8], _ at: Int, _ id: String) -> Bool
   {
      return data[min(at, data.count)...].starts(with: id.utf8)
   }

   private static func u16(_ data: [UInt8], _ at: Int) throws -> Int { try number(data, at, U16_BYTES) }

   private static func u32(_ data: [UInt8], _ at: Int) throws -> Int { try number(data, at, U32_BYTES) }

   private static func number(_ data: [UInt8], _ at: Int, _ bytes: Int) throws -> Int
   {
      guard at + bytes <= data.count else
      {
         throw AudioFormatError("a chunk is too short")
      }

      return data.number(at: at, bytes: bytes)
   }

   private mutating func read_format(_ body: [UInt8]) throws -> (kind: SampleKind, width: Int)
   {
      if try WavFile.u16(body, WavFile.FORMAT_CHANNELS) != 1
      {
         throw AudioFormatError("not mono")
      }

      let tag = try WavFile.u16(body, WavFile.FORMAT_TAG)
      let align = try WavFile.u16(body, WavFile.FORMAT_ALIGN)
      let bits = try WavFile.u16(body, WavFile.FORMAT_BITS)
      let kind: SampleKind

      // The tag is 1 for whole numbers and 3 for floating point.
      switch (tag, align, bits)
      {
         case (1, 1, 8):
            kind = .unsigned_8

         case (1, 2, 16), (1, 3, 24), (1, 4, 32):
            kind = .signed

         case (3, 4, 32):
            kind = .single

         case (3, 8, 64):
            kind = .double

         default:
            throw AudioFormatError("unsupported sample format (tag, align, bits) (\(tag), \(align), \(bits))")
      }

      rate = try WavFile.u32(body, WavFile.FORMAT_RATE)
      return (kind, align)
   }

   private mutating func read_sampler(_ body: [UInt8]) throws
   {
      key = min(try WavFile.u32(body, WavFile.SAMPLER_KEY), AudioFormat.KEY_MAX)
      tune = Double(try WavFile.u32(body, WavFile.SAMPLER_FRACTION)) / WavFile.FRACTION_SCALE
      let loops = try WavFile.u32(body, WavFile.SAMPLER_LOOPS)

      if loops > 1
      {
         throw AudioFormatError("more than one loop in the smpl chunk")
      }

      if loops == 1
      {
         if try WavFile.u32(body, WavFile.SAMPLER_LOOP_TYPE) != 0
         {
            throw AudioFormatError("an unsupported loop type")
         }

         loop_start = try WavFile.u32(body, WavFile.SAMPLER_LOOP_START)

         // The chunk names the last sample played.
         loop_end = Int(UInt32(try WavFile.u32(body, WavFile.SAMPLER_LOOP_END)) &+ 1)
         is_looping = true
      }
   }
}
