/// What a command's argument is.
public enum ArgumentKind
{
   /// A byte.
   case byte

   /// A byte with a sign.
   case signed

   /// A place in the song, two bytes.
   case target

   /// A number of two bytes.
   case word

   /// A number of four bytes.
   case long

   /// Bytes it takes.
   public var size: Int
   {
      switch self
      {
         case .byte, .signed:
            return MemoryLayout<UInt8>.size

         case .target, .word:
            return MemoryLayout<UInt16>.size

         case .long:
            return MemoryLayout<UInt32>.size
      }
   }
}

/// The commands of a song's tracks, as bytes and names (the engine's audio format, section 3).
public enum SongCommands
{
   /// The first note command; the length's place in LENGTHS is added.
   public static let NOTE = 0x80

   /// The first wait command; the length's place is added.
   public static let WAIT = 0xB1

   /// Ends the track.
   public static let END = 0xE2

   /// Goes on at another place.
   public static let JUMP = 0xE3

   /// Plays another place and returns.
   public static let CALL = 0xE4

   /// Returns from a call.
   public static let RETURN = 0xE5

   /// Jumps a number of times.
   public static let REPEAT = 0xE6

   /// Works with the song's variables.
   public static let VAR = 0xE7

   /// The track's priority.
   public static let PRIORITY = 0xE8

   /// Beats per minute, halved.
   public static let TEMPO = 0xE9

   /// Moves every key.
   public static let TRANSPOSE = 0xEA

   /// Chooses the voice. From here on, commands can be repeated without their byte.
   public static let PROGRAM = 0xEB

   /// The track's volume.
   public static let VOLUME = 0xEC

   /// Left or right; 64 is the middle.
   public static let PAN = 0xED

   /// Bends the pitch.
   public static let BEND = 0xEE

   /// How far a bend goes.
   public static let BEND_RANGE = 0xEF

   /// Speed of the vibrato.
   public static let LFO_SPEED = 0xF0

   /// Time before the vibrato starts.
   public static let LFO_DELAY = 0xF1

   /// Strength of the vibrato.
   public static let MOD_DEPTH = 0xF2

   /// What the vibrato changes.
   public static let MOD_TYPE = 0xF3

   /// Fine tuning.
   public static let FINE_TUNE = 0xF4

   /// A further command follows.
   public static let EXT = 0xF5

   /// Ends a held note.
   public static let NOTE_OFF = 0xF6

   /// The first byte without a meaning.
   public static let RESERVED = 0xF7

   /// Bytes from here on start a command; those below are arguments.
   public static let COMMAND_FIRST = 0x80

   /// The highest argument byte.
   public static let ARGUMENT_MAX = 0x7F

   /// The most arguments of a note: key, velocity and further length.
   public static let NOTE_ARGUMENTS = 3

   /// Operation, address and value of a variable command.
   public static let VAR_ARGUMENTS = 3

   /// Operations on variables.
   public static let VAR_OPERATIONS = 18

   /// The first operation that jumps.
   public static let VAR_FIRST_JUMP = 6

   /// Bytes of variables.
   public static let VAR_BYTES = 16

   /// The highest key.
   public static let KEY_MAX = 127

   /// The most tracks of a song.
   public static let TRACKS_MAX = 16

   /// Further command: length of a held note.
   public static let EXT_HOLD = 3

   /// Further command: where in its sample a note starts.
   public static let EXT_START = 4

   /// Keys of an octave.
   public static let KEYS_PER_OCTAVE = 12

   /// The lengths a note or a wait can have, in ticks.
   public static let LENGTHS = [
      0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 28, 30, 32, 36, 40, 42,
      44, 48, 52, 54, 56, 60, 64, 66, 68, 72, 76, 78, 80, 84, 88, 90, 92, 96]

   /// A command's name and its arguments.
   public typealias Known = (name: String, arguments: [ArgumentKind])

   /// The commands with fixed arguments, by byte.
   public static let FIXED: [Int: Known] = [
      END: ("END", []), JUMP: ("JUMP", [.target]), CALL: ("CALL", [.target]), RETURN: ("RETURN", []),
      REPEAT: ("REPEAT", [.byte, .target]), PRIORITY: ("PRIORITY", [.byte]), TEMPO: ("TEMPO", [.byte]),
      TRANSPOSE: ("TRANSPOSE", [.signed]), PROGRAM: ("PROGRAM", [.byte]), VOLUME: ("VOLUME", [.byte]),
      PAN: ("PAN", [.byte]), BEND: ("BEND", [.byte]), BEND_RANGE: ("BEND_RANGE", [.byte]),
      LFO_SPEED: ("LFO_SPEED", [.byte]), LFO_DELAY: ("LFO_DELAY", [.byte]), MOD_DEPTH: ("MOD_DEPTH", [.byte]),
      MOD_TYPE: ("MOD_TYPE", [.byte]), FINE_TUNE: ("FINE_TUNE", [.byte])]

   /// The further commands, by number.
   public static let FURTHER: [(name: String, argument: ArgumentKind)] = [
      ("ECHO_VOLUME", .byte), ("ECHO_LENGTH", .byte), ("RELEASE", .byte), ("HOLD", .word), ("START_OFFSET", .long),
      ("ATTACK", .byte), ("DECAY", .byte), ("SUSTAIN", .byte), ("TONE_LENGTH", .byte), ("SWEEP", .byte)]

   private static let KEY_NAMES = ["c", "cs", "d", "ds", "e", "f", "fs", "g", "gs", "a", "as", "b"]
   private static let HEX_RADIX = 16

   /// A key's name: 60 is "c4".
   public static func key_name(_ key: Int) -> String
   {
      return KEY_NAMES[key % KEYS_PER_OCTAVE] + String(key / KEYS_PER_OCTAVE - 1)
   }

   /// A command's byte as text; every command has two digits.
   static func hex(_ command: Int) -> String { "0x" + String(command, radix: HEX_RADIX, uppercase: true) }

   /// A command's name, or its byte when it has none.
   public static func name(of command: Int) -> String
   {
      switch command
      {
         case VAR:
            return "VAR"

         case EXT:
            return "EXT"

         case NOTE_OFF:
            return "NOTE_OFF"

         default:
            return FIXED[command]?.name ?? hex(command)
      }
   }

   /// Whether a byte starts a note.
   public static func is_note(_ command: Int) -> Bool { command >= NOTE && command < WAIT }

   /// Whether a byte is a wait.
   public static func is_wait(_ command: Int) -> Bool { command >= WAIT && command < END }

   /// Whether a command can be repeated by giving only its arguments.
   public static func is_running(_ command: Int) -> Bool
   {
      return is_note(command) || (command >= PROGRAM && command < RESERVED)
   }
}
