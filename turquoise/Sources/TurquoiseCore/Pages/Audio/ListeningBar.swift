import Foundation

/// The buttons that play something: Render, Play, Stop, Open in player and Save WAV as..., how long and how it is
/// mixed, and what came of it.
final class ListeningBar: Panel
{
   /// The key of the line that says what came of it.
   static let MESSAGE = "message"

   private static let FOLDER_NAME = "capsule-studio-sounds"
   private static let ENDING = "wav"
   private static let SECONDS = 1...600
   private static let PLAYHEAD_SECONDS = 0.03
   private static let NOTHING_YET = "Not rendered yet"

   /// The folder the WAV files for other players are written to.
   static var folder: String { Files.join(NSTemporaryDirectory(), FOLDER_NAME) }

   /// The computer's sound.
   var sounds: SoundHost = SilentSounds()

   /// The panel's own controls, between the first button and Play.
   var extra: () -> [Node] = { [] }

   /// Called with the seconds played while it plays, and with nil when it stops.
   var moved: (Double?) -> Void = { _ in }

   /// How long and how it is mixed.
   private(set) var options = RenderOptions()

   /// What was heard last, or nil.
   private(set) var result: SoundRender?

   private let name: String
   private let button: String
   private let tip: String
   private let has_choices: Bool
   private let plays_at_once: Bool
   private let render: () -> Void
   private var message = NOTHING_YET
   private var is_busy = false
   private var playing: PlayingSound?
   private var waiting: WaitingWork?

   /// Counts what was started, so an answer that comes too late is dropped.
   private var started = 0

   /// - Parameters:
   ///   - name: Its name, also that of its WAV file.
   ///   - button: The label of its first button.
   ///   - tip: What the pointer shows over that button.
   ///   - has_choices: Whether the length and the mix can be chosen.
   ///   - plays_at_once: Whether it plays as soon as it is ready.
   ///   - render: What that button does: it calls `start`.
   init(_ name: String, button: String, tip: String, has_choices: Bool = true, plays_at_once: Bool = false,
        render: @escaping () -> Void)
   {
      self.name = name
      self.button = button
      self.tip = tip
      self.has_choices = has_choices
      self.plays_at_once = plays_at_once
      self.render = render
   }

   /// Forgets what was heard: another manifest is open.
   func reset()
   {
      stop()
      started += 1
      is_busy = false
      result = nil
      tell(ListeningBar.NOTHING_YET)
   }

   /// Shows a message.
   func tell(_ text: String)
   {
      message = text
      refresh()
   }

   /// Renders something beside the window.
   /// - Parameters:
   ///   - what: What it is, for the message.
   ///   - work: Renders it; it must not touch the open documents.
   ///   - done: Called with it on the window's thread.
   func start(_ what: String, _ work: @escaping () throws -> SoundRender,
              then done: @escaping (SoundRender) -> Void = { _ in })
   {
      if is_busy
      {
         return
      }

      stop()
      started += 1
      is_busy = true
      tell("Rendering \(what)...")
      let number = started
      var outcome: Result<SoundRender, Error>?

      sounds.background({ outcome = Result { try work() } }) { [weak self] in
         if let self, let outcome, number == self.started
         {
            self.finish(outcome, done)
         }
      }
   }

   /// Stops the sound and the playhead.
   func stop()
   {
      waiting?.cancel()
      playing?.stop()
      waiting = nil

      if playing != nil
      {
         playing = nil
         moved(nil)
      }
   }

   override func view() -> Node
   {
      let can_play = result != nil && !is_busy
      let first = Node.button(button, is_primary: true, render).with(tip: tip, enabled: !is_busy)
      let buttons: [Node] = [
         .button("Play") { [weak self] in self?.play() }.with(tip: "Play what was rendered", enabled: can_play),
         .button("Stop") { [weak self] in self?.stop() }.with(enabled: can_play),
         .button("Open in player") { [weak self] in self?.open_outside() }
            .with(tip: "Open the sound in the system's player", enabled: can_play),
         .button("Save WAV as...") { [weak self] in self?.save() }.with(enabled: can_play)]
      return .column(.row([first] + extra() + buttons), has_choices ? choices : nil,
                     .label(message).with(key: ListeningBar.MESSAGE))
   }

   private var choices: Node
   {
      return .row(
         .number("Length (s)", options.seconds, ListeningBar.SECONDS) { [weak self] in self?.choose(\.seconds, $0) }
            .with(tip: "Render at most this long (a looping song renders this long)"),
         .check("Mono", options.is_mono) { [weak self] in self?.choose(\.is_mono, $0) },
         .check("HQ", options.is_fine) { [weak self] in self?.choose(\.is_fine, $0) }
            .with(tip: "A finer mix for computers: 4x the samples, 16-bit sums. The console plays the normal mix."))
   }

   private func choose<Value>(_ option: WritableKeyPath<RenderOptions, Value>, _ value: Value)
   {
      options[keyPath: option] = value
      refresh()
   }

   private func finish(_ outcome: Result<SoundRender, Error>, _ done: (SoundRender) -> Void)
   {
      is_busy = false

      switch outcome
      {
         case .success(let heard):
            result = heard
            tell(heard.summary)
            done(heard)

            if plays_at_once
            {
               play()
            }

         case .failure(let error):
            tell("Render failed: \(words(for: error))")
      }
   }

   private func play()
   {
      guard let result else
      {
         return
      }

      stop()

      do
      {
         playing = try sounds.play(result.to_wav())
      }
      catch
      {
         playing = SilentTime(length: result.seconds)
         tell("The playhead runs without sound: \(words(for: error))")
      }

      wait()
   }

   private func wait()
   {
      waiting = host.later(ListeningBar.PLAYHEAD_SECONDS) { [weak self] in self?.move_playhead() }
   }

   private func move_playhead()
   {
      if let seconds = playing?.position
      {
         moved(seconds)
         wait()
      }
      else
      {
         stop()
      }
   }

   private func open_outside()
   {
      attempt("Open in player")
      {
         if let result
         {
            let path = Files.join(ListeningBar.folder, "\(name).\(ListeningBar.ENDING)")
            try FileManager.default.createDirectory(atPath: ListeningBar.folder, withIntermediateDirectories: true)
            try Files.write(path, result.to_wav())
            sounds.open_outside(path)
         }
      }
   }

   private func save()
   {
      let question = FileQuestion("Save WAV", [ListeningBar.ENDING], name: "render.\(ListeningBar.ENDING)")

      if let result, let path = host.save_file(question)
      {
         attempt("Save WAV")
         {
            try Files.write(path, result.to_wav())
            tell("Saved \(Files.name(of: path))")
         }
      }
   }
}
