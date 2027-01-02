/// A track's bytes, with its labels and the places that name them.
struct MidiTrackCode
{
   private static let SIZE_MAX = Int(UInt16.max) + 1

   /// A label, by its kind and number.
   struct Label: Hashable
   {
      let kind: String
      let number: Int

      /// It as messages show it.
      var words: String { "('\(kind)', \(number))" }
   }

   private var bytes: [UInt8] = []
   private var labels: [Label: Int] = [:]
   private var targets: [(at: Int, label: Label)] = []

   /// Puts the tracks behind each other and fills in where each label is.
   static func join(_ tracks: [MidiTrackCode]) throws -> SongBytes
   {
      var song = SongBytes([], tracks: [])

      for track in tracks
      {
         let start = song.data.count
         song.tracks.append(start)
         song.data += track.bytes

         for target in track.targets
         {
            guard let place = track.labels[target.label] else
            {
               throw AudioFormatError("track \(song.tracks.count): undefined label \(target.label.words)")
            }

            song.data.put_u16(start + place, at: start + target.at)
         }
      }

      if song.data.count > SIZE_MAX
      {
         throw AudioFormatError("\(song.data.count) bytes of song data (at most \(SIZE_MAX))")
      }

      return song
   }

   /// Adds a byte.
   mutating func add(_ value: Int) throws
   {
      guard let byte = UInt8(exactly: value) else
      {
         throw AudioFormatError("byte value \(value) out of range")
      }

      bytes.append(byte)
   }

   /// Adds the place of a label.
   mutating func add_target(_ kind: String, _ number: Int)
   {
      targets.append((bytes.count, Label(kind: kind, number: number)))
      bytes += [0, 0]
   }

   /// Puts a label here.
   mutating func add_label(_ kind: String, _ number: Int) throws
   {
      let label = Label(kind: kind, number: number)

      if labels.updateValue(bytes.count, forKey: label) != nil
      {
         throw AudioFormatError("label \(label.words) defined twice")
      }
   }
}

/// Writes a track's commands. With compression, a command's byte is left out when it is the last one's, and a note's
/// key and velocity when they stay. What the song's extended controllers chose carries over from track to track.
struct MidiTrackWriter
{
   /// The length of a note that is held until an event ends it.
   static let HELD = -1

   // Kinds of labels.
   private static let BLOCK = "block"
   private static let VARIABLE = "var"
   private static let PATTERN = "pattern"

   // Controllers with a meaning of their own.
   private static let CONTROL_VOLUME = 7
   private static let CONTROL_VARIABLE_WRITE = 12
   private static let CONTROL_VARIABLE_OPERATION = 13
   private static let CONTROL_VARIABLE_ADDRESS = 14
   private static let CONTROL_VARIABLE_LABEL = 15
   private static let CONTROL_VARIABLE_WRITE_2 = 16
   private static let CONTROL_LABEL = 17
   private static let CONTROL_FURTHER_VALUE = 29
   private static let CONTROL_FURTHER_CHOICE = 30
   private static let CONTROL_FURTHER_VALUE_2 = 31
   private static let CONTROL_PRIORITY = 33
   private static let CONTROL_PRIORITY_2 = 39

   /// Controllers that are a command of the song: modulation, volume, pan, bend range, vibrato speed, what it changes,
   /// fine tuning, and the time before the vibrato.
   private static let COMMANDS = [
      1: SongCommands.MOD_DEPTH, CONTROL_VOLUME: SongCommands.VOLUME, 10: SongCommands.PAN,
      20: SongCommands.BEND_RANGE, 21: SongCommands.LFO_SPEED, 22: SongCommands.MOD_TYPE,
      24: SongCommands.FINE_TUNE, 26: SongCommands.LFO_DELAY]

   /// The choice that sets the echo's volume; the next one sets its length.
   private static let CHOICE_ECHO_VOLUME = 8

   private static let MICROSECONDS_PER_MINUTE: Float = 60_000_000
   private static let HALF = 0.5

   /// The tempo command holds half the beats per minute.
   private static let TEMPO_DIVISOR = 2

   /// Added to a held or timed note's length, so its name differs from every command's byte.
   private static let NOTE_NAME = 0x1000

   private static let NUMBER_MASK = MidiSong.PATTERN_FLAG - 1

   private let options: MidiOptions
   private var output = MidiTrackCode()

   /// The last command written, or nil: its byte, or a note's name with its length.
   private var last_command: Int?

   /// Whether the next note may follow the last command.
   private var is_kept = false

   private var last_key: Int?
   private var last_velocity: Int?
   private var is_key_changed = false
   private var is_in_pattern = false
   private var further_choice = 0
   private var variable_operation = 0
   private var variable_address = 0
   private var variable_label = 0
   private var block = 0

   init(_ options: MidiOptions)
   {
      self.options = options
   }

   /// Writes one track.
   /// - Parameters:
   ///   - events: Its events, each with the wait after it.
   ///   - first_wait: The wait before the first one.
   mutating func write(_ events: [MidiEvent], first_wait: Int) throws -> MidiTrackCode
   {
      output = MidiTrackCode()
      forget()
      let first = events.first {
         $0.kind == .note || ($0.kind == .controller && $0.first == MidiTrackWriter.CONTROL_VOLUME)
      }

      if first?.kind != .controller
      {
         try add_plain(SongCommands.VOLUME, options.volume)
      }

      try add_wait(first_wait)
      try add_plain(SongCommands.TRANSPOSE, 0)
      var loop = 0
      var index = 0

      while events[index].kind != .end
      {
         let event = events[index]

         if event.is_boundary
         {
            if is_in_pattern
            {
               try add_plain(SongCommands.RETURN)
            }

            is_in_pattern = false
         }

         if event.kind == .pattern
         {
            try add_plain(SongCommands.CALL)
            output.add_target(MidiTrackWriter.PATTERN, event.second)
            forget()

            // The rest of the measure is played by the call.
            while !events[index + 1].is_boundary
            {
               index += 1
            }
         }
         else
         {
            try add_event(event, &loop)
         }

         index += 1
      }

      try add_plain(SongCommands.END)
      return output
   }

   private mutating func add_event(_ event: MidiEvent, _ loop: inout Int) throws
   {
      switch event.kind
      {
         case .note:
            try add_note(event)

         case .end_of_tie:
            try add_note_end(event)

         case .label:
            try add_block(event)

         case .loop_begin:
            try add_block(event)
            loop = block

         case .loop_end, .loop_end_begin:
            try add_plain(SongCommands.JUMP)
            output.add_target(MidiTrackWriter.BLOCK, loop)
            try add_block(event)
            loop = event.kind == .loop_end_begin ? block : loop

         case .measure_mark:
            if event.second & MidiSong.PATTERN_FLAG != 0
            {
               try output.add_label(MidiTrackWriter.PATTERN, event.second & MidiTrackWriter.NUMBER_MASK)
               forget()
               is_in_pattern = true
            }

            try add_wait(event.time)

         case .tempo:
            let tempo = try MidiTrackWriter.beats_per_minute(event.second) * options.factor
            try add_plain(SongCommands.TEMPO, tempo / MidiTrackWriter.TEMPO_DIVISOR)
            try add_wait(event.time)

         case .program:
            try add_running(event.time, SongCommands.PROGRAM, [event.first])

         case .bend:
            try add_running(event.time, SongCommands.BEND, [event.second])

         case .controller:
            try add_controller(event)

         default:
            try add_wait(event.time)
      }
   }

   /// A tempo as the reference converter counts it: divided in single precision, halves rounded up.
   private static func beats_per_minute(_ microseconds: Int) throws -> Int
   {
      guard microseconds > 0 else
      {
         throw AudioFormatError("invalid tempo")
      }

      return Int((Double(MICROSECONDS_PER_MINUTE / Float(microseconds)) + HALF).rounded(.down))
   }

   private mutating func forget()
   {
      last_velocity = nil
      last_key = nil
      last_command = nil
      is_key_changed = false
      is_kept = false
      is_in_pattern = false
   }

   private static func length_index(_ ticks: Int) -> Int { SongCommands.LENGTHS.firstIndex(of: ticks) ?? -1 }

   private mutating func add_wait(_ ticks: Int) throws
   {
      if ticks > 0
      {
         try add_plain(SongCommands.WAIT + MidiTrackWriter.length_index(ticks))
      }
   }

   private mutating func add_plain(_ values: Int...) throws
   {
      try values.forEach { try output.add($0) }
      is_kept = true
      is_key_changed = true
   }

   /// Adds a command whose byte may be left out.
   /// - Parameters:
   ///   - wait: The wait after it.
   ///   - command: Its byte.
   ///   - arguments: Its arguments; without any, the byte is always written.
   ///   - name: What decides whether it is the last one again; nil for the byte.
   private mutating func add_running(_ wait: Int, _ command: Int, _ arguments: [Int], name: Int? = nil) throws
   {
      let name = name ?? command

      if arguments.isEmpty || !options.is_compressed || last_command != name
      {
         try output.add(command)
         last_command = name
      }

      try arguments.forEach { try output.add($0) }
      try add_wait(wait)
   }

   private mutating func add_note(_ event: MidiEvent) throws
   {
      let velocity = MidiSong.round_velocity(event.first)
      let is_held = event.second == MidiTrackWriter.HELD
      let length = is_held ? event.second : MidiSong.round_down(event.second)
      let extra = options.is_exact && !is_held ? event.second - length : 0
      let command = SongCommands.NOTE + (is_held ? 0 : MidiTrackWriter.length_index(length))
      let has_new_key = !options.is_compressed || event.note != last_key
      let has_new_velocity = !options.is_compressed || velocity != last_velocity
      var arguments: [Int] = []

      if !is_kept
      {
         last_command = nil
      }

      is_kept = false

      if has_new_key || has_new_velocity || extra > 0
      {
         last_key = event.note
         arguments.append(event.note)

         if has_new_velocity || extra > 0
         {
            last_velocity = velocity
            arguments.append(velocity)
         }

         if extra > 0
         {
            arguments.append(extra)
         }
      }

      try add_running(event.time, command, arguments, name: MidiTrackWriter.NOTE_NAME + length)
      is_key_changed = has_new_key
   }

   private mutating func add_note_end(_ event: MidiEvent) throws
   {
      let has_new_key = event.note != last_key

      if !has_new_key || !is_key_changed
      {
         last_command = nil
      }

      let is_short = !has_new_key && options.is_compressed
      last_key = event.note
      try add_running(event.time, SongCommands.NOTE_OFF, is_short ? [] : [event.note])
      is_key_changed = has_new_key
   }

   private mutating func add_block(_ event: MidiEvent) throws
   {
      block = event.first + 1
      try output.add_label(MidiTrackWriter.BLOCK, block)
      try add_wait(event.time)
      forget()
   }

   private mutating func add_controller(_ event: MidiEvent) throws
   {
      if let command = MidiTrackWriter.COMMANDS[event.first]
      {
         let value = command == SongCommands.VOLUME ? event.second * options.volume / MidiOptions.VOLUME_MAX
            : event.second
         try add_running(event.time, command, [value])
         return
      }

      switch event.first
      {
         case MidiTrackWriter.CONTROL_VARIABLE_WRITE, MidiTrackWriter.CONTROL_VARIABLE_WRITE_2:
            try add_variable(event.second)

         case MidiTrackWriter.CONTROL_VARIABLE_OPERATION:
            variable_operation = event.second

         case MidiTrackWriter.CONTROL_VARIABLE_ADDRESS:
            variable_address = event.second

         case MidiTrackWriter.CONTROL_VARIABLE_LABEL:
            variable_label = event.second

         case MidiTrackWriter.CONTROL_LABEL:
            try output.add_label(MidiTrackWriter.VARIABLE, event.second)
            try add_wait(event.time)
            forget()
            return

         case MidiTrackWriter.CONTROL_FURTHER_VALUE, MidiTrackWriter.CONTROL_FURTHER_VALUE_2:
            let choice = further_choice - MidiTrackWriter.CHOICE_ECHO_VOLUME

            if choice == 0 || choice == 1
            {
               // Always written in full.
               last_command = nil
               try add_running(event.time, SongCommands.EXT, [choice, event.second])
               return
            }

         case MidiTrackWriter.CONTROL_FURTHER_CHOICE:
            // The reference converter loses the wait after this one, and songs are made to sound like that.
            further_choice = event.second
            return

         case MidiTrackWriter.CONTROL_PRIORITY, MidiTrackWriter.CONTROL_PRIORITY_2:
            try add_plain(SongCommands.PRIORITY, event.second)

         default:
            break
      }

      try add_wait(event.time)
   }

   private mutating func add_variable(_ value: Int) throws
   {
      guard variable_operation < SongCommands.VAR_OPERATIONS else
      {
         return
      }

      try add_plain(SongCommands.VAR, variable_operation, variable_address, value)

      if variable_operation >= SongCommands.VAR_FIRST_JUMP
      {
         output.add_target(MidiTrackWriter.VARIABLE, variable_label)
      }
   }
}
