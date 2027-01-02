/// A note of a track.
public struct SongNote: Equatable
{
   /// The track.
   public let track: Int

   /// When it starts.
   public let tick: Int

   /// How long it sounds.
   public var length: Int

   /// Its key as it is written.
   public let key: Int

   /// Its key with the track's transposition.
   public let played: Int

   /// Its velocity.
   public let velocity: Int

   /// The instrument, or nil before the first one is chosen.
   public let program: Int?

   /// Whether it sounds until a command ends it.
   public let is_held: Bool

   /// Where its command is in the song.
   public let at: Int
}

/// A change of the tempo.
public struct TempoChange: Equatable
{
   /// When.
   public let tick: Int

   /// The track that has the command.
   public let track: Int

   /// Beats per minute, halved.
   public let tempo: Int
}

/// What a track plays.
public struct TrackView
{
   /// Its number.
   public let index: Int

   /// Where it starts in the song.
   public let start: Int

   /// What it runs, or nil when it can't be followed.
   public let run: TrackRun?

   /// Its notes.
   public let notes: [SongNote]

   /// The instruments it uses, in the order they come.
   public let programs: [Int]

   /// Why it can't be followed, or nil.
   public let error: String?

   /// When it ends, or nil.
   public var end_tick: Int? { run?.end_tick }

   /// When it jumps back, or nil.
   public var loop_tick: Int? { run?.loop_tick }

   /// Whether it neither ends nor jumps back in the time it was followed.
   public var runs_on: Bool { run != nil && end_tick == nil && loop_tick == nil }
}

/// A song as the editor shows it: its notes over time, its commands and its tempo.
public struct SongView
{
   /// Ticks of a beat.
   public static let TICKS_PER_BEAT = 24

   /// Frames of the console's screen in a second.
   public static let FRAMES_PER_SECOND = 59.7275

   private static let WALK_LIMIT = 1 << 16
   private static let VELOCITY_ARGUMENT = 1
   private static let EXTRA_ARGUMENT = 2

   /// Digits of a tick and of a place in the listing.
   private static let TICK_WIDTH = 7
   private static let PLACE_WIDTH = 5

   /// Where a command's target is, from its first byte.
   private static let TARGET_PLACES = [
      SongCommands.JUMP: 1, SongCommands.CALL: 1, SongCommands.REPEAT: 2, SongCommands.VAR: 4]

   /// The song's commands.
   public let code: SongBytes

   /// Its tracks.
   public let tracks: [TrackView]

   /// Its changes of tempo.
   public let tempo: [TempoChange]

   /// The frame each tick runs in, from 1.
   public let tick_frames: [Int]

   /// Its ticks, up to the last end or loop.
   public let length: Int

   /// Follows a song's tracks.
   public init(_ code: SongBytes)
   {
      self.code = code
      tracks = code.tracks.enumerated().map { SongView.track(code.data, index: $0, start: $1) }

      // Tracks come in their order, so sorting by the tick is enough.
      tempo = tracks.flatMap { track in
         (track.run?.steps ?? []).filter { $0.command == SongCommands.TEMPO }.map {
            TempoChange(tick: $0.tick, track: track.index, tempo: $0.arguments[0])
         }
      }.sorted(by_key: \.tick)
      let ends = tracks.map { $0.end_tick ?? $0.loop_tick ?? 0 }
      let notes = tracks.flatMap(\.notes).map { $0.tick + $0.length }
      length = (ends + notes).max() ?? 0
      tick_frames = SongView.frames(tempo, length)
   }

   /// Follows a song of a manifest.
   public init(_ document: Document, _ key: String) throws { self.init(try Songs.code(document, key)) }

   /// Whether a track goes on for ever.
   public var loops: Bool { tracks.contains { $0.loop_tick != nil || $0.runs_on } }

   /// The frame its last track ends in, or nil when one doesn't.
   public var end_frame: Int?
   {
      let ends = tracks.compactMap(\.end_tick)

      guard let end = ends.max() else
      {
         return tracks.isEmpty ? 1 : nil
      }

      return ends.count == tracks.count && end < tick_frames.count ? tick_frames[end] : nil
   }

   /// The frame a tick runs in.
   public func frame(of tick: Int) -> Int
   {
      return tick_frames.isEmpty ? 1 : tick_frames[min(max(tick, 0), tick_frames.count - 1)]
   }

   /// The last tick that has run by a frame.
   public func tick(at frame: Int) -> Int
   {
      var (low, high) = (0, tick_frames.count)

      while low < high
      {
         let middle = (low + high) / 2

         if tick_frames[middle] > frame
         {
            high = middle
         }
         else
         {
            low = middle + 1
         }
      }

      return max(low - 1, 0)
   }

   /// A track's commands with their ticks, in the order they run.
   public func listing(_ track: Int) -> [String]
   {
      let view = tracks[track]

      func line(_ tick: Int, _ text: String) -> String
      {
         return String(tick).padded(SongView.TICK_WIDTH, with: " ") + " " + text
      }

      let lines = (view.run?.steps ?? []).map { line($0.tick, "@\(SongView.place($0.at)) \($0.text)") }

      if let error = view.error
      {
         return lines + ["error: \(error)"]
      }

      if let end = view.end_tick
      {
         return lines + [line(end, "end")]
      }

      if let loop = view.loop_tick
      {
         return lines + [line(loop, "loops to @\(SongView.place(view.run?.loop_to ?? 0))")]
      }

      return lines + [line(SongView.WALK_LIMIT,
                           "runs on (no END and no jump back within \(SongView.WALK_LIMIT) ticks)")]
   }

   /// A place in a song as listings show it.
   static func place(_ at: Int) -> String { String(at).padded(PLACE_WIDTH, with: "0") }

   /// A song with some tracks silent. They keep their timing and still take channels, as on a mixer: they run a copy
   /// of the song in which every volume is 0. Refused when the copy would make the song too long.
   public static func mute(_ code: SongBytes, _ muted: Set<Int>) throws -> SongBytes
   {
      guard muted.contains(where: code.tracks.indices.contains) else
      {
         return code
      }

      let size = code.data.count

      if size + size > Int(UInt16.max) + 1
      {
         throw DocumentError("the song's \(size) bytes are too many to mute a track (the copy passes 64 KiB)")
      }

      var copy = code.data
      var running = 0

      for command in SongCode.decode(code.data)
      {
         let first = Int(code.data[command.at])
         let is_whole = first >= SongCommands.COMMAND_FIRST
         running = is_whole && SongCommands.is_running(first) ? first : running
         let argument = is_whole ? command.at + 1 : command.at

         if (is_whole ? first : running) == SongCommands.VOLUME && argument < size && command.problem == nil
         {
            copy[argument] = 0
         }

         if let target = command.target, let place = TARGET_PLACES[first], command.at + place + 1 < size
         {
            copy.put_u16(target + size, at: command.at + place)
         }
      }

      return SongBytes(code.data + copy, tracks: code.tracks.enumerated().map { muted.contains($0) ? $1 + size : $1 })
   }

   /// The tracks that are silent: the muted ones, and all others when some play alone.
   public static func silent_tracks(_ count: Int, alone: Set<Int>, muted: Set<Int>) -> Set<Int>
   {
      return Set((0..<count).filter { muted.contains($0) || (!alone.isEmpty && !alone.contains($0)) })
   }

   private static func track(_ data: [UInt8], index: Int, start: Int) -> TrackView
   {
      var run: TrackRun

      do
      {
         run = try SongWalker.walk(data, start: start, tick_limit: WALK_LIMIT)
      }
      catch
      {
         return TrackView(index: index, start: start, run: nil, notes: [], programs: [], error: words(for: error))
      }

      // A repeat without an end is the track's loop.
      if run.end_tick == nil, run.loop_tick == nil, let loop = run.steps.firstIndex(where: {
         $0.command == SongCommands.REPEAT && $0.arguments[0] == 0 && $0.arguments[1] <= $0.at
      })
      {
         let last = run.steps[loop]
         run.steps.removeSubrange((loop + 1)...)
         run.loop_tick = last.tick
         run.loop_to = last.arguments[1]
      }

      let programs = run.steps.filter { $0.command == SongCommands.PROGRAM }.map { $0.arguments[0] }.distinct()
      return TrackView(index: index, start: start, run: run, notes: notes(run, track: index), programs: programs,
                       error: nil)
   }

   private static func notes(_ run: TrackRun, track: Int) -> [SongNote]
   {
      var notes: [SongNote] = []

      // Notes that sound until a command ends them, by their place in `notes`.
      var held: [Int] = []
      var key = AudioFormat.BASE_KEY
      var velocity = 0
      var shift = 0
      var program: Int?

      for step in run.steps
      {
         let arguments = step.arguments

         if step.is_note
         {
            key = arguments.first ?? key
            velocity = arguments.count > VELOCITY_ARGUMENT ? arguments[VELOCITY_ARGUMENT] : velocity
            let extra = arguments.count > EXTRA_ARGUMENT ? arguments[EXTRA_ARGUMENT] : 0
            let is_held = step.length == 0

            if is_held
            {
               held.append(notes.count)
            }

            notes.append(SongNote(track: track, tick: step.tick, length: step.length + extra, key: key,
                                  played: key + shift, velocity: velocity, program: program, is_held: is_held,
                                  at: step.at))
            continue
         }

         switch step.command
         {
            case SongCommands.NOTE_OFF:
               key = arguments.first ?? key

               if let ended = held.firstIndex(where: { notes[$0].key == key })
               {
                  let note = held.remove(at: ended)
                  notes[note].length = step.tick - notes[note].tick
               }

            case SongCommands.PROGRAM:
               program = arguments[0]

            case SongCommands.TRANSPOSE:
               shift = Int(Int8(truncatingIfNeeded: arguments[0]))

            default:
               break
         }
      }

      // The others sound to the end, or to the loop.
      let last = run.end_tick ?? run.loop_tick ?? WALK_LIMIT

      for note in held
      {
         notes[note].length = max(last - notes[note].tick, 1)
      }

      return notes
   }

   /// The frame each tick runs in: a frame adds the tempo to a counter and runs a tick per 150.
   private static func frames(_ tempo: [TempoChange], _ length: Int) -> [Int]
   {
      var frames: [Int] = []
      frames.reserveCapacity(length + 1)
      var rate = SongWalker.START_TEMPO
      var counter = 0
      var next = 0
      var frame = 1

      while frames.count <= length && (rate > 0 || frame == 1)
      {
         counter += rate

         while counter >= SongWalker.TICK_THRESHOLD && frames.count <= length
         {
            while next < tempo.count && tempo[next].tick <= frames.count
            {
               rate = tempo[next].tempo * SongWalker.TEMPO_FACTOR
               next += 1
            }

            frames.append(frame)
            counter -= SongWalker.TICK_THRESHOLD
         }

         frame += 1
      }

      return frames
   }
}

extension String
{
   /// The text with a character put before it until it has a width.
   func padded(_ width: Int, with filler: Character) -> String
   {
      return String(repeating: filler, count: max(0, width - count)) + self
   }
}
