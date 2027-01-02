/// One of two sounds and a track of it.
public struct TrackOwner: Equatable
{
   /// 0 for the first sound, 1 for the second.
   public let sound: Int

   /// The track.
   public let track: Int
}

/// A channel that one sound took from the other.
public struct ChannelTheft
{
   /// The frame, counted from the first sound's start.
   public let frame: Int

   /// The channel.
   public let channel: Int

   /// Who had it, and with which priority.
   public let lost: TrackOwner
   public let lost_priority: Int

   /// Who took it, and with which priority.
   public let taken: TrackOwner
   public let taken_priority: Int
}

/// Two sounds started a few frames apart: who has each channel, and which ones the second took.
public struct SoundPair
{
   /// Frames that are played.
   public static let DEFAULT_FRAMES = 300

   /// The frame of a render in which its sound starts.
   static let FIRST_FRAME = 2

   /// The two sounds' numbers.
   public let numbers: (first: Int, second: Int)

   /// Frames between them.
   public let delay: Int

   /// What was heard.
   public let render: SoundRender

   /// The channels in use, by the columns of `owned`.
   public let channels: [Int]

   /// Who has each channel, for each frame from the first sound's start.
   public private(set) var owned: [[TrackOwner?]] = []

   /// Whether each sound plays, for each such frame.
   public private(set) var playing: [(first: Bool, second: Bool)] = []

   /// The channels one sound took from the other.
   public private(set) var thefts: [ChannelTheft] = []

   /// Whether the second sound was refused: its player checks priorities and played a higher one.
   public let is_refused: Bool

   /// Whether both play on one player, so that the second replaces the first.
   public let is_one_player: Bool

   init(_ numbers: (first: Int, second: Int), players: (first: Int, second: Int), delay: Int, _ render: SoundRender)
   {
      let frames = render.frames.dropFirst(SoundPair.FIRST_FRAME - 1)
      self.numbers = numbers
      self.delay = delay
      self.render = render
      is_one_player = players.first == players.second
      channels = frames.first?.channels.map(\.index) ?? []
      is_refused = frames.dropFirst(delay + 1).first.map { $0.players[players.second].sound != 1 } ?? false
      var before: [TrackOwner?] = Array(repeating: nil, count: channels.count)
      var priorities = Array(repeating: 0, count: channels.count)

      for (number, frame) in frames.enumerated()
      {
         // The channel's track, whether it sounds or not: a note can end in the frame in which it took it.
         let holders = frame.channels.map { SoundPair.holder(render, players, frame, $0) }

         for (index, channel) in frame.channels.enumerated()
         {
            if let taken = holders[index], let lost = before[index], lost.sound != taken.sound, !is_one_player
            {
               thefts.append(ChannelTheft(frame: number, channel: channel.index, lost: lost,
                                          lost_priority: priorities[index], taken: taken,
                                          taken_priority: channel.priority))
            }

            before[index] = channel.is_on ? holders[index] : nil
            priorities[index] = before[index] == nil ? 0 : channel.priority
         }

         let (first, second) = (frame.players[players.first], frame.players[players.second])
         owned.append(before)
         playing.append((first.sound == 0 && first.is_playing, second.sound == 1 && second.is_playing))
      }
   }

   /// What happened, in words.
   public func lines() -> [String]
   {
      let (first, second) = numbers
      let start = is_refused ? "refused (its player's start check: a higher-priority song was playing)" : "started"
      var lines = ["sound \(first) at frame 0, sound \(second) at frame \(delay): \(start)"]

      if is_one_player && !is_refused
      {
         lines.append("both play on one player: sound \(second) replaced sound \(first) at frame \(delay)")
      }

      lines += thefts.map {
         "frame \($0.frame): channel \($0.channel) taken from \(name(of: $0.lost)) (priority \($0.lost_priority)) "
            + "by \(name(of: $0.taken)) (priority \($0.taken_priority))"
      }

      if thefts.isEmpty && !is_one_player
      {
         lines.append("no channel was taken from a sounding note")
      }

      return lines
   }

   private func name(of owner: TrackOwner) -> String
   {
      return "sound \(owner.sound == 0 ? numbers.first : numbers.second) track \(owner.track)"
   }

   private static func holder(_ render: SoundRender, _ players: (first: Int, second: Int), _ frame: SoundFrame,
                              _ channel: ChannelState) -> TrackOwner?
   {
      if channel.track == 0
      {
         return nil
      }

      let (player, track) = render.owners[channel.track - 1]
      let sound = frame.players[player].sound

      if player == players.second && sound == 1
      {
         return TrackOwner(sound: 1, track: track)
      }

      return player == players.first && sound == 0 ? TrackOwner(sound: 0, track: track) : nil
   }
}
