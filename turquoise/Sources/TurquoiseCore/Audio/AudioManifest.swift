/// Entries of an audio manifest and their edits. An edit that adds a problem is refused and the manifest put back as
/// it was, so a manifest never gets worse than it was opened.
public enum AudioManifest
{
   /// Users of an entry that a message names.
   private static let SHOWN_USERS = 4

   /// Tracks of a new manifest's players.
   private static let MUSIC_TRACKS = 10
   private static let EFFECT_TRACKS = 3

   private static let KIND_MARK: Character = ":"

   /// The fields of a voice that name another entry.
   private static let VOICE_KEYS = ["sample", "wave", "instruments", "keymap"]

   /// Opens a manifest. A file a tool wrote in Python's layout keeps it.
   public static func open(_ path: String) throws -> Document
   {
      return try Document.open(path, schema: AudioFormat.SCHEMA, keeps_layout: true)
   }

   /// Writes a new manifest: the console's usual mixer, a player for music and one for sound effects.
   public static func create(_ path: String) throws
   {
      let mixer = JsonObject([
         ("rate", .int(AudioFormat.DEFAULT_RATE)), ("channels", .int(AudioFormat.DEFAULT_CHANNELS)),
         ("master_volume", .int(AudioFormat.DEFAULT_MASTER_VOLUME)), ("dac_bits", .int(AudioFormat.DEFAULT_DAC_BITS)),
         ("output", .string(AudioFormat.DEFAULT_OUTPUT))])
      let music = JsonObject([("name", "music"), ("tracks", .int(MUSIC_TRACKS)), ("start_check", false)])
      let effects = JsonObject([("name", "sfx"), ("tracks", .int(EFFECT_TRACKS)), ("start_check", true)])
      let sections = ["song_table", "samples", "waves", "keymaps", "voice_banks", "instrument_sets", "songs", "clips"]
      let data = JsonObject([("schema", .string(AudioFormat.SCHEMA)), ("mixer", .object(mixer)),
                             ("players", [.object(music), .object(effects)])] + sections.map { ($0, []) })
      try Document(data: data, path: path, schema: AudioFormat.SCHEMA).save()
   }

   /// The imported files no save has written yet, in order.
   public static func unsaved_files(_ document: Document) -> [String] { document.pending_sounds.keys.sorted() }

   /// What is wrong with a manifest. The last answer is kept until the document changes.
   public static func problems(_ document: Document) -> [String]
   {
      if let known = document.known_problems, known.revision == document.revision
      {
         return known.problems
      }

      return check(document)
   }

   /// Checks a manifest again, also when it didn't change: the files it names may have.
   @discardableResult
   public static func check(_ document: Document) -> [String]
   {
      let found = AudioCheck.run(document).problems
      document.known_problems = (document.revision, found)
      return found
   }

   /// Makes a change as one step, or refuses it when it adds problems, which the message lists.
   public static func edit(_ document: Document, _ label: String, _ change: () throws -> Void) throws
   {
      let before = Set(problems(document))
      var after: [String] = []

      try document.edit(label) {
         try change()
         after = AudioCheck.run(document).problems
         let added = after.filter { !before.contains($0) }

         if !added.isEmpty
         {
            throw DocumentError("\(label): \(added.joined(separator: "; "))")
         }
      }

      document.known_problems = (document.revision, after)
   }

   /// The section entries of a kind are in, or nil for a kind there isn't.
   public static func section(of kind: String) -> String?
   {
      return AudioFormat.SECTIONS.first { $0.kind == kind }?.section
   }

   /// The keys of one kind, in the manifest's order.
   public static func keys(_ document: Document, _ kind: String) -> [String]
   {
      return section(of: kind).map(document.data.objects)?.compactMap { $0.text("key") } ?? []
   }

   /// All keys by kind.
   public static func known_keys(_ document: Document) -> [String: Set<String>]
   {
      return Dictionary(uniqueKeysWithValues: AudioFormat.SECTIONS.map { ($0.kind, Set(keys(document, $0.kind))) })
   }

   /// An entry by its key.
   public static func entry(_ document: Document, _ key: String) throws -> JsonObject
   {
      guard let section = section(of: kind(of: key)) else
      {
         let kinds = AudioFormat.SECTIONS.map(\.kind).joined(separator: ", ")
         throw DocumentError("\(JsonText.repr(key)): an audio key starts with one of \(kinds):")
      }

      guard let found = document.data.objects(section).first(where: { $0.text("key") == key }) else
      {
         throw DocumentError("no \(key) in the manifest")
      }

      return found
   }

   /// A name with its kind in front: "song:town" for "town".
   public static func full_key(_ name: String, _ kind: String) -> String
   {
      return name.hasPrefix(kind + ":") ? name : "\(kind):\(name)"
   }

   /// The kind a key starts with.
   static func kind(of key: String) -> String { String(key.prefix { $0 != KIND_MARK }) }

   /// A key without its kind.
   public static func name(of key: String) -> String
   {
      return key.firstIndex(of: KIND_MARK).map { String(key[key.index(after: $0)...]) } ?? key
   }

   /// A key as the name of a file.
   static func file_stem(_ key: String) -> String { String(name(of: key).map { $0 == "/" ? "_" : $0 }) }

   /// Makes sure that a new entry can have a key: it must not be empty or taken.
   public static func check_new_key(_ document: Document, _ key: String, _ kind: String) throws
   {
      if !key.hasPrefix(kind + ":") || key.count == kind.count + 1
      {
         throw DocumentError("\(JsonText.repr(key)): the key must look like \(kind):NAME")
      }

      if keys(document, kind).contains(key)
      {
         throw DocumentError("\(key) already exists")
      }
   }

   /// The entry an import replaces, or nil after making sure that a new one can have its key.
   static func replaced(_ document: Document, _ key: String, _ kind: String, replaces: Bool) throws -> JsonObject?
   {
      if replaces && keys(document, kind).contains(key)
      {
         return try entry(document, key)
      }

      try check_new_key(document, key, kind)
      return nil
   }

   /// Adds an entry under a new key.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - kind: Its kind.
   ///   - name: Its name, with or without the kind.
   ///   - fields: What it holds besides the key.
   /// - Returns: Its key.
   public static func add(_ document: Document, _ kind: String, _ name: String,
                          _ fields: [(String, Json)]) throws -> String
   {
      let key = full_key(name, kind)
      try check_new_key(document, key, kind)
      let made = JsonObject([("key", .string(key))] + fields)
      try edit(document, "Add \(key)") {
         document.data.array_or_new(section(of: kind) ?? kind).append(.object(made))
      }
      return key
   }

   /// Adds an entry with its file, or puts it in an old one's place.
   static func put(_ document: Document, _ section: String, in_place_of old: JsonObject?, _ made: JsonObject,
                   file: String, _ bytes: [UInt8], label: String, also: () -> Void = {}) throws
   {
      let unsaved = document.pending_sounds[file]

      if old != nil && unsaved == nil
      {
         // Kept with the step, so that undoing it brings back the sound too, also after a save.
         document.pending_sounds[file] = try? SoundFiles.read(document, file)
      }

      do
      {
         try edit(document, label) {
            document.pending_sounds[file] = bytes
            let entries = document.data.array_or_new(section)

            if let place = old.flatMap(entries.position)
            {
               entries[place] = .object(made)
            }
            else
            {
               entries.append(.object(made))
            }

            also()
         }
      }
      catch
      {
         document.pending_sounds[file] = unsaved
         throw error
      }
   }

   /// Removes an entry that nothing uses.
   public static func remove(_ document: Document, _ key: String) throws
   {
      let removed = try entry(document, key)
      let users = references(document, key)

      if !users.isEmpty
      {
         throw DocumentError("\(key) is used by \(users.prefix(SHOWN_USERS).joined(separator: ", "))"
                             + (users.count > SHOWN_USERS ? " ..." : ""))
      }

      try edit(document, "Remove \(key)") {
         let entries = section(of: kind(of: key)).flatMap(document.data.array)
         entries?.items.removeAll { $0.object === removed }
      }
   }

   /// Where a key is used: voices, sets, songs, clips and the song table.
   public static func references(_ document: Document, _ key: String) -> [String]
   {
      let data = document.data
      var found: [String] = []

      func look_at_voices(_ container: JsonObject)
      {
         for (index, voice) in (container.array("voices")?.items ?? []).enumerated() where names(voice, key)
         {
            found.append("\(container.text("key") ?? "None") voice \(index)")
         }
      }

      func look_at_field(_ entry: JsonObject, _ field: String)
      {
         if entry.text(field) == key
         {
            found.append(entry.text("key") ?? "None")
         }
      }

      data.objects("voice_banks").forEach(look_at_voices)

      for set in data.objects("instrument_sets")
      {
         look_at_field(set, "bank")
         look_at_voices(set)
      }

      data.objects("songs").forEach { look_at_field($0, "instruments") }

      for clip in data.objects("clips")
      {
         if names(clip["voice"], key)
         {
            found.append(clip.text("key") ?? "None")
         }

         look_at_field(clip, "reverse_of")
      }

      for (index, row) in (data.array("song_table")?.items ?? []).enumerated() where row.object?.text("song") == key
      {
         found.append("sound \(index)")
      }

      return found
   }

   private static func names(_ voice: Json, _ key: String) -> Bool
   {
      return voice.object.map { fields in VOICE_KEYS.contains { fields.text($0) == key } } ?? false
   }
}
