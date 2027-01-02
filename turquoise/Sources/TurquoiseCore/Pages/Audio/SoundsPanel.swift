import Foundation

/// The Sound effects tab: the song table, the players and the mixer; two sounds at once, to see which channels one
/// takes from the other; and the clips.
final class SoundsPanel: AudioPanel
{
   /// The keys of the tab's views.
   private enum View
   {
      static let TABLE = "table"
      static let PAIR = "pair"
      static let CLIPS = "clips"
   }

   private static let TABS = [
      Tabs.Tab(View.TABLE, "Song table and players"), Tabs.Tab(View.PAIR, "Two sounds at once"),
      Tabs.Tab(View.CLIPS, "Clips")]
   private static let EMPTY_SONG = "(none: the empty song)"
   private static let NAME_COLUMN = 0
   private static let TRACKS_COLUMN = 1
   private static let DELAYS = 0...600
   private static let FRAMES = 1...3600
   private static let SONG_WIDTH = 210.0
   private static let PLAYERS_WIDTH = 400.0
   private static let OUTCOME_HEIGHT = 200.0

   /// A clip's numbers: the name, the range and where it is kept.
   private static let CLIP_FIELDS:
      [(name: String, range: ClosedRange<Int>, place: WritableKeyPath<ClipOptions, Int>)] = [
      ("Volume", 0...Int(Int8.max), \.volume), ("Pan", ClipOptions.PANS, \.pan),
      ("Pitch", Int(Int16.min)...Int(Int16.max), \.pitch), ("Hold", 0...Int(UInt16.max), \.hold),
      ("Release", 0...AudioFormat.BYTE_MAX, \.release), ("Chorus", 0...AudioFormat.BYTE_MAX, \.chorus),
      ("Priority", 0...AudioFormat.PRIORITY_MAX, \.priority)]

   private let chart = PriorityChart()
   private lazy var bar = ListeningBar("sound", button: "Play sound",
                                       tip: "Play the sound that is picked on its player", plays_at_once: true) {
      [weak self] in self?.play_picked()
   }
   private lazy var pair_bar = ListeningBar("sounds", button: "Preview",
                                            tip: "Play both sounds and show which channels each has",
                                            has_choices: false) { [weak self] in self?.play_pair() }
   private lazy var clip_bar = ListeningBar("clip", button: "Play clip",
                                            tip: "Play the clip that is picked with these numbers",
                                            plays_at_once: true) { [weak self] in self?.play_clip() }

   private var tab = View.TABLE

   /// The picked sound, and the fields as they are typed.
   private var chosen = 0
   private var song: String?
   private var player: String?
   private var name = ""

   /// The sound and the manifest the fields were filled from.
   private var made_for: (number: Int, revision: Int)?
   private var plays_saved = false
   private var new_player = ""

   private var first = 0
   private var second = 0
   private var delay = 1
   private var frames = SoundPair.DEFAULT_FRAMES
   private var outcome = ""

   private var chosen_clip = 0
   private var clip = ClipOptions()

   override init(_ page: AudioPage)
   {
      super.init(page)
      bar.extra = { [weak self] in
         guard let self else
         {
            return []
         }

         return [.check("Whole saved table", self.plays_saved) { saved in
            self.plays_saved = saved
            self.bar.refresh()
         }.with(tip: "Play from the table as saved, instead of the editor's current data")]
      }
   }

   override var id: String { "audio_sounds" }
   override var title: String { "Sound effects" }
   override var bars: [ListeningBar] { [bar, pair_bar, clip_bar] }
   override var inner_panels: [Panel] { [bar, pair_bar, clip_bar, chart] }

   private var sounds: [SoundRow] { document.map(SoundTable.sounds) ?? [] }

   private var clips: [JsonObject] { document?.data.objects("clips") ?? [] }

   override func reset()
   {
      super.reset()
      (chosen, first, second, chosen_clip) = (0, 0, 0, 0)
      (song, player, name, made_for) = (nil, nil, "", nil)
      outcome = ""
      chart.show(nil)
      follow()
   }

   /// Fills the fields from the picked sound when it or the manifest changed.
   override func follow()
   {
      let rows = sounds
      let last = max(rows.count - 1, 0)
      chosen = chosen <= last ? chosen : 0
      (first, second) = (min(first, last), min(second, last))
      chosen_clip = chosen_clip < clips.count ? chosen_clip : 0

      guard let document, !rows.isEmpty else
      {
         player = picked(player_names, player)
         return
      }

      if let made_for, made_for == (chosen, document.revision)
      {
         return
      }

      made_for = (chosen, document.revision)
      let row = rows[chosen]
      (song, player, name, first) = (row.song, row.player, row.name ?? "", chosen)
   }

   override func view() -> Node
   {
      let content: Node

      switch tab
      {
         case View.PAIR:
            content = two_sounds

         case View.CLIPS:
            content = clip_list

         default:
            content = .split(is_horizontal: true, song_table.with(fills: true),
                             players.with(width: SoundsPanel.PLAYERS_WIDTH))
      }

      let views = Tabs(SoundsPanel.TABS, selected: tab, content: content.with(key: tab, fills: true)) {
         [weak self] tab in
         self?.stop()
         self?.set { self?.tab = tab }
      }
      return Node(.tabs(views)).with(key: Key.VIEWS)
   }

   private func pick(_ number: Int)
   {
      chosen = number
      follow()
      refresh()
   }

   // -- the song table -----------------------------------------------------------------------------------------------

   private var song_table: Node
   {
      let rows = sounds
      let columns = [
         DataTable.Column("Sound"), DataTable.Column("Song", width: SoundsPanel.SONG_WIDTH), DataTable.Column("Player"),
         DataTable.Column("Name"), DataTable.Column("Priority"), DataTable.Column("Start check")]
      let cells = rows.map { row in
         [String(row.number), row.song ?? "(none)", row.player, row.name ?? "", String(row.priority),
          row.has_start_check ? "yes" : "no"].map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, cells, selected: rows.isEmpty ? nil : chosen,
                            select: { [weak self] in self?.pick($0) }, activate: { [weak self] in self?.play($0) })
      return .column(
         .label("Song table (double-click a sound to play it on its player)", .heading),
         Node(.table(table)).with(key: "sounds", fills: true),
         .row(.choice("Song", [SoundsPanel.EMPTY_SONG] + keys("song"), song ?? SoundsPanel.EMPTY_SONG) {
                 [weak self] key in self?.set { self?.song = key == SoundsPanel.EMPTY_SONG ? nil : key }
              }.with(width: AudioPanel.CHOICE_WIDTH),
              .choice("Player", player_names, player) { [weak self] name in self?.set { self?.player = name } },
              .text("Name", name, placeholder: "Optional") { [weak self] name in
                 self?.set { self?.name = name.trimmingCharacters(in: .whitespaces) }
              }.with(width: AudioPanel.CHOICE_WIDTH)),
         .row(.button("Apply") { [weak self] in self?.apply() }.with(tip: "Write the entry", enabled: !rows.isEmpty),
              .button("Add sound") { [weak self] in self?.add() }
                 .with(tip: "Append an entry with this song and player"),
              .button("Remove last") { [weak self] in self?.remove_last() }.with(enabled: !rows.isEmpty)),
         Node(.embedded(bar)))
   }

   private var typed_name: String? { name.isEmpty ? nil : name }

   private func apply()
   {
      if !sounds.isEmpty
      {
         change("Change sound \(chosen)")
         {
            try SoundTable.set($0, chosen, song: song, player: player ?? "", name: typed_name)
         }
      }
   }

   private func add()
   {
      change("Add a sound")
      {
         chosen = try SoundTable.add($0, song: song, player: player ?? "", name: typed_name)
         follow()
      }
   }

   private func remove_last()
   {
      if let last = sounds.last
      {
         change("Remove sound \(last.number)") { try SoundTable.remove($0, last.number) }
      }
   }

   private func play_picked() { play(chosen) }

   private func play(_ number: Int)
   {
      guard let document, sounds.indices.contains(number), let copy = try? document.snapshot() else
      {
         return
      }

      let (options, path, is_saved) = (bar.options, document.path, plays_saved)
      bar.start("sound \(number)") {
         try Listening.sound(is_saved ? AudioManifest.open(path) : copy, number, options)
      }
   }

   // -- players and mixer --------------------------------------------------------------------------------------------

   private var players: Node
   {
      let rows = sounds
      let entries = document.map(SoundTable.players) ?? []
      let total = document.map(SoundTable.track_total) ?? 0
      let columns = [
         DataTable.Column("Player", .text), DataTable.Column("Tracks", .text), DataTable.Column("Start check", .check),
         DataTable.Column("Sounds")]
      let cells = entries.enumerated().map { index, entry in
         [DataTable.Cell(entry.text("name") ?? ""), DataTable.Cell(String(entry.integer("tracks") ?? 0)),
          DataTable.Cell(ticked: entry["start_check"].flag == true),
          DataTable.Cell(String(rows.filter { $0.player_index == index }.count))]
      }
      let table = DataTable(columns, cells, commit: { [weak self] in self?.change_player($0, $1, $2) })
      return .column(
         .label("Players and mixer", .heading),
         Node(.table(table)).with(key: "players", fills: true),
         .row(.text("New player", new_player) { [weak self] name in
                 self?.set { self?.new_player = name.trimmingCharacters(in: .whitespaces) }
              }.with(fills: true),
              .button("Add player") { [weak self] in self?.add_player() }),
         .label("\(total) tracks of \(AudioFormat.ALL_TRACKS_MAX) with the clip players' \(AudioFormat.CLIP_TRACKS); "
                   + "players run in this order").with(key: "tracks_info"),
         mixer)
   }

   private var mixer: Node
   {
      let mixer = document?.data.child("mixer")
      let rates = AudioFormat.RATES.map { String($0) }
      return .column(
         .row(.choice("Rate (Hz)", rates, String(mixer?.integer("rate") ?? AudioFormat.DEFAULT_RATE)) { [weak self] in
                 self?.change_mixer("rate", .int(Int($0) ?? AudioFormat.DEFAULT_RATE))
              },
              .number("Sampled channels", mixer?.integer("channels") ?? AudioFormat.DEFAULT_CHANNELS,
                      AudioFormat.CHANNELS) { [weak self] in self?.change_mixer("channels", .int($0)) }),
         .row(.choice("Output at start", AudioFormat.OUTPUTS, mixer?.text("output") ?? AudioFormat.DEFAULT_OUTPUT) {
                 [weak self] in self?.change_mixer("output", .string($0))
              },
              .number("Master volume", mixer?.integer("master_volume") ?? AudioFormat.DEFAULT_MASTER_VOLUME,
                      0...AudioFormat.MASTER_VOLUME_MAX) { [weak self] in
                 self?.change_mixer("master_volume", .int($0))
              }))
   }

   private func change_player(_ row: Int, _ column: Int, _ text: String)
   {
      let typed = text.trimmingCharacters(in: .whitespaces)
      let tracks = Int(typed)

      if column == SoundsPanel.TRACKS_COLUMN && tracks == nil
      {
         say("The tracks are a number")
         refresh()
         return
      }

      change("Change a player")
      {
         switch column
         {
            case SoundsPanel.NAME_COLUMN:
               try SoundTable.change_player($0, row, name: typed)

            case SoundsPanel.TRACKS_COLUMN:
               try SoundTable.change_player($0, row, tracks: tracks)

            default:
               try SoundTable.change_player($0, row, start_check: text == DataTable.TICKED)
         }
      }
   }

   private func add_player()
   {
      if new_player.isEmpty
      {
         say("Type the new player's name first")
         return
      }

      change("Add a player")
      {
         _ = try SoundTable.add_player($0, name: new_player, tracks: 1, start_check: false)
         new_player = ""
      }
   }

   private func change_mixer(_ field: String, _ value: Json)
   {
      if let document, document.data.child("mixer")?[field] != value
      {
         change("Change the mixer") { try SoundTable.set_mixer($0, field, value) }
      }
   }

   // -- two sounds at once -------------------------------------------------------------------------------------------

   private var two_sounds: Node
   {
      let numbers = 0...max(sounds.count - 1, 0)
      return .column(
         .label("Priority and channel stealing: two sounds at once", .heading),
         .row(.number("First sound", first, numbers) { [weak self] value in self?.set { self?.first = value } },
              .number("then", second, numbers) { [weak self] value in self?.set { self?.second = value } },
              .number("after (frames)", delay, SoundsPanel.DELAYS) { [weak self] value in
                 self?.set { self?.delay = value }
              },
              .number("run (frames)", frames, SoundsPanel.FRAMES) { [weak self] value in
                 self?.set { self?.frames = value }
              }),
         Node(.embedded(pair_bar)),
         .split(is_horizontal: false, Node(.embedded(chart)).with(fills: true),
                text("outcome", outcome).with(height: SoundsPanel.OUTCOME_HEIGHT)).with(fills: true))
   }

   private func play_pair()
   {
      let rows = sounds

      guard rows.indices.contains(first), rows.indices.contains(second), let copy = try? document?.snapshot() else
      {
         return
      }

      let (one, other, delay, frames) = (rows[first], rows[second], delay, frames)
      var heard: SoundPair?
      pair_bar.start("two sounds", {
         let pair = try Listening.pair(copy, one.number, other.number, delay: delay, frames: frames)
         heard = pair
         return pair.render
      }) { [weak self] _ in
         if let self, let heard
         {
            self.chart.show(heard)
            self.outcome = ([SoundsPanel.line("first", one), SoundsPanel.line("second", other), ""] + heard.lines())
               .joined(separator: "\n")
            self.pair_bar.tell("\(heard.thefts.count) channels taken; the mix is ready to play")
            self.refresh()
         }
      }
   }

   private static func line(_ which: String, _ row: SoundRow) -> String
   {
      return "\(which): sound \(row.number) = \(row.song ?? "no song") on \(row.player) (priority \(row.priority))"
   }

   // -- clips --------------------------------------------------------------------------------------------------------

   private var clip_list: Node
   {
      let entries = clips.enumerated().map { index, entry in
         ListEntry(String(index), "\(index): \(entry.text("key") ?? "")", detail: SoundsPanel.words(for: entry))
      }
      let list = EntryList(entries, selected: entries.isEmpty ? nil : String(chosen_clip), activate: { [weak self] in
         self?.chosen_clip = Int($0) ?? 0
         self?.play_clip()
      }) { [weak self] picked in self?.set { self?.chosen_clip = Int(picked) ?? 0 } }
      let fields = SoundsPanel.CLIP_FIELDS.map { field in
         Node.number(field.name, clip[keyPath: field.place], field.range) { [weak self] value in
            self?.set { self?.clip[keyPath: field.place] = value }
         }
      }
      return .column(
         .label("Clips", .heading),
         .split(is_horizontal: true, Node(.list(list)).with(key: "clips", fills: true),
                .scroll(.column(fields)).with(width: AudioPanel.LIST_WIDTH)).with(fills: true),
         Node(.embedded(clip_bar)))
   }

   private static func words(for clip: JsonObject) -> String
   {
      return clip.text("reverse_of").map { "reverse of \($0)" } ?? VoiceFields.summary(clip.child("voice"))
   }

   private func play_clip()
   {
      guard clips.indices.contains(chosen_clip), let copy = try? document?.snapshot() else
      {
         return
      }

      let (number, clip, options) = (chosen_clip, clip, clip_bar.options)
      clip_bar.start("clip \(number)") { try Listening.clip(copy, number, clip, options) }
   }
}
