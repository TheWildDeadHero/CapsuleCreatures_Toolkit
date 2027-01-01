/// @file
/// See envelopes.h.
#include "audio/envelopes.h"

#include <algorithm>
#include <limits>

#include "compilers/audio/audio_rules.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr int kScaleBits = 8;
constexpr int kToneGoal = 15;
constexpr int kToneSustainBits = 4;
constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

enum class Phase
{
   Attack,
   Decay,
   Sustain,
   Release,
};

/// The curve of a sample: attack adds, decay and release multiply.
std::vector<int> sample_curve(const Envelope& envelope, int held)
{
   int level = std::min(envelope.attack, kByteMax);
   Phase phase = envelope.attack >= kByteMax ? Phase::Decay : Phase::Attack;
   std::vector<int> levels = {level};

   for (int frame = 1; frame < held + envelopes::kTail && (level != 0 || frame == 1); frame++)
   {
      if (frame >= held)
      {
         level = (level * envelope.release) >> kScaleBits;
      }
      else if (phase == Phase::Attack)
      {
         level = std::min(level + envelope.attack, kByteMax);
         phase = level >= kByteMax ? Phase::Decay : phase;
      }
      else if (phase == Phase::Decay)
      {
         level = (level * envelope.decay) >> kScaleBits;

         if (level <= envelope.sustain)
         {
            level = envelope.sustain;
            phase = Phase::Sustain;
         }
      }

      levels.push_back(level);
   }

   return levels;
}

/// The curve of a tone: a step every so many frames.
class ToneCurve
{
public:
   explicit ToneCurve(const Envelope& envelope)
      : envelope_(envelope), rest_((kToneGoal * envelope.sustain + kToneGoal) >> kToneSustainBits),
        level_(envelope.attack != 0 ? 0 : kToneGoal), phase_(envelope.attack != 0 ? Phase::Attack : Phase::Decay),
        counter_(envelope.attack)
   {
      if (phase_ == Phase::Decay && envelope.decay == 0)
      {
         hold();
      }
   }

   std::vector<int> levels(int held)
   {
      std::vector<int> levels = {level_};

      for (int frame = 1; frame < held + envelopes::kTail; frame++)
      {
         if (frame < held)
         {
            play();
         }
         else
         {
            release();
         }

         levels.push_back(level_);

         if (frame >= held && level_ == 0)
         {
            break;
         }
      }

      return levels;
   }

private:
   void hold()
   {
      level_ = rest_;
      phase_ = Phase::Sustain;
   }

   void play()
   {
      if (phase_ == Phase::Sustain || --counter_ > 0)
      {
         return;
      }

      if (phase_ == Phase::Attack)
      {
         level_++;
         counter_ = envelope_.attack;

         if (level_ < kToneGoal)
         {
            return;
         }

         level_ = kToneGoal;
         phase_ = Phase::Decay;
         counter_ = envelope_.decay;

         if (envelope_.decay == 0)
         {
            hold();
         }
      }
      else
      {
         level_--;
         counter_ = envelope_.decay;

         if (level_ <= rest_)
         {
            hold();
         }
      }
   }

   void release()
   {
      counter_ = (phase_ == Phase::Release ? counter_ : envelope_.release) - 1;
      phase_ = Phase::Release;

      if (envelope_.release == 0)
      {
         level_ = 0;
      }
      else if (counter_ <= 0)
      {
         level_ = std::max(level_ - 1, 0);
         counter_ = envelope_.release;
      }
   }

   Envelope envelope_;
   int rest_;       ///< The level while the note is held.
   int level_;
   Phase phase_;
   int counter_;    ///< Frames to the next step.
};

} // namespace

Envelope Envelope::of(const json::Object& voice)
{
   auto number = [&](const char* name) { return static_cast<int>(voice.integer(name, 0)); };
   return {number("attack"), number("decay"), number("sustain"), number("release")};
}

EnvelopeCurve envelopes::of(const json::Object& voice, int held)
{
   Envelope envelope = Envelope::of(voice);

   if (contains(rules::tone_kinds(), voice.text_or("kind", "")))
   {
      return {ToneCurve(envelope).levels(held), kToneGoal};
   }

   return {sample_curve(envelope, held), kByteMax};
}

} // namespace jasper::audio
