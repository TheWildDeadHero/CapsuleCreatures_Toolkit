/// A song made from a MIDI file.
public struct MidiSong
{
   /// Ticks of a whole note: the longest length a command can have.
   static let WHOLE_NOTE = 96

   /// Marks a measure whose notes are played again later.
   static let PATTERN_FLAG = 0x80000000

   private static let CHANNELS = 16

   /// Velocities are rounded up to a multiple of this.
   private static let VELOCITY_STEP = 4

   private static let VELOCITY_MAX = 127

   /// A measure that saves less than this is not worth repeating by a call.
   private static let SCORE_MIN = 6

   // What a measure's first note is compared with when its worth is counted.
   private static let SCORE_VELOCITY = 0x80
   private static let SCORE_KEY = 0x40
   private static let SCORE_NO_LENGTH = Int.min
   private static let SCORE_HELD_LENGTH = Int.max

   private static let TICK_WIDTH = 6

   /// Where a track of the song comes from.
   public struct Source
   {
      /// The track of the file.
      public let track: Int

      /// The channel.
      public let channel: Int
   }

   /// Its name.
   public let name: String

   /// The key of its instrument set.
   public let instruments: String

   /// Its priority.
   public let priority: Int

   /// Its reverb, or nil.
   public let reverb: Int?

   /// Its commands.
   public let code: SongBytes

   /// The track and channel of the file each track comes from.
   public let sources: [Source]

   /// Converts a file.
   /// - Parameters:
   ///   - data: The file.
   ///   - options: How to convert it.
   ///   - file_name: The song's name when the options give none.
   public init(_ data: [UInt8], _ options: MidiOptions, file_name: String = "song") throws
   {
      let range = 0...AudioFormat.BYTE_MAX

      guard range.contains(options.priority), range.contains(options.volume) else
      {
         throw AudioFormatError("priority and volume must be 0-255")
      }

      guard 0...AudioFormat.REVERB_MAX ~= options.reverb ?? 0 else
      {
         throw AudioFormatError("reverb must be 0-\(AudioFormat.REVERB_MAX)")
      }

      var file = try MidiReader(data, factor: options.factor)
      var sequence = file.sequence
      var writer = MidiTrackWriter(options)
      var tracks: [MidiTrackCode] = []
      var sources: [Source] = []

      for track in 0..<file.count
      {
         for channel in 0..<MidiSong.CHANNELS
         {
            guard let found = try file.read_track(track, channel: channel) else
            {
               continue
            }

            var events = MidiSong.arrange(MidiSong.merge(found, sequence), division: file.division, options,
                                          is_first: tracks.isEmpty)
            let first_wait = MidiSong.make_waits(&events)

            if options.is_compressed
            {
               MidiSong.find_patterns(&events)
            }

            tracks.append(try writer.write(events, first_wait: first_wait))
            sources.append(Source(track: track, channel: channel))

            // Only the first track of the song sets the tempo.
            sequence.removeAll { $0.kind == .tempo }
         }
      }

      if tracks.count > SongCommands.TRACKS_MAX
      {
         throw AudioFormatError("\(tracks.count) tracks (at most \(SongCommands.TRACKS_MAX))")
      }

      name = options.name.flatMap { $0.isEmpty ? nil : $0 } ?? file_name
      instruments = options.instruments
      priority = options.priority
      reverb = options.reverb
      code = try MidiTrackCode.join(tracks)
      self.sources = sources
   }

   /// Every track's commands with their ticks. Refused when a track can't be followed.
   public func listing() throws -> String
   {
      var text = ""

      for (index, run) in try SongWalker.walk(code).enumerated()
      {
         let source = sources[index]
         text += "track \(index) (MIDI track \(source.track), channel \(source.channel)):\n"

         for step in run.steps
         {
            let tick = String(step.tick).padded(MidiSong.TICK_WIDTH, with: " ")
            text += "   \(tick) @\(SongView.place(step.at)) \(step.text)\n"
         }

         func shown(_ number: Int?) -> String { number.map(String.init) ?? "None" }

         text += run.end_tick.map { "   end \($0)\n" }
            ?? "   loops at \(shown(run.loop_tick)) to @\(shown(run.loop_to))\n"
      }

      // A song without tracks still gives an empty line, as the engine's tool does.
      return text.isEmpty ? "\n" : text
   }

   /// The longest length of a command that is not above a number of ticks.
   static func round_down(_ ticks: Int) -> Int { SongCommands.LENGTHS.last { $0 <= ticks } ?? 0 }

   /// A velocity as the engine's songs have it.
   static func round_velocity(_ velocity: Int) -> Int
   {
      return min(VELOCITY_MAX, (velocity + VELOCITY_STEP - 1) / VELOCITY_STEP * VELOCITY_STEP)
   }

   /// A track's events with those of the whole song between them.
   private static func merge(_ track: [MidiEvent], _ sequence: [MidiEvent]) -> [MidiEvent]
   {
      var merged: [MidiEvent] = []
      var (i, j) = (0, 0)

      // Both lists end with the end of their track; the later end counts.
      while track[i].kind != .end || sequence[j].kind != .end
      {
         if sequence[j].kind == .end || (track[i].kind != .end && track[i].is_before(sequence[j]))
         {
            merged.append(track[i])
            i += 1
         }
         else
         {
            merged.append(sequence[j])
            j += 1
         }
      }

      merged.append(track[i].is_before(sequence[j]) ? sequence[j] : track[i])
      return merged
   }

   private static func arrange(_ events: [MidiEvent], division: Int, _ options: MidiOptions,
                               is_first: Bool) -> [MidiEvent]
   {
      let scale = MidiOptions.CLOCKS_PER_BEAT * options.factor

      let scaled = events.map { event in
         var event = event
         event.time = scale * event.time / division

         if event.kind == .note
         {
            let length = max(1, scale * event.second / division)
            event.first = round_velocity(event.first)
            event.second = options.is_exact || length >= WHOLE_NOTE ? length : round_down(length)
         }

         return event
      }

      let marked = hold_long_notes(mark_measures(scaled, factor: options.factor, is_first: is_first))

      // Events of the same order keep their places.
      let ordered = marked.enumerated().sorted {
         $0.element.order == $1.element.order ? $0.offset < $1.offset : $0.element.is_before($1.element)
      }
      return split_waits(ordered.map(\.element))
   }

   private static func mark_measures(_ events: [MidiEvent], factor: Int, is_first: Bool) -> [MidiEvent]
   {
      var marked: [MidiEvent] = []
      var mark = MidiEvent(time: 0, kind: .measure, second: WHOLE_NOTE * factor)

      for event in events
      {
         while mark.is_before(event)
         {
            marked.append(mark)
            mark.time += mark.second
         }

         if event.kind == .measure
         {
            if is_first && event.second != mark.second
            {
               var old = event
               old.kind = .old_measure
               marked.append(old)
            }

            mark.second = event.second
            mark.time = event.time + mark.second
         }

         marked.append(event)
      }

      return marked
   }

   /// A note longer than a whole note is held, and ended by an event of its own.
   private static func hold_long_notes(_ events: [MidiEvent]) -> [MidiEvent]
   {
      return events.flatMap { event in
         guard event.kind == .note, event.second > WHOLE_NOTE else
         {
            return [event]
         }

         var held = event
         held.second = MidiTrackWriter.HELD
         return [held, MidiEvent(time: event.time + event.second, kind: .end_of_tie, note: event.note)]
      }
   }

   /// Puts in further times where a wait has no length of its own.
   private static func split_waits(_ events: [MidiEvent]) -> [MidiEvent]
   {
      var split: [MidiEvent] = []
      var time = 0

      for event in events
      {
         while event.time - time > WHOLE_NOTE
         {
            time += WHOLE_NOTE
            split.append(MidiEvent(time: time, kind: .time_split))
         }

         let wait = event.time - time
         let length = round_down(wait)

         if length != wait
         {
            split.append(MidiEvent(time: time + length, kind: .time_split))
         }

         time = event.time
         split.append(event)
      }

      return split
   }

   /// Turns each time into the wait after the event, and numbers the measures. Gives the wait before the first event.
   private static func make_waits(_ events: inout [MidiEvent]) -> Int
   {
      let first_wait = events[0].time
      var measures = 0
      var index = 0

      while events[index].kind != .end
      {
         events[index].time = events[index + 1].time - events[index].time

         if events[index].kind == .measure
         {
            events[index].kind = .measure_mark
            events[index].second = measures
            measures += 1
         }

         index += 1
      }

      return first_wait
   }

   /// Finds measures that are played again, so they are written only once.
   private static func find_patterns(_ events: inout [MidiEvent])
   {
      let end = events.firstIndex { $0.kind == .end } ?? events.count

      for one in 0..<end where events[one].kind == .measure_mark && score(events, one) >= SCORE_MIN
      {
         for other in one + 1..<max(end, one + 1)
            where events[other].kind == .measure_mark && is_same_measure(events, one, other)
         {
            events[other].kind = .pattern
            events[other].second = events[one].second & (PATTERN_FLAG - 1)
            events[one].second |= PATTERN_FLAG
         }
      }
   }

   /// About how many bytes a measure takes.
   private static func score(_ events: [MidiEvent], _ index: Int) -> Int
   {
      var total = events[index].time > 0 ? 1 : 0
      var last = events[index]
      var last_velocity = SCORE_VELOCITY
      var last_key = SCORE_KEY
      var last_length = SCORE_NO_LENGTH

      for event in events[(index + 1)...].prefix(while: { !$0.is_boundary })
      {
         if event.kind == .note
         {
            let length = event.second < 0 ? SCORE_HELD_LENGTH : round_down(event.second)
            let changes = [event.note != last_key, event.first != last_velocity, length != last_length,
                           event.second != length].filter { $0 }.count
            (last_key, last_velocity, last_length) = (event.note, event.first, length)
            total += max(changes, 1)
         }
         else
         {
            last_length = SCORE_NO_LENGTH
            let is_repeated = event.kind == last.kind && (event.kind != .controller || event.first == last.first)
            total += is_repeated ? 1 : 2
         }

         last = event
         total += event.time != 0 ? 1 : 0
      }

      return total
   }

   private static func is_same_measure(_ events: [MidiEvent], _ one: Int, _ other: Int) -> Bool
   {
      let (a, b) = (events[one], events[other])

      guard a.kind == b.kind, a.note == b.note, a.first == b.first, a.time == b.time else
      {
         return false
      }

      var (one, other) = (one, other)

      // The first event is compared even when it is the next measure.
      repeat
      {
         one += 1
         other += 1

         if other >= events.count || events[one] != events[other]
         {
            return false
         }
      }
      while !events[one + 1].is_boundary

      return other + 1 < events.count && events[other + 1].is_boundary
   }
}
