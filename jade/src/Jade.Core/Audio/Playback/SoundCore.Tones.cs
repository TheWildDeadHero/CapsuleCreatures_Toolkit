using Jade.Core.Compilers.Audio;

namespace Jade.Core.Audio.Playback;

/// <content>The four tone channels: their envelopes, and the registers they write.</content>
internal sealed partial class SoundCore
{
   private const int TONE_VOLUME = 1;
   private const int TONE_PITCH = 2;
   private const int TONE_PAN_BASE = 0x11;
   private const int TONE_LEVEL_MAX = 15;
   private const int TONE_LEVEL_SHIFT = 4;
   private const int TONE_SUSTAIN_FRAMES = 7;
   private const int PAN_RIGHT = 0x0F;
   private const int PAN_LEFT = 0xF0;
   private const int ENVELOPE_FRAMES = 14;
   private const int PHASE_ATTACK = 3;
   private const int PHASE_DECAY = 2;
   private const int PHASE_SUSTAIN = 1;
   private const int PHASE_RELEASE = 0;
   private const int ENVELOPE_UP = 0x08;
   private const int ENVELOPE_MASK = 0x0F;
   private const int CONTROL_TRIGGER = 0x80;
   private const int CONTROL_LENGTH = 0x40;
   private const int DUTY_SHIFT = 6;
   private const int NOISE_PERIOD_SHIFT = 3;
   private const int NOISE_PERIOD_BIT = 0x08;
   private const int SWEEP_DOWN = 0x08;
   private const int WAVE_ON = 0x80;
   private const int WAVE_BANK = 0x40;
   private const int EVEN_STEP = 1;
   private const int EVEN_MASK = 0x7FE;

   /// <summary>The wave channel's volume register for each level.</summary>
   private static readonly byte[] wave_volumes =
      [0, 0, 0x60, 0x60, 0x60, 0x60, 0x40, 0x40, 0x40, 0x40, 0x80, 0x80, 0x80, 0x80, 0x20, 0x20];

   private static readonly ToneRegisters[] tone_registers =
   [
      new(ToneModel.NR10, ToneModel.NR11, ToneModel.NR12, ToneModel.NR13, ToneModel.NR14),
      new(ToneModel.NR10, ToneModel.NR21, ToneModel.NR22, ToneModel.NR23, ToneModel.NR24),
      new(ToneModel.NR30, ToneModel.NR31, ToneModel.NR32, ToneModel.NR33, ToneModel.NR34),
      new(ToneModel.NR10, ToneModel.NR41, ToneModel.NR42, ToneModel.NR43, ToneModel.NR44),
   ];

   private int envelope_frame;

   /// <summary>What a tone's envelope does next.</summary>
   private enum ToneStep
   {
      /// <summary>The frame's step is done.</summary>
      Done,

      /// <summary>It counts on.</summary>
      Counted,

      /// <summary>The tone ends.</summary>
      Off,
   }

   /// <summary>A tone channel's registers.</summary>
   /// <param name="first">The sweep of the first square, or the wave's switch.</param>
   /// <param name="length">Its duty and length.</param>
   /// <param name="volume">Its volume and envelope.</param>
   /// <param name="pitch">The low bits of its frequency.</param>
   /// <param name="control">The high ones, and its start.</param>
   private readonly record struct ToneRegisters(int first, int length, int volume, int pitch, int control);

   /// <summary>Silences a tone channel.</summary>
   private void stop_tone(VoiceKind kind)
   {
      ToneRegisters registers = tone_registers[kind - VoiceKind.SquareSweep];

      if (kind == VoiceKind.Wave)
      {
         tones.write(registers.first, 0);
      }
      else
      {
         tones.write(registers.volume, ENVELOPE_UP);
         tones.write(registers.control, CONTROL_TRIGGER);
      }
   }

   private void run_tones()
   {
      // The envelopes run at 64 steps a second, a little faster than the frames: each 15th frame has two.
      envelope_frame = envelope_frame == 0 ? ENVELOPE_FRAMES : envelope_frame - 1;

      foreach (Channel channel in channels.AsSpan(TONES_FIRST))
      {
         if ((channel.status & CHANNEL_ON) != 0)
         {
            run_tone(channel);
         }
      }
   }

   private void run_tone(Channel channel)
   {
      ToneRegisters registers = tone_registers[channel.voice.kind - VoiceKind.SquareSweep];
      bool is_wave = channel.voice.kind == VoiceKind.Wave;

      // The low bits of the envelope register: which way the hardware's own envelope goes, and how fast.
      int slope = tones.read(registers.volume);
      ToneStep step = run_envelope(channel, registers, ref slope);

      if (step == ToneStep.Counted && envelope_frame == 0)
      {
         step = next_level(channel, ref slope);
      }

      if (step == ToneStep.Off)
      {
         stop_tone(channel.voice.kind);
         channel.status = 0;
         channel.changes = 0;
         return;
      }

      if ((channel.changes & TONE_PITCH) != 0)
      {
         if (channel.voice.has_even_pitch && channel.voice.kind != VoiceKind.Noise)
         {
            channel.frequency = (channel.frequency + EVEN_STEP) & EVEN_MASK;
         }

         int kept = channel.voice.kind == VoiceKind.Noise ? tones.read(registers.pitch) & NOISE_PERIOD_BIT : 0;
         tones.write(registers.pitch, kept | (int)channel.frequency);
         channel.control = (channel.control & (CONTROL_TRIGGER | CONTROL_LENGTH)) +
                           ((int)(channel.frequency >> BYTE_BITS) & BYTE_MASK);
         tones.write(registers.control, channel.control);
      }

      if ((channel.changes & TONE_VOLUME) != 0)
      {
         tones.write(ToneModel.NR51, (tones.read(ToneModel.NR51) & ~channel.pan_mask) | channel.pan);

         if (is_wave)
         {
            // A song can set a higher sustain than a tone has levels; only the low bits count then.
            tones.write(registers.volume, wave_volumes[channel.envelope & TONE_LEVEL_MAX]);

            if ((channel.control & CONTROL_TRIGGER) != 0)
            {
               tones.write(registers.first, WAVE_ON);
               tones.write(registers.control, channel.control);
               channel.control &= ~CONTROL_TRIGGER;
            }
         }
         else
         {
            tones.write(registers.volume, (slope & ENVELOPE_MASK) + (channel.envelope << TONE_LEVEL_SHIFT));
            tones.write(registers.control, channel.control | CONTROL_TRIGGER);

            if (channel.voice.kind == VoiceKind.SquareSweep && (tones.read(registers.first) & SWEEP_DOWN) == 0)
            {
               tones.write(registers.control, channel.control | CONTROL_TRIGGER);
            }
         }
      }

      channel.changes = 0;
   }

   /// <summary>Starts, releases or goes on with a tone's envelope.</summary>
   private ToneStep run_envelope(Channel channel, ToneRegisters registers, ref int slope)
   {
      if ((channel.status & CHANNEL_START) != 0)
      {
         return (channel.status & CHANNEL_STOP) != 0 ? ToneStep.Off : start_tone(channel, registers, ref slope);
      }

      if ((channel.status & CHANNEL_ECHO) != 0)
      {
         channel.echo_length = (channel.echo_length - 1) & BYTE_MASK;
         return signed(channel.echo_length) <= 0 ? ToneStep.Off : ToneStep.Done;
      }

      if ((channel.status & CHANNEL_STOP) != 0 && (channel.status & CHANNEL_PHASE) != 0)
      {
         channel.status &= ~CHANNEL_PHASE;
         channel.counter = channel.release;

         if (channel.release == 0)
         {
            return start_echo(channel, ref slope);
         }

         channel.changes |= TONE_VOLUME;
         slope = channel.release;
         return count(channel);
      }

      return next_level(channel, ref slope);
   }

   private ToneStep start_tone(Channel channel, ToneRegisters registers, ref int slope)
   {
      PlayedVoice voice = channel.voice;
      channel.status = PHASE_ATTACK;
      channel.changes = TONE_VOLUME | TONE_PITCH;
      set_goal(channel);
      channel.control = channel.length != 0 ? CONTROL_LENGTH : 0;

      if (voice.kind == VoiceKind.Wave)
      {
         if (!ReferenceEquals(voice.wave, channel.loaded_wave))
         {
            tones.write(registers.first, WAVE_BANK);
            tones.write_wave(voice.wave);
            channel.loaded_wave = voice.wave;
         }

         tones.write(registers.first, 0);
         tones.write(registers.length, channel.length);
         channel.control |= CONTROL_TRIGGER;
      }
      else
      {
         slope = channel.attack + ENVELOPE_UP;

         if (voice.kind == VoiceKind.Noise)
         {
            tones.write(registers.length, channel.length);
            tones.write(registers.pitch, voice.shape << NOISE_PERIOD_SHIFT);
         }
         else
         {
            if (voice.kind == VoiceKind.SquareSweep)
            {
               tones.write(registers.first, channel.sweep);
            }

            tones.write(registers.length, (voice.shape << DUTY_SHIFT) + channel.length);
         }
      }

      channel.counter = channel.attack;

      if (channel.attack == 0)
      {
         return start_decay(channel, ref slope);
      }

      channel.envelope = 0;
      return count(channel);
   }

   private static ToneStep count(Channel channel)
   {
      channel.counter = (channel.counter - 1) & BYTE_MASK;
      return ToneStep.Counted;
   }

   /// <summary>Counts on, or takes the envelope to its next level.</summary>
   private ToneStep next_level(Channel channel, ref int slope)
   {
      if (channel.counter != 0)
      {
         return count(channel);
      }

      channel.changes |= channel.voice.kind == VoiceKind.Wave ? TONE_VOLUME : 0;
      set_goal(channel);

      switch (channel.status & CHANNEL_PHASE)
      {
         case PHASE_RELEASE:
            channel.envelope = (channel.envelope - 1) & BYTE_MASK;

            if (signed(channel.envelope) <= 0)
            {
               return start_echo(channel, ref slope);
            }

            channel.counter = channel.release;
            break;

         case PHASE_SUSTAIN:
            channel.envelope = channel.sustain_goal;
            channel.counter = TONE_SUSTAIN_FRAMES;
            break;

         case PHASE_DECAY:
            channel.envelope = (channel.envelope - 1) & BYTE_MASK;

            if (signed(channel.envelope) <= signed(channel.sustain_goal))
            {
               return start_sustain(channel, ref slope);
            }

            channel.counter = channel.decay;
            break;

         default:
            channel.envelope = (channel.envelope + 1) & BYTE_MASK;

            if (channel.envelope >= channel.goal)
            {
               return start_decay(channel, ref slope);
            }

            channel.counter = channel.attack;
            break;
      }

      return count(channel);
   }

   private static ToneStep start_decay(Channel channel, ref int slope)
   {
      channel.status--;
      channel.counter = channel.decay;

      if (channel.counter == 0)
      {
         return start_sustain(channel, ref slope);
      }

      channel.changes |= TONE_VOLUME;
      channel.envelope = channel.goal;
      slope = channel.decay;
      return count(channel);
   }

   private static ToneStep start_sustain(Channel channel, ref int slope)
   {
      if (channel.sustain == 0)
      {
         channel.status &= ~CHANNEL_PHASE;
         return start_echo(channel, ref slope);
      }

      channel.status--;
      channel.changes |= TONE_VOLUME;
      slope = ENVELOPE_UP;
      channel.envelope = channel.sustain_goal;
      channel.counter = TONE_SUSTAIN_FRAMES;
      return count(channel);
   }

   /// <summary>The quiet rest of a note, or its end.</summary>
   private static ToneStep start_echo(Channel channel, ref int slope)
   {
      channel.envelope = ((channel.goal * channel.echo_volume + BYTE_MASK) >> BYTE_BITS) & BYTE_MASK;

      if (channel.envelope == 0)
      {
         return ToneStep.Off;
      }

      channel.status |= CHANNEL_ECHO;
      channel.changes |= TONE_VOLUME;
      slope = ENVELOPE_UP;
      return ToneStep.Done;
   }

   /// <summary>A tone's level and sides. A tone is only ever on one side, on the other, or on both.</summary>
   private void set_goal(Channel channel)
   {
      bool is_right = !is_mono && channel.right >= channel.left && channel.right / TWICE >= channel.left;
      bool is_left = !is_mono && channel.right < channel.left && channel.left / TWICE >= channel.right;
      channel.goal = ((channel.left + channel.right) & BYTE_MASK) >> TONE_LEVEL_SHIFT;
      channel.pan = (is_right ? PAN_RIGHT : is_left ? PAN_LEFT : BYTE_MASK) & channel.pan_mask;
      channel.sustain_goal = (channel.goal * channel.sustain + TONE_LEVEL_MAX) >> TONE_LEVEL_SHIFT;
   }
}
