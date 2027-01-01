import Foundation

/// The Songs tab: a song's tracks with mute and solo, its notes, its commands, its tempo and its header. A song plays
/// as it is now, unsaved changes included.
final class SongsPanel: AudioPanel
{
   /// The keys of the tab's controls and views.
   private enum View
   {
      static let TIMELINE = "timeline"
      static let COMMANDS = "commands"
      static let TEMPO = "tempo"
      static let STATE = "state"
      static let OUTPUT = "output"
   }

   private static let TABS = [
      Tabs.Tab(View.TIMELINE, "Timeline"), Tabs.Tab(View.COMMANDS, "Commands"), Tabs.Tab(View.TEMPO, "Tempo"),
      Tabs.Tab(View.STATE, "Player state"), Tabs.Tab(View.OUTPUT, "Output")]
   private static let TEXT_ENDING = "cseq"
   private static let MUTE_COLUMN = 4
   private static let SONG_HEIGHT = 380.0
   private static let LANES_HEIGHT = 220.0
   private static let WIDE_COLUMN = 110.0
   private static let NOTHING_HEARD = "Render to see the output"
   private static let ALL_TRACKS = "All tracks (text form)"

   private let roll = PianoRoll()
   private let lanes = ChannelLanes()
   private let wave = Waveform(NOTHING_HEARD)
   private lazy var bar = ListeningBar("song", button: "Render", tip: "Render the song as the game plays it") {
      [weak self] in self?.render()
   }

   private var filter = ""
   private var chosen: String?
   private var player: String?
   private var tab = View.TIMELINE

   /// The track whose commands are shown, or nil for the text form of all.
   private var commands_of: Int?
   private var muted: Set<Int> = []
   private var alone: Set<Int> = []

   /// The song that is shown and the manifest it was read from.
   private var made_for: (key: String, revision: Int)?
   private var song: SongView?
   private var problem: String?

   /// What was heard of the picked song, and the frame that is shown.
   private var heard: SoundRender?
   private var shown_frame: Int?

   override init(_ page: AudioPage)
   {
      super.init(page)
      roll.picked = { [weak self] in self?.pick(tick: $0) }
      lanes.picked = { [weak self] in self?.show(frame: $0) }
      bar.moved = { [weak self] in self?.move_playhead($0) }
   }

   override var id: String { "audio_songs" }
   override var title: String { "Songs" }
   override var bars: [ListeningBar] { [bar] }
   override var inner_panels: [Panel] { [bar, roll, lanes, wave] }

   private var shown_songs: [String]
   {
      let wanted = filter.trimmingCharacters(in: .whitespaces)
      return keys("song").filter { wanted.isEmpty || $0.range(of: wanted, options: .caseInsensitive) != nil }
   }

   private var key: String? { picked(shown_songs, chosen) }

   /// The tracks that are not heard.
   private var silent: Set<Int> { SongView.silent_tracks(song?.tracks.count ?? 0, alone: alone, muted: muted) }

   override func reset()
   {
      super.reset()
      (chosen, player, made_for, song, problem) = (nil, nil, nil, nil, nil)
      forget_sound()
      follow()
   }

   /// Reads the picked song again when it or the manifest changed.
   override func follow()
   {
      guard let key, let document else
      {
         if made_for != nil
         {
            (made_for, song, problem) = (nil, nil, nil)
            forget_sound()
         }

         return
      }

      if let made_for, made_for == (key, document.revision)
      {
         return
      }

      if made_for?.key != key
      {
         forget_sound()
         player = nil
      }

      made_for = (key, document.revision)

      do
      {
         song = try SongView(document, key)
         problem = nil
      }
      catch
      {
         song = nil
         problem = words(for: error)
      }

      let count = song?.tracks.count ?? 0
      commands_of = commands_of.flatMap { $0 < count ? $0 : nil }
      roll.show(song)
      roll.mute(silent)
   }

   override func view() -> Node
   {
      let songs = Node.column(
         .text("Filter", filter, placeholder: "Part of a name") { [weak self] in self?.pick(filter: $0) },
         list("songs", shown_songs, key) { [weak self] in self?.pick(song: $0) },
         .button("Export text form...") { [weak self] in self?.export() }
            .with(tip: "Write the song's .\(SongsPanel.TEXT_ENDING) text form", enabled: song != nil))
      let details = Node.column(header, .label(description).with(key: Key.INFO), tracks.with(fills: true),
                                Node(.embedded(bar)))
      let views = Tabs(SongsPanel.TABS, selected: tab, content: tab_content.with(key: tab, fills: true)) {
         [weak self] tab in self?.set { self?.tab = tab }
      }
      return .split(is_horizontal: true, songs.with(width: AudioPanel.LIST_WIDTH),
                    .split(is_horizontal: false, details.with(height: SongsPanel.SONG_HEIGHT),
                           Node(.tabs(views)).with(key: Key.VIEWS, fills: true)).with(fills: true))
   }

   private func pick(filter: String)
   {
      self.filter = filter
      follow()
      refresh()
   }

   private func pick(song: String)
   {
      chosen = song
      follow()
      refresh()
   }

   private func forget_sound()
   {
      muted = []
      alone = []
      shown_frame = nil
      heard = nil
      lanes.show(nil)
      wave.clear(SongsPanel.NOTHING_HEARD)
      roll.show(nil)
   }

   // -- the song -----------------------------------------------------------------------------------------------------

   private var header: Node
   {
      let entry = entry(key)
      let is_open = entry != nil
      let reverb = entry?.integer("reverb")
      return .column(
         .row(.choice("Instruments", keys("instruments"), entry?.text("instruments")) { [weak self] in
                 self?.change("instruments", .string($0))
              }.with(enabled: is_open, width: AudioPanel.CHOICE_WIDTH),
              .choice("Play on", player_names, shown_player) { [weak self] name in
                 self?.set { self?.player = name }
              }.with(tip: "The player the preview plays the song on (its track count and order)", enabled: is_open,
                     width: AudioPanel.CHOICE_WIDTH)),
         .row(.number("Priority", entry?.integer("priority") ?? 0, 0...AudioFormat.PRIORITY_MAX) { [weak self] in
                 self?.change("priority", .int($0))
              }.with(enabled: is_open),
              .check("Sets the reverb", reverb != nil) { [weak self] in
                 self?.change("reverb", $0 ? .int(0) : .null)
              }.with(tip: "Without it, the reverb stays as the song before left it", enabled: is_open),
              .number("Reverb", reverb ?? 0, 0...AudioFormat.REVERB_MAX) { [weak self] in
                 self?.change("reverb", .int($0))
              }.with(enabled: reverb != nil)))
   }

   private var shown_player: String?
   {
      if let player, player_names.contains(player)
      {
         return player
      }

      return document.flatMap { document in key.flatMap { try? Listening.player(of: $0, document) } }
   }

   private var description: String
   {
      guard let song, let entry = entry(key) else
      {
         return problem ?? "No song"
      }

      let form = ["data", "asm", "midi"].first { entry.has($0) } ?? "?"
      let how = song.end_frame.map { "ends on frame \($0) (\(SongsPanel.seconds($0)) s)" }
         ?? "loops (plays until stopped)"
      return "\(song.tracks.count) tracks, \(song.code.data.count) bytes (\(form) form), \(song.length) ticks, \(how); "
         + "\(song.tempo.count) tempo changes"
   }

   private static func seconds(_ frame: Int) -> String
   {
      return String(format: "%.2f", Double(frame) / SongView.FRAMES_PER_SECOND)
   }

   private var tracks: Node
   {
      let columns = [
         DataTable.Column("Track"), DataTable.Column("Notes"),
         DataTable.Column("Programs", width: SongsPanel.WIDE_COLUMN),
         DataTable.Column("End", width: SongsPanel.WIDE_COLUMN), DataTable.Column("Mute", .check),
         DataTable.Column("Solo", .check)]
      let rows = (song?.tracks ?? []).map { track in
         let programs = track.programs.map { String($0) }.joined(separator: ", ")
         return [DataTable.Cell("Track \(track.index)", swatch: SoundColors.track(track.index).color),
                 DataTable.Cell(String(track.notes.count)), DataTable.Cell(programs.isEmpty ? "-" : programs),
                 DataTable.Cell(SongsPanel.end(of: track)), DataTable.Cell(ticked: muted.contains(track.index)),
                 DataTable.Cell(ticked: alone.contains(track.index))]
      }
      return Node(.table(DataTable(columns, rows, commit: { [weak self] in self?.tick(track: $0, column: $1, $2) })))
         .with(key: "tracks")
   }

   private static func end(of track: TrackView) -> String
   {
      if let error = track.error
      {
         return error
      }

      return track.end_tick.map { "end \($0)" } ?? track.loop_tick.map { "loops at \($0)" } ?? "runs on"
   }

   private func tick(track: Int, column: Int, _ text: String)
   {
      let is_mute = column == SongsPanel.MUTE_COLUMN
      let changed = Set([track])
      let tracks = is_mute ? muted : alone
      let made = text == DataTable.TICKED ? tracks.union(changed) : tracks.subtracting(changed)
      muted = is_mute ? made : muted
      alone = is_mute ? alone : made
      roll.mute(silent)
      refresh()

      if bar.result != nil
      {
         say("Render again to hear the change")
      }
   }

   private func change(_ field: String, _ value: Json)
   {
      if let key, let entry = entry(key), entry[field] != value
      {
         change("Change \(key)") { try Songs.set_field($0, key, field, value) }
      }
   }

   private func export()
   {
      guard let song, let key else
      {
         return
      }

      let ending = SongsPanel.TEXT_ENDING
      let question = FileQuestion("Export text form", [ending], name: "\(AudioManifest.file_stem(key)).\(ending)")

      if let path = host.save_file(question)
      {
         attempt("Export text form")
         {
            try Files.write(path, Array(SongCode.disassemble(song.code).utf8))
            say("Wrote \(path)")
         }
      }
   }

   // -- its views ----------------------------------------------------------------------------------------------------

   private var tab_content: Node
   {
      switch tab
      {
         case View.COMMANDS:
            return commands

         case View.TEMPO:
            return tempo

         case View.STATE:
            return state

         case View.OUTPUT:
            return .column(Node(.embedded(wave)))

         default:
            return Node(.embedded(roll))
      }
   }

   private var commands: Node
   {
      let tracks = song?.tracks.map { "Track \($0.index) (commands with ticks)" } ?? []
      let choice = Choice(label: "Show", options: [SongsPanel.ALL_TRACKS] + tracks,
                          selected: commands_of.map { $0 + 1 } ?? 0) { [weak self] index in
         self?.set { self?.commands_of = index == 0 ? nil : index - 1 }
      }
      let listing = song.map { song in
         commands_of.map { song.listing($0).joined(separator: "\n") } ?? SongCode.disassemble(song.code)
      }
      return .column(Node(.choice(choice)), text("listing", listing ?? ""))
   }

   private var tempo: Node
   {
      let columns = ["Tick", "Frame", "Seconds", "Track", "TEMPO"].map { DataTable.Column($0) }
      let rows = song.map { song in
         song.tempo.map { change in
            let frame = song.frame(of: change.tick)
            return [String(change.tick), String(frame), SongsPanel.seconds(frame), String(change.track),
                    String(change.tempo)].map { DataTable.Cell($0) }
         }
      }
      return Node(.table(DataTable(columns, rows ?? [])))
   }

   private var state: Node
   {
      let columns = ["Channel", "Player", "Track", "Key", "Velocity", "Priority", "Envelope", "Status"].map {
         DataTable.Column($0)
      }
      var text = "Click a frame"
      var rows: [[DataTable.Cell]] = []

      if let heard, let shown_frame, heard.frames.indices.contains(shown_frame)
      {
         let used = heard.frames[shown_frame].channels.filter { $0.track != 0 }
         text = "Frame \(shown_frame + 1): \(used.filter(\.is_on).count) channels sounding, "
            + "\(heard.tracks_running(shown_frame)) tracks running"
         rows = used.map { row(of: $0, heard) }
      }

      return .split(is_horizontal: false, Node(.embedded(lanes)).with(height: SongsPanel.LANES_HEIGHT),
                    .column(.label(text).with(key: "frame"),
                            Node(.table(DataTable(columns, rows))).with(key: "channels", fills: true))
                       .with(fills: true))
   }

   private func row(of channel: ChannelState, _ heard: SoundRender) -> [DataTable.Cell]
   {
      let (owner, track) = heard.owners[channel.track - 1]
      let names = player_names
      return [String(channel.index), names.indices.contains(owner) ? names[owner] : "clip", String(track),
              SongCommands.key_name(channel.key), String(channel.velocity), String(channel.priority),
              String(channel.level), channel.is_on ? "on" : "idle"].map { DataTable.Cell($0) }
   }

   // -- listening ----------------------------------------------------------------------------------------------------

   private func render()
   {
      guard let key, let copy = try? document?.snapshot() else
      {
         return
      }

      guard let player = shown_player else
      {
         bar.tell("The manifest has no players")
         return
      }

      let options = bar.options
      var sound = PreviewSound(song: key, player: player)
      sound.muted = silent
      bar.start(key, { try Listening.play(copy, sound, options) }) { [weak self] made in
         // The song may no longer be the one that is shown.
         if let self, self.key == key
         {
            self.heard = made
            self.wave.show(made)
            self.shown_frame = nil
            self.lanes.show(made, player: self.player_names.firstIndex(of: player) ?? 0)
            self.refresh()
         }
      }
   }

   private func move_playhead(_ seconds: Double?)
   {
      guard let seconds, let heard, let song else
      {
         roll.mark(nil)
         wave.move_playhead(nil)
         return
      }

      let frame = PlayedTime.frame(at: seconds, in: heard)
      roll.mark(PlayedTime.tick(at: frame, in: song))
      lanes.mark(frame)
      wave.move_playhead(seconds / heard.seconds)
   }

   private func pick(tick: Int)
   {
      roll.mark(tick)

      if let heard, let song
      {
         show(frame: min(PlayedTime.frame(of: tick, in: song), heard.frames.count - 1))
      }
   }

   private func show(frame: Int)
   {
      if heard?.frames.indices.contains(frame) == true
      {
         shown_frame = frame
         lanes.mark(frame)
         refresh()
      }
   }
}
