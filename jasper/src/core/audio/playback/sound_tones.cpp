/// @file
/// See sound_core.h: the four tone channels, their envelopes, and the registers they write.
#include "audio/playback/sound_bits.h"
#include "audio/playback/sound_core.h"

namespace jasper::audio
{

namespace
{

using namespace tone_registers;

constexpr int kToneLevelMax = 15;
constexpr int kToneLevelShift = 4;
constexpr int kToneSustainFrames = 7;
constexpr int kPanRight = 0x0F;
constexpr int kPanLeft = 0xF0;
constexpr int kEnvelopeFrames = 14;

/// @name Bits of the registers
///@{
constexpr int kEnvelopeUp = 0x08;
constexpr int kEnvelopeMask = 0x0F;
constexpr int kControlTrigger = 0x80;
constexpr int kControlLength = 0x40;
constexpr int kDutyShift = 6;
constexpr int kNoisePeriodShift = 3;
constexpr int kNoisePeriodBit = 0x08;
constexpr int kSweepDown = 0x08;
constexpr int kWaveOn = 0x80;
constexpr int kWaveBank = 0x40;
///@}

constexpr uint32_t kEvenMask = 0x7FE;
constexpr int kByteBits = bytes::kBitsPerByte;

/// The wave channel's volume register for each level.
constexpr std::array<uint8_t, 16> kWaveVolumes = {0,    0,    0x60, 0x60, 0x60, 0x60, 0x40, 0x40,
                                                  0x40, 0x40, 0x80, 0x80, 0x80, 0x80, 0x20, 0x20};

} // namespace

const SoundCore::ToneRegisters& SoundCore::registers_of(VoiceKind kind)
{
   static constexpr std::array<ToneRegisters, kToneChannels> kRegisters = {{
      {kNr10, kNr11, kNr12, kNr13, kNr14}, {kNr10, kNr21, kNr22, kNr23, kNr24}, {kNr30, kNr31, kNr32, kNr33, kNr34},
      {kNr10, kNr41, kNr42, kNr43, kNr44},
   }};
   return kRegisters[static_cast<size_t>(kind) - static_cast<size_t>(VoiceKind::SquareSweep)];
}

void SoundCore::stop_tone(VoiceKind kind)
{
   const ToneRegisters& registers = registers_of(kind);

   if (kind == VoiceKind::Wave)
   {
      tones_.write(registers.first, 0);
   }
   else
   {
      tones_.write(registers.volume, kEnvelopeUp);
      tones_.write(registers.control, kControlTrigger);
   }
}

void SoundCore::run_tones()
{
   // The envelopes run at 64 steps a second, a little faster than the frames: each 15th frame has two.
   envelope_frame_ = envelope_frame_ == 0 ? kEnvelopeFrames : envelope_frame_ - 1;

   for (Channel& channel : std::span(channels_).subspan(kFirstToneChannel))
   {
      if ((channel.status & kChannelOn) != 0)
      {
         run_tone(channel);
      }
   }
}

void SoundCore::run_tone(Channel& channel)
{
   int slope = tones_.read(registers_of(channel.voice.kind).volume);
   ToneStep step = run_envelope(channel, slope);

   if (step == ToneStep::Counted && envelope_frame_ == 0)
   {
      step = next_level(channel, slope);
   }

   if (step == ToneStep::Off)
   {
      stop_tone(channel.voice.kind);
      channel.status = 0;
      channel.changes = 0;
      return;
   }

   if ((channel.changes & kTonePitch) != 0)
   {
      write_tone_pitch(channel);
   }

   if ((channel.changes & kToneVolume) != 0)
   {
      write_tone_volume(channel, slope);
   }

   channel.changes = 0;
}

void SoundCore::write_tone_pitch(Channel& channel)
{
   const ToneRegisters& registers = registers_of(channel.voice.kind);
   bool is_noise = channel.voice.kind == VoiceKind::Noise;

   if (channel.voice.has_even_pitch && !is_noise)
   {
      channel.frequency = (channel.frequency + 1) & kEvenMask;
   }

   int kept = is_noise ? tones_.read(registers.pitch) & kNoisePeriodBit : 0;
   tones_.write(registers.pitch, kept | static_cast<int>(channel.frequency));
   channel.control = (channel.control & (kControlTrigger | kControlLength)) +
                     (static_cast<int>(channel.frequency >> kByteBits) & kByteMask);
   tones_.write(registers.control, channel.control);
}

void SoundCore::write_tone_volume(Channel& channel, int slope)
{
   const ToneRegisters& registers = registers_of(channel.voice.kind);
   tones_.write(kNr51, (tones_.read(kNr51) & ~channel.pan_mask) | channel.pan);

   if (channel.voice.kind == VoiceKind::Wave)
   {
      // A song can set a higher sustain than a tone has levels; only the low bits count then.
      tones_.write(registers.volume, kWaveVolumes[channel.envelope & kToneLevelMax]);

      if ((channel.control & kControlTrigger) != 0)
      {
         tones_.write(registers.first, kWaveOn);
         tones_.write(registers.control, channel.control);
         channel.control &= ~kControlTrigger;
      }

      return;
   }

   tones_.write(registers.volume, (slope & kEnvelopeMask) + (channel.envelope << kToneLevelShift));
   tones_.write(registers.control, channel.control | kControlTrigger);

   if (channel.voice.kind == VoiceKind::SquareSweep && (tones_.read(registers.first) & kSweepDown) == 0)
   {
      tones_.write(registers.control, channel.control | kControlTrigger);
   }
}

SoundCore::ToneStep SoundCore::run_envelope(Channel& channel, int& slope)
{
   if ((channel.status & kChannelStart) != 0)
   {
      return (channel.status & kChannelStop) != 0 ? ToneStep::Off : start_tone(channel, slope);
   }

   if ((channel.status & kChannelEcho) != 0)
   {
      channel.echo_length = (channel.echo_length - 1) & kByteMask;
      return signed_byte(channel.echo_length) <= 0 ? ToneStep::Off : ToneStep::Done;
   }

   if ((channel.status & kChannelStop) != 0 && (channel.status & kChannelPhase) != 0)
   {
      channel.status &= ~kChannelPhase;
      channel.counter = channel.release;

      if (channel.release == 0)
      {
         return start_echo(channel, slope);
      }

      channel.changes |= kToneVolume;
      slope = channel.release;
      return count_on(channel);
   }

   return next_level(channel, slope);
}

SoundCore::ToneStep SoundCore::start_tone(Channel& channel, int& slope)
{
   const PlayedVoice& voice = channel.voice;
   const ToneRegisters& registers = registers_of(voice.kind);
   channel.status = kPhaseAttack;
   channel.changes = kToneVolume | kTonePitch;
   set_goal(channel);
   channel.control = channel.length != 0 ? kControlLength : 0;

   if (voice.kind == VoiceKind::Wave)
   {
      if (voice.wave != channel.loaded_wave)
      {
         tones_.write(registers.first, kWaveBank);
         tones_.write_wave(*voice.wave);
         channel.loaded_wave = voice.wave;
      }

      tones_.write(registers.first, 0);
      tones_.write(registers.length, channel.length);
      channel.control |= kControlTrigger;
   }
   else if (voice.kind == VoiceKind::Noise)
   {
      slope = channel.attack + kEnvelopeUp;
      tones_.write(registers.length, channel.length);
      tones_.write(registers.pitch, voice.shape << kNoisePeriodShift);
   }
   else
   {
      slope = channel.attack + kEnvelopeUp;

      if (voice.kind == VoiceKind::SquareSweep)
      {
         tones_.write(registers.first, channel.sweep);
      }

      tones_.write(registers.length, (voice.shape << kDutyShift) + channel.length);
   }

   channel.counter = channel.attack;

   if (channel.attack == 0)
   {
      return start_decay(channel, slope);
   }

   channel.envelope = 0;
   return count_on(channel);
}

SoundCore::ToneStep SoundCore::count_on(Channel& channel)
{
   channel.counter = (channel.counter - 1) & kByteMask;
   return ToneStep::Counted;
}

SoundCore::ToneStep SoundCore::next_level(Channel& channel, int& slope)
{
   if (channel.counter != 0)
   {
      return count_on(channel);
   }

   channel.changes |= channel.voice.kind == VoiceKind::Wave ? kToneVolume : 0;
   set_goal(channel);

   switch (channel.status & kChannelPhase)
   {
   case kPhaseRelease:
      channel.envelope = (channel.envelope - 1) & kByteMask;

      if (signed_byte(channel.envelope) <= 0)
      {
         return start_echo(channel, slope);
      }

      channel.counter = channel.release;
      break;

   case kPhaseSustain:
      channel.envelope = channel.sustain_goal;
      channel.counter = kToneSustainFrames;
      break;

   case kPhaseDecay:
      channel.envelope = (channel.envelope - 1) & kByteMask;

      if (signed_byte(channel.envelope) <= signed_byte(channel.sustain_goal))
      {
         return start_sustain(channel, slope);
      }

      channel.counter = channel.decay;
      break;

   default:
      channel.envelope = (channel.envelope + 1) & kByteMask;

      if (channel.envelope >= channel.goal)
      {
         return start_decay(channel, slope);
      }

      channel.counter = channel.attack;
      break;
   }

   return count_on(channel);
}

SoundCore::ToneStep SoundCore::start_decay(Channel& channel, int& slope)
{
   channel.status--;
   channel.counter = channel.decay;

   if (channel.counter == 0)
   {
      return start_sustain(channel, slope);
   }

   channel.changes |= kToneVolume;
   channel.envelope = channel.goal;
   slope = channel.decay;
   return count_on(channel);
}

SoundCore::ToneStep SoundCore::start_sustain(Channel& channel, int& slope)
{
   if (channel.sustain == 0)
   {
      channel.status &= ~kChannelPhase;
      return start_echo(channel, slope);
   }

   channel.status--;
   channel.changes |= kToneVolume;
   slope = kEnvelopeUp;
   channel.envelope = channel.sustain_goal;
   channel.counter = kToneSustainFrames;
   return count_on(channel);
}

SoundCore::ToneStep SoundCore::start_echo(Channel& channel, int& slope)
{
   channel.envelope = (channel.goal * channel.echo_volume + kByteMask) >> kByteBits & kByteMask;

   if (channel.envelope == 0)
   {
      return ToneStep::Off;
   }

   channel.status |= kChannelEcho;
   channel.changes |= kToneVolume;
   slope = kEnvelopeUp;
   return ToneStep::Done;
}

void SoundCore::set_goal(Channel& channel) const
{
   bool is_right = !is_mono_ && channel.right >= channel.left && channel.right / kTwice >= channel.left;
   bool is_left = !is_mono_ && channel.right < channel.left && channel.left / kTwice >= channel.right;
   int sides = is_right ? kPanRight : is_left ? kPanLeft : kByteMask;
   channel.goal = ((channel.left + channel.right) & kByteMask) >> kToneLevelShift;
   channel.pan = sides & channel.pan_mask;
   channel.sustain_goal = (channel.goal * channel.sustain + kToneLevelMax) >> kToneLevelShift;
}

} // namespace jasper::audio
