namespace Jade.Core.Audio.Playback;

/// <content>The channels for samples: their envelopes, and the mix into a ring that plays one frame later.</content>
internal sealed partial class SoundCore
{
   /// <summary>How many times the samples the fine mix has.</summary>
   public const int FINE_FACTOR = 4;

   /// <summary>The output's sides.</summary>
   public const int SIDES = 2;

   private const int RING_BYTES = 1584;
   private const uint CPU_CLOCK = 16777216;
   private const long FRAME_RATE_SCALED = 597275;
   private const long RATE_HALF = 5000;
   private const long RATE_DIVISOR = 10000;
   private const int FRACTION_BITS = 23;
   private const uint FRACTION_MASK = (1u << FRACTION_BITS) - 1;
   private const uint STEP_ONE = 1u << FRACTION_BITS;

   /// <summary>What the core takes away from a fraction after a step: seven bits, so a very high one stays.</summary>
   private const uint FRACTION_CLEAR = 0x3F800000;

   private const int FINE_FRACTION_BITS = FRACTION_BITS + 2;
   private const uint FINE_FRACTION_MASK = (1u << FINE_FRACTION_BITS) - 1;
   private const int REVERB_SHIFT = 9;
   private const int REVERB_ROUND = 0x80;
   private const int MASTER_SHIFT = 4;

   private static readonly int[] SAMPLES_PER_FRAME = [96, 132, 176, 224, 264, 304, 352, 448, 528, 608, 672, 704];

   private readonly sbyte[] ring_right = new sbyte[RING_BYTES];
   private readonly sbyte[] ring_left = new sbyte[RING_BYTES];
   private readonly int frame_samples;
   private readonly int segments;
   private readonly uint divider;
   private readonly bool is_fine;
   private readonly int[] fine_right;
   private readonly int[] fine_left;

   /// <summary>The fine mix of each segment, right and left in turn, for the reverb.</summary>
   private readonly short[] history;

   private int reverb;
   private int segments_left;
   private int read_position;

   /// <summary>Samples a second of the mix.</summary>
   private long rate => (FRAME_RATE_SCALED * frame_samples + RATE_HALF) / RATE_DIVISOR;

   /// <summary>Samples of one frame and side in the output.</summary>
   public int output_samples => frame_samples * (is_fine ? FINE_FACTOR : 1);

   /// <summary>Samples a second in the output.</summary>
   public int output_rate => (int)rate * (is_fine ? FINE_FACTOR : 1);

   private void mix()
   {
      int segment = segments_left <= 1 ? 0 : segments - (segments_left - 1);
      int next = segment + 1 == segments ? 0 : segment + 1;
      Span<sbyte> right = ring_right.AsSpan(segment * frame_samples, frame_samples);
      Span<sbyte> left = ring_left.AsSpan(segment * frame_samples, frame_samples);

      for (int i = 0; i < frame_samples; i++)
      {
         int later = next * frame_samples + i;
         int echo = ((right[i] + left[i] + ring_right[later] + ring_left[later]) * reverb) >> REVERB_SHIFT;
         echo += (echo & REVERB_ROUND) != 0 ? 1 : 0;
         right[i] = left[i] = unchecked((sbyte)echo);
      }

      if (is_fine)
      {
         begin_fine(segment, next);
      }

      for (int i = 0; i < bank.channels; i++)
      {
         Channel channel = channels[i];

         if ((channel.status & CHANNEL_ON) == 0 || !run_sample_envelope(channel))
         {
            continue;
         }

         if (channel.voice.is_reversed || channel.voice.sample!.is_compressed)
         {
            channel.status |= CHANNEL_DECODER;
         }

         if (is_fine)
         {
            mix_fine(channel);
         }

         mix_channel(channel, right, left);
      }

      if (is_fine)
      {
         end_fine(segment);
      }
   }

   /// <summary>One frame of a sample's envelope.</summary>
   /// <returns>Whether it still sounds.</returns>
   private bool run_sample_envelope(Channel channel)
   {
      PlayedSample sample = channel.voice.sample!;
      int level = channel.envelope;

      if ((channel.status & CHANNEL_START) != 0)
      {
         if ((channel.status & CHANNEL_STOP) != 0 || channel.count >= sample.length)
         {
            channel.status = 0;
            return false;
         }

         int offset = (int)channel.count;
         channel.position = channel.voice.is_reversed ? sample.length - offset - 1 : offset;
         channel.count = (uint)(sample.length - offset);
         channel.fraction = 0;
         channel.status = PHASE_ATTACK | (sample.is_looped ? CHANNEL_LOOP : 0);
         level = attack(channel, 0);
      }
      else if ((channel.status & CHANNEL_ECHO) != 0)
      {
         bool is_over = channel.echo_length <= 1;
         channel.echo_length = (channel.echo_length - 1) & BYTE_MASK;

         if (is_over)
         {
            channel.status = 0;
            return false;
         }
      }
      else if ((channel.status & CHANNEL_STOP) != 0)
      {
         level = (level * channel.release) >> BYTE_BITS;

         if (level <= channel.echo_volume)
         {
            level = channel.echo_volume;
            channel.status = level == 0 ? 0 : channel.status | CHANNEL_ECHO;
         }
      }
      else if ((channel.status & CHANNEL_PHASE) == PHASE_DECAY)
      {
         level = (level * channel.decay) >> BYTE_BITS;

         if (level <= channel.sustain)
         {
            if (channel.sustain != 0)
            {
               level = channel.sustain;
               channel.status--;
            }
            else
            {
               level = channel.echo_volume;
               channel.status = level == 0 ? 0 : channel.status | CHANNEL_ECHO;
            }
         }
      }
      else if ((channel.status & CHANNEL_PHASE) == PHASE_ATTACK)
      {
         level = attack(channel, level);
      }

      if (channel.status == 0)
      {
         return false;
      }

      channel.envelope = level;
      int loudness = ((bank.master_volume + 1) * level) >> MASTER_SHIFT;
      channel.envelope_right = (channel.right * loudness) >> BYTE_BITS;
      channel.envelope_left = (channel.left * loudness) >> BYTE_BITS;
      return true;

      static int attack(Channel channel, int level)
      {
         level += channel.attack;

         if (level >= LEVEL_MAX)
         {
            level = LEVEL_MAX;
            channel.status--;
         }

         return level;
      }
   }

   private uint step_of(Channel channel) => channel.voice.is_fixed_rate ? STEP_ONE : divider * channel.frequency;

   private static int loop_of(Channel channel)
   {
      PlayedSample sample = channel.voice.sample!;
      bool is_looped = (channel.status & CHANNEL_LOOP) != 0 && !channel.voice.is_reversed;
      return is_looped ? sample.length - sample.loop_start : 0;
   }

   /// <summary>Goes on in a sample.</summary>
   /// <returns>Whether it goes on, rather than ending there.</returns>
   private static bool advance(ref int position, ref int count, int steps, int direction, int loop, int loop_start)
   {
      count -= steps;

      if (count > 0)
      {
         position += direction * steps;
         return true;
      }

      if (loop == 0)
      {
         return false;
      }

      int over = -count % loop;
      count = loop - over;
      position = loop_start + over;
      return true;
   }

   /// <summary>Mixes a channel's frame; between two of its levels it takes a straight line.</summary>
   private void mix_channel(Channel channel, Span<sbyte> right, Span<sbyte> left)
   {
      PlayedSample sample = channel.voice.sample!;
      int direction = channel.voice.is_reversed ? -1 : 1;
      int loop = loop_of(channel);
      uint step = step_of(channel);
      uint fraction = channel.fraction;
      int position = channel.position;
      int count = (int)channel.count;
      int level = sample.at(position);
      int change = sample.at(position + direction) - level;

      for (int i = 0; i < right.Length; i++)
      {
         int value = level + (unchecked((int)(fraction * (uint)change)) >> FRACTION_BITS);
         right[i] = unchecked((sbyte)(right[i] + ((channel.envelope_right * value) >> BYTE_BITS)));
         left[i] = unchecked((sbyte)(left[i] + ((channel.envelope_left * value) >> BYTE_BITS)));
         fraction = unchecked(fraction + step);
         int steps = (int)(fraction >> FRACTION_BITS);

         if (steps == 0)
         {
            continue;
         }

         fraction &= ~FRACTION_CLEAR;

         if (!advance(ref position, ref count, steps, direction, loop, sample.loop_start))
         {
            channel.status = 0;
            return;
         }

         level = sample.at(position);
         change = sample.at(position + direction) - level;
      }

      channel.fraction = fraction;
      channel.position = position;
      channel.count = (uint)count;
   }

   private void begin_fine(int segment, int next)
   {
      int samples = output_samples;
      ReadOnlySpan<short> now = history.AsSpan(segment * samples * SIDES, samples * SIDES);
      ReadOnlySpan<short> later = history.AsSpan(next * samples * SIDES, samples * SIDES);

      for (int i = 0; i < samples; i++)
      {
         int sum = now[i * SIDES] + now[i * SIDES + 1] + later[i * SIDES] + later[i * SIDES + 1];
         fine_right[i] = fine_left[i] = (sum * reverb) >> REVERB_SHIFT;
      }
   }

   /// <summary>Mixes a channel's frame with four times the samples; the channel stays where it is.</summary>
   private void mix_fine(Channel channel)
   {
      PlayedSample sample = channel.voice.sample!;
      int direction = channel.voice.is_reversed ? -1 : 1;
      int loop = loop_of(channel);
      uint step = step_of(channel);
      uint fraction = (channel.fraction & FRACTION_MASK) << (FINE_FRACTION_BITS - FRACTION_BITS);
      int position = channel.position;
      int count = (int)channel.count;
      long level = sample.at(position);
      long change = sample.at(position + direction) - level;

      for (int i = 0; i < fine_right.Length; i++)
      {
         int value = (int)((level << BYTE_BITS) + ((fraction * change) >> (FINE_FRACTION_BITS - BYTE_BITS)));
         fine_right[i] += (channel.envelope_right * value) >> BYTE_BITS;
         fine_left[i] += (channel.envelope_left * value) >> BYTE_BITS;
         fraction = unchecked(fraction + step);
         int steps = (int)(fraction >> FINE_FRACTION_BITS);

         if (steps == 0)
         {
            continue;
         }

         fraction &= FINE_FRACTION_MASK;

         if (!advance(ref position, ref count, steps, direction, loop, sample.loop_start))
         {
            return;
         }

         level = sample.at(position);
         change = sample.at(position + direction) - level;
      }
   }

   private void end_fine(int segment)
   {
      Span<short> kept = history.AsSpan(segment * output_samples * SIDES, output_samples * SIDES);

      for (int i = 0; i < output_samples; i++)
      {
         kept[i * SIDES] = (short)Math.Clamp(fine_right[i], short.MinValue, short.MaxValue);
         kept[i * SIDES + 1] = (short)Math.Clamp(fine_left[i], short.MinValue, short.MaxValue);
      }
   }

   /// <summary>Plays one frame: the tones with the ring, or with the fine mix.</summary>
   private void play_out(Span<short> output)
   {
      if (is_fine)
      {
         int segment = segments_left <= 1 ? 0 : segments - (segments_left - 1);
         tones.run_fine(history.AsSpan(segment * output_samples * SIDES, output_samples * SIDES), output);
      }
      else
      {
         tones.run(ring_right.AsSpan(read_position, frame_samples), ring_left.AsSpan(read_position, frame_samples),
                   output);
      }

      read_position += frame_samples;
   }
}
