/// What an imported MIDI file gives, in lines to show.
public struct MidiReport
{
   /// The size and end of the song, then each track.
   public let lines: [String]

   /// The frames until it ends, or nil when it loops.
   public let frames: Int?
}

/// Songs: their import from MIDI files, their commands and their header.
public enum Songs
{
   /// How an import goes into the manifest.
   public struct Placing
   {
      /// Whether to keep the MIDI file, which the build converts, instead of the song's commands.
      public var is_midi = true

      /// A player: the song also gets a sound number there. Or nil.
      public var player: String?

      /// That sound's name, or nil.
      public var sound_name: String?

      /// Whether a song of that name is replaced.
      public var replaces = false

      public init(is_midi: Bool = true, player: String? = nil, sound_name: String? = nil, replaces: Bool = false)
      {
         self.is_midi = is_midi
         self.player = player
         self.sound_name = sound_name
         self.replaces = replaces
      }
   }

   private static let FOLDER = "songs"
   private static let MIDI_SUFFIX = ".mid"
   private static let CODE_SUFFIX = ".seq"
   private static let FIELDS = ["instruments", "priority", "reverb", "options"]

   /// A song's commands. Refused when they can't be loaded.
   public static func code(_ document: Document, _ key: String) throws -> SongBytes
   {
      return try AudioCheck.load_song(AudioManifest.entry(document, key), at: "songs \(key)") {
         try SoundFiles.read(document, $0)
      }
   }

   /// Options from their text and the fields of a manifest that go over it. Refused when one is unknown or wrong.
   public static func options(_ text: String, over: JsonObject? = nil) throws -> MidiOptions
   {
      let entry = over?.shallow_copy() ?? JsonObject()
      entry["options"] = .string(text)

      do
      {
         return try MidiOptions(entry: entry)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// Converts a MIDI file.
   public static func convert(_ file: [UInt8], _ options: MidiOptions, name: String = "song") throws -> MidiSong
   {
      do
      {
         return try MidiSong(file, options, file_name: name)
      }
      catch
      {
         throw DocumentError("MIDI: \(words(for: error))")
      }
   }

   /// What a converted song's tracks do.
   public static func report(_ song: MidiSong) throws -> MidiReport
   {
      let runs: [TrackRun]

      do
      {
         runs = try SongWalker.walk(song.code)
      }
      catch
      {
         throw DocumentError("MIDI: \(words(for: error))")
      }

      let frames = SongWalker.frames_to_end(runs)
      let end = frames.map { "ends after \($0) frames" } ?? "loops (no end)"
      var lines = ["\(runs.count) tracks, \(song.code.data.count) bytes, \(end)"]

      for (index, run) in runs.enumerated()
      {
         let source = song.sources[index]
         let notes = run.steps.filter(\.is_note).count
         let early = run.steps.prefix { $0.command != SongCommands.PROGRAM }.filter(\.is_note).count
         let end = run.end_tick.map { "end tick \($0)" }
            ?? "loops at tick \(run.loop_tick.map(String.init) ?? "None")"
         lines.append("track \(index): MIDI track \(source.track) channel \(source.channel): \(notes) notes, "
                      + "\(run.steps.count) commands, \(end)")

         if early > 0
         {
            lines.append("   \(early) notes come before the track's first PROGRAM (a program change): "
                         + "they play the track's reset voice, a square with envelope 0/0/0/0 (near silent)")
         }
      }

      return MidiReport(lines: lines, frames: frames)
   }

   /// Imports a MIDI file: the file itself, which the build converts, or its commands. Gives the song's key and its
   /// sound number.
   @discardableResult
   public static func add(_ document: Document, from path: String, name: String, _ options: MidiOptions,
                          _ placing: Placing = Placing()) throws -> (key: String, sound: Int?)
   {
      let key = AudioManifest.full_key(name, "song")
      let old = try AudioManifest.replaced(document, key, "song", replaces: placing.replaces)
      let bytes = try SoundFiles.read(path, shown: path)
      let song = try convert(bytes, options, name: AudioManifest.name(of: key))
      let is_midi = placing.is_midi
      let form = is_midi ? "midi" : "data"
      let file = old?.text(form) ?? SoundFiles.unique_path(
         document, folder: FOLDER, stem: AudioManifest.file_stem(key), suffix: is_midi ? MIDI_SUFFIX : CODE_SUFFIX)
      let made = JsonObject([
         ("key", .string(key)), ("instruments", .string(options.instruments)), ("priority", .int(options.priority)),
         ("reverb", .optional(options.reverb)), (form, .string(file)),
         is_midi ? ("options", .string(options.text)) : ("tracks", .integers(song.code.tracks))])

      if let player = placing.player, !SoundTable.player_names(document).contains(player)
      {
         throw DocumentError("no player \(JsonText.repr(player))")
      }

      let number = document.data.array("song_table")?.count ?? 0
      try AudioManifest.put(document, "songs", in_place_of: old, made, file: file,
                            is_midi ? bytes : song.code.data, label: "Import \(Files.name(of: path)) as \(key)") {
         if let player = placing.player
         {
            document.data.array_or_new("song_table").append(SoundTable.row(key, player, placing.sound_name))
         }
      }
      return (key, placing.player == nil ? nil : number)
   }

   /// Changes a field of a song's header. Null removes the options, or leaves the reverb as it is.
   public static func set_field(_ document: Document, _ key: String, _ field: String, _ value: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("\(field): a song's header fields are instruments, priority, reverb "
                             + "(options: MIDI songs)")
      }

      let entry = try AudioManifest.entry(document, key)
      try AudioManifest.edit(document, "\(field) of \(key)") {
         if value.is_null && field == "options"
         {
            entry.remove(field)
         }
         else
         {
            entry[field] = value
         }
      }
   }
}
