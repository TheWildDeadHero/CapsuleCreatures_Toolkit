using Jade.Core.Compilers.Audio;

namespace Jade.Core.Audio.Playback;

/// <summary>How a clip is played: a voice on its own, as games play cries and other short sounds.</summary>
public sealed record ClipOptions
{
   private const int PITCH_ROUND = 0x80;
   private const int FINE_SHIFT = 1;
   private const int KEY_SHIFT = 8;
   private const int SEVEN_BITS = 0x7F;

   /// <summary>The left-most panning.</summary>
   public const int PAN_LOWEST = -PAN_MIDDLE;

   /// <summary>The right-most panning.</summary>
   public const int PAN_HIGHEST = PAN_MIDDLE - 1;

   private const int PAN_MIDDLE = 64;
   private const int BYTE_BITS = 8;
   private const int EXT_RELEASE = 2;
   private const int EXT_HOLD = 3;
   private const int EXT_START = 4;
   private const int VELOCITY_MAX = 127;

   /// <summary>The volume, up to 127.</summary>
   public int volume { get; init; } = VELOCITY_MAX;

   /// <summary>The panning, from -64 (left) to 63.</summary>
   public int pan { get; init; }

   /// <summary>The pitch in 256ths of a key.</summary>
   public int pitch { get; init; } = AudioRules.DEFAULT_KEY << KEY_SHIFT;

   /// <summary>Ticks until it is released.</summary>
   public int hold { get; init; }

   /// <summary>The release of its envelope.</summary>
   public int release { get; init; }

   /// <summary>How far a second track is out of tune, or 0 for one track.</summary>
   public int chorus { get; init; }

   /// <summary>The priority.</summary>
   public int priority { get; init; }

   /// <summary>Levels of the sample to leave out at the start.</summary>
   public uint offset { get; init; }

   /// <summary>The song that plays it, with the commands that the engine writes for a clip.</summary>
   internal PlayedSong song_of(PlayedVoice voice)
   {
      int rounded = unchecked((short)(pitch + PITCH_ROUND));
      int key = (rounded >> KEY_SHIFT) & SEVEN_BITS;
      int tune = (rounded >> FINE_SHIFT) & SEVEN_BITS;

      List<int> data =
      [
         SongFormat.FINE_TUNE, tune, SongFormat.JUMP, 0, 0, SongFormat.FINE_TUNE, (tune + chorus) & SEVEN_BITS,
      ];
      const int TARGET = 3;
      const int SECOND_TRACK = 5;
      data[TARGET] = data.Count;
      data.AddRange(
      [
         SongFormat.PROGRAM, 0, SongFormat.VOLUME, volume & SEVEN_BITS,
         SongFormat.EXTENDED, EXT_START, .. Enumerable.Range(0, sizeof(uint)).Select(byte_of),
         SongFormat.EXTENDED, EXT_RELEASE, release, SongFormat.PAN, (pan + PAN_MIDDLE) & SEVEN_BITS,
         SongFormat.NOTE_FIRST, key, VELOCITY_MAX,
         SongFormat.EXTENDED, EXT_HOLD, hold & byte.MaxValue, hold >> BYTE_BITS,
         SongFormat.NOTE_OFF, SongFormat.END,
      ]);
      return new PlayedSong(data.Select(value => unchecked((byte)value)).ToArray(),
                            chorus != 0 ? [0, SECOND_TRACK] : [0], priority, null, _ => voice);

      int byte_of(int place) => (int)(offset >> (place * BYTE_BITS)) & byte.MaxValue;
   }
}

/// <summary>A value a clip is played with.</summary>
/// <param name="name">Its name.</param>
/// <param name="lowest">The lowest value.</param>
/// <param name="highest">The highest one.</param>
/// <param name="usual">The one it has unless told otherwise.</param>
public sealed record ClipField(string name, int lowest, int highest, int usual = 0)
{
   /// <summary>The engine's own program holds a clip this long; without a hold it ends unheard.</summary>
   private const int USUAL_HOLD = 140;

   private static readonly ClipOptions usual_options = new();

   /// <summary>All of them.</summary>
   public static readonly IReadOnlyList<ClipField> ALL =
   [
      new("volume", 0, usual_options.volume, usual_options.volume),
      new("pan", ClipOptions.PAN_LOWEST, ClipOptions.PAN_HIGHEST),
      new("pitch", short.MinValue, short.MaxValue, usual_options.pitch), new("hold", 0, ushort.MaxValue, USUAL_HOLD),
      new("release", 0, byte.MaxValue), new("chorus", 0, byte.MaxValue), new("priority", 0, byte.MaxValue),
   ];

   /// <summary>The options that values by name give.</summary>
   /// <param name="values">A value for each field.</param>
   public static ClipOptions options_of(IReadOnlyDictionary<string, int> values)
   {
      return new ClipOptions
      {
         volume = values["volume"], pan = values["pan"], pitch = values["pitch"], hold = values["hold"],
         release = values["release"], chorus = values["chorus"], priority = values["priority"],
      };
   }
}
