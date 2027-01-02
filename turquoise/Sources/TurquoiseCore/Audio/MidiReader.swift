/// Reads a MIDI file: its tracks, and what belongs to the whole song.
struct MidiReader
{
   private static let FIRST_TRACK = 14
   private static let HEADER_LENGTH = 6
   private static let U16_BYTES = 2
   private static let U32_BYTES = 4
   private static let BYTE_BITS = 8
   private static let STATUS = 0x80
   private static let SYSTEM = 0xF0
   private static let META = 0xFF
   private static let CHANNEL_MASK = 0x0F
   private static let NIBBLE_BITS = 4
   private static let DIVISION_MAX = Int(Int16.max)

   /// Numbers of any length hold 7 bits in each byte.
   private static let LENGTH_BITS = 7

   /// Times above this are refused rather than counted wrongly.
   private static let TIME_LIMIT = 1 << 48

   // Events of a channel, by the upper half of their first byte.
   private static let NOTE_OFF = 0x8
   private static let NOTE_ON = 0x9
   private static let CONTROL = 0xB
   private static let PROGRAM = 0xC
   private static let PRESSURE = 0xD
   private static let BEND = 0xE

   // Events of the file, by their second byte.
   private static let TEXTS = 1...7
   private static let END_OF_TRACK = 0x2F
   private static let TEMPO = 0x51
   private static let TIME_SIGNATURE = 0x58
   private static let TEMPO_BYTES = 3
   private static let SIGNATURE_BYTES = 4
   private static let MARKER_MAX = 2
   private static let EXPONENT_LIMIT = 16
   private static let MEASURES = 1..<0x10000

   /// Texts with a meaning for the song.
   private static let MARKERS: [String: MidiKind] = [
      "[": .loop_begin, "][": .loop_end_begin, "]": .loop_end, ":": .label]

   /// What kind of event follows.
   private enum Category
   {
      /// Of a channel: its first byte, and the bytes behind that.
      case channel(first: Int, size: Int)

      case system
      case meta
   }

   /// Ticks of the file in a beat.
   let division: Int

   /// Loops, labels, tempo and time signatures of the whole song.
   private(set) var sequence: [MidiEvent] = []

   private let data: [UInt8]

   /// Where each track's events start.
   private var starts: [Int] = []

   private var position = 0

   /// The first byte of the last event of a channel, which the next one may leave out; or 0.
   private var status = 0

   /// Reads the file's header, its tracks' places, and what its first track says about the song.
   init(_ file: [UInt8], factor: Int) throws
   {
      data = file

      if !MidiReader.has_id(file, 0, "MThd")
      {
         throw AudioFormatError("not a MIDI file")
      }

      var header = Array(file.dropFirst(MidiReader.U32_BYTES))

      func take(_ bytes: Int) throws -> Int
      {
         guard header.count >= bytes else
         {
            throw AudioFormatError("unexpected end of file")
         }

         defer { header.removeFirst(bytes) }
         return header.prefix(bytes).reduce(0) { $0 << MidiReader.BYTE_BITS | Int($1) }
      }

      if try take(MidiReader.U32_BYTES) != MidiReader.HEADER_LENGTH
      {
         throw AudioFormatError("the MIDI header's length isn't 6")
      }

      let format = try take(MidiReader.U16_BYTES)
      let count = try take(MidiReader.U16_BYTES)
      division = try take(MidiReader.U16_BYTES)

      if format > 1
      {
         throw AudioFormatError("unsupported MIDI format (\(format))")
      }

      if division == 0 || division > MidiReader.DIVISION_MAX
      {
         throw AudioFormatError("unsupported MIDI time division (\(division))")
      }

      var at = MidiReader.FIRST_TRACK

      for _ in 0..<count
      {
         if !MidiReader.has_id(file, at, "MTrk")
         {
            throw AudioFormatError("a track header doesn't start with MTrk")
         }

         position = at + MidiReader.U32_BYTES
         let size = try big(MidiReader.U32_BYTES)
         starts.append(position)
         at = position + size
      }

      guard let first = starts.first else
      {
         throw AudioFormatError("no tracks")
      }

      position = first
      sequence = try read_sequence(factor)
   }

   /// Tracks in the file.
   var count: Int { starts.count }

   /// The events of one channel in one track, or nil when no note sounds there.
   mutating func read_track(_ track: Int, channel: Int) throws -> [MidiEvent]?
   {
      position = starts[track]
      status = 0
      var time = 0
      var has_notes = false
      var events: [MidiEvent] = []

      while true
      {
         time = try MidiReader.checked(time + length())

         switch try next()
         {
            case .system:
               try skip_counted()

            case .meta:
               let type = try u8()
               try skip_counted()

               if type == MidiReader.END_OF_TRACK
               {
                  events.append(MidiEvent(time: time, kind: .end))
                  return has_notes ? events : nil
               }

            case .channel(let first, let size):
               guard first & MidiReader.CHANNEL_MASK == channel,
                     let event = try read_event(time, first >> MidiReader.NIBBLE_BITS, channel) else
               {
                  position += size
                  continue
               }

               has_notes = has_notes || (event.kind == .note && event.second > 0)
               events.append(event)
         }
      }
   }

   private static func checked(_ time: Int) throws -> Int
   {
      if time > TIME_LIMIT
      {
         throw AudioFormatError("a time is too large")
      }

      return time
   }

   private static func has_id(_ data: [UInt8], _ at: Int, _ id: String) -> Bool
   {
      return data[min(at, data.count)...].starts(with: id.utf8)
   }

   private mutating func u8() throws -> Int
   {
      guard position < data.count else
      {
         throw AudioFormatError("unexpected end of file")
      }

      defer { position += 1 }
      return Int(data[position])
   }

   /// A number of some bytes, the highest first.
   private mutating func big(_ bytes: Int) throws -> Int
   {
      var value = 0

      for _ in 0..<bytes
      {
         value = value << MidiReader.BYTE_BITS | (try u8())
      }

      return value
   }

   /// A number of any length.
   private mutating func length() throws -> Int
   {
      var value = 0

      while true
      {
         let next = try u8()
         value = try MidiReader.checked(value << MidiReader.LENGTH_BITS | next & (MidiReader.STATUS - 1))

         if next & MidiReader.STATUS == 0
         {
            return value
         }
      }
   }

   /// Goes past bytes whose number comes first.
   private mutating func skip_counted() throws
   {
      let bytes = try length()
      position += bytes
   }

   /// What kind of event follows. Its first byte may be left out when it is the last one's.
   private mutating func next() throws -> Category
   {
      var first = try u8()

      if first < MidiReader.STATUS
      {
         position -= 1
         first = status
      }

      if first >= MidiReader.SYSTEM
      {
         status = 0
         return first == MidiReader.META ? .meta : .system
      }

      if first < MidiReader.STATUS
      {
         throw AudioFormatError("invalid event (a data byte without running status)")
      }

      status = first
      let type = first >> MidiReader.NIBBLE_BITS
      return .channel(first: first, size: type == MidiReader.PROGRAM || type == MidiReader.PRESSURE ? 1 : 2)
   }

   private mutating func read_event(_ time: Int, _ type: Int, _ channel: Int) throws -> MidiEvent?
   {
      switch type
      {
         case MidiReader.NOTE_ON:
            let key = try u8()
            let velocity = try u8()

            // A note without velocity only marks the time: it ends a part that may repeat.
            return velocity == 0 ? MidiEvent(time: time)
               : MidiEvent(time: time, kind: .note, note: key, first: velocity,
                           second: try note_length(channel, key))

         case MidiReader.CONTROL:
            return MidiEvent(time: time, kind: .controller, first: try u8(), second: try u8())

         case MidiReader.PROGRAM:
            return MidiEvent(time: time, kind: .program, first: try u8())

         case MidiReader.BEND:
            return MidiEvent(time: time, kind: .bend, first: try u8(), second: try u8())

         default:
            return nil
      }
   }

   /// The time until the note that was just read ends. Reading goes on after the note.
   private mutating func note_length(_ channel: Int, _ key: Int) throws -> Int
   {
      let old = (position, status)
      defer { (position, status) = old }
      var passed = 0

      while true
      {
         passed = try MidiReader.checked(passed + length())

         switch try next()
         {
            case .system:
               try skip_counted()

            case .meta:
               let type = try u8()
               try skip_counted()

               if type == MidiReader.END_OF_TRACK
               {
                  throw AudioFormatError("a note doesn't end")
               }

            case .channel(let first, let size):
               let type = first >> MidiReader.NIBBLE_BITS
               let is_note = type == MidiReader.NOTE_OFF || type == MidiReader.NOTE_ON

               guard first & MidiReader.CHANNEL_MASK == channel, is_note else
               {
                  position += size
                  continue
               }

               let other_key = try u8()
               let velocity = try u8()

               if other_key == key && (type == MidiReader.NOTE_OFF || velocity == 0)
               {
                  return passed
               }
         }
      }
   }

   private mutating func read_sequence(_ factor: Int) throws -> [MidiEvent]
   {
      var events: [MidiEvent] = []
      var time = 0
      var labels = 0

      while true
      {
         time = try MidiReader.checked(time + length())

         switch try next()
         {
            case .channel(_, let size):
               position += size
               continue

            case .system:
               try skip_counted()
               continue

            case .meta:
               break
         }

         switch try u8()
         {
            case MidiReader.TEXTS:
               if let marker = try read_marker()
               {
                  events.append(MidiEvent(time: time, kind: marker, first: labels & AudioFormat.BYTE_MAX))
                  labels += 1
               }

            case MidiReader.END_OF_TRACK:
               try skip_counted()
               events.append(MidiEvent(time: time, kind: .end))
               return events

            case MidiReader.TEMPO:
               if try length() != MidiReader.TEMPO_BYTES
               {
                  throw AudioFormatError("invalid tempo size")
               }

               events.append(MidiEvent(time: time, kind: .tempo, second: try big(MidiReader.TEMPO_BYTES)))

            case MidiReader.TIME_SIGNATURE:
               events.append(MidiEvent(time: time, kind: .measure, second: try read_signature(factor)))

            default:
               try skip_counted()
         }
      }
   }

   private mutating func read_marker() throws -> MidiKind?
   {
      let size = try length()

      if size == 0
      {
         throw AudioFormatError("failed to read event text")
      }

      defer { position += size }
      let text = data[min(position, data.count)...].prefix(size)
      return size > MidiReader.MARKER_MAX ? nil : MidiReader.MARKERS[String(decoding: text, as: UTF8.self)]
   }

   /// A measure's length in ticks.
   private mutating func read_signature(_ factor: Int) throws -> Int
   {
      if try length() != MidiReader.SIGNATURE_BYTES
      {
         throw AudioFormatError("invalid time signature size")
      }

      let numerator = try u8()
      let exponent = try u8()

      if exponent >= MidiReader.EXPONENT_LIMIT
      {
         throw AudioFormatError("invalid time signature denominator")
      }

      // Two bytes about the metronome follow.
      position += MidiReader.U16_BYTES
      let measure = MidiSong.WHOLE_NOTE * numerator * factor / (1 << exponent)

      guard MidiReader.MEASURES.contains(measure) else
      {
         throw AudioFormatError("invalid time signature")
      }

      return measure
   }
}
