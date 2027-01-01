import Foundation

/// How long a sound is played, and how it is mixed.
public struct RenderOptions: Equatable
{
   /// Frames a second, to turn seconds into frames.
   public static let FRAMES_PER_SECOND = 60

   /// The most seconds, and the frames after the end, unless told otherwise.
   public static let SECONDS = 30, TAIL = 30

   /// The most seconds; songs that loop go on this long.
   public var seconds: Int

   /// Frames after the end, to hear the last notes fade.
   public var tail = TAIL

   /// Whether both sides are the same.
   public var is_mono = false

   /// Whether it is mixed finer than the console does: four times the samples, in 16 bits.
   public var is_fine = false

   public init(seconds: Int = RenderOptions.SECONDS)
   {
      self.seconds = seconds
   }

   /// The most frames.
   public var frames: Int { max(seconds, 1) * RenderOptions.FRAMES_PER_SECOND }
}

/// When a sound ended.
public struct SoundEnd
{
   /// The frame in which its last track ran its end, or nil.
   public var frame: Int?

   /// The first frame in which its player showed the end, or nil.
   public var status_frame: Int?
}

/// A sound as the console plays it, with what players, tracks and channels did in each frame.
public struct SoundRender
{
   /// The sides: left and right.
   public static let SIDES = SampleMixer.SIDES

   private static let WAV_HEADER_BYTES = 44
   private static let WAV_CHUNK_BYTES = 8
   private static let WAV_FORMAT_BYTES = 16
   private static let WAV_PCM = 1
   private static let SAMPLE_BYTES = MemoryLayout<Int16>.size
   private static let BYTE_BITS = 8

   /// What was played.
   public let what: String

   /// Samples a second.
   public let rate: Int

   /// Samples of a frame and side.
   public let samples_per_frame: Int

   /// The samples, left and right in turn.
   public let samples: [Int16]

   /// What happened in each frame. The first one is empty: the sound starts in the second.
   public let frames: [SoundFrame]

   /// The player of each track, and the track's number there; a channel's track counts from 1.
   public let owners: [(player: Int, track: Int)]

   /// When the sound ended.
   public let end: SoundEnd

   /// Its length.
   public var seconds: Double { Double(samples.count / SoundRender.SIDES) / Double(rate) }

   /// A line about it.
   public var summary: String
   {
      let ending = end.frame.map { "ends on frame \($0) (status \(end.status_frame ?? 0))" } ?? "did not end"
      return "\(what): \(frames.count) frames, \(ending), \(rate) Hz"
   }

   /// Tracks that have not run their end, of one player or of all.
   /// - Parameters:
   ///   - frame: The place of the frame in `frames`.
   ///   - player: The player's number, or nil for all.
   public func tracks_running(_ frame: Int, player: Int? = nil) -> Int
   {
      return frames[frame].tracks.indices.filter {
         frames[frame].tracks[$0].is_running && (player == nil || owners[$0].player == player)
      }.count
   }

   /// The lowest and highest sample of each of so many equal parts, to draw it.
   public func peaks(_ parts: Int) -> [(low: Int, high: Int)]
   {
      let count = samples.count / SoundRender.SIDES

      if count == 0
      {
         return []
      }

      return (0..<parts).map { part in
         let from = part * count / parts
         let to = max((part + 1) * count / parts, from + 1)
         let found = samples[from * SoundRender.SIDES..<to * SoundRender.SIDES]
         return (Int(found.min() ?? 0), Int(found.max() ?? 0))
      }
   }

   /// It as a WAV file.
   public func to_wav() -> [UInt8] { SoundRender.to_wav(rate, samples) }

   /// Stereo samples as a WAV file.
   public static func to_wav(_ rate: Int, _ samples: [Int16]) -> [UInt8]
   {
      func u16(_ value: Int) -> [UInt8] { bytes(of: UInt16(truncatingIfNeeded: value)) }

      func u32(_ value: Int) -> [UInt8] { bytes(of: UInt32(truncatingIfNeeded: value)) }

      let size = samples.count * SAMPLE_BYTES
      var file: [UInt8] = []
      file.reserveCapacity(WAV_HEADER_BYTES + size)
      file += Array("RIFF".utf8) + u32(WAV_HEADER_BYTES - WAV_CHUNK_BYTES + size) + Array("WAVEfmt ".utf8)
      file += u32(WAV_FORMAT_BYTES) + u16(WAV_PCM) + u16(SIDES) + u32(rate) + u32(rate * SIDES * SAMPLE_BYTES)
      file += u16(SIDES * SAMPLE_BYTES) + u16(SAMPLE_BYTES * BYTE_BITS) + Array("data".utf8) + u32(size)

      for sample in samples
      {
         file.append(UInt8(truncatingIfNeeded: sample))
         file.append(UInt8(truncatingIfNeeded: sample >> BYTE_BITS))
      }

      return file
   }

   /// A number's bytes, the lowest first.
   private static func bytes<Number: FixedWidthInteger>(of value: Number) -> [UInt8]
   {
      return withUnsafeBytes(of: value.littleEndian) { Array($0) }
   }
}
