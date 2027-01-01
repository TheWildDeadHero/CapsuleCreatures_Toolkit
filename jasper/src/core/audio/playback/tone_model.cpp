/// @file
/// See tone_model.h.
#include "audio/playback/tone_model.h"

#include <algorithm>
#include <limits>

#include "bytes.h"

namespace jasper::audio
{

namespace
{

using namespace tone_registers;

constexpr int kSides = 2;
constexpr int kWaveChannel = 2;
constexpr int kNoiseChannel = 3;

/// @name Bits of the registers
///@{
constexpr int kTrigger = 0x80;
constexpr int kLengthEnable = 0x40;
constexpr int kLengthMask = 0x3F;
constexpr int kFrequencyHighMask = 0x07;
constexpr int kLengthRange = 64;
constexpr int kWaveLengthRange = 256;
constexpr int kDutyShift = 6;
constexpr int kVolumeMask = 0xF8;
constexpr int kVolumeShift = 4;
constexpr int kEnvelopeUp = 0x08;
constexpr int kEnvelopePeriod = 0x07;
constexpr int kLevelMax = 15;
constexpr int kSweepShiftMask = 0x07;
constexpr int kSweepDown = 0x08;
constexpr int kSweepTimeShift = 4;
constexpr int kSweepTimeMask = 0x07;
constexpr int kSweepTimeZero = 8;
constexpr int kFrequencyRange = 2048;
constexpr int kWaveOn = 0x80;
constexpr int kWaveBankShift = 6;
constexpr int kWaveLoud = 0x80;
constexpr int kWaveLoudFactor = 3;
constexpr int kWaveLoudShift = 2;
constexpr int kWaveVolumeShift = 5;
constexpr int kWaveVolumeMask = 0x03;
constexpr int kLevelsPerByte = 2;
constexpr int kNibbleBits = 4;
constexpr int kNibbleMask = 0x0F;
constexpr int kNoiseDivisorMask = 0x07;
constexpr int kNoiseNarrow = 0x08;
constexpr int kNoiseShiftShift = 4;
constexpr int kNoiseShiftStop = 14;
constexpr int kNoiseTopBit = 14;
constexpr int kNoiseNarrowBit = 6;
constexpr int kSideVolumeMask = 0x07;
constexpr int kLeftShift = 4;
constexpr int kBothSidesFull = 0x77;
///@}

/// @name Times, in cycles of the console's clock
///@{
constexpr int kFrameCycles = 280896;
constexpr int kSequencerCycles = 32768;
constexpr int kSequencerSteps = 8;
constexpr int kLengthSteps = 2;
constexpr int kSweepStepFirst = 2;
constexpr int kSweepStepSecond = 6;
constexpr int kEnvelopeStep = 7;
constexpr int kSquareCycles = 16;
constexpr int kWaveCycles = 8;
constexpr int kNoiseHalfCycles = 32;
constexpr int kNoiseCycles = 64;
constexpr int kDutySteps = 8;
///@}

/// @name The output
///@{
constexpr int kToneGain = 2;
constexpr int kStereoGain = 4;
constexpr int kMonoGain = 2;
constexpr int kBias = 0x200;
constexpr int kOutputMax = 0x3FF;
constexpr int kOutputCut = 0x03;
constexpr int kOutputFactor = 64;
///@}

/// The levels of a square over its eight steps, first bit first.
constexpr std::array<uint8_t, 4> kDuties = {0x01, 0x81, 0x87, 0x7E};

/// A channel's registers.
struct Places
{
   int length;
   int volume;
   int pitch;
   int control;
};

constexpr std::array<Places, 4> kPlaces = {{
   {kNr11, kNr12, kNr13, kNr14}, {kNr21, kNr22, kNr23, kNr24}, {kNr31, kNr32, kNr33, kNr34},
   {kNr41, kNr42, kNr43, kNr44},
}};

int16_t clamped(int level)
{
   return static_cast<int16_t>(std::clamp<int>(level, std::numeric_limits<int16_t>::min(),
                                               std::numeric_limits<int16_t>::max()));
}

/// A level of the output, which has ten bits and keeps eight of them.
int16_t output_level(int sum)
{
   int level = std::clamp(sum + kBias, 0, kOutputMax) & ~kOutputCut;
   return static_cast<int16_t>((level - kBias) * kOutputFactor);
}

} // namespace

ToneModel::ToneModel()
{
   for (int channel : {0, 1, kNoiseChannel})
   {
      write(kPlaces[channel].volume, kEnvelopeUp);
      write(kPlaces[channel].control, kTrigger);
   }

   write(kNr50, kBothSidesFull);
}

void ToneModel::set_output(bool is_stereo)
{
   is_stereo_ = is_stereo;
}

int ToneModel::read(int register_number) const
{
   return registers_[register_number];
}

void ToneModel::write(int register_number, int value)
{
   registers_[register_number] = static_cast<uint8_t>(value);
   value = registers_[register_number];

   for (int i = 0; i < kChannels; i++)
   {
      Tone& tone = tones_[i];
      const Places& places = kPlaces[i];

      if (register_number == places.length)
      {
         tone.length = i == kWaveChannel ? kWaveLengthRange - value : kLengthRange - (value & kLengthMask);
      }
      else if (register_number == places.volume && i != kWaveChannel && (value & kVolumeMask) == 0)
      {
         tone.is_on = false;
      }
      else if (register_number == places.pitch || register_number == places.control)
      {
         tone.frequency = frequency_of(i);
      }

      if (register_number == places.control && (value & kTrigger) != 0)
      {
         start(i);
      }
   }

   if (register_number == kNr30 && (value & kWaveOn) == 0)
   {
      tones_[kWaveChannel].is_on = false;
   }
}

void ToneModel::write_wave(const Wave& wave)
{
   int bank = (registers_[kNr30] >> kWaveBankShift & 1) ^ 1;
   std::copy(wave.begin(), wave.end(), waves_.begin() + bank * kWaveBytes);
}

void ToneModel::run(std::span<const int8_t> right, std::span<const int8_t> left, std::span<int16_t> output)
{
   int samples = static_cast<int>(right.size());
   int done = 0;

   for (int i = 0; i < samples; i++)
   {
      done = run_to(i, samples, done);
      int both = (left[i] + right[i]) * kMonoGain;
      int on_left = is_stereo_ ? left[i] * kStereoGain : both;
      int on_right = is_stereo_ ? right[i] * kStereoGain : both;
      output[i * kSides] = output_level(on_left + tones_of(true));
      output[i * kSides + 1] = output_level(on_right + tones_of(false));
   }
}

void ToneModel::run_fine(std::span<const int16_t> mixed, std::span<int16_t> output)
{
   int samples = static_cast<int>(mixed.size()) / kSides;
   int done = 0;

   for (int i = 0; i < samples; i++)
   {
      done = run_to(i, samples, done);
      int right = mixed[i * kSides];
      int left = mixed[i * kSides + 1];
      int both = (left >> 1) + (right >> 1);
      output[i * kSides] = clamped((is_stereo_ ? left : both) + tones_of(true) * kOutputFactor);
      output[i * kSides + 1] = clamped((is_stereo_ ? right : both) + tones_of(false) * kOutputFactor);
   }
}

int ToneModel::run_to(int sample, int samples, int done)
{
   int until = static_cast<int>((sample + int64_t{1}) * kFrameCycles / samples);
   run_cycles(until - done);
   return until;
}

int ToneModel::frequency_of(int channel) const
{
   return registers_[kPlaces[channel].pitch] |
          (registers_[kPlaces[channel].control] & kFrequencyHighMask) << bytes::kBitsPerByte;
}

void ToneModel::start(int channel)
{
   Tone& tone = tones_[channel];
   int envelope = registers_[kPlaces[channel].volume];
   bool is_wave = channel == kWaveChannel;
   tone.is_on = is_wave ? (registers_[kNr30] & kWaveOn) != 0 : (envelope & kVolumeMask) != 0;
   tone.frequency = frequency_of(channel);
   tone.timer = period_of(channel);

   if (tone.length == 0)
   {
      tone.length = is_wave ? kWaveLengthRange : kLengthRange;
   }

   if (is_wave)
   {
      tone.position = 0;
      return;
   }

   tone.level = envelope >> kVolumeShift;
   tone.envelope_timer = envelope & kEnvelopePeriod;
   noise_ = channel == kNoiseChannel ? kNoiseStart : noise_;

   if (channel == 0)
   {
      int time = sweep_time();
      sweep_frequency_ = tone.frequency;
      sweep_timer_ = time != 0 ? time : kSweepTimeZero;
      is_sweeping_ = time != 0 || has_sweep();
      tone.is_on = tone.is_on && (!has_sweep() || swept() < kFrequencyRange);
   }
}

int ToneModel::sweep_time() const
{
   return registers_[kNr10] >> kSweepTimeShift & kSweepTimeMask;
}

bool ToneModel::has_sweep() const
{
   return (registers_[kNr10] & kSweepShiftMask) != 0;
}

int ToneModel::swept() const
{
   int change = sweep_frequency_ >> (registers_[kNr10] & kSweepShiftMask);
   return sweep_frequency_ + ((registers_[kNr10] & kSweepDown) != 0 ? -change : change);
}

int ToneModel::period_of(int channel) const
{
   if (channel == kNoiseChannel)
   {
      int divisor = registers_[kNr43] & kNoiseDivisorMask;
      return (divisor == 0 ? kNoiseHalfCycles : divisor * kNoiseCycles) << (registers_[kNr43] >> kNoiseShiftShift);
   }

   return (kFrequencyRange - tones_[channel].frequency) * (channel == kWaveChannel ? kWaveCycles : kSquareCycles);
}

void ToneModel::run_cycles(int cycles)
{
   while (cycles > 0)
   {
      // Up to the next step of the sequencer, so that the channels change just then.
      int part = std::min(cycles, kSequencerCycles - sequencer_cycles_);

      for (int i = 0; i < kNoiseChannel; i++)
      {
         Tone& tone = tones_[i];

         if (!tone.is_on)
         {
            continue;
         }

         tone.timer -= part;

         if (tone.timer <= 0)
         {
            int period = period_of(i);
            int steps = 1 - tone.timer / period;
            tone.timer += steps * period;
            tone.position = (tone.position + steps) % (i == kWaveChannel ? rules::kWaveDigits : kDutySteps);
         }
      }

      run_noise(part);
      cycles -= part;
      sequencer_cycles_ += part;

      if (sequencer_cycles_ == kSequencerCycles)
      {
         sequencer_cycles_ = 0;
         step_sequencer();
      }
   }
}

void ToneModel::run_noise(int cycles)
{
   Tone& tone = tones_[kNoiseChannel];

   if (!tone.is_on || registers_[kNr43] >> kNoiseShiftShift >= kNoiseShiftStop)
   {
      return;
   }

   tone.timer -= cycles;

   while (tone.timer <= 0)
   {
      tone.timer += period_of(kNoiseChannel);
      int bit = (noise_ ^ noise_ >> 1) & 1;
      noise_ = noise_ >> 1 | bit << kNoiseTopBit;

      if ((registers_[kNr43] & kNoiseNarrow) != 0)
      {
         noise_ = (noise_ & ~(1 << kNoiseNarrowBit)) | bit << kNoiseNarrowBit;
      }
   }
}

void ToneModel::step_sequencer()
{
   int step = sequencer_step_;
   sequencer_step_ = (step + 1) % kSequencerSteps;

   for (int i = 0; i < kChannels && step % kLengthSteps == 0; i++)
   {
      Tone& tone = tones_[i];

      if ((registers_[kPlaces[i].control] & kLengthEnable) != 0 && tone.length > 0)
      {
         tone.length--;
         tone.is_on = tone.is_on && tone.length != 0;
      }
   }

   if (step == kSweepStepFirst || step == kSweepStepSecond)
   {
      step_sweep();
   }

   if (step == kEnvelopeStep)
   {
      step_envelopes();
   }
}

void ToneModel::step_envelopes()
{
   for (int i : {0, 1, kNoiseChannel})
   {
      int envelope = registers_[kPlaces[i].volume];
      int period = envelope & kEnvelopePeriod;
      Tone& tone = tones_[i];

      if (period == 0)
      {
         continue;
      }

      tone.envelope_timer = std::max(tone.envelope_timer - 1, 0);

      if (tone.envelope_timer == 0)
      {
         tone.envelope_timer = period;
         tone.level = std::clamp(tone.level + ((envelope & kEnvelopeUp) != 0 ? 1 : -1), 0, kLevelMax);
      }
   }
}

void ToneModel::step_sweep()
{
   Tone& tone = tones_[0];
   sweep_timer_ = std::max(sweep_timer_ - 1, 0);

   if (sweep_timer_ > 0)
   {
      return;
   }

   int time = sweep_time();
   sweep_timer_ = time != 0 ? time : kSweepTimeZero;

   if (!is_sweeping_ || time == 0)
   {
      return;
   }

   int next = swept();

   if (next < kFrequencyRange && has_sweep())
   {
      sweep_frequency_ = tone.frequency = next;
      next = swept();
   }

   tone.is_on = tone.is_on && next < kFrequencyRange;
}

int ToneModel::tones_of(bool is_left) const
{
   int side = is_left ? kLeftShift : 0;
   int routing = registers_[kNr51] >> side;
   int sum = 0;

   for (int i = 0; i < kChannels; i++)
   {
      if (tones_[i].is_on && (routing >> i & 1) != 0)
      {
         sum += level_of(i);
      }
   }

   int volume = (registers_[kNr50] >> side & kSideVolumeMask) + 1;
   return sum * kToneGain * volume;
}

int ToneModel::level_of(int channel) const
{
   const Tone& tone = tones_[channel];

   if (channel == kNoiseChannel)
   {
      return (noise_ & 1) == 0 ? tone.level : 0;
   }

   if (channel != kWaveChannel)
   {
      int duty = kDuties[registers_[kPlaces[channel].length] >> kDutyShift];
      return (duty >> (kDutySteps - 1 - tone.position) & 1) != 0 ? tone.level : 0;
   }

   int bank = registers_[kNr30] >> kWaveBankShift & 1;
   int pair = waves_[bank * kWaveBytes + tone.position / kLevelsPerByte];
   int level = tone.position % kLevelsPerByte == 0 ? pair >> kNibbleBits : pair & kNibbleMask;
   int volume = registers_[kNr32];

   if ((volume & kWaveLoud) != 0)
   {
      return level * kWaveLoudFactor >> kWaveLoudShift;
   }

   int code = volume >> kWaveVolumeShift & kWaveVolumeMask;
   return code == 0 ? 0 : level >> (code - 1);
}

} // namespace jasper::audio
