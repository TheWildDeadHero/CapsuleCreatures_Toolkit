/// How a clip is played: a voice on its own, as games play cries and other short sounds.
public struct ClipOptions
{
   private static let PITCH_ROUND = 0x80
   private static let FINE_SHIFT = 1
   private static let KEY_SHIFT = 8
   private static let SEVEN_BITS = 0x7F
   private static let PAN_MIDDLE = 64
   private static let BYTE_BITS = 8
   private static let EXT_RELEASE = 2
   private static let VELOCITY_MAX = 127

   /// Where the commands of both tracks start, and where the second track does.
   private static let COMMON_PART = 7
   private static let SECOND_TRACK = 5

   /// The panning, from the left to the right.
   public static let PANS = -PAN_MIDDLE...PAN_MIDDLE - 1

   /// The volume, up to 127.
   public var volume = VELOCITY_MAX

   /// The panning, from -64 (left) to 63.
   public var pan = 0

   /// The pitch in 256ths of a key.
   public var pitch = AudioFormat.BASE_KEY << KEY_SHIFT

   /// Ticks until it is released.
   public var hold = 0

   /// The release of its envelope.
   public var release = 0

   /// How far a second track is out of tune, or 0 for one track.
   public var chorus = 0

   /// The priority.
   public var priority = 0

   /// Levels of the sample to leave out at the start.
   public var offset = 0

   public init()
   {
   }

   /// The song that plays it, with the commands that the engine writes for a clip.
   func song(_ voice: PlayedVoice) -> PlayedSong
   {
      let bits = ClipOptions.SEVEN_BITS
      let rounded = Int(Int16(truncatingIfNeeded: pitch + ClipOptions.PITCH_ROUND))
      let key = (rounded >> ClipOptions.KEY_SHIFT) & bits
      let tune = (rounded >> ClipOptions.FINE_SHIFT) & bits
      let start = (0..<ArgumentKind.long.size).map { offset >> ($0 * ClipOptions.BYTE_BITS) }
      let first = [SongCommands.FINE_TUNE, tune, SongCommands.JUMP, ClipOptions.COMMON_PART, 0,
                   SongCommands.FINE_TUNE, (tune + chorus) & bits]
      let sound = [SongCommands.PROGRAM, 0, SongCommands.VOLUME, volume & bits, SongCommands.EXT,
                   SongCommands.EXT_START]
      let note = [SongCommands.EXT, ClipOptions.EXT_RELEASE, release, SongCommands.PAN,
                  (pan + ClipOptions.PAN_MIDDLE) & bits, SongCommands.NOTE, key, ClipOptions.VELOCITY_MAX,
                  SongCommands.EXT, SongCommands.EXT_HOLD, hold, hold >> ClipOptions.BYTE_BITS,
                  SongCommands.NOTE_OFF, SongCommands.END]
      let data = (first + sound + start + note).map { UInt8(truncatingIfNeeded: $0) }
      let code = SongBytes(data, tracks: chorus != 0 ? [0, ClipOptions.SECOND_TRACK] : [0])
      return PlayedSong(code, priority: priority) { _ in voice }
   }
}
