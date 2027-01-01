/// @file
/// See sound_core.h: the channels for samples, their envelopes, and the mix into a ring that plays one frame later.
#include <algorithm>
#include <limits>

#include "audio/playback/sound_bits.h"
#include "audio/playback/sound_core.h"

namespace jasper::audio
{

namespace
{

constexpr uint32_t kCpuClock = 16777216;

/// @name The console's frame rate, with four decimals
///@{
constexpr int64_t kFrameRateScaled = 597275;
constexpr int64_t kRateDivisor = 10000;
///@}

/// @name Where playback is between two levels
///@{
constexpr int kFractionBits = 23;
constexpr uint32_t kStepOne = 1u << kFractionBits;
constexpr uint32_t kFractionMask = kStepOne - 1;
constexpr uint32_t kFractionClear = 0x3F800000;   ///< The core takes away seven bits, so a very high one stays.
constexpr int kFineExtraBits = 2;
constexpr int kFineFractionBits = kFractionBits + kFineExtraBits;
constexpr uint32_t kFineFractionMask = (1u << kFineFractionBits) - 1;
///@}

constexpr int kReverbShift = 9;
constexpr int kReverbRound = 0x80;
constexpr int kMasterShift = 4;
constexpr int kByteBits = bytes::kBitsPerByte;
constexpr int kByteRange = 1 << kByteBits;

/// The mix's samples of a frame, for each rate.
constexpr std::array<int, 12> kSamplesPerFrame = {96, 132, 176, 224, 264, 304, 352, 448, 528, 608, 672, 704};

int16_t clamped(int level)
{
   return static_cast<int16_t>(std::clamp<int>(level, std::numeric_limits<int16_t>::min(),
                                               std::numeric_limits<int16_t>::max()));
}

} // namespace

void SoundCore::set_up_mixer()
{
   frame_samples_ = kSamplesPerFrame.at(static_cast<size_t>(bank_.rate_index()));
   segments_ = kRingBytes / frame_samples_;
   rate_ = static_cast<int>((kFrameRateScaled * frame_samples_ + kRateDivisor / kTwice) / kRateDivisor);
   divider_ = (kCpuClock / static_cast<uint32_t>(rate_) + 1) >> 1;

   if (is_fine_)
   {
      size_t samples = static_cast<size_t>(output_samples());
      history_.resize(samples * kSides * static_cast<size_t>(segments_));
      fine_right_.resize(samples);
      fine_left_.resize(samples);
   }
}

int SoundCore::output_samples() const
{
   return frame_samples_ * (is_fine_ ? kFineFactor : 1);
}

int SoundCore::output_rate() const
{
   return rate_ * (is_fine_ ? kFineFactor : 1);
}

int SoundCore::current_segment() const
{
   return segments_left_ <= 1 ? 0 : segments_ - (segments_left_ - 1);
}

std::span<int16_t> SoundCore::fine_part(int segment)
{
   int size = output_samples() * kSides;
   return std::span(history_).subspan(segment * size, size);
}

void SoundCore::mix()
{
   int segment = current_segment();
   int next = segment + 1 == segments_ ? 0 : segment + 1;
   std::span<int8_t> right = std::span(ring_right_).subspan(segment * frame_samples_, frame_samples_);
   std::span<int8_t> left = std::span(ring_left_).subspan(segment * frame_samples_, frame_samples_);

   for (int i = 0; i < frame_samples_; i++)
   {
      int later = next * frame_samples_ + i;
      int echo = (right[i] + left[i] + ring_right_[later] + ring_left_[later]) * reverb_ >> kReverbShift;
      echo += (echo & kReverbRound) != 0 ? 1 : 0;
      right[i] = left[i] = static_cast<int8_t>(echo);
   }

   if (is_fine_)
   {
      begin_fine(segment, next);
   }

   for (Channel& channel : std::span(channels_).first(bank_.channels()))
   {
      if ((channel.status & kChannelOn) == 0 || !run_sample_envelope(channel))
      {
         continue;
      }

      if (channel.voice.is_reversed || channel.voice.sample->is_compressed)
      {
         channel.status |= kChannelDecoder;
      }

      if (is_fine_)
      {
         mix_fine(channel);
      }

      mix_channel(channel, right, left);
   }

   if (is_fine_)
   {
      end_fine(segment);
   }
}

void SoundCore::sample_attack(Channel& channel)
{
   channel.envelope += channel.attack;

   if (channel.envelope >= kLevelMax)
   {
      channel.envelope = kLevelMax;
      channel.status--;
   }
}

void SoundCore::sample_echo(Channel& channel)
{
   channel.envelope = channel.echo_volume;
   channel.status = channel.envelope == 0 ? 0 : channel.status | kChannelEcho;
}

void SoundCore::start_sample(Channel& channel)
{
   const PlayedSample& sample = *channel.voice.sample;

   if ((channel.status & kChannelStop) != 0 || channel.count >= static_cast<uint32_t>(sample.length))
   {
      channel.status = 0;
      return;
   }

   int offset = static_cast<int>(channel.count);
   channel.position = channel.voice.is_reversed ? sample.length - offset - 1 : offset;
   channel.count = static_cast<uint32_t>(sample.length - offset);
   channel.fraction = 0;
   channel.status = kPhaseAttack | (sample.is_looped ? kChannelLoop : 0);
   channel.envelope = 0;
   sample_attack(channel);
}

void SoundCore::step_sample_envelope(Channel& channel)
{
   if ((channel.status & kChannelStop) != 0)
   {
      channel.envelope = channel.envelope * channel.release >> kByteBits;

      if (channel.envelope <= channel.echo_volume)
      {
         sample_echo(channel);
      }
   }
   else if ((channel.status & kChannelPhase) == kPhaseDecay)
   {
      channel.envelope = channel.envelope * channel.decay >> kByteBits;

      if (channel.envelope <= channel.sustain && channel.sustain != 0)
      {
         channel.envelope = channel.sustain;
         channel.status--;
      }
      else if (channel.envelope <= channel.sustain)
      {
         sample_echo(channel);
      }
   }
   else if ((channel.status & kChannelPhase) == kPhaseAttack)
   {
      sample_attack(channel);
   }
}

bool SoundCore::run_sample_envelope(Channel& channel)
{
   if ((channel.status & kChannelStart) != 0)
   {
      start_sample(channel);
   }
   else if ((channel.status & kChannelEcho) != 0)
   {
      bool is_over = channel.echo_length <= 1;
      channel.echo_length = (channel.echo_length - 1) & kByteMask;
      channel.status = is_over ? 0 : channel.status;
   }
   else
   {
      // An envelope that ends here keeps the level it had.
      int before = channel.envelope;
      step_sample_envelope(channel);
      channel.envelope = channel.status == 0 ? before : channel.envelope;
   }

   if (channel.status == 0)
   {
      return false;
   }

   int loudness = (bank_.master_volume() + 1) * channel.envelope >> kMasterShift;
   channel.envelope_right = channel.right * loudness >> kByteBits;
   channel.envelope_left = channel.left * loudness >> kByteBits;
   return true;
}

uint32_t SoundCore::step_of(const Channel& channel) const
{
   return channel.voice.is_fixed_rate ? kStepOne : divider_ * channel.frequency;
}

SoundCore::Place SoundCore::place_of(const Channel& channel)
{
   const PlayedSample& sample = *channel.voice.sample;
   bool is_looped = (channel.status & kChannelLoop) != 0 && !channel.voice.is_reversed;
   return {.position = channel.position, .count = static_cast<int>(channel.count),
           .direction = channel.voice.is_reversed ? -1 : 1, .loop = is_looped ? sample.length - sample.loop_start : 0,
           .loop_start = sample.loop_start};
}

bool SoundCore::Place::advance(int steps)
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

void SoundCore::mix_channel(Channel& channel, std::span<int8_t> right, std::span<int8_t> left)
{
   const PlayedSample& sample = *channel.voice.sample;
   Place place = place_of(channel);
   uint32_t step = step_of(channel);
   uint32_t fraction = channel.fraction;
   int level = sample.at(place.position);
   int change = sample.at(place.position + place.direction) - level;

   for (size_t i = 0; i < right.size(); i++)
   {
      int value = level + (static_cast<int32_t>(fraction * static_cast<uint32_t>(change)) >> kFractionBits);
      right[i] = static_cast<int8_t>(right[i] + (channel.envelope_right * value >> kByteBits));
      left[i] = static_cast<int8_t>(left[i] + (channel.envelope_left * value >> kByteBits));
      fraction += step;
      int steps = static_cast<int>(fraction >> kFractionBits);

      if (steps == 0)
      {
         continue;
      }

      fraction &= ~kFractionClear;

      if (!place.advance(steps))
      {
         channel.status = 0;
         return;
      }

      level = sample.at(place.position);
      change = sample.at(place.position + place.direction) - level;
   }

   channel.fraction = fraction;
   channel.position = place.position;
   channel.count = static_cast<uint32_t>(place.count);
}

void SoundCore::begin_fine(int segment, int next)
{
   std::span<const int16_t> now = fine_part(segment);
   std::span<const int16_t> later = fine_part(next);

   for (size_t i = 0; i < fine_right_.size(); i++)
   {
      size_t right = i * kSides;
      size_t left = right + 1;
      int sum = now[right] + now[left] + later[right] + later[left];
      fine_right_[i] = fine_left_[i] = sum * reverb_ >> kReverbShift;
   }
}

void SoundCore::mix_fine(const Channel& channel)
{
   const PlayedSample& sample = *channel.voice.sample;
   Place place = place_of(channel);
   uint32_t step = step_of(channel);
   uint32_t fraction = (channel.fraction & kFractionMask) << kFineExtraBits;
   int level = sample.at(place.position);
   int64_t change = sample.at(place.position + place.direction) - level;

   for (size_t i = 0; i < fine_right_.size(); i++)
   {
      int value = level * kByteRange +
                  static_cast<int>(fraction * change >> (kFineFractionBits - kByteBits));
      fine_right_[i] += channel.envelope_right * value >> kByteBits;
      fine_left_[i] += channel.envelope_left * value >> kByteBits;
      fraction += step;
      int steps = static_cast<int>(fraction >> kFineFractionBits);

      if (steps == 0)
      {
         continue;
      }

      fraction &= kFineFractionMask;

      if (!place.advance(steps))
      {
         return;
      }

      level = sample.at(place.position);
      change = sample.at(place.position + place.direction) - level;
   }
}

void SoundCore::end_fine(int segment)
{
   std::span<int16_t> kept = fine_part(segment);

   for (size_t i = 0; i < fine_right_.size(); i++)
   {
      kept[i * kSides] = clamped(fine_right_[i]);
      kept[i * kSides + 1] = clamped(fine_left_[i]);
   }
}

void SoundCore::play_out(std::span<int16_t> output)
{
   if (is_fine_)
   {
      tones_.run_fine(fine_part(current_segment()), output);
   }
   else
   {
      tones_.run(std::span(ring_right_).subspan(read_position_, frame_samples_),
                 std::span(ring_left_).subspan(read_position_, frame_samples_), output);
   }

   read_position_ += frame_samples_;
}

} // namespace jasper::audio
