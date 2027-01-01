/// @file
/// See midi_tempo.h.
#include "compilers/audio/midi/midi_tempo.h"

#include "compilers/manifests.h"
#include "numbers.h"

namespace jasper::audio::midi
{

int64_t beats_per_minute(int64_t microseconds)
{
   constexpr int64_t kMicrosecondsPerMinute = 60'000'000;
   constexpr int64_t kMantissaLimit = 1 << 24;

   if (microseconds == 0)
   {
      manifests::refuse("Fraction(", kMicrosecondsPerMinute, ", 0)");
   }

   // The quotient times 2^shift has 24 bits.
   int64_t over = kMicrosecondsPerMinute;
   int64_t under = microseconds;
   int shift = 0;

   while (over / under < kMantissaLimit / kHalves)
   {
      over *= kHalves;
      shift++;
   }

   while (over / under >= kMantissaLimit)
   {
      under *= kHalves;
      shift--;
   }

   int64_t whole = over / under;
   int64_t rest = over % under;

   if (rest * kHalves > under || (rest * kHalves == under && whole % kHalves != 0))
   {
      whole++;
   }

   return shift > 0 ? (whole + (int64_t{1} << (shift - 1))) >> shift : whole << -shift;
}

} // namespace jasper::audio::midi
