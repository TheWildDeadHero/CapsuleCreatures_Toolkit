import Foundation

/// The MIDI import tab: a MIDI file converted with the options of the engine's converter. Before anything changes it
/// shows where each track ends, the commands, the notes, and plays the song. The song is added as the MIDI file with
/// its options, which the build converts, or as the converted commands; a sound number can be added with it.
final class MidiPanel: AudioPanel
{
   /// The keys of the tab's views.
   private enum View
   {
      static let REPORT = "report"
      static let COMMANDS = "commands"
      static let TIMELINE = "timeline"
   }

   private static let TABS = [
      Tabs.Tab(View.REPORT, "Report"), Tabs.Tab(View.COMMANDS, "Commands"), Tabs.Tab(View.TIMELINE, "Timeline")]
   private static let MIDI_FORM = "midi"
   private static let FORMS = [MIDI_FORM, "compiled"]
   private static let NO_SOUND = "(no song table entry)"
   private static let ENDINGS = ["mid", "midi"]
   private static let COARSE = String(MidiOptions.CLOCKS_PER_BEAT)
   private static let FINE = String(MidiOptions.CLOCKS_PER_BEAT * MidiOptions.FINE_FACTOR)

   private let roll = PianoRoll()
   private lazy var bar = ListeningBar("midi", button: "Render",
                                       tip: "Render the converted song as the game would play it") { [weak self] in
      self?.render()
   }

   private var path = ""
   private var name = ""
   private var instruments: String?
   private var volume = MidiOptions.VOLUME_MAX
   private var priority = 0
   private var reverb: Int?
   private var is_fine = false
   private var is_exact = false
   private var is_compressed = true
   private var options_line = ""
   private var form = MIDI_FORM
   private var player = NO_SOUND
   private var sound_name = ""
   private var replaces = false
   private var message = "Choose a MIDI file and convert it"
   private var tab = View.REPORT
   private var report = ""
   private var listing = ""

   /// The converted song and its notes, or nil.
   private var song: MidiSong?
   private var notes: SongView?

   override init(_ page: AudioPage)
   {
      super.init(page)
      bar.moved = { [weak self] in self?.move_playhead($0) }
      write_options()
   }

   override var id: String { "audio_midi" }
   override var title: String { "MIDI import" }
   override var bars: [ListeningBar] { [bar] }
   override var inner_panels: [Panel] { [bar, roll] }

   override func reset()
   {
      super.reset()
      follow()
   }

   /// Picks another set when the picked one is gone.
   override func follow()
   {
      if let now = picked(keys("instruments"), instruments), now != instruments
      {
         instruments = now
         write_options()
      }
   }

   override func view() -> Node
   {
      let content: Node

      switch tab
      {
         case View.COMMANDS:
            content = text(View.COMMANDS, listing)

         case View.TIMELINE:
            content = Node(.embedded(roll))

         default:
            content = text(View.REPORT, report)
      }

      let views = Tabs(MidiPanel.TABS, selected: tab, content: content.with(key: tab, fills: true)) {
         [weak self] tab in self?.set { self?.tab = tab }
      }
      return .column(
         .row(.text("MIDI", path, placeholder: "A MIDI file (format 0 or 1)") { [weak self] path in
                 self?.set { self?.path = path.trimmingCharacters(in: .whitespaces) }
              }.with(fills: true),
              .button("Browse...") { [weak self] in self?.browse() }),
         song_fields,
         .text("Options", options_line) { [weak self] line in
            self?.set { self?.options_line = line.trimmingCharacters(in: .whitespaces) }
         }.with(tip: "One line for the converter: -V volume, -G instrument set, -P priority, -R reverb, -X 48 clocks "
                   + "per beat, -E exact gate times, -N no compression"),
         import_fields,
         .row(.button("Convert") { [weak self] in _ = self?.convert() }
                 .with(tip: "Convert and report (nothing changes)"),
              .button("Import") { [weak self] in self?.add() }.with(tip: "Add the song to the manifest"),
              .label(message).with(key: "import_info", fills: true)),
         Node(.embedded(bar)),
         Node(.tabs(views)).with(key: Key.VIEWS, fills: true))
   }

   private var song_fields: Node
   {
      return .column(
         .row(.text("Name", name, placeholder: "Song name") { [weak self] name in
                 self?.set { self?.name = name.trimmingCharacters(in: .whitespaces) }
              }.with(width: AudioPanel.CHOICE_WIDTH),
              .choice("Instruments", keys("instruments"), instruments) { [weak self] key in
                 self?.set_option { self?.instruments = key }
              }.with(width: AudioPanel.CHOICE_WIDTH),
              .choice("Clocks per beat", [MidiPanel.COARSE, MidiPanel.FINE],
                      is_fine ? MidiPanel.FINE : MidiPanel.COARSE) { [weak self] clocks in
                 self?.set_option { self?.is_fine = clocks == MidiPanel.FINE }
              }),
         .row(.number("Volume", volume, 0...MidiOptions.VOLUME_MAX) { [weak self] value in
                 self?.set_option { self?.volume = value }
              },
              .number("Priority", priority, 0...AudioFormat.PRIORITY_MAX) { [weak self] value in
                 self?.set_option { self?.priority = value }
              },
              .check("Sets the reverb", reverb != nil) { [weak self] value in
                 self?.set_option { self?.reverb = value ? 0 : nil }
              }.with(tip: "Without it, the reverb stays as the song before left it"),
              .number("Reverb", reverb ?? 0, 0...AudioFormat.REVERB_MAX) { [weak self] value in
                 self?.set_option { self?.reverb = value }
              }.with(enabled: reverb != nil)),
         .row(.check("Exact gate (-E)", is_exact) { [weak self] value in
                 self?.set_option { self?.is_exact = value }
              },
              .check("Compress (patterns, running status)", is_compressed) { [weak self] value in
                 self?.set_option { self?.is_compressed = value }
              }))
   }

   private var import_fields: Node
   {
      return .column(
         .row(.choice("Form", MidiPanel.FORMS, form) { [weak self] form in self?.set { self?.form = form } }
                 .with(tip: "midi: the MIDI file and its options (the build converts it); " +
                    "compiled: the converted bytes"),
              .choice("Add to", [MidiPanel.NO_SOUND] + player_names, sound_player ?? MidiPanel.NO_SOUND) {
                 [weak self] player in self?.set { self?.player = player }
              },
              .text("Sound name", sound_name, placeholder: "Optional") { [weak self] name in
                 self?.set { self?.sound_name = name.trimmingCharacters(in: .whitespaces) }
              }.with(width: AudioPanel.CHOICE_WIDTH),
              .check("Replace a song of that name", replaces) { [weak self] value in
                 self?.set { self?.replaces = value }
              }))
   }

   /// The player of the sound number to add, or nil for none.
   private var sound_player: String? { player_names.contains(player) ? player : nil }

   /// Changes a choice that the options line tells.
   private func set_option(_ change: () -> Void)
   {
      change()
      write_options()
      refresh()
   }

   private func write_options()
   {
      options_line = [
         String(format: "-V%03d", volume), instruments.map { "-G\(AudioManifest.name(of: $0))" }, "-P\(priority)",
         reverb.map { "-R\($0)" }, is_fine ? "-X" : nil, is_exact ? "-E" : nil, is_compressed ? nil : "-N"]
         .compactMap { $0 }.joined(separator: " ")
   }

   private func browse()
   {
      if let picked = host.open_file(FileQuestion("Import a MIDI file", MidiPanel.ENDINGS))
      {
         set
         {
            path = picked
            name = name.isEmpty ? AudioPanel.stem(of: picked) : name
         }
      }
   }

   // -- the conversion -----------------------------------------------------------------------------------------------

   /// Converts the file and shows what came of it, or why it can't be converted.
   private func convert() -> MidiSong?
   {
      if path.isEmpty
      {
         set { message = "Choose a MIDI file first" }
         return nil
      }

      do
      {
         let options = try Songs.options(options_line)
         let file = try SoundFiles.read(path, shown: path)
         let made = try Songs.convert(file, options, name: name.isEmpty ? AudioPanel.stem(of: path) : name)
         let lines = try Songs.report(made).lines
         listing = try made.listing()
         (song, notes) = (made, SongView(made.code))
         report = (lines + ["", "options: \(options.text)"]).joined(separator: "\n")
         message = lines.first ?? ""
      }
      catch
      {
         (song, notes) = (nil, nil)
         message = words(for: error)
         (report, listing) = (message, "")
      }

      roll.show(notes)
      refresh()
      return song
   }

   private func render()
   {
      guard let song = song ?? convert(), let copy = try? document?.snapshot() else
      {
         return
      }

      if !keys("instruments").contains(song.instruments)
      {
         bar.tell("\(song.instruments) is not in the manifest: choose its instrument set")
         return
      }

      guard let player = sound_player ?? player_names.first else
      {
         bar.tell("The manifest has no players")
         return
      }

      let key = "song:\(AudioManifest.name(of: song.name))"
      let options = bar.options
      var sound = PreviewSound(song: key, player: player)
      sound.code = song.code
      sound.instruments = song.instruments
      sound.priority = song.priority
      bar.start(key, { [sound] in try Listening.play(copy, sound, options) })
   }

   private func move_playhead(_ seconds: Double?)
   {
      guard let seconds, let heard = bar.result, let notes else
      {
         roll.mark(nil)
         return
      }

      roll.mark(PlayedTime.tick(at: PlayedTime.frame(at: seconds, in: heard), in: notes))
   }

   private func add()
   {
      if path.isEmpty || name.isEmpty
      {
         set { message = "Choose a MIDI file and a name first" }
         return
      }

      change("Import a song")
      {
         let placing = Songs.Placing(is_midi: form == MidiPanel.MIDI_FORM, player: sound_player,
                                     sound_name: sound_name.isEmpty ? nil : sound_name, replaces: replaces)
         let made = try Songs.add($0, from: path, name: name, Songs.options(options_line), placing)
         let place = made.sound.map { " as sound \($0) on \(sound_player ?? "")" } ?? ""
         message = "Added \(made.key) (\(form) form)\(place)"
      }
   }
}
