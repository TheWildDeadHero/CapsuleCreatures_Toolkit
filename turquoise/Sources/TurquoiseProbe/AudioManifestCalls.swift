import TurquoiseCore

/// Edits and views of audio manifests (the Python editor's core/audio.py and audio_song.py).
enum AudioManifestCalls
{
   /// Makes one edit: "op" names it, the other values are its arguments.
   static func edit(_ document: Document, _ request: JsonObject) throws -> Json
   {
      let a = request.text("a") ?? ""
      let b = request.text("b")
      let value = request["value"]
      let number = request.integer("number") ?? 0

      switch request.text("op")
      {
         case "remove":
            try AudioManifest.remove(document, a)

         case "voice":
            try InstrumentSets.set_voice(document, a, number, value.object ?? JsonObject())

         case "voice_field":
            try InstrumentSets.set_field(document, a, number, b ?? "", value)

         case "append_voice":
            return .int(try InstrumentSets.append_voice(document, a, value.object ?? JsonObject()))

         case "add_set":
            return .string(try InstrumentSets.add(document, a, bank: b, offset: number))

         case "add_bank":
            return .string(try InstrumentSets.add_bank(document, a))

         case "offset":
            try InstrumentSets.set_offset(document, a, number)

         case "add_keymap":
            return .string(try Keymaps.add(document, a, entry: number))

         case "keymap_range":
            try Keymaps.set_range(document, a, first: number, last: request.integer("other") ?? 0,
                                  entry: value.integer ?? 0)

         case "add_wave":
            return .string(try Keymaps.add_wave(document, a, value.array?.integers ?? []))

         case "sample":
            try Samples.set_field(document, a, b ?? "", value)

         case "import_wav":
            return .string(try Samples.add(document, from: request.text("file") ?? "", name: a,
                                           WavChoices(is_compressed: b == AudioFormat.COMPRESSED_FORMAT),
                                           replaces: value.flag == true))

         case "import_midi":
            let placing = Songs.Placing(is_midi: request["midi"].flag == true, player: request.text("player"),
                                        sound_name: request.text("name"), replaces: value.flag == true)
            let (key, sound) = try Songs.add(document, from: request.text("file") ?? "", name: a,
                                             Songs.options(b ?? ""), placing)
            return [.string(key), .optional(sound)]

         case "song":
            try Songs.set_field(document, a, b ?? "", value)

         default:
            return try edit_table(document, request)
      }

      return .null
   }

   /// Edits of the song table, the players and the mixer.
   private static func edit_table(_ document: Document, _ request: JsonObject) throws -> Json
   {
      let a = request.text("a") ?? ""
      let b = request.text("b")
      let value = request["value"]
      let number = request.integer("number") ?? 0

      switch request.text("op")
      {
         case "sound_song":
            try SoundTable.set_song(document, number, b)

         case "sound_player":
            try SoundTable.set_player(document, of: number, a)

         case "sound_name":
            try SoundTable.set_name(document, number, b)

         case "add_sound":
            return .int(try SoundTable.add(document, song: b, player: a, name: request.text("name")))

         case "remove_sound":
            try SoundTable.remove(document, number)

         case "player":
            try SoundTable.change_player(document, number, name: b, tracks: value.integer,
                                         start_check: request["check"].flag)

         case "add_player":
            return .int(try SoundTable.add_player(document, name: a, tracks: number, start_check: value.flag == true))

         default:
            try SoundTable.set_mixer(document, a, value)
      }

      return .null
   }

   /// Everything the editor reads from a manifest.
   static func look(_ document: Document, _ request: JsonObject) throws -> Json
   {
      let set = request.text("set") ?? ""
      let sample = request.text("sample") ?? ""
      let window = try InstrumentSets.window(document, set, count: request.integer("count") ?? 0)
      let like = window[0].voice ?? JsonObject()
      let envelope = Envelope(like, held: request.integer("held") ?? 1)
      let voices = window.map {
         [.string($0.container), .int($0.position ?? -1), .string(VoiceFields.summary($0.voice))] as Json
      }
      let made = try VoiceFields.create(document, request.text("kind") ?? "", like: like)

      let banks = InstrumentSets.banks(document).map { bank in
         [.string(bank.key), .int(bank.length),
          AudioCalls.list(bank.windows.map { [.string($0.set), .int($0.first)] }),
          AudioCalls.list(bank.overlaps.map { [.string($0.one), .string($0.other), .int($0.shared)] })] as Json
      }

      let sounds = SoundTable.sounds(document).map {
         [.int($0.number), .optional($0.song), .string($0.player), .int($0.player_index ?? -1), .optional($0.name),
          .int($0.priority), .bool($0.has_start_check)] as Json
      }
      let sets = InstrumentSets.sets(document, with: window[0].container, window[0].position ?? 0)
      return [AudioCalls.list(voices), .object(made), .strings(sets), AudioCalls.list(banks), AudioCalls.list(sounds),
              .int(SoundTable.track_total(document)), .integers(try Samples.levels(document, sample)),
              .strings(AudioManifest.references(document, sample)),
              .strings(AudioManifest.references(document, set)), [.integers(envelope.levels), .int(envelope.full)]]
   }

   /// What the editor shows of a song, and the song with some tracks silent.
   static func song_view(_ request: JsonObject) throws -> Json
   {
      let code = SongBytes(AudioCalls.bytes(request, "data"), tracks: request.array("tracks")?.integers ?? [])
      let view = SongView(code)
      let muted = try SongView.mute(code, Set(request.array("muted")?.integers ?? []))
      let notes = view.tracks.flatMap(\.notes).map {
         [.int($0.track), .int($0.tick), .int($0.length), .int($0.key), .int($0.played), .int($0.velocity),
          .int($0.program ?? -1), .bool($0.is_held), .int($0.at)] as Json
      }
      let frames = request.array("frames")?.integers ?? []
      return [.int(view.length), .bool(view.loops), .optional(view.end_frame), .integers(view.tick_frames),
              AudioCalls.list(notes), AudioCalls.list(view.tracks.map { .strings(view.listing($0.index)) }),
              AudioCalls.list(view.tracks.map { .integers($0.programs) }),
              .integers(frames.map(view.tick(at:))), AudioCalls.text(muted.data), .integers(muted.tracks)]
   }

   /// Opens a file, makes some edits, those refused included, and saves it.
   static func save(_ request: JsonObject) throws -> Json
   {
      let document = try AudioManifest.open(request.text("path") ?? "")
      let refused = request.objects("edits").map { given -> Json in
         do
         {
            _ = try edit(document, given)
            return .null
         }
         catch
         {
            return .string(words(for: error))
         }
      }
      try document.save()
      return AudioCalls.list(refused)
   }
}
