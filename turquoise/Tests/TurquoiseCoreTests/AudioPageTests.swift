import XCTest
@testable import TurquoiseCore

/// Uses the Audio page's tabs as a user does.
final class AudioPageTests: XCTestCase
{
   private static let SONGS = "audio_songs"
   private static let INSTRUMENTS = "audio_instruments"
   private static let SAMPLES = "audio_samples"
   private static let MIDI = "audio_midi"
   private static let SOUNDS = "audio_sounds"
   private static let MUTE_COLUMN = 4
   private static let SOLO_COLUMN = 5
   private static let WAV_HEADER = 44

   private var files: TestSounds!
   private var page = AudioPage()
   private var host = SilentHost()
   private var sounds = SilentSounds()
   private var said: [String] = []

   override func setUpWithError() throws
   {
      files = try TestSounds()
      (page, host, sounds, said) = (AudioPage(), SilentHost(), SilentSounds(), [])
      page.host = host
      page.sounds = sounds
      page.on_status = { [weak self] in self?.said.append($0) }
      try page.open(files.path("audio.json"))
   }

   override func tearDownWithError() throws { try files.delete() }

   private var view: Node { page.view() }

   private var document: Document { page.document! }

   private func entry(_ key: String) throws -> JsonObject { try AudioManifest.entry(document, key) }

   /// The text of a label.
   private func text(_ key: String) throws -> String
   {
      return try XCTUnwrap(view.all.first { $0.key == key }?.label)
   }

   private func show(_ panel: String, _ tab: String? = nil) throws
   {
      page.show_panel(panel)

      if let tab
      {
         try view.show_tab(tab)
      }
   }

   private func number(_ label: String) throws -> Int
   {
      for case .number_field(let field) in view.all.map(\.kind) where field.label == label
      {
         return field.value
      }

      throw DocumentError("no number \(label)")
   }

   private func choice(_ label: String) throws -> String?
   {
      for case .choice(let choice) in view.all.map(\.kind) where choice.label == label
      {
         return choice.selected.map { choice.options[$0] }
      }

      throw DocumentError("no choice \(label)")
   }

   private func cells(_ key: String, _ row: Int) throws -> [String] { try view.table(key).rows[row].map(\.text) }

   private func assert_starts(_ text: String, _ start: String, line: UInt = #line)
   {
      XCTAssertTrue(text.hasPrefix(start), "\"\(text)\" doesn't start with \"\(start)\"", line: line)
   }

   private func assert_contains(_ text: String?, _ part: String, line: UInt = #line)
   {
      XCTAssertTrue(text?.contains(part) == true, "\"\(text ?? "nothing")\" doesn't contain \"\(part)\"", line: line)
   }

   // -- the page -----------------------------------------------------------------------------------------------------

   func test_problems_are_listed_below_the_tabs() throws
   {
      assert_contains(try view.list("problems").entries.first?.text, "No problems")
      try FileManager.default.removeItem(atPath: files.path("samples/saw.bin"))
      page.menus[0].entries[0].click?()
      assert_contains(said.last, "problems")
      XCTAssertTrue(try view.list("problems").entries.contains { $0.text.contains("samples/saw.bin") })
   }

   func test_a_new_manifest_is_written_and_opened() throws
   {
      page.close()
      let path = files.path("new/audio.json")
      host.answer(.text(path))
      try view.press("New audio manifest...")
      XCTAssertEqual(page.file, path)
      XCTAssertEqual(SoundTable.player_names(document), ["music", "sfx"])
      assert_contains(try view.list("problems").entries.first?.text, "No problems")

      // Every tab shows a manifest without entries.
      for panel in page.inner_panels.compactMap({ $0 as? AudioPanel })
      {
         try show(panel.id)
         XCTAssertGreaterThan(view.all.count, 1)
      }
   }

   func test_the_studio_opens_an_audio_manifest() throws
   {
      let studio = Studio()
      XCTAssertEqual(try studio.open(files.path("audio.json")), [])
      XCTAssertEqual(studio.page.id, "audio")
   }

   // -- songs --------------------------------------------------------------------------------------------------------

   func test_a_song_shows_its_tracks_and_header() throws
   {
      assert_starts(try text("info"), "2 tracks, ")
      assert_contains(try text("info"), "(asm form), 24 ticks, ends on frame ")
      XCTAssertEqual(try cells("tracks", 1), ["Track 1", "1", "1", "end 12", DataTable.CLEARED, DataTable.CLEARED])
      XCTAssertEqual(try choice("Play on"), "music")
      try show(AudioPageTests.SONGS, "commands")
      assert_contains(try view.code("listing").text, "NOTE 24 c4")
      try view.pick("Show", "Track 1 (commands with ticks)")
      assert_contains(try view.code("listing").text, "end")
      try show(AudioPageTests.SONGS, "tempo")
      let tempo = try XCTUnwrap(view.all.compactMap { node -> DataTable? in
         guard case .table(let table) = node.kind, table.columns.last?.title == "TEMPO" else
         {
            return nil
         }

         return table
      }.first)
      XCTAssertEqual(tempo.rows.map { $0[4].text }, ["75"])
   }

   func test_songs_are_filtered_and_keep_a_pick() throws
   {
      try view.enter("Filter", "BEEP")
      XCTAssertEqual(try view.list("songs").entries.map(\.id), ["song:beep"])
      XCTAssertEqual(try view.list("songs").selected, "song:beep")
      XCTAssertEqual(try choice("Play on"), "sfx")
   }

   func test_a_songs_header_changes_and_undoes() throws
   {
      XCTAssertThrowsError(try view.enter("Reverb", 40))
      try view.enter("Priority", 9)
      try view.tick("Sets the reverb", true)
      try view.enter("Reverb", 40)
      XCTAssertEqual(try entry("song:tune").integer("priority"), 9)
      XCTAssertEqual(try entry("song:tune").integer("reverb"), 40)
      try view.tick("Sets the reverb", false)
      XCTAssertTrue(try entry("song:tune")["reverb"].is_null)
      (0..<4).forEach { _ in page.undo() }
      XCTAssertEqual(try entry("song:tune").integer("priority"), 0)
      XCTAssertEqual(try number("Priority"), 0)
      XCTAssertNil(page.undo_label)
   }

   func test_a_song_is_heard_and_its_channels_are_shown() throws
   {
      try view.press("Render")
      assert_starts(try text("message"), "song:tune on music: ")
      try show(AudioPageTests.SONGS, "state")
      try view.picture("picture").on_event(.press(.left, x: Lanes.LABEL_WIDTH + 8, y: 4))
      assert_starts(try text("frame"), "Frame 5: 2 channels sounding, 2 tracks running")
      XCTAssertTrue(try view.table("channels").rows.contains { $0[1].text == "music" && $0[3].text == "c4" })
      try show(AudioPageTests.SONGS, "output")
      XCTAssertEqual(try view.picture("wave").image.w, Waveform.WIDTH)
   }

   func test_a_muted_track_is_silent_in_the_next_render() throws
   {
      try view.press("Render")
      let both = try rendered()
      try view.table("tracks").commit(0, AudioPageTests.MUTE_COLUMN, DataTable.TICKED)
      try view.table("tracks").commit(1, AudioPageTests.MUTE_COLUMN, DataTable.TICKED)
      assert_contains(said.last, "Render again")
      try view.press("Render")
      XCTAssertGreaterThan(loudest(both), 0)
      XCTAssertEqual(loudest(try rendered()), 0)
      assert_contains(try text("message"), "muted")
      try view.table("tracks").commit(0, AudioPageTests.SOLO_COLUMN, DataTable.TICKED)
      try view.table("tracks").commit(0, AudioPageTests.MUTE_COLUMN, "false")
      try view.press("Render")
      assert_contains(try text("message"), "tracks [1] muted")
   }

   func test_playing_moves_the_playhead_and_stops_with_the_tab() throws
   {
      XCTAssertThrowsError(try view.press("Play"))
      try view.press("Render")
      try view.press("Play")
      XCTAssertEqual(sounds.played.count, 1)
      sounds.playing?.position = 0.2
      host.run_waiting()
      let first = try view.picture("picture").frames
      sounds.playing?.position = 0.3
      host.run_waiting()
      XCTAssertEqual(first.count, 1)
      XCTAssertNotEqual(try view.picture("picture").frames, first)
      try show(AudioPageTests.SOUNDS)
      XCTAssertNil(sounds.playing?.position)
      try show(AudioPageTests.SONGS)
      XCTAssertEqual(try view.picture("picture").frames, [])
   }

   func test_a_wav_and_a_text_form_are_written() throws
   {
      try view.press("Render")
      host.answer(.text(files.path("out.wav")))
      host.answer(.text(files.path("out.cseq")))
      try view.press("Save WAV as...")
      XCTAssertEqual(try text("message"), "Saved out.wav")
      XCTAssertEqual(try Files.read(files.path("out.wav")), try rendered())
      try view.press("Open in player")
      XCTAssertEqual(try Files.read(try XCTUnwrap(sounds.opened.last)), try rendered())
      try view.press("Export text form...")
      assert_starts(String(decoding: try Files.read(files.path("out.cseq")), as: UTF8.self), "TRACK")
   }

   func test_a_song_that_goes_in_a_circle_is_refused() throws
   {
      var sound = PreviewSound(song: "song:circle", player: "music")
      sound.code = SongBytes([UInt8(SongCommands.JUMP), 0, 0], tracks: [0])
      sound.instruments = "instruments:main"
      XCTAssertThrowsError(try Listening.play(document, sound, RenderOptions()))
   }

   /// Plays the last render and gives its WAV file.
   private func rendered() throws -> [UInt8]
   {
      try view.press("Play")
      return try XCTUnwrap(sounds.played.last)
   }

   private func loudest(_ wav: [UInt8]) -> Int
   {
      return stride(from: AudioPageTests.WAV_HEADER, to: wav.count, by: 2).map {
         abs(Int(Int16(bitPattern: UInt16(wav[$0]) | UInt16(wav[$0 + 1]) << 8)))
      }.max() ?? 0
   }

   // -- instruments --------------------------------------------------------------------------------------------------

   func test_a_voices_field_changes_for_every_set_that_reads_it() throws
   {
      try show(AudioPageTests.INSTRUMENTS)
      try view.table("window").select(1)
      XCTAssertEqual(try text("voice_info"), "Program 1 of instruments:main: bank:main voice 1; a change reaches "
                        + "instruments:main, instruments:late")
      try view.enter("duty", 3)
      try view.list("sets").select("instruments:late")
      XCTAssertEqual(try number("duty"), 3)
      try view.pick("Kind", "noise")
      assert_contains(try cells("window", 0)[2], "noise period 0")
   }

   func test_sets_and_voices_are_added() throws
   {
      try show(AudioPageTests.INSTRUMENTS)
      try view.press("Add bank")
      assert_contains(said.last, "name first")
      try view.enter("New name", "own")
      try view.press("Add set (own voices)")
      XCTAssertEqual(try view.list("sets").selected, "instruments:own")
      let count = try view.table("window").rows.count
      try view.pick("New voice's kind", "square")
      try view.press("Append voice")
      XCTAssertEqual(try view.table("window").rows.count, count + 1)
      try view.list("sets").select("instruments:late")
      try view.enter("Window at", 2)
      XCTAssertEqual(try entry("instruments:late").integer("offset"), 2)
   }

   func test_keys_of_a_split_are_picked_on_the_strip() throws
   {
      try show(AudioPageTests.INSTRUMENTS, "split")
      try view.table("window").select(2)
      XCTAssertEqual(try view.table("split_table").rows.count, 2)
      try view.picture("keys").on_event(.press(.left, x: SoundPictures.KEY_WIDTH * 10, y: 5))
      try view.picture("keys").on_event(.press(.right, x: SoundPictures.KEY_WIDTH * 12, y: 5))
      assert_contains(try text("key_range"), "(10-12)")
      try view.enter("Entry", 1)
      try view.press("Set keys")
      XCTAssertEqual(try view.table("split_table").rows.map { $0[1].text }, ["0", "1", "0", "1"])
      XCTAssertEqual(try entry("keymap:halves").array("entries")?[11], .int(1))
   }

   func test_a_drum_opens_with_a_double_click() throws
   {
      try show(AudioPageTests.INSTRUMENTS, "drums")
      try view.table("window").select(3)
      try view.table("drum_table").activate(1)
      assert_contains(try text("voice_info"), "Program 1 of instruments:main")
   }

   func test_a_note_plays_at_once() throws
   {
      try show(AudioPageTests.INSTRUMENTS)
      try view.press("Play note")
      XCTAssertEqual(sounds.played.count, 1)
      assert_contains(try text("message"), "sample_note_c4")
      try show(AudioPageTests.INSTRUMENTS, "banks")
      assert_contains(try view.code("overlaps").text, "share 127 voices")
      XCTAssertGreaterThan(try view.picture("banks").image.w, 0)
   }

   // -- samples ------------------------------------------------------------------------------------------------------

   func test_an_imported_sample_is_written_with_the_manifest() throws
   {
      try import_hum()
      assert_contains(try text("info"), "(imported, saved with the manifest)")
      let file = try XCTUnwrap(try entry("sample:hum").text("data"))
      XCTAssertFalse(Files.exists(files.path(file)))

      // It can be heard before it is saved.
      try view.press("Render note")
      assert_starts(try text("message"), "song:sample_note_c4")
      try page.save()
      XCTAssertTrue(Files.exists(files.path(file)))
      XCTAssertFalse(page.dirty)
      try page.open(files.path("audio.json"))
      assert_contains(try view.list("problems").entries.first?.text, "No problems")
   }

   func test_an_import_taken_back_leaves_the_old_file_alone() throws
   {
      try import_hum()
      try page.save()
      let file = files.path(try XCTUnwrap(try entry("sample:hum").text("data")))
      let before = try Files.read(file)

      // Another file replaces it, and is taken back.
      try view.enter("WAV", files.path("hum.wav"))
      try view.pick("Format", "dpcm4")
      try view.tick("Replace a sample of that name", true)
      try view.press("Import")
      XCTAssertEqual(AudioManifest.unsaved_files(document).count, 1)
      page.undo()
      try view.enter("Pitch", 8_000_000)
      try page.save()
      XCTAssertEqual(try Files.read(file), before)
   }

   func test_a_refused_change_says_why_and_keeps_the_value() throws
   {
      try show(AudioPageTests.SAMPLES)
      try view.enter("Loop start", 100_000)
      assert_contains(host.asked.last, "must be below length")
      XCTAssertEqual(try number("Loop start"), 0)
      XCTAssertFalse(page.dirty)
   }

   func test_a_tuning_is_a_number_in_its_range() throws
   {
      try show(AudioPageTests.SAMPLES)
      try view.enter("Tune", "loud")
      assert_contains(said.last, "from -1200 to 1200")
      try view.enter("Tune", "1200")
      try view.enter("WAV", files.path("hum.wav"))
      try view.press("Convert")

      // Twelve semitones: twice the rate.
      assert_contains(try text("import_info"), "16000.0 Hz")
   }

   /// Converts and imports the WAV file as sample:hum.
   private func import_hum() throws
   {
      try show(AudioPageTests.SAMPLES)
      host.answer(.text(files.path("hum.wav")))
      try view.press("Browse...")
      try view.press("Convert")
      XCTAssertEqual(try text("import_info"), "pcm8, 8000.0 Hz at key 60, 64 samples, 64 data bytes, one-shot")
      XCTAssertFalse(page.dirty)
      try view.press("Import")
      XCTAssertEqual(try view.list("samples").selected, "sample:hum")
   }

   // -- MIDI ---------------------------------------------------------------------------------------------------------

   func test_a_midi_file_becomes_a_song_and_a_sound() throws
   {
      try show(AudioPageTests.MIDI)
      host.answer(.text(files.path("jingle.mid")))
      try view.press("Browse...")
      try view.enter("Volume", 80)
      try view.tick("Exact gate (-E)", true)
      try view.press("Convert")
      assert_starts(try text("import_info"), "1 tracks, ")
      assert_contains(try view.code("report").text, "options: -V080 -Gmain -P0 -E")
      try show(AudioPageTests.MIDI, "commands")
      assert_starts(try view.code("commands").text, "track 0 (MIDI track 0, channel 0):\n")
      try show(AudioPageTests.MIDI, "timeline")
      try view.press("Render")
      assert_starts(try text("message"), "song:jingle on music")
      try view.pick("Add to", "sfx")
      try view.press("Import")
      XCTAssertEqual(try text("import_info"), "Added song:jingle (midi form) as sound 2 on sfx")
      XCTAssertEqual(SoundTable.sounds(document).count, 3)
      try page.save()
      XCTAssertTrue(Files.exists(files.path(try XCTUnwrap(try entry("song:jingle").text("midi")))))
   }

   func test_a_wrong_file_is_explained() throws
   {
      try show(AudioPageTests.MIDI)
      try view.press("Convert")
      XCTAssertEqual(try text("import_info"), "Choose a MIDI file first")
      try view.enter("MIDI", files.path("hum.wav"))
      try view.press("Convert")
      assert_starts(try text("import_info"), "MIDI: ")
   }

   // -- sounds -------------------------------------------------------------------------------------------------------

   func test_sounds_are_changed_added_and_removed() throws
   {
      try show(AudioPageTests.SOUNDS)
      try view.table("sounds").select(1)
      XCTAssertEqual(try choice("Song"), "song:beep")
      try view.pick("Song", "(none: the empty song)")
      try view.enter("Name", "quiet")
      try view.press("Apply")
      XCTAssertEqual(try cells("sounds", 1), ["1", "(none)", "sfx", "sound:quiet", "0", "yes"])
      try view.enter("Name", "")
      try view.press("Add sound")
      XCTAssertEqual(try view.table("sounds").rows.count, 3)
      XCTAssertEqual(try view.table("sounds").selected, 2)
      try view.press("Remove last")
      try view.press("Remove last")
      XCTAssertEqual(try view.table("sounds").rows.count, 1)
   }

   func test_players_and_mixer_are_changed() throws
   {
      try show(AudioPageTests.SOUNDS)
      try view.table("players").commit(1, 0, "effects")
      XCTAssertEqual(SoundTable.sounds(document).last?.player, "effects")
      try view.table("players").commit(1, 1, "4")
      try view.table("players").commit(1, 1, "many")
      try view.table("players").commit(1, 2, "false")
      try view.enter("New player", "voice")
      try view.press("Add player")
      XCTAssertEqual(try cells("players", 1), ["effects", "4", DataTable.CLEARED, "1"])
      assert_starts(try text("tracks_info"), "19 tracks of 40")
      try view.pick("Rate (Hz)", String(AudioFormat.RATES[0]))
      try view.enter("Master volume", 15)
      XCTAssertEqual(document.data.child("mixer")?.integer("rate"), AudioFormat.RATES[0])
      XCTAssertEqual(document.data.child("mixer")?.integer("master_volume"), 15)
   }

   func test_a_double_click_plays_a_sound_also_from_the_saved_table() throws
   {
      try show(AudioPageTests.SOUNDS)
      try view.pick("Song", "(none: the empty song)")
      try view.press("Apply")
      try view.table("sounds").activate(0)
      assert_starts(try text("message"), "sound 0 (None) on music")
      try view.tick("Whole saved table", true)
      try view.press("Play sound")
      assert_starts(try text("message"), "sound 0 (song:tune) on music")
   }

   func test_two_sounds_and_a_clip_are_heard() throws
   {
      try show(AudioPageTests.SOUNDS, "pair")
      try view.enter("then", 1)
      try view.press("Preview")
      assert_starts(try view.code("outcome").text, "first: sound 0 = song:tune on music (priority 0)\n"
                       + "second: sound 1 = song:beep on sfx")
      assert_contains(try text("message"), "channels taken")
      XCTAssertGreaterThan(try view.picture("picture").image.w, 0)
      try show(AudioPageTests.SOUNDS, "clips")
      try view.enter("Volume", 60)
      try view.press("Play clip")
      assert_starts(try text("message"), "clip 0 (clip:saw)")
   }
}
