using Jade.Core.Compilers.Audio;

namespace Jade.Core.Audio.Playback;

/// <summary>What a player does in one frame.</summary>
/// <param name="sound">The sound it plays.</param>
/// <param name="status">Its running tracks, one bit each, and the paused bit.</param>
/// <param name="clock">Its ticks so far.</param>
/// <param name="priority">Its priority.</param>
public readonly record struct PlayerState(int sound, uint status, uint clock, int priority)
{
   /// <summary>Whether it plays.</summary>
   public bool is_playing => (status & SoundCore.PLAYER_TRACKS) != 0 && (status & SoundCore.PLAYER_PAUSED) == 0;
}

/// <summary>What a track does in one frame.</summary>
/// <param name="key">Its last key.</param>
/// <param name="velocity">Its last velocity.</param>
/// <param name="volume">Its volume.</param>
/// <param name="program">Its program.</param>
/// <param name="offset">Its place in the song.</param>
/// <param name="is_running">Whether it has not run its end.</param>
public readonly record struct TrackState(int key, int velocity, int volume, int program, int offset, bool is_running);

/// <summary>What a channel does in one frame.</summary>
/// <param name="index">Its number; the tones' start at 12.</param>
/// <param name="status">Its status, 0 when it is idle.</param>
/// <param name="kind">The place of its voice's kind in <see cref="AudioRules.VOICE_KINDS"/>.</param>
/// <param name="track">Its track, counted from 1 over all players, or 0.</param>
/// <param name="key">The key it sounds at.</param>
/// <param name="velocity">Its note's velocity.</param>
/// <param name="priority">Its priority.</param>
/// <param name="level">The level of its envelope.</param>
public readonly record struct ChannelState(int index, int status, int kind, int track, int key, int velocity,
                                           int priority, int level)
{
   /// <summary>Whether it sounds.</summary>
   public bool is_on => (status & SoundCore.CHANNEL_ON) != 0;
}

/// <summary>What everything does in one frame.</summary>
/// <param name="frame">The frame, from 1.</param>
/// <param name="players">The players, the clips' last.</param>
/// <param name="tracks">The tracks of all players.</param>
/// <param name="channels">The channels in use.</param>
public sealed record SoundFrame(int frame, IReadOnlyList<PlayerState> players, IReadOnlyList<TrackState> tracks,
                                IReadOnlyList<ChannelState> channels);
