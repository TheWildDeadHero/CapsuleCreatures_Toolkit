/// The Instruments tab: the instrument sets, each set's voices, a voice's fields with its envelope, the keys of a key
/// split or a drum set, and the windows that sets read from the voice banks. A voice of a bank belongs to every set
/// whose window covers it; the form names the sets a change reaches.
final class InstrumentsPanel: AudioPanel
{
   /// The keys of the tab's views.
   private enum View
   {
      static let VOICE = "voice"
      static let SPLIT = "split"
      static let DRUMS = "drums"
      static let BANKS = "banks"
   }

   private static let TABS = [
      Tabs.Tab(View.VOICE, "Voice"), Tabs.Tab(View.SPLIT, "Key split"), Tabs.Tab(View.DRUMS, "Drum set"),
      Tabs.Tab(View.BANKS, "Bank windows")]

   /// Kinds of voices with a view of their own.
   private static let NO_VOICE = "none"
   private static let SAMPLE = "sample"
   private static let SPLIT = "split"
   private static let DRUMS = "drums"

   private static let START_HELD = 30
   private static let HELD = 1...600
   private static let OFFSETS = 0...Int(UInt16.max)
   private static let FIELDS_IN_A_ROW = 3
   private static let WINDOW_WIDTH = 430.0
   private static let VOICE_COLUMN_WIDTH = 200.0
   private static let OVERLAPS_HEIGHT = 140.0

   private lazy var bar = ListeningBar("instrument", button: "Play note",
                                       tip: "Play this key of the voice for the frames held above",
                                       plays_at_once: true) { [weak self] in self?.play() }

   private var chosen_set: String?
   private var chosen_index = 0
   private var tab = View.VOICE
   private var new_name = ""
   private var new_offset = 0
   private var shows_padding = false
   private var added_kind = AudioFormat.VOICE_KINDS[0]
   private var held = START_HELD
   private var played_key = AudioFormat.BASE_KEY
   private var picked_keys: ClosedRange<Int>?
   private var entry_value = 0

   override init(_ page: AudioPage)
   {
      super.init(page)
      bar.extra = { [weak self] in
         guard let self else
         {
            return []
         }

         return [.number("Key", self.played_key, 0...AudioFormat.KEY_MAX) { key in
            self.played_key = key
            self.bar.refresh()
         }]
      }
   }

   override var id: String { "audio_instruments" }
   override var title: String { "Instruments" }
   override var bars: [ListeningBar] { [bar] }
   override var inner_panels: [Panel] { [bar] }

   private var set: String? { picked(keys("instruments"), chosen_set) }

   private var set_entry: JsonObject? { entry(set) }

   /// Whether the picked set has its own voices instead of a window of a bank.
   private var has_own_voices: Bool { set_entry?.has("voices") == true }

   /// The programs of the set. A set that names a bank that isn't there has none: the list of problems says so.
   private var window: [SetEntry]
   {
      guard let document, let set, let found = try? InstrumentSets.window(document, set) else
      {
         return []
      }

      return found.filter { $0.voice != nil || shows_padding }
   }

   /// The picked program, or nil.
   private var program: Int?
   {
      let shown = window.map(\.index)
      return shown.contains(chosen_index) ? chosen_index : shown.first
   }

   private var voice: JsonObject?
   {
      guard let document, let set, let program else
      {
         return nil
      }

      return try? InstrumentSets.voice(document, set, program)
   }

   override func reset()
   {
      super.reset()
      chosen_set = nil
      chosen_index = 0
      picked_keys = nil
   }

   override func view() -> Node
   {
      let views = Tabs(InstrumentsPanel.TABS, selected: tab, content: tab_content.with(key: tab, fills: true)) {
         [weak self] tab in self?.show(tab: tab)
      }
      return .split(is_horizontal: true, sets.with(width: AudioPanel.LIST_WIDTH),
                    programs.with(width: InstrumentsPanel.WINDOW_WIDTH),
                    Node(.tabs(views)).with(key: Key.VIEWS, fills: true))
   }

   private var tab_content: Node
   {
      switch tab
      {
         case View.SPLIT:
            return key_split

         case View.DRUMS:
            return drum_set

         case View.BANKS:
            return bank_windows

         default:
            return voice_form
      }
   }

   private func show(tab: String)
   {
      self.tab = tab
      refresh()
   }

   private func pick(_ set: String, _ index: Int)
   {
      if set != self.set || index != program
      {
         picked_keys = nil
      }

      chosen_set = set
      chosen_index = index
      refresh()
   }

   // -- the sets -----------------------------------------------------------------------------------------------------

   private var sets: Node
   {
      let is_window = set_entry != nil && !has_own_voices
      let offset = is_window ? set_entry?.integer("offset") ?? 0 : new_offset
      return .column(
         .label("Instrument sets", .heading),
         list("sets", keys("instruments"), set) { [weak self] in self?.pick($0, 0) },
         .label(set_text).with(key: "set_info"),
         .number("Window at", offset, InstrumentsPanel.OFFSETS) { [weak self] in self?.move_window($0) }
            .with(tip: "The window's first voice in its bank"),
         .text("New name", new_name) { [weak self] name in
            self?.set_name(name)
         },
         .button("Add set (own voices)") { [weak self] in self?.add_set(has_voices: true) },
         .button("Add window of this bank") { [weak self] in self?.add_set(has_voices: false) }
            .with(tip: "A new set reading the selected set's bank from the offset above"),
         .button("Add bank") { [weak self] in self?.add_bank() })
   }

   private func set_name(_ name: String)
   {
      new_name = name.trimmingCharacters(in: .whitespaces)
      refresh()
   }

   private var set_text: String
   {
      guard let entry = set_entry else
      {
         return "No instrument set"
      }

      if has_own_voices
      {
         return "\(entry.array("voices")?.count ?? 0) voices of its own"
      }

      let bank = entry.text("bank") ?? ""
      return self.entry(bank).map { "Window of \(bank) (\($0.array("voices")?.count ?? 0) voices)" }
         ?? "no \(bank) in the manifest"
   }

   /// Moves the set's window; for a set with its own voices, only the start of the next new window.
   private func move_window(_ offset: Int)
   {
      new_offset = offset

      if let set, let entry = set_entry, !has_own_voices, entry.integer("offset") ?? 0 != offset
      {
         change("Move the window") { try InstrumentSets.set_offset($0, set, offset) }
      }
      else
      {
         refresh()
      }
   }

   private func add_set(has_voices: Bool)
   {
      let bank = has_voices ? nil : set_entry?.text("bank") ?? keys("bank").first

      if new_name.isEmpty
      {
         say("Type the new set's name first")
      }
      else if !has_voices && bank == nil
      {
         say("There is no bank: add one first")
      }
      else
      {
         let shown_offset = has_own_voices ? new_offset : set_entry?.integer("offset") ?? new_offset
         change("Add an instrument set")
         {
            chosen_set = try InstrumentSets.add($0, new_name, bank: bank, offset: has_voices ? 0 : shown_offset)
            chosen_index = 0
            picked_keys = nil
            new_name = ""
         }
      }
   }

   private func add_bank()
   {
      if new_name.isEmpty
      {
         say("Type the new bank's name first")
         return
      }

      change("Add a bank")
      {
         _ = try InstrumentSets.add_bank($0, new_name)
         new_name = ""
      }
   }

   // -- the voices of a set ------------------------------------------------------------------------------------------

   private var programs: Node
   {
      let lines = window
      let columns = [
         DataTable.Column("Program"), DataTable.Column("Kind"),
         DataTable.Column("Voice", width: InstrumentsPanel.VOICE_COLUMN_WIDTH), DataTable.Column("Also in")]
      let rows = lines.map { line in
         [String(line.index), line.voice.map { $0.text("kind") ?? "?" } ?? "-", VoiceFields.summary(line.voice),
          readers(line).filter { $0 != set }.joined(separator: ", ")].map { DataTable.Cell($0) }
      }
      let table = DataTable(columns, rows, selected: lines.firstIndex { $0.index == program }, select: {
         [weak self] row in
         if let self, let set = self.set
         {
            self.pick(set, lines[row].index)
         }
      })
      return .column(
         Node(.table(table)).with(key: "window", fills: true),
         .check("Show entries past the bank (none voices)", shows_padding) { [weak self] shows in
            self?.shows_padding = shows
            self?.refresh()
         },
         .row(.button("Append voice") { [weak self] in self?.append() }
                 .with(tip: "Append a voice of this kind to the set's voices or its bank", enabled: set_entry != nil),
              .choice("New voice's kind", AudioFormat.VOICE_KINDS, added_kind) { [weak self] kind in
                 self?.added_kind = kind
                 self?.refresh()
              }))
   }

   /// The sets that a change of an entry's voice reaches.
   private func readers(_ line: SetEntry) -> [String]
   {
      guard let document, let position = line.position else
      {
         return []
      }

      return InstrumentSets.sets(document, with: line.container, position)
   }

   private func append()
   {
      if let set, let entry = set_entry
      {
         let container = has_own_voices ? set : entry.text("bank") ?? ""
         change("Append a voice")
         {
            _ = try InstrumentSets.append_voice($0, container, VoiceFields.create($0, added_kind))
         }
      }
   }

   // -- one voice ----------------------------------------------------------------------------------------------------

   private var voice_form: Node
   {
      let voice = voice
      let kind = voice?.text("kind")
      let has_envelope = kind == InstrumentsPanel.SAMPLE || kind.map(AudioFormat.TONE_KINDS.contains) == true
      let envelope = voice.flatMap { has_envelope ? Envelope($0, held: held) : nil }
      let fields = voice.map { voice in VoiceFields.of(kind ?? "").map { field($0, voice) } } ?? []
      let rows = stride(from: 0, to: fields.count, by: InstrumentsPanel.FIELDS_IN_A_ROW).map {
         Node.row(Array(fields[$0..<min($0 + InstrumentsPanel.FIELDS_IN_A_ROW, fields.count)]))
      }
      let above: [Node] = [
         .label(voice_text).with(key: "voice_info"),
         .choice("Kind", AudioFormat.VOICE_KINDS, kind) { [weak self] in self?.change_kind($0) }
            .with(enabled: voice != nil, width: AudioPanel.CHOICE_WIDTH)]
      let below: [Node] = [
         .label("Envelope (level per frame; dashed: the note's end)"),
         Node(.picture(PixelPicture(SoundPictures.envelope(envelope, held: held)))).with(key: "envelope"),
         .number("Frames held", held, InstrumentsPanel.HELD) { [weak self] frames in
            self?.held = frames
            self?.refresh()
         },
         Node(.embedded(bar))]
      return .scroll(.column(above + rows + below))
   }

   private var voice_text: String
   {
      guard let set, let program else
      {
         return "No voice selected"
      }

      guard let line = window.first(where: { $0.index == program }), let position = line.position else
      {
         return "No voice: past the bank's end (a none voice)"
      }

      return "Program \(program) of \(set): \(line.container) voice \(position); a change reaches "
         + readers(line).joined(separator: ", ")
   }

   private func field(_ field: VoiceField, _ voice: JsonObject) -> Node
   {
      let label = String(field.name.map { $0 == "_" ? " " : $0 })
      let name = field.name

      if field.is_flag
      {
         return .check(label, voice[name].flag == true) { [weak self] in self?.change(name, .bool($0)) }
      }

      if let kind = field.kind
      {
         return .choice(label, keys(kind), voice.text(name)) { [weak self] in self?.change(name, .string($0)) }
            .with(width: AudioPanel.CHOICE_WIDTH)
      }

      let is_key = name == "key"
      let tip = "The voice's base key (sampled: the key playing the sample at its rate; drums: the key the drum " +
         "plays at)"
      let value = voice.integer(name) ?? (is_key ? AudioFormat.BASE_KEY : 0)
      return .number(label, value, 0...field.high) { [weak self] in self?.change(name, .int($0)) }
         .with(tip: is_key ? tip : nil)
   }

   private func change(_ field: String, _ value: Json)
   {
      if let set, let program, let voice, voice[field] != value
      {
         change("Change the voice") { try InstrumentSets.set_field($0, set, program, field, value) }
      }
   }

   private func change_kind(_ kind: String)
   {
      if let set, let program, let voice, voice.text("kind") != kind
      {
         change("Change the voice's kind")
         {
            try InstrumentSets.set_voice($0, set, program, VoiceFields.create($0, kind, like: voice))
         }
      }
   }

   private func play()
   {
      guard let voice, voice.text("kind") != InstrumentsPanel.NO_VOICE, let copy = try? document?.snapshot() else
      {
         bar.tell("Select a voice that plays")
         return
      }

      let (key, frames, options, played) = (played_key, held, bar.options, voice.copy())
      bar.start("\(voice.text("kind") ?? "") at \(SongCommands.key_name(key))") {
         try Listening.note(copy, played, key: key, held: frames, options)
      }
   }

   // -- key splits and drum sets -------------------------------------------------------------------------------------

   private var key_split: Node
   {
      let voice = voice?.text("kind") == InstrumentsPanel.SPLIT ? voice : nil
      let keymap = voice?.text("keymap")
      let entries = entry(keymap)?.array("entries")
      let runs = split_runs(entries == nil ? nil : voice)
      let text = entries == nil ? "Select a split voice (a key split: a keymap picks a voice of a set per key)"
         : "\(keymap ?? "") picks a voice of \(voice?.text("instruments") ?? "") per key; it plays at the note's key"
      let range = picked_keys.map {
         "Keys \(SongCommands.key_name($0.lowerBound))-\(SongCommands.key_name($0.upperBound)) "
            + "(\($0.lowerBound)-\($0.upperBound))"
      }
      var strip = PixelPicture(SoundPictures.keys(entries, picked: picked_keys))
      strip.on_event = { [weak self] in self?.follow($0, entries) }
      let columns = [
         DataTable.Column("Keys"), DataTable.Column("Entry"),
         DataTable.Column("Plays", width: InstrumentsPanel.VOICE_COLUMN_WIDTH)]
      let rows = runs.map { keys, voice in
         [DataTable.Cell("\(SongCommands.key_name(keys.first))-\(SongCommands.key_name(keys.last))"),
          DataTable.Cell(String(keys.entry)), DataTable.Cell(VoiceFields.summary(voice))]
      }
      let table = DataTable(columns, rows, selected: runs.firstIndex { $0.keys.first...$0.keys.last == picked_keys }) {
         [weak self] in self?.pick_keys(runs[$0].keys.first...runs[$0].keys.last, entries)
      }
      return .column(
         .label(text).with(key: "split_info"),
         .scroll(Node(.picture(strip)).with(
            key: "keys", tip: "Click a key; right-click another to pick all keys between them")),
         .row(.label(range ?? "Click a key; right-click another for a range").with(key: "key_range", fills: true),
              .number("Entry", entry_value, 0...AudioFormat.BYTE_MAX) { [weak self] entry in
                 self?.entry_value = entry
                 self?.refresh()
              },
              .button("Set keys") { [weak self] in self?.set_keys(keymap) }
                 .with(tip: "Give the selected keys this entry of the split's instrument set")),
         Node(.table(table)).with(key: "split_table", fills: true))
   }

   private func split_runs(_ voice: JsonObject?) -> [(keys: KeyRange, voice: JsonObject?)]
   {
      guard let document, let voice else
      {
         return []
      }

      return (try? Keymaps.split(document, voice)) ?? []
   }

   private func follow(_ event: PixelPicture.Event, _ entries: JsonArray?)
   {
      guard case .press(let button, let x, _) = event, x >= 0, x / SoundPictures.KEY_WIDTH < AudioFormat.KEYS else
      {
         return
      }

      let key = x / SoundPictures.KEY_WIDTH
      let other = button == .right ? picked_keys?.lowerBound ?? key : key
      pick_keys(min(other, key)...max(other, key), entries)
   }

   private func pick_keys(_ keys: ClosedRange<Int>, _ entries: JsonArray?)
   {
      picked_keys = keys

      if let entries, entries.items.indices.contains(keys.lowerBound)
      {
         entry_value = entries[keys.lowerBound].integer ?? entry_value
      }

      refresh()
   }

   private func set_keys(_ keymap: String?)
   {
      guard let keymap else
      {
         say("Select a split voice first")
         return
      }

      guard let keys = picked_keys else
      {
         say("Select keys on the strip first")
         return
      }

      change("Set keys")
      {
         try Keymaps.set_range($0, keymap, first: keys.lowerBound, last: keys.upperBound, entry: entry_value)
      }
   }

   private var drum_set: Node
   {
      let drums = voice?.text("kind") == InstrumentsPanel.DRUMS ? voice?.text("instruments") : nil
      let played = drum_voices(drums)
      let text = drums.map { "\($0): \(played.count) keys play a voice (double-click one to edit it)" }
         ?? "Select a drum set voice (each key plays its own voice of the set, at that voice's key and pan)"
      let columns = [
         DataTable.Column("Key"), DataTable.Column("Name"),
         DataTable.Column("Voice", width: InstrumentsPanel.VOICE_COLUMN_WIDTH)]
      let rows = played.map { line in
         [String(line.index), SongCommands.key_name(line.index), VoiceFields.summary(line.voice)].map {
            DataTable.Cell($0)
         }
      }
      let table = DataTable(columns, rows, activate: { [weak self] row in
         self?.shows_padding = true
         self?.tab = View.VOICE
         self?.pick(drums ?? "", played[row].index)
      })
      return .column(.label(text).with(key: "drum_info"),
                     Node(.table(table)).with(key: "drum_table", fills: true))
   }

   private func drum_voices(_ set: String?) -> [SetEntry]
   {
      guard let document, let set, let found = try? InstrumentSets.window(document, set) else
      {
         return []
      }

      return found.filter { ($0.voice?.text("kind") ?? InstrumentsPanel.NO_VOICE) != InstrumentsPanel.NO_VOICE }
   }

   // -- the banks ----------------------------------------------------------------------------------------------------

   private var bank_windows: Node
   {
      let banks = document.map(InstrumentSets.banks) ?? []
      let lines = banks.flatMap { bank in
         bank.overlaps.map {
            "\(bank.key): \($0.one) and \($0.other) share \($0.shared) voices (a program past one set's voices reads "
               + "the other's)"
         }
      }
      let picture = PixelPicture(SoundPictures.banks(banks, current: set))
      return .split(is_horizontal: false,
                    .scroll(Node(.picture(picture)).with(key: "banks")).with(fills: true),
                    text("overlaps", lines.isEmpty ? "No windows overlap" : lines.joined(separator: "\n"))
                       .with(height: InstrumentsPanel.OVERLAPS_HEIGHT))
   }
}
