/// Chooses a frame of a preview: with buttons, a slider or a number, or by playing them in turn.
final class FrameBar: Panel
{
   enum Key
   {
      static let FRAME = "Frame"
      static let SLIDER = "Position"
   }

   private static let NUMBER_WIDTH = 90.0

   /// The frame shown.
   private(set) var frame = 0

   /// The frames there are.
   private(set) var range = 0...0

   private let playback = Playback()

   /// The frame playing started from.
   private var first = 0
   private let on_frame: (Int) -> Void

   /// - Parameter on_frame: called when another frame is chosen.
   init(_ on_frame: @escaping (Int) -> Void)
   {
      self.on_frame = on_frame
      super.init()
   }

   /// Sets the frames there are, without telling anybody.
   /// - Parameter shown: the frame to show; nil: the one shown, kept inside them.
   func set_range(_ next: ClosedRange<Int>, showing shown: Int? = nil)
   {
      range = next
      frame = min(max(shown ?? frame, next.lowerBound), next.upperBound)
   }

   /// Shows a frame.
   func show(_ next: Int)
   {
      let kept = min(max(next, range.lowerBound), range.upperBound)

      if kept != frame
      {
         frame = kept
         on_frame(kept)
      }

      refresh()
   }

   private func play()
   {
      if frame >= range.upperBound
      {
         show(range.lowerBound)
      }

      first = frame
      playback.start(host) { [weak self] in self?.follow() }
      refresh()
   }

   /// Shows the frame whose time it is; playing ends with the last one.
   private func follow()
   {
      let next = first + playback.frame

      if next >= range.upperBound
      {
         playback.stop()
      }

      show(next)
   }

   /// Stops playing.
   func stop()
   {
      if playback.is_running
      {
         playback.stop()
         refresh()
      }
   }

   /// A choice of the user: playing stops.
   private func choose(_ next: Int)
   {
      playback.stop()
      show(next)
   }

   override func view() -> Node
   {
      return .row(
         .button("|<") { [weak self] in self?.choose(self?.range.lowerBound ?? 0) }.with(tip: "First frame"),
         .button("<") { [weak self] in self?.choose((self?.frame ?? 0) - 1) }.with(tip: "Previous frame"),
         .button(">") { [weak self] in self?.choose((self?.frame ?? 0) + 1) }.with(tip: "Next frame"),
         .button(playback.is_running ? "Pause" : "Play") { [weak self] in
            self?.playback.is_running == true ? self?.stop() : self?.play()
         }.with(tip: "Play the frames in turn (again to pause)"),
         .slider(Key.SLIDER, frame, range) { [weak self] in self?.choose($0) }.with(fills: true),
         .number(Key.FRAME, frame, range) { [weak self] in self?.choose($0) }.with(width: FrameBar.NUMBER_WIDTH))
   }
}
