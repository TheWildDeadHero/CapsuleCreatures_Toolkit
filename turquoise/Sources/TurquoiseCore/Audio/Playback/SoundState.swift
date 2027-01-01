/// What a player does in one frame.
public struct PlayerState
{
   /// The sound it plays.
   public let sound: Int

   /// Its running tracks, one bit each, and the paused bit.
   public let status: UInt32

   /// Its ticks so far.
   public let clock: Int

   /// Its priority.
   public let priority: Int

   /// Whether it plays.
   public var is_playing: Bool
   {
      return status & SoundCore.PLAYER_TRACKS != 0 && status & SoundCore.PLAYER_PAUSED == 0
   }
}

/// What a track does in one frame.
public struct TrackState
{
   /// Its last key.
   public let key: Int

   /// Its last velocity.
   public let velocity: Int

   /// Its volume.
   public let volume: Int

   /// Its program.
   public let program: Int

   /// Its place in the song.
   public let offset: Int

   /// Whether it has not run its end.
   public let is_running: Bool
}

/// What a channel does in one frame.
public struct ChannelState
{
   /// Its number; the tones' start at 12.
   public let index: Int

   /// Its status, 0 when it is idle.
   public let status: Int

   /// Its track, counted from 1 over all players, or 0.
   public let track: Int

   /// The key it sounds at.
   public let key: Int

   /// Its note's velocity.
   public let velocity: Int

   /// Its priority.
   public let priority: Int

   /// The level of its envelope.
   public let level: Int

   /// Whether it sounds.
   public var is_on: Bool { status & SoundCore.CHANNEL_ON != 0 }
}

/// What everything does in one frame.
public struct SoundFrame
{
   /// The players, the clips' last.
   public let players: [PlayerState]

   /// The tracks of all players.
   public let tracks: [TrackState]

   /// The channels in use.
   public let channels: [ChannelState]
}
