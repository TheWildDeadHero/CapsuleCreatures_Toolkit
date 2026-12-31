using Jade.Core.Documents;

namespace Jade.Core.Audio.Playback;

/// <summary>One of two sounds and a track of it.</summary>
/// <param name="sound">0 for the first sound, 1 for the second.</param>
/// <param name="track">The track.</param>
public readonly record struct TrackOwner(int sound, int track);

/// <summary>A channel that one sound took from the other.</summary>
/// <param name="frame">The frame, counted from the first sound's start.</param>
/// <param name="channel">The channel.</param>
/// <param name="lost">Who had it.</param>
/// <param name="lost_priority">With which priority.</param>
/// <param name="taken">Who took it.</param>
/// <param name="taken_priority">With which priority.</param>
public sealed record ChannelTheft(int frame, int channel, TrackOwner lost, int lost_priority, TrackOwner taken,
                                  int taken_priority);

/// <summary>Two sounds started a few frames apart: who has each channel, and which ones the second took.</summary>
public sealed class SoundPair
{
   /// <summary>Frames that are played.</summary>
   public const int DEFAULT_FRAMES = 300;

   /// <summary>The frame of a render in which its sound starts.</summary>
   internal const int FIRST_FRAME = SongView.FIRST_RENDER_FRAME;

   private readonly TrackOwner?[][] owned;

   internal SoundPair((int first, int second) numbers, (int first, int second) players, int delay, SoundRender render)
   {
      this.numbers = numbers;
      this.delay = delay;
      this.render = render;
      is_one_player = players.first == players.second;
      SoundFrame[] frames = render.frames.Skip(FIRST_FRAME - 1).ToArray();
      channels = frames.Length > 0 ? frames[0].channels.Select(channel => channel.index).ToList() : [];
      owned = new TrackOwner?[frames.Length][];
      List<ChannelTheft> thefts = [];
      List<(bool, bool)> playing = [];
      TrackOwner?[] before = new TrackOwner?[channels.Count];
      int[] priorities = new int[channels.Count];

      for (int f = 0; f < frames.Length; f++)
      {
         owned[f] = new TrackOwner?[channels.Count];

         for (int i = 0; i < channels.Count; i++)
         {
            ChannelState channel = frames[f].channels[i];

            // The channel's track, whether it sounds or not: a note can end in the frame in which it took it.
            TrackOwner? holder = holder_of(frames[f], channel);

            if (holder is TrackOwner taken && before[i] is TrackOwner lost && lost.sound != taken.sound &&
                !is_one_player)
            {
               thefts.Add(new ChannelTheft(f, channel.index, lost, priorities[i], taken, channel.priority));
            }

            before[i] = owned[f][i] = channel.is_on ? holder : null;
            priorities[i] = before[i] is null ? 0 : channel.priority;
         }

         playing.Add((plays(frames[f], players.first, 0), plays(frames[f], players.second, 1)));
      }

      this.thefts = thefts;
      this.playing = playing;
      is_refused = delay + 1 < frames.Length && frames[delay + 1].players[players.second].sound != 1;

      TrackOwner? holder_of(SoundFrame frame, ChannelState channel)
      {
         if (channel.track == 0)
         {
            return null;
         }

         (int player, int track) = render.owners[channel.track - 1];
         int sound = frame.players[player].sound;
         return player == players.second && sound == 1 ? new TrackOwner(1, track)
              : player == players.first && sound == 0 ? new TrackOwner(0, track)
              : null;
      }

      static bool plays(SoundFrame frame, int player, int sound)
      {
         return frame.players[player].sound == sound && frame.players[player].is_playing;
      }
   }

   /// <summary>Takes two sounds of a manifest to play them.</summary>
   /// <exception cref="DocumentError">There is no such sound, or it has no player.</exception>
   public static PreviewManifest preview_of(Document document, int first, int second)
   {
      PreviewSound[] sounds = [PreviewSound.of_sound(document, first), PreviewSound.of_sound(document, second)];
      List<SoundRow> rows = SoundTable.sounds(document);

      foreach (int number in (int[])[first, second])
      {
         if (rows[number].player_index < 0)
         {
            throw new DocumentError($"sound {number}: there is no player '{rows[number].player}'");
         }
      }

      return PreviewManifest.of(document, sounds);
   }

   /// <summary>The two sounds' numbers.</summary>
   public (int first, int second) numbers { get; }

   /// <summary>Frames between them.</summary>
   public int delay { get; }

   /// <summary>What was heard.</summary>
   public SoundRender render { get; }

   /// <summary>The channels in use, by the columns of <see cref="owner"/>.</summary>
   public IReadOnlyList<int> channels { get; }

   /// <summary>Whether each sound plays, for each frame from the first sound's start.</summary>
   public IReadOnlyList<(bool first, bool second)> playing { get; }

   /// <summary>The channels one sound took from the other.</summary>
   public IReadOnlyList<ChannelTheft> thefts { get; }

   /// <summary>Whether the second sound was refused: its player checks priorities and played a higher one.</summary>
   public bool is_refused { get; }

   /// <summary>Whether both play on one player, so that the second replaces the first.</summary>
   public bool is_one_player { get; }

   /// <summary>Who has a channel.</summary>
   /// <param name="frame">The frame, counted from the first sound's start.</param>
   /// <param name="column">The place of the channel in <see cref="channels"/>.</param>
   public TrackOwner? owner(int frame, int column) => owned[frame][column];

   /// <summary>What happened, in words.</summary>
   public List<string> lines()
   {
      string start = is_refused ? "refused (its player's start check: a higher-priority song was playing)" : "started";
      List<string> lines = [$"sound {numbers.first} at frame 0, sound {numbers.second} at frame {delay}: {start}"];

      if (is_one_player && !is_refused)
      {
         lines.Add($"both play on one player: sound {numbers.second} replaced sound {numbers.first} at frame {delay}");
      }

      lines.AddRange(thefts.Select(theft => $"frame {theft.frame}: channel {theft.channel} taken from " +
         $"{name_of(theft.lost)} (priority {theft.lost_priority}) by {name_of(theft.taken)} " +
         $"(priority {theft.taken_priority})"));

      if (thefts.Count == 0 && !is_one_player)
      {
         lines.Add("no channel was taken from a sounding note");
      }

      return lines;
   }

   private string name_of(TrackOwner owner)
   {
      return $"sound {(owner.sound == 0 ? numbers.first : numbers.second)} track {owner.track}";
   }
}
