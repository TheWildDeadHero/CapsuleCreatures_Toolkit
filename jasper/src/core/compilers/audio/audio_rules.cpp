/// @file
/// See audio_rules.h.
#include "compilers/audio/audio_rules.h"

#include <algorithm>
#include <cmath>
#include <limits>

#include "collections.h"

namespace jasper::audio::rules
{

const std::vector<std::string>& voice_kinds()
{
   static const std::vector<std::string> kinds = {"none", "sample", "square_sweep", "square",
                                                  "wave", "noise", "split", "drums"};
   return kinds;
}

const std::vector<std::string>& tone_kinds()
{
   static const std::vector<std::string> kinds = {"square_sweep", "square", "wave", "noise"};
   return kinds;
}

std::optional<int64_t> whole(const json::Value& value)
{
   if (const bool* flag = value.flag())
   {
      return *flag ? 1 : 0;
   }

   return value.integer() != nullptr ? std::optional(*value.integer()) : std::nullopt;
}

std::optional<int64_t> cut(const json::Value& value)
{
   // Every limit is far inside these.
   constexpr int64_t kFar = std::numeric_limits<int64_t>::max() / 2;
   constexpr double kFarDecimal = static_cast<double>(kFar);

   if (const double* decimal = value.decimal())
   {
      return static_cast<int64_t>(std::clamp(std::trunc(*decimal), -kFarDecimal, kFarDecimal));
   }

   if (const json::BigNumber* big = value.big())
   {
      return big->digits.starts_with('-') ? -kFar : kFar;
   }

   return value.integer() != nullptr ? std::optional(*value.integer()) : std::nullopt;
}

int rate_index(const json::Value& rate)
{
   return place_of_first(kRates, [&](int one) { return rate == json::Value(one); });
}

} // namespace jasper::audio::rules
