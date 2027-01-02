import Foundation

/// The Samples tab: each sample's header and wave, a note of it, and the import of WAV files, which shows the converted
/// wave before anything is added. A new sample's file is written when the manifest is saved.
final class SamplesPanel: AudioPanel
{
   /// A number that counts only while its box is ticked.
   private struct Optional
   {
      var is_used = false
      var value: Int

      var chosen: Int? { is_used ? value : nil }
   }

   private static let COUNTS = 0...Int(Int32.max)
   private static let LENGTHS = 1...Int(Int32.max)
   private static let PITCH_SCALE = 1024.0
   private static let TUNES = -1200.0...1200.0
   private static let SHOWN_USERS = 4
   private static let NO_SAMPLE = "No sample"
   private static let WAV_ENDING = "wav"

   private let wave = Waveform(NO_SAMPLE)
   private lazy var bar = ListeningBar("sample", button: "Render note",
                                       tip: "Render one note of the sample at the play key") { [weak self] in
      self?.play()
   }

   private var chosen: String?

   /// The sample whose wave is shown and the manifest it was read from.
   private var made_for: (key: String, revision: Int)?
   private var played_key = AudioFormat.BASE_KEY

   private var wav_path = ""
   private var name = ""
   private var format = AudioFormat.PLAIN_FORMAT
   private var lookahead = DpcmCode.LOOKAHEADS.lowerBound
   private var is_padded = true
   private var replaces = false
   private var loop = Optional(value: 0)
   private var length = Optional(value: 1)
   private var key = Optional(value: AudioFormat.BASE_KEY)

   /// Hundredths of a semitone, or nil.
   private var tune: Double?
   private var import_text = "Convert to preview the sample before it is added"

   override var id: String { "audio_samples" }
   override var title: String { "Samples" }
   override var bars: [ListeningBar] { [bar] }
   override var inner_panels: [Panel] { [bar, wave] }

   private var sample: String? { picked(keys("sample"), chosen) }

   override func reset()
   {
      super.reset()
      (chosen, made_for) = (nil, nil)
      wave.clear(SamplesPanel.NO_SAMPLE)
      follow()
   }

   /// Draws the wave again when the sample changed.
   override func follow()
   {
      guard let document, let sample else
      {
         made_for = nil
         wave.clear(SamplesPanel.NO_SAMPLE)
         return
      }

      if let made_for, made_for == (sample, document.revision)
      {
         return
      }

      made_for = (sample, document.revision)

      do
      {
         let entry = entry(sample)
         wave.show(levels: try Samples.levels(document, sample),
                   loop_start: entry?["loop"].flag == true ? entry?.integer("loop_start") ?? 0 : nil)
      }
      catch
      {
         wave.clear(words(for: error))
      }
   }

   override func view() -> Node
   {
      let samples = Node.column(.label("Samples", .heading),
                                list("samples", keys("sample"), sample) { [weak self] in self?.pick($0) })
      let details = Node.column(.label(description).with(key: Key.INFO), header, Node(.embedded(wave)),
                                Node(.embedded(bar)), .group("Import a WAV", import_form))
      return .split(is_horizontal: true, samples.with(width: AudioPanel.LIST_WIDTH), .scroll(details).with(fills: true))
   }

   private func pick(_ sample: String)
   {
      chosen = sample
      follow()
      refresh()
   }

   private static func hertz(_ pitch: Int) -> String { String(format: "%.1f", Double(pitch) / PITCH_SCALE) }

   // -- the sample ---------------------------------------------------------------------------------------------------

   private var description: String
   {
      guard let document, let sample, let entry = entry(sample) else
      {
         return SamplesPanel.NO_SAMPLE
      }

      let users = AudioManifest.references(document, sample)
      let data = entry.text("data") ?? ""
      let waits = document.pending_sounds[data] == nil ? "" : " (imported, saved with the manifest)"
      let some = users.prefix(SamplesPanel.SHOWN_USERS).joined(separator: ", ")
         + (users.count > SamplesPanel.SHOWN_USERS ? "..." : "")
      return "\(sample): \(entry.text("format") ?? AudioFormat.PLAIN_FORMAT), "
         + "\(SamplesPanel.hertz(entry.integer("pitch") ?? 0)) Hz at key \(AudioFormat.BASE_KEY), "
         + "\(entry.integer("length") ?? 0) samples, data \(data)\(waits); used by \(users.count) voices"
         + (users.isEmpty ? "" : " (\(some))")
   }

   private var header: Node
   {
      let entry = entry(sample)
      let is_open = entry != nil
      return .column(
         .row(.number("Pitch", entry?.integer("pitch") ?? 0, SamplesPanel.COUNTS) { [weak self] in
                 self?.change("pitch", .int($0))
              }.with(tip: "The playback rate in Hz x 1024 at key 60 (the base key)", enabled: is_open),
              .number("Play key", played_key, 0...AudioFormat.KEY_MAX) { [weak self] key in
                 self?.set { self?.played_key = key }
              }.with(tip: "The key that is played (60: the sample's own rate)")),
         .row(.check("Loop", entry?["loop"].flag == true) { [weak self] in self?.change("loop", .bool($0)) }
                 .with(enabled: is_open),
              .number("Loop start", entry?.integer("loop_start") ?? 0, SamplesPanel.COUNTS) { [weak self] in
                 self?.change("loop_start", .int($0))
              }.with(enabled: is_open),
              .number("Length", entry?.integer("length") ?? 1, SamplesPanel.LENGTHS) { [weak self] in
                 self?.change("length", .int($0))
              }.with(enabled: is_open)))
   }

   private func change(_ field: String, _ value: Json)
   {
      if let sample, let entry = entry(sample), entry[field] != value
      {
         change("Change \(sample)") { try Samples.set_field($0, sample, field, value) }
      }
   }

   private func play()
   {
      guard let sample, let copy = try? document?.snapshot() else
      {
         return
      }

      let full = Json.int(AudioFormat.BYTE_MAX)
      let voice = JsonObject([
         ("kind", "sample"), ("sample", .string(sample)), ("key", .int(AudioFormat.BASE_KEY)), ("attack", full),
         ("decay", 0), ("sustain", full), ("release", 0)])
      let (key, options) = (played_key, bar.options)
      bar.start(sample) { try Listening.note(copy, voice, key: key, held: Listening.NOTE_TICKS, options) }
   }

   // -- import -------------------------------------------------------------------------------------------------------

   private var import_form: Node
   {
      let is_compressed = format == AudioFormat.COMPRESSED_FORMAT
      return .column(
         .row(.text("WAV", wav_path, placeholder: "A WAV file (8/16/24/32-bit or float, mono)") { [weak self] path in
                 self?.set { self?.wav_path = path.trimmingCharacters(in: .whitespaces) }
              }.with(fills: true),
              .button("Browse...") { [weak self] in self?.browse() }),
         .row(.text("Name", name, placeholder: "Sample name") { [weak self] name in
                 self?.set { self?.name = name.trimmingCharacters(in: .whitespaces) }
              }.with(width: AudioPanel.CHOICE_WIDTH),
              .check("Replace a sample of that name", replaces) { [weak self] value in
                 self?.set { self?.replaces = value }
              }),
         .row(.choice("Format", AudioFormat.SAMPLE_FORMATS, format) { [weak self] value in
                 self?.set { self?.format = value }
              }.with(tip: "pcm8: a byte for each sample; dpcm4: compressed to about half"),
              .number("Lookahead", lookahead, DpcmCode.LOOKAHEADS) { [weak self] value in
                 self?.set { self?.lookahead = value }
              }.with(tip: "How far the compressor looks ahead: more sounds better and takes longer",
                     enabled: is_compressed),
              .check("Whole DPCM blocks", is_padded) { [weak self] value in
                 self?.set { self?.is_padded = value }
              }.with(enabled: is_compressed)),
         .row(optional("Loop from", loop, SamplesPanel.COUNTS) { [weak self] in self?.loop = $0 },
              optional("Length", length, SamplesPanel.LENGTHS) { [weak self] in self?.length = $0 },
              optional("Base key", key, 0...AudioFormat.KEY_MAX) { [weak self] in self?.key = $0 },
              .text("Tune", tune.map { String($0) } ?? "", placeholder: "none") { [weak self] in self?.set_tune($0) }
                 .with(tip: "Hundredths of a semitone, from -1200 to 1200; empty: the file's own tuning")),
         .row(.button("Convert") { [weak self] in self?.convert() }
                 .with(tip: "Convert the WAV and show it (nothing changes)"),
              .button("Import") { [weak self] in self?.add() }.with(tip: "Add the sample to the manifest"),
              .label(import_text).with(key: "import_info", fills: true)))
   }

   /// A number with a box that turns it on.
   private func optional(_ label: String, _ shown: Optional, _ range: ClosedRange<Int>,
                         _ put: @escaping (Optional) -> Void) -> Node
   {
      return .row(
         .check(label, shown.is_used) { [weak self] used in
            self?.set { put(Optional(is_used: used, value: shown.value)) }
         }.with(key: "use \(label)"),
         .number("", shown.value, range) { [weak self] value in
            self?.set { put(Optional(is_used: shown.is_used, value: value)) }
         }.with(key: "\(label) value", enabled: shown.is_used))
   }

   private func set_tune(_ text: String)
   {
      let typed = text.trimmingCharacters(in: .whitespaces)
      let number = Double(typed).flatMap { SamplesPanel.TUNES.contains($0) ? $0 : nil }

      if number == nil && !typed.isEmpty
      {
         say("The tuning is a number from -1200 to 1200, in hundredths of a semitone")
      }

      set { tune = number ?? (typed.isEmpty ? nil : tune) }
   }

   private func browse()
   {
      if let path = host.open_file(FileQuestion("Import a WAV", [SamplesPanel.WAV_ENDING]))
      {
         set
         {
            wav_path = path
            name = name.isEmpty ? AudioPanel.stem(of: path) : name
         }
      }
   }

   private var choices: WavChoices
   {
      var choices = WavChoices(is_compressed: format == AudioFormat.COMPRESSED_FORMAT)
      choices.lookahead = lookahead
      choices.is_padded = is_padded
      choices.loop_start = loop.chosen
      choices.loop_end = length.chosen
      choices.key = key.chosen
      choices.tune = tune
      return choices
   }

   private func convert()
   {
      if wav_path.isEmpty
      {
         set { import_text = "Choose a WAV first" }
         return
      }

      do
      {
         let made = try Samples.convert(wav_path, choices)
         let levels = made.format == AudioFormat.COMPRESSED_FORMAT ? try DpcmCode.decode(made.data, count: made.length)
            : made.data.prefix(made.length).map { Int(Int8(bitPattern: $0)) }
         wave.show(levels: levels, loop_start: made.loop ? made.loop_start : nil)

         // The next change of the manifest shows the picked sample again.
         made_for = nil
         import_text = "\(made.format), \(SamplesPanel.hertz(made.pitch)) Hz at key \(AudioFormat.BASE_KEY), "
            + "\(made.length) samples, \(made.data.count) data bytes, "
            + (made.loop ? "loop from \(made.loop_start)" : "one-shot")
      }
      catch
      {
         import_text = words(for: error)
      }

      refresh()
   }

   private func add()
   {
      if wav_path.isEmpty || name.isEmpty
      {
         set { import_text = "Choose a WAV and a name first" }
         return
      }

      change("Import a sample")
      {
         let made = try Samples.add($0, from: wav_path, name: name, choices, replaces: replaces)
         import_text = "Added \(made) (its data is written when the manifest is saved)"
         chosen = made
         follow()
      }
   }
}
