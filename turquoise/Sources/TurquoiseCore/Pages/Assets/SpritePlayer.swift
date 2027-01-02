/// Plays an animation of a sprite at the console's frame rate. It is a panel of its own, so that only it is drawn again
/// for each frame.
final class SpritePlayer: Panel
{
   static let PICTURE = "playback"

   private static let MAX_ZOOM = 12
   private static let ZOOM = 4

   /// The slow walk of the engine shows each step twice as long.
   private static let HALF_SPEED = 2

   /// The step of each display frame.
   private var timeline: [SpriteStep] = []
   private var images: [PixelImage?] = []
   private var loops = true

   /// The display frame shown while it stands.
   private var resting = 0
   private var zoom = ZOOM
   private var is_slow = false
   private let playback = Playback()

   /// Shows an animation.
   func show(_ timeline: [SpriteStep], _ images: [PixelImage?], loops: Bool)
   {
      (self.timeline, self.images, self.loops) = (timeline, images, loops)
   }

   /// Shows a display frame while it doesn't play.
   func rest(at frame: Int) { resting = frame }

   func stop()
   {
      if playback.is_running
      {
         playback.stop()
         refresh()
      }
   }

   private func toggle()
   {
      if playback.is_running
      {
         playback.stop()
      }
      else
      {
         playback.start(host) { [weak self] in self?.refresh() }
      }

      refresh()
   }

   /// The place in the timeline that is shown now.
   private var place: Int
   {
      let frame = playback.is_running ? playback.frame / (is_slow ? SpritePlayer.HALF_SPEED : 1) : resting
      return loops ? frame % timeline.count : min(frame, timeline.count - 1)
   }

   override func view() -> Node
   {
      let controls = Node.row(
         .button(playback.is_running ? "Pause" : "Play") { [weak self] in self?.toggle() }
            .with(enabled: !timeline.isEmpty),
         .number("Zoom", zoom, 1...SpritePlayer.MAX_ZOOM) { [weak self] zoom in
            self?.zoom = zoom
            self?.refresh()
         },
         .check("Half speed", is_slow) { [weak self] is_slow in
            self?.is_slow = is_slow
            self?.refresh()
         }.with(tip: "Preview the animation at half speed, as the engine plays a slow walk in place"))

      guard !timeline.isEmpty else
      {
         return .column(controls)
      }

      let (place, step) = (place, timeline[place])
      let image = images.indices.contains(step.number) ? images[step.number] : nil
      let shown = image.map { $0.mirrored(across: step.is_mirrored, down: step.is_upside_down) }

      return .column(
         .scroll(shown.map { Node(.picture(PixelPicture($0, zoom: zoom))).with(key: SpritePlayer.PICTURE) } ??
                 .label("The frame can't be shown.", .muted)).with(fills: true),
         controls,
         .label("frame \(step.number)  ·  \(place + 1)/\(timeline.count)  (\(DisplayClock.milliseconds(place)) ms)"))
   }
}
