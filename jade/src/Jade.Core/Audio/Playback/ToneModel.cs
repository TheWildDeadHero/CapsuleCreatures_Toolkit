using Jade.Core.Compilers.Audio;

namespace Jade.Core.Audio.Playback;

/// <summary>
/// The console's four tone channels (two squares, a wave and noise) and its final mix, in whole numbers, as the
/// engine models them for computers (src/hal/common/apu_model).
/// </summary>
internal sealed class ToneModel
{
   /// <summary>Sweep of the first square.</summary>
   public const int NR10 = 0x00;

   /// <summary>Its duty and length.</summary>
   public const int NR11 = 0x02;

   /// <summary>Its volume and envelope.</summary>
   public const int NR12 = 0x03;

   /// <summary>The low bits of its frequency.</summary>
   public const int NR13 = 0x04;

   /// <summary>The high ones, and its start.</summary>
   public const int NR14 = 0x05;

   /// <summary>Duty and length of the second square.</summary>
   public const int NR21 = 0x08;

   /// <summary>Its volume and envelope.</summary>
   public const int NR22 = 0x09;

   /// <summary>The low bits of its frequency.</summary>
   public const int NR23 = 0x0C;

   /// <summary>The high ones, and its start.</summary>
   public const int NR24 = 0x0D;

   /// <summary>The wave's switch and bank.</summary>
   public const int NR30 = 0x10;

   /// <summary>Its length.</summary>
   public const int NR31 = 0x12;

   /// <summary>Its volume.</summary>
   public const int NR32 = 0x13;

   /// <summary>The low bits of its frequency.</summary>
   public const int NR33 = 0x14;

   /// <summary>The high ones, and its start.</summary>
   public const int NR34 = 0x15;

   /// <summary>Length of the noise.</summary>
   public const int NR41 = 0x18;

   /// <summary>Its volume and envelope.</summary>
   public const int NR42 = 0x19;

   /// <summary>Its frequency and period.</summary>
   public const int NR43 = 0x1C;

   /// <summary>Its start.</summary>
   public const int NR44 = 0x1D;

   /// <summary>The volumes of the two sides.</summary>
   public const int NR50 = 0x20;

   /// <summary>Which channels go to which side.</summary>
   public const int NR51 = 0x21;

   private const int REGISTERS = 0x30;
   private const int CHANNELS = 4;
   private const int SIDES = 2;
   private const int WAVE_CHANNEL = 2;
   private const int NOISE_CHANNEL = 3;

   private const int TRIGGER = 0x80;
   private const int LENGTH_ENABLE = 0x40;
   private const int LENGTH_MASK = 0x3F;
   private const int FREQUENCY_HIGH_MASK = 0x07;
   private const int LENGTH_RANGE = 64;
   private const int WAVE_LENGTH_RANGE = 256;
   private const int DUTY_SHIFT = 6;
   private const int VOLUME_MASK = 0xF8;
   private const int VOLUME_SHIFT = 4;
   private const int ENVELOPE_UP = 0x08;
   private const int ENVELOPE_PERIOD = 0x07;
   private const int LEVEL_MAX = 15;
   private const int SWEEP_SHIFT_MASK = 0x07;
   private const int SWEEP_DOWN = 0x08;
   private const int SWEEP_TIME_SHIFT = 4;
   private const int SWEEP_TIME_MASK = 0x07;
   private const int SWEEP_TIME_ZERO = 8;
   private const int FREQUENCY_RANGE = 2048;
   private const int WAVE_ON = 0x80;
   private const int WAVE_BANK_SHIFT = 6;
   private const int WAVE_LOUD = 0x80;
   private const int WAVE_LOUD_FACTOR = 3;
   private const int WAVE_LOUD_SHIFT = 2;
   private const int WAVE_VOLUME_SHIFT = 5;
   private const int WAVE_VOLUME_MASK = 0x03;
   private const int WAVE_BANKS = 2;
   private const int LEVELS_PER_BYTE = 2;
   private const int WAVE_BYTES = AudioRules.WAVE_DIGITS / LEVELS_PER_BYTE;
   private const int NIBBLE_BITS = 4;
   private const int NIBBLE_MASK = 0x0F;
   private const int NOISE_DIVISOR_MASK = 0x07;
   private const int NOISE_NARROW = 0x08;
   private const int NOISE_SHIFT_SHIFT = 4;
   private const int NOISE_SHIFT_STOP = 14;
   private const int NOISE_START = 0x7FFF;
   private const int NOISE_TOP_BIT = 14;
   private const int NOISE_NARROW_BIT = 6;
   private const int SIDE_VOLUME_MASK = 0x07;
   private const int LEFT_SHIFT = 4;

   private const int FRAME_CYCLES = 280896;
   private const int SEQUENCER_CYCLES = 32768;
   private const int SEQUENCER_STEPS = 8;
   private const int LENGTH_STEPS = 2;
   private const int SWEEP_STEP_FIRST = 2;
   private const int SWEEP_STEP_SECOND = 6;
   private const int ENVELOPE_STEP = 7;
   private const int SQUARE_CYCLES = 16;
   private const int WAVE_CYCLES = 8;
   private const int NOISE_HALF_CYCLES = 32;
   private const int NOISE_CYCLES = 64;
   private const int DUTY_STEPS = 8;

   private const int TONE_GAIN = 2;
   private const int STEREO_GAIN = 4;
   private const int MONO_GAIN = 2;
   private const int BIAS = 0x200;
   private const int OUTPUT_MAX = 0x3FF;
   private const int OUTPUT_CUT = 0x03;
   private const int OUTPUT_SHIFT = 6;
   private const int BYTE_BITS = 8;

   /// <summary>The levels of a square over its eight steps, first bit first.</summary>
   private static readonly byte[] duties = [0x01, 0x81, 0x87, 0x7E];

   /// <summary>Each channel's registers: length, volume, frequency and control.</summary>
   private static readonly (int length, int volume, int pitch, int control)[] places =
      [(NR11, NR12, NR13, NR14), (NR21, NR22, NR23, NR24), (NR31, NR32, NR33, NR34), (NR41, NR42, NR43, NR44)];

   private readonly byte[] registers = new byte[REGISTERS];
   private readonly byte[] waves = new byte[WAVE_BYTES * WAVE_BANKS];
   private readonly Tone[] tones = [new(), new(), new(), new()];
   private bool is_stereo = true;
   private int noise = NOISE_START;
   private int sequencer_cycles;
   private int sequencer_step;
   private int sweep_frequency;
   private int sweep_timer;
   private bool is_sweeping;

   /// <summary>One tone channel.</summary>
   private sealed class Tone
   {
      public bool is_on;
      public int level;
      public int envelope_timer;
      public int length;
      public int frequency;

      /// <summary>Its place in the duty or the wave.</summary>
      public int position;

      /// <summary>Cycles until the next place.</summary>
      public int timer;
   }

   /// <summary>Starts with the registers as the engine sets them.</summary>
   public ToneModel()
   {
      const int BOTH_SIDES_FULL = 0x77;

      foreach (int channel in (int[])[0, 1, NOISE_CHANNEL])
      {
         write(places[channel].volume, ENVELOPE_UP);
         write(places[channel].control, TRIGGER);
      }

      write(NR50, BOTH_SIDES_FULL);
   }

   /// <summary>Chooses stereo, or both sides the same.</summary>
   public void set_output(bool is_stereo)
   {
      this.is_stereo = is_stereo;
   }

   /// <summary>A register as it was last written.</summary>
   public int read(int register) => registers[register];

   /// <summary>Writes a register.</summary>
   public void write(int register, int value)
   {
      registers[register] = unchecked((byte)value);
      value = registers[register];

      for (int i = 0; i < CHANNELS; i++)
      {
         Tone tone = tones[i];

         if (register == places[i].length)
         {
            tone.length = i == WAVE_CHANNEL ? WAVE_LENGTH_RANGE - value : LENGTH_RANGE - (value & LENGTH_MASK);
         }
         else if (register == places[i].volume && i != WAVE_CHANNEL && (value & VOLUME_MASK) == 0)
         {
            tone.is_on = false;
         }
         else if (register == places[i].pitch || register == places[i].control)
         {
            tone.frequency = frequency_of(i);
         }

         if (register == places[i].control && (value & TRIGGER) != 0)
         {
            start(i);
         }
      }

      if (register == NR30 && (value & WAVE_ON) == 0)
      {
         tones[WAVE_CHANNEL].is_on = false;
      }
   }

   /// <summary>Loads a wave into the bank that does not play.</summary>
   public void write_wave(ReadOnlySpan<byte> wave)
   {
      int bank = ((registers[NR30] >> WAVE_BANK_SHIFT) & 1) ^ 1;
      wave.CopyTo(waves.AsSpan(bank * WAVE_BYTES));
   }

   /// <summary>Runs one frame.</summary>
   /// <param name="right">The mixed samples of the right side.</param>
   /// <param name="left">Those of the left side.</param>
   /// <param name="output">Gets the frame, left and right in turn.</param>
   public void run(ReadOnlySpan<sbyte> right, ReadOnlySpan<sbyte> left, Span<short> output)
   {
      int done = 0;

      for (int i = 0; i < right.Length; i++)
      {
         done = run_to(i, right.Length, done);
         (int on_left, int on_right) = is_stereo
            ? (left[i] * STEREO_GAIN, right[i] * STEREO_GAIN)
            : ((left[i] + right[i]) * MONO_GAIN, (left[i] + right[i]) * MONO_GAIN);
         output[i * SIDES] = level_of(on_left + tones_of(true));
         output[i * SIDES + 1] = level_of(on_right + tones_of(false));
      }

      // The output has ten bits, of which it keeps eight.
      static short level_of(int sum)
      {
         int level = Math.Clamp(sum + BIAS, 0, OUTPUT_MAX) & ~OUTPUT_CUT;
         return (short)((level - BIAS) << OUTPUT_SHIFT);
      }
   }

   /// <summary>Runs one frame of the fine mix, in 16 bits.</summary>
   /// <param name="mixed">The mixed samples, right and left in turn.</param>
   /// <param name="output">Gets the frame, left and right in turn.</param>
   public void run_fine(ReadOnlySpan<short> mixed, Span<short> output)
   {
      int samples = mixed.Length / SIDES;
      int done = 0;

      for (int i = 0; i < samples; i++)
      {
         done = run_to(i, samples, done);
         (int right, int left) = (mixed[i * SIDES], mixed[i * SIDES + 1]);
         int both = (left >> 1) + (right >> 1);
         (int on_left, int on_right) = is_stereo ? (left, right) : (both, both);
         output[i * SIDES] = clamp(on_left + (tones_of(true) << OUTPUT_SHIFT));
         output[i * SIDES + 1] = clamp(on_right + (tones_of(false) << OUTPUT_SHIFT));
      }

      static short clamp(int level) => (short)Math.Clamp(level, short.MinValue, short.MaxValue);
   }

   /// <summary>Runs the channels up to a sample of the frame.</summary>
   /// <returns>The frame's cycles so far.</returns>
   private int run_to(int sample, int samples, int done)
   {
      int until = (int)((sample + 1L) * FRAME_CYCLES / samples);
      run(until - done);
      return until;
   }

   private int frequency_of(int channel)
   {
      return registers[places[channel].pitch] |
             ((registers[places[channel].control] & FREQUENCY_HIGH_MASK) << BYTE_BITS);
   }

   private void start(int channel)
   {
      Tone tone = tones[channel];
      int envelope = registers[places[channel].volume];
      bool is_wave = channel == WAVE_CHANNEL;
      tone.is_on = is_wave ? (registers[NR30] & WAVE_ON) != 0 : (envelope & VOLUME_MASK) != 0;
      tone.frequency = frequency_of(channel);
      tone.timer = period_of(channel);

      if (tone.length == 0)
      {
         tone.length = is_wave ? WAVE_LENGTH_RANGE : LENGTH_RANGE;
      }

      if (is_wave)
      {
         tone.position = 0;
         return;
      }

      tone.level = envelope >> VOLUME_SHIFT;
      tone.envelope_timer = envelope & ENVELOPE_PERIOD;
      noise = channel == NOISE_CHANNEL ? NOISE_START : noise;

      if (channel == 0)
      {
         int time = sweep_time;
         sweep_frequency = tone.frequency;
         sweep_timer = time != 0 ? time : SWEEP_TIME_ZERO;
         is_sweeping = time != 0 || has_sweep;
         tone.is_on &= !has_sweep || swept < FREQUENCY_RANGE;
      }
   }

   private int sweep_time => (registers[NR10] >> SWEEP_TIME_SHIFT) & SWEEP_TIME_MASK;

   private bool has_sweep => (registers[NR10] & SWEEP_SHIFT_MASK) != 0;

   /// <summary>The frequency after the next step of the sweep.</summary>
   private int swept
   {
      get
      {
         int change = sweep_frequency >> (registers[NR10] & SWEEP_SHIFT_MASK);
         return sweep_frequency + ((registers[NR10] & SWEEP_DOWN) != 0 ? -change : change);
      }
   }

   /// <summary>Cycles between two places of a channel.</summary>
   private int period_of(int channel)
   {
      if (channel == NOISE_CHANNEL)
      {
         int divisor = registers[NR43] & NOISE_DIVISOR_MASK;
         return (divisor == 0 ? NOISE_HALF_CYCLES : divisor * NOISE_CYCLES) << (registers[NR43] >> NOISE_SHIFT_SHIFT);
      }

      return (FREQUENCY_RANGE - tones[channel].frequency) * (channel == WAVE_CHANNEL ? WAVE_CYCLES : SQUARE_CYCLES);
   }

   private void run(int cycles)
   {
      while (cycles > 0)
      {
         // Up to the next step of the sequencer, so that the channels change just then.
         int part = Math.Min(cycles, SEQUENCER_CYCLES - sequencer_cycles);

         for (int i = 0; i < NOISE_CHANNEL; i++)
         {
            Tone tone = tones[i];

            if (tone.is_on)
            {
               tone.timer -= part;

               if (tone.timer <= 0)
               {
                  int period = period_of(i);
                  int steps = 1 - tone.timer / period;
                  tone.timer += steps * period;
                  tone.position = (tone.position + steps) % (i == WAVE_CHANNEL ? AudioRules.WAVE_DIGITS : DUTY_STEPS);
               }
            }
         }

         run_noise(part);
         cycles -= part;
         sequencer_cycles += part;

         if (sequencer_cycles == SEQUENCER_CYCLES)
         {
            sequencer_cycles = 0;
            step_sequencer();
         }
      }
   }

   private void run_noise(int cycles)
   {
      Tone tone = tones[NOISE_CHANNEL];

      if (!tone.is_on || registers[NR43] >> NOISE_SHIFT_SHIFT >= NOISE_SHIFT_STOP)
      {
         return;
      }

      tone.timer -= cycles;

      while (tone.timer <= 0)
      {
         tone.timer += period_of(NOISE_CHANNEL);
         int bit = (noise ^ (noise >> 1)) & 1;
         noise = (noise >> 1) | (bit << NOISE_TOP_BIT);

         if ((registers[NR43] & NOISE_NARROW) != 0)
         {
            noise = (noise & ~(1 << NOISE_NARROW_BIT)) | (bit << NOISE_NARROW_BIT);
         }
      }
   }

   /// <summary>One of the 512 steps a second that count lengths, sweeps and envelopes.</summary>
   private void step_sequencer()
   {
      int step = sequencer_step;
      sequencer_step = (step + 1) % SEQUENCER_STEPS;

      for (int i = 0; i < CHANNELS && step % LENGTH_STEPS == 0; i++)
      {
         Tone tone = tones[i];

         if ((registers[places[i].control] & LENGTH_ENABLE) != 0 && tone.length > 0)
         {
            tone.length--;
            tone.is_on &= tone.length != 0;
         }
      }

      if (step is SWEEP_STEP_FIRST or SWEEP_STEP_SECOND)
      {
         step_sweep();
      }

      for (int i = 0; i < CHANNELS && step == ENVELOPE_STEP; i++)
      {
         int envelope = registers[places[i].volume];
         int period = envelope & ENVELOPE_PERIOD;
         Tone tone = tones[i];

         if (i == WAVE_CHANNEL || period == 0)
         {
            continue;
         }

         tone.envelope_timer = Math.Max(tone.envelope_timer - 1, 0);

         if (tone.envelope_timer == 0)
         {
            tone.envelope_timer = period;
            int change = (envelope & ENVELOPE_UP) != 0 ? 1 : -1;
            tone.level = Math.Clamp(tone.level + change, 0, LEVEL_MAX);
         }
      }
   }

   private void step_sweep()
   {
      Tone tone = tones[0];
      sweep_timer = Math.Max(sweep_timer - 1, 0);

      if (sweep_timer > 0)
      {
         return;
      }

      int time = sweep_time;
      sweep_timer = time != 0 ? time : SWEEP_TIME_ZERO;

      if (!is_sweeping || time == 0)
      {
         return;
      }

      int next = swept;

      if (next < FREQUENCY_RANGE && has_sweep)
      {
         sweep_frequency = tone.frequency = next;
         next = swept;
      }

      tone.is_on &= next < FREQUENCY_RANGE;
   }

   /// <summary>What the tones add to one side, on the scale of the ten-bit output.</summary>
   private int tones_of(bool is_left)
   {
      int routing = registers[NR51] >> (is_left ? LEFT_SHIFT : 0);
      int sum = 0;

      for (int i = 0; i < CHANNELS; i++)
      {
         if (tones[i].is_on && ((routing >> i) & 1) != 0)
         {
            sum += level_of(i);
         }
      }

      int volume = ((registers[NR50] >> (is_left ? LEFT_SHIFT : 0)) & SIDE_VOLUME_MASK) + 1;
      return sum * TONE_GAIN * volume;
   }

   private int level_of(int channel)
   {
      Tone tone = tones[channel];

      if (channel == NOISE_CHANNEL)
      {
         return (noise & 1) == 0 ? tone.level : 0;
      }

      if (channel != WAVE_CHANNEL)
      {
         int duty = duties[registers[places[channel].length] >> DUTY_SHIFT];
         return ((duty >> (DUTY_STEPS - 1 - tone.position)) & 1) != 0 ? tone.level : 0;
      }

      int bank = (registers[NR30] >> WAVE_BANK_SHIFT) & 1;
      int pair = waves[bank * WAVE_BYTES + tone.position / LEVELS_PER_BYTE];
      int level = tone.position % LEVELS_PER_BYTE == 0 ? pair >> NIBBLE_BITS : pair & NIBBLE_MASK;
      int volume = registers[NR32];

      if ((volume & WAVE_LOUD) != 0)
      {
         return (level * WAVE_LOUD_FACTOR) >> WAVE_LOUD_SHIFT;
      }

      int code = (volume >> WAVE_VOLUME_SHIFT) & WAVE_VOLUME_MASK;
      return code == 0 ? 0 : level >> (code - 1);
   }
}
