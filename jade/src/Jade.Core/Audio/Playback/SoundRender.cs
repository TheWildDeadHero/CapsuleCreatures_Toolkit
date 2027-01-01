using System.Buffers.Binary;

namespace Jade.Core.Audio.Playback;

/// <summary>How long a sound is played, and how it is mixed.</summary>
public sealed record RenderOptions
{
   /// <summary>Frames a second, to turn seconds into frames.</summary>
   public const int FRAMES_PER_SECOND = 60;

   /// <summary>The most seconds; songs that loop go on this long.</summary>
   public int seconds { get; init; } = 30;

   /// <summary>Frames after the end, to hear the last notes fade.</summary>
   public int tail { get; init; } = 30;

   /// <summary>Whether both sides are the same.</summary>
   public bool is_mono { get; init; }

   /// <summary>Whether it is mixed finer than the console does: four times the samples, in 16 bits.</summary>
   public bool is_fine { get; init; }

   /// <summary>The most frames.</summary>
   public int frames => Math.Max(seconds, 1) * FRAMES_PER_SECOND;
}

/// <summary>When a sound ended.</summary>
/// <param name="frame">The frame in which its last track ran its end, or null.</param>
/// <param name="status_frame">The first frame in which its player showed the end, or null.</param>
public readonly record struct SoundEnd(int? frame, int? status_frame);

/// <summary>A sound as the console plays it, with what players, tracks and channels did in each frame.</summary>
public sealed class SoundRender
{
   /// <summary>The sides: left and right.</summary>
   public const int SIDES = SoundCore.SIDES;

   private const int WAV_HEADER_BYTES = 44;
   private const int WAV_CHUNK_BYTES = 8;
   private const int WAV_FORMAT_BYTES = 16;
   private const short WAV_PCM = 1;
   private const short SAMPLE_BYTES = sizeof(short);
   private const short SAMPLE_BITS = 16;

   internal SoundRender(string what, int rate, int samples_per_frame, short[] samples, List<SoundFrame> frames,
                        (int player, int track)[] owners, SoundEnd end)
   {
      this.what = what;
      this.rate = rate;
      this.samples_per_frame = samples_per_frame;
      this.samples = samples;
      this.frames = frames;
      this.owners = owners;
      this.end = end;
   }

   /// <summary>What was played.</summary>
   public string what { get; }

   /// <summary>Samples a second.</summary>
   public int rate { get; }

   /// <summary>Samples of a frame and side.</summary>
   public int samples_per_frame { get; }

   /// <summary>The samples, left and right in turn.</summary>
   public short[] samples { get; }

   /// <summary>What happened in each frame. The first one is empty: the sound starts in the second.</summary>
   public IReadOnlyList<SoundFrame> frames { get; }

   /// <summary>The player of each track, and the track's number there; a channel's track counts from 1.</summary>
   public IReadOnlyList<(int player, int track)> owners { get; }

   /// <summary>When the sound ended.</summary>
   public SoundEnd end { get; }

   /// <summary>Its length.</summary>
   public double seconds => (double)samples.Length / SIDES / rate;

   /// <summary>The frame, from 1, that is heard at a time.</summary>
   public int frame_at(double seconds) => (int)(seconds * rate / samples_per_frame) + 1;

   /// <summary>A line about it.</summary>
   public string summary
   {
      get
      {
         string ending = end.frame is int frame ? $"ends on frame {frame} (status {end.status_frame ?? 0})"
                                                : "did not end";
         return $"{what}: {frames.Count} frames, {ending}, {rate} Hz";
      }
   }

   /// <summary>Tracks that have not run their end, of one player or of all.</summary>
   /// <param name="frame">The place of the frame in <see cref="frames"/>.</param>
   /// <param name="player">The player's number, or null for all.</param>
   public int tracks_running(int frame, int? player = null)
   {
      return frames[frame].tracks.Where((track, i) => track.is_running &&
                                                      (player is null || owners[i].player == player)).Count();
   }

   /// <summary>The lowest and highest sample of each of so many equal parts, to draw it.</summary>
   public List<(int low, int high)> peaks(int parts)
   {
      long count = samples.Length / SIDES;
      List<(int, int)> found = [];

      for (int i = 0; i < parts && count > 0; i++)
      {
         long from = i * count / parts;
         long to = Math.Max((i + 1) * count / parts, from + 1);
         ReadOnlySpan<short> part = samples.AsSpan((int)from * SIDES, (int)(to - from) * SIDES);
         int low = short.MaxValue;
         int high = short.MinValue;

         foreach (short sample in part)
         {
            low = Math.Min(low, sample);
            high = Math.Max(high, sample);
         }

         found.Add((low, high));
      }

      return found;
   }

   /// <summary>It as a WAV file.</summary>
   public byte[] to_wav() => to_wav(rate, samples);

   /// <summary>Stereo samples as a WAV file.</summary>
   public static byte[] to_wav(int rate, ReadOnlySpan<short> samples)
   {
      int bytes = samples.Length * SAMPLE_BYTES;
      using MemoryStream file = new(WAV_HEADER_BYTES + bytes);
      using BinaryWriter writer = new(file);
      writer.Write("RIFF"u8);
      writer.Write(WAV_HEADER_BYTES - WAV_CHUNK_BYTES + bytes);
      writer.Write("WAVEfmt "u8);
      writer.Write(WAV_FORMAT_BYTES);
      writer.Write(WAV_PCM);
      writer.Write((short)SIDES);
      writer.Write(rate);
      writer.Write(rate * SIDES * SAMPLE_BYTES);
      writer.Write((short)(SIDES * SAMPLE_BYTES));
      writer.Write(SAMPLE_BITS);
      writer.Write("data"u8);
      writer.Write(bytes);
      byte[] data = new byte[bytes];

      for (int i = 0; i < samples.Length; i++)
      {
         BinaryPrimitives.WriteInt16LittleEndian(data.AsSpan(i * SAMPLE_BYTES), samples[i]);
      }

      writer.Write(data);
      writer.Flush();
      return file.ToArray();
   }
}
