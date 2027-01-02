/// A sound to listen to.
public struct PreviewSound
{
   /// Its song's key, or nil for silence.
   public var song: String?

   /// The player it plays on.
   public var player: String

   /// Tracks that stay silent.
   public var muted: Set<Int> = []

   /// The commands, when the song is not one of the manifest's: a converted MIDI file, or a note.
   public var code: SongBytes?

   /// The instrument set of such a song.
   public var instruments: String?

   /// The priority of such a song.
   public var priority = 0

   public init(song: String?, player: String)
   {
      self.song = song
      self.player = player
   }
}

/// The part of a manifest that some sounds need, unsaved edits included: their songs, the voices these can reach and
/// those voices' samples. Problems elsewhere in the manifest don't keep them from being heard.
final class PreviewTable
{
   /// The set that holds only the voice of a note.
   static let NOTE_SET = "instruments:studio_note_preview"

   /// Voices that keymaps and drums can reach in a set.
   private static let REACHED_VOICES = 256

   private let document: Document
   private let known_sets: Set<String>
   private var songs: [String: [UInt8]] = [:]
   private var samples: Set<String> = []
   private var sets: Set<String> = []
   private var own_sets: [JsonObject] = []

   private init(_ document: Document)
   {
      self.document = document
      known_sets = AudioManifest.known_keys(document)["instruments"] ?? []
   }

   /// Makes sounds ready to play, as sound 0, 1 and so on. Refused when the build would not take them.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - sounds: The sounds.
   ///   - own_voice: The only voice of a set that such a sound names as `NOTE_SET`.
   static func bank(_ document: Document, _ sounds: [PreviewSound], own_voice: JsonObject? = nil) throws -> SoundBank
   {
      let table = PreviewTable(document)

      if let voice = own_voice
      {
         table.own_sets.append(JsonObject([("key", .string(NOTE_SET)), ("voices", [.object(voice)])]))
         try table.reach(voice)
      }

      var entries: [Json] = []
      var rows: [Json] = []

      for sound in sounds
      {
         let key = "song:preview_\(entries.count)"
         rows.append(["song": sound.song == nil ? .null : .string(key), "player": .string(sound.player)])

         if let song = sound.song
         {
            entries.append(.object(try table.entry(sound, song, key)))
         }
      }

      return try table.bank(entries, rows, [])
   }

   /// Makes one clip ready to play, as clip 0.
   static func bank(_ document: Document, clip: JsonObject) throws -> SoundBank
   {
      let table = PreviewTable(document)

      guard let other = clip.text("reverse_of") else
      {
         try table.reach(clip.child("voice"))
         return try table.bank([], [], [clip])
      }

      let source = document.data.objects("clips").first { $0.text("key") == other }
      try table.reach(source?.child("voice"))
      return try table.bank([], [], source.map { $0 === clip ? [clip] : [clip, $0] } ?? [clip])
   }

   private func entry(_ sound: PreviewSound, _ song: String, _ key: String) throws -> JsonObject
   {
      let entry = sound.code == nil ? try AudioManifest.entry(document, song)
         : JsonObject([("instruments", .optional(sound.instruments)), ("priority", .int(sound.priority))])
      let code = try SongView.mute(sound.code ?? Songs.code(document, song), sound.muted)
      let file = "\(key).bin"
      songs[file] = code.data
      try reach(set: entry.text("instruments"))
      return JsonObject([
         ("key", .string(key)), ("instruments", entry["instruments"]), ("priority", entry.get("priority", missing: 0)),
         ("reverb", entry["reverb"]), ("data", .string(file)), ("tracks", .integers(code.tracks))])
   }

   /// Notes a set, and what its voices play.
   private func reach(set: String?) throws
   {
      if let set, known_sets.contains(set), sets.insert(set).inserted
      {
         for entry in try InstrumentSets.window(document, set, count: PreviewTable.REACHED_VOICES)
         {
            try reach(entry.voice)
         }
      }
   }

   private func reach(_ voice: JsonObject?) throws
   {
      switch voice?.text("kind")
      {
         case "split", "drums":
            try reach(set: voice?.text("instruments"))

         case "sample":
            samples.formUnion([voice?.text("sample")].compactMap { $0 })

         default:
            break
      }
   }

   private func bank(_ entries: [Json], _ rows: [Json], _ clips: [JsonObject]) throws -> SoundBank
   {
      func objects(_ found: [JsonObject]) -> Json { .array(JsonArray(found.map { .object($0) })) }

      func section(_ name: String) -> Json { document.data.get(name, missing: []) }

      let used = document.data.objects("samples").filter { samples.contains($0.text("key") ?? "") }
      let manifest = JsonObject([
         ("schema", .string(AudioFormat.SCHEMA)),
         ("mixer", document.data.get("mixer", missing: .object(JsonObject()))),
         ("players", section("players")),
         ("song_table", .array(JsonArray(rows))),
         ("samples", objects(used)),
         ("waves", section("waves")),
         ("keymaps", section("keymaps")),
         ("voice_banks", objects(pruned("voice_banks"))),
         ("instrument_sets", objects(pruned("instrument_sets") + own_sets)),
         ("songs", .array(JsonArray(entries))),
         ("clips", objects(clips))])
      return try SoundBank(manifest) { [document, songs] in try songs[$0] ?? SoundFiles.read(document, $0) }
   }

   /// Sets or banks without the voices whose samples no sound here reaches.
   private func pruned(_ section: String) -> [JsonObject]
   {
      let silent_voice: Json = ["kind": "none"]
      return document.data.objects(section).map { entry in
         guard let voices = entry.array("voices") else
         {
            return entry
         }

         let copy = entry.shallow_copy()
         copy["voices"] = .array(JsonArray(voices.items.map { is_reached($0) ? $0 : silent_voice }))
         return copy
      }
   }

   private func is_reached(_ voice: Json) -> Bool
   {
      return voice.object?.text("kind") != "sample" || samples.contains(voice.object?.text("sample") ?? "")
   }
}
