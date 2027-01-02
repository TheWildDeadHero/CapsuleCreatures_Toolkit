/// Measures of the pictures with a lane for each channel.
enum Lanes
{
   /// Height of a lane, pixels.
   static let HEIGHT = 16

   /// Width of the channels' names, pixels.
   static let LABEL_WIDTH = 52

   /// Lanes there is room for, also without channels.
   static let LEAST = 4

   private static let LABEL_INSET = 2

   /// Writes a channel's name and draws the line below its lane.
   static func draw_name(_ drawing: inout PixelDrawing, lane: Int, channel: Int)
   {
      let bottom = (lane + 1) * HEIGHT - 1
      drawing.write(LABEL_INSET, bottom - PixelDrawing.TEXT_HEIGHT - LABEL_INSET, "ch \(channel)", SoundColors.TEXT)
      drawing.fill(CellArea(LABEL_WIDTH, bottom, drawing.image.w, 1), SoundColors.GRID)
   }
}

/// The player's state over time: a lane for each channel, in the color of the track that has it (gray for those of
/// other players), as high as its envelope.
final class ChannelLanes: ZoomedView
{
   private static let FRAME_PIXELS = 2.0
   private static let SPACE = 2
   private static let SAMPLE_FULL = 255
   private static let TONE_FULL = 15

   private var render: SoundRender?
   private var player = 0

   init()
   {
      super.init(point_pixels: ChannelLanes.FRAME_PIXELS, margin: Lanes.LABEL_WIDTH)
   }

   override var points: Double
   {
      return render.map { Double($0.frames.count) } ?? Double(ZoomedView.FITTED_WIDTH) / ChannelLanes.FRAME_PIXELS
   }

   override var height: Int { max(channels.count, Lanes.LEAST) * Lanes.HEIGHT }

   /// Shows what was heard, or nothing.
   /// - Parameters:
   ///   - heard: What was heard.
   ///   - player: The player whose tracks have their colors.
   func show(_ heard: SoundRender?, player: Int = 0)
   {
      render = heard
      self.player = player
      mark(nil)
      repaint()
   }

   override func draw(_ drawing: inout PixelDrawing)
   {
      guard let render else
      {
         drawing.write_in_middle("Render to see the player state over time", SoundColors.TEXT)
         return
      }

      for (lane, channel) in channels.enumerated()
      {
         let bottom = (lane + 1) * Lanes.HEIGHT - 1
         let full = channel.index >= SoundCore.TONES_FIRST ? ChannelLanes.TONE_FULL : ChannelLanes.SAMPLE_FULL
         Lanes.draw_name(&drawing, lane: lane, channel: channel.index)

         for (number, frame) in render.frames.enumerated()
         {
            let state = frame.channels[lane]

            if state.is_on && state.track != 0
            {
               let (owner, track) = render.owners[state.track - 1]
               let level = max(1, (Lanes.HEIGHT - ChannelLanes.SPACE) * min(state.level, full) / full)
               drawing.fill(x(of: number), Double(bottom - level), max(step, 1), Double(level),
                            owner == player ? SoundColors.track(track) : SoundColors.OTHER)
            }
         }
      }
   }

   private var channels: [ChannelState] { render?.frames.first?.channels ?? [] }
}

/// Who has each channel while two sounds play: the first in one color, the second in another, darker from track to
/// track. The second sound's start and each channel taken are marked.
final class PriorityChart: ZoomedView
{
   private static let FRAME_PIXELS = 3.0
   private static let LINE_WIDTH = 2
   private static let MARK_WIDTH = 4
   private static let SHADE_STEP = 0.18

   private var pair: SoundPair?

   init()
   {
      super.init(point_pixels: PriorityChart.FRAME_PIXELS, margin: Lanes.LABEL_WIDTH)
   }

   override var points: Double
   {
      return pair.map { Double($0.playing.count) } ?? Double(ZoomedView.FITTED_WIDTH) / PriorityChart.FRAME_PIXELS
   }

   override var height: Int { max(pair?.channels.count ?? 0, Lanes.LEAST) * Lanes.HEIGHT }

   /// Shows two sounds, or nothing.
   func show(_ heard: SoundPair?)
   {
      pair = heard
      fit()
   }

   override func draw(_ drawing: inout PixelDrawing)
   {
      guard let pair else
      {
         drawing.write_in_middle("Preview two sounds", SoundColors.TEXT)
         return
      }

      for (lane, channel) in pair.channels.enumerated()
      {
         Lanes.draw_name(&drawing, lane: lane, channel: channel)

         for (frame, owners) in pair.owned.enumerated()
         {
            if let owner = owners[lane]
            {
               let shade = 1 + PriorityChart.SHADE_STEP * Double(owner.track)
               drawing.fill(x(of: frame), Double(lane * Lanes.HEIGHT + 1), max(step, 1),
                            Double(Lanes.HEIGHT - PriorityChart.LINE_WIDTH),
                            SoundColors.track(owner.sound).darker(shade))
            }
         }
      }

      drawing.upright(Int(x(of: pair.delay)), SoundColors.TEXT, width: PriorityChart.LINE_WIDTH, is_dashed: true)

      for theft in pair.thefts
      {
         let lane = pair.channels.firstIndex(of: theft.channel) ?? 0
         let left = Int(x(of: theft.frame)) - PriorityChart.MARK_WIDTH / PriorityChart.LINE_WIDTH
         drawing.frame(CellArea(left, lane * Lanes.HEIGHT, PriorityChart.MARK_WIDTH, Lanes.HEIGHT - 1),
                       SoundColors.THEFT)
      }
   }
}
