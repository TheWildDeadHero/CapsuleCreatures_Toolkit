import Foundation

/// The Audio page: a game's songs, instruments, samples and sounds. What is wrong with the manifest is listed below the
/// tabs, unsaved changes included; a change that the build would refuse is refused here too.
public final class AudioPage: StudioPage
{
   /// The keys of the page's controls.
   public enum Key
   {
      public static let PROBLEMS = "problems"
   }

   private static let PROBLEMS_HEIGHT = 90.0
   private static let ENDING = "json"

   /// The audio manifest, or nil while none is open.
   public private(set) var document: Document?

   /// The computer's sound.
   public var sounds: SoundHost = SilentSounds()
   {
      didSet { panels.forEach { $0.connect(sounds) } }
   }

   private lazy var panels: [AudioPanel] = [
      SongsPanel(self), InstrumentsPanel(self), SamplesPanel(self), MidiPanel(self), SoundsPanel(self)]
   private lazy var shown = panels[0]

   public override init()
   {
      super.init()

      for panel in panels
      {
         panel.on_status = { [weak self] in self?.say($0) }
      }
   }

   public override var id: String { "audio" }
   public override var title: String { "Audio" }
   public override var file_key: String { "audio" }
   public override var inner_panels: [Panel] { panels }
   public override var dirty: Bool { document?.dirty == true }
   public override var undo_label: String? { document?.undo_label }
   public override var redo_label: String? { document?.redo_label }
   public override var unsaved: [Document] { document.map { $0.dirty ? [$0] : [] } ?? [] }

   public override func document(at path: String) -> Document?
   {
      return document.flatMap { Files.real_path($0.path) == Files.real_path(path) ? $0 : nil }
   }

   // -- files --------------------------------------------------------------------------------------------------------

   public override func open_file(_ path: String) throws
   {
      let opened = try AudioManifest.open(path)
      document = opened
      opened.listen { [weak self, weak opened] in
         if let self, self.document === opened
         {
            self.follow()
         }
      }
      panels.forEach { $0.reset() }
   }

   public override func close_file()
   {
      document = nil
      panels.forEach { $0.reset() }
   }

   public override func save() throws { try document?.save() }

   public override func undo() { document?.undo() }

   public override func redo() { document?.redo() }

   /// The files that the manifest names may have changed.
   public override func appear() { check() }

   public override func disappear() { shown.stop() }

   private func follow()
   {
      panels.forEach { $0.follow() }
      refresh()
   }

   private func check()
   {
      if let document
      {
         AudioManifest.check(document)
         follow()
      }
   }

   private func open_manifest()
   {
      if let path = host.open_file(FileQuestion("Open audio manifest", [AudioPage.ENDING]))
      {
         attempt("Open audio manifest") { try open(path) }
      }
   }

   private func new_manifest()
   {
      let question = FileQuestion("New audio manifest", [AudioPage.ENDING], name: "audio.\(AudioPage.ENDING)")

      if let path = host.save_file(question)
      {
         attempt("New audio manifest")
         {
            try AudioManifest.create(path)
            try open(path)
         }
      }
   }

   private func show_folder()
   {
      attempt("Show the render folder")
      {
         try FileManager.default.createDirectory(atPath: ListeningBar.folder, withIntermediateDirectories: true)
         sounds.open_outside(ListeningBar.folder)
      }
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   public override var menus: [PageMenu]
   {
      return [PageMenu("Audio",
      [
         MenuEntry("Check Manifest", enabled: document != nil, shortcut: "k") { [weak self] in self?.tell_problems() },
         MenuEntry(),
         MenuEntry("Open Audio Manifest...") { [weak self] in self?.open_manifest() },
         MenuEntry("New Audio Manifest...") { [weak self] in self?.new_manifest() },
         MenuEntry(),
         MenuEntry("Show the Render Folder") { [weak self] in self?.show_folder() }
      ])]
   }

   public override var parts: [PagePart] { document == nil ? [] : panels.map { PagePart($0.id, $0.title) } }
   public override var front_part: String? { document == nil ? nil : shown.id }
   public override func show_part(_ id: String) { show_panel(id) }

   public override func view() -> Node
   {
      guard let document else
      {
         return .column(.label("This game has no audio open", .heading),
                        .label("An audio manifest holds a game's songs, instruments, samples and sounds."),
                        .row(.button("Open audio manifest...") { [weak self] in self?.open_manifest() },
                             .button("New audio manifest...") { [weak self] in self?.new_manifest() }))
      }

      let tabs = Tabs(panels.map { Tabs.Tab($0.id, $0.title) }, selected: shown.id,
                      content: Node(.embedded(shown)).with(key: shown.id, fills: true)) { [weak self] in
         self?.show_panel($0)
      }
      return .split(is_horizontal: false, Node(.tabs(tabs)).with(fills: true),
                    problems(document).with(height: AudioPage.PROBLEMS_HEIGHT))
   }

   /// Brings a tab to the front; the others stop playing.
   func show_panel(_ id: String)
   {
      if let next = panels.first(where: { $0.id == id }), next !== shown
      {
         shown.stop()
         shown = next
         refresh()
      }
   }

   private func problems(_ document: Document) -> Node
   {
      let found = AudioManifest.problems(document).enumerated().map {
         ListEntry(String($0), $1, style: .error, tip: $1)
      }
      let fine = ListEntry("none", "No problems: the build's audio compiler takes this manifest")
      return Node(.list(EntryList(found.isEmpty ? [fine] : found, selected: nil) { _ in }))
         .with(key: Key.PROBLEMS, tip: "What is wrong with the manifest (the build refuses these)")
   }

   private func tell_problems()
   {
      check()

      if let document
      {
         let count = AudioManifest.problems(document).count
         say(count == 0 ? "No problems" : "\(count) problems")
      }
   }
}

/// A tab of the Audio page.
class AudioPanel: Panel
{
   /// The keys that several tabs use.
   enum Key
   {
      static let VIEWS = "views"
      static let INFO = "info"
   }

   /// Width of a tab's list, points.
   static let LIST_WIDTH = 220.0

   /// Width of a drop-down list and of a field for a name, points.
   static let CHOICE_WIDTH = 220.0

   private unowned let page: AudioPage

   init(_ page: AudioPage)
   {
      self.page = page
   }

   /// Its name in the program and on its tab.
   var id: String { "" }
   var title: String { "" }

   /// The buttons that play something.
   var bars: [ListeningBar] { [] }

   /// Forgets what was picked: another manifest is open, or none.
   func reset() { bars.forEach { $0.reset() } }

   /// Reads again what it keeps of the manifest: that has changed.
   func follow() {}

   /// Stops what it plays: another tab is in front.
   final func stop() { bars.forEach { $0.stop() } }

   /// Sets the computer's sound.
   final func connect(_ sounds: SoundHost) { bars.forEach { $0.sounds = sounds } }

   /// The audio manifest, or nil while none is open.
   final var document: Document? { page.document }

   /// The names of the players.
   final var player_names: [String] { document.map { SoundTable.player_names($0).compactMap { $0 } } ?? [] }

   /// The keys of a kind.
   final func keys(_ kind: String) -> [String] { document.map { AudioManifest.keys($0, kind) } ?? [] }

   /// An entry of the manifest, or nil.
   final func entry(_ key: String?) -> JsonObject?
   {
      return document.flatMap { document in key.flatMap { try? AudioManifest.entry(document, $0) } }
   }

   /// The one that is picked: the one chosen while it is there, else the first.
   final func picked(_ names: [String], _ chosen: String?) -> String?
   {
      return chosen.flatMap { names.contains($0) ? $0 : nil } ?? names.first
   }

   /// Changes what the panel keeps, and shows it.
   final func set(_ change: () -> Void)
   {
      change()
      refresh()
   }

   /// Changes the manifest. A refusal is told under a title.
   @discardableResult
   final func change(_ title: String, _ work: (Document) throws -> Void) -> Bool
   {
      guard let document else
      {
         return false
      }

      return attempt(title) { try work(document) }
   }

   /// A file's name without its ending, for a new entry's name.
   static func stem(of path: String) -> String
   {
      return URL(fileURLWithPath: path).deletingPathExtension().lastPathComponent
   }

   /// A list of keys.
   final func list(_ name: String, _ names: [String], _ chosen: String?, _ select: @escaping (String) -> Void) -> Node
   {
      return Node(.list(EntryList(names.map { ListEntry($0, $0) }, selected: chosen, select: select)))
         .with(key: name, fills: true)
   }

   /// A text that can only be read, in columns.
   final func text(_ name: String, _ text: String) -> Node
   {
      var code = CodeField(text: text, color: { _ in [] }, commit: { _ in })
      code.is_read_only = true
      return Node(.code(code)).with(key: name, fills: true)
   }
}

/// Finds a song's ticks in what was heard of it.
enum PlayedTime
{
   // A song starts in the second frame; places in a list of frames count from 0.
   private static let SONG_START = SoundPair.FIRST_FRAME - 1

   /// The place of the frame that sounds at a time.
   static func frame(at seconds: Double, in heard: SoundRender) -> Int
   {
      return min(Int(seconds * Double(heard.rate) / Double(heard.samples_per_frame)), heard.frames.count - 1)
   }

   /// The place of the frame in which a tick runs.
   static func frame(of tick: Int, in song: SongView) -> Int { song.frame(of: tick) + SONG_START - 1 }

   /// The tick that ran last by a frame, or nil before the song starts.
   static func tick(at frame: Int, in song: SongView) -> Int?
   {
      return frame >= SONG_START ? song.tick(at: frame + 1 - SONG_START) : nil
   }
}
