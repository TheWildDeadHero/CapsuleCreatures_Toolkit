/// @file
/// See dpcm.h.
#include "compilers/audio/dpcm.h"

#include <algorithm>
#include <cmath>
#include <limits>
#include <span>

#include "compilers/manifests.h"

namespace jasper::audio::dpcm
{

namespace
{

constexpr double kScale = 128;
constexpr int kLowest = std::numeric_limits<int8_t>::min();
constexpr int kHighest = std::numeric_limits<int8_t>::max();
constexpr int kLevels = kHighest - kLowest + 1;
constexpr int kStepBits = 4;
constexpr int kStepMask = (1 << kStepBits) - 1;
constexpr int kStepsPerByte = 2;

/// A chosen step and how far the levels are off with it.
struct Choice
{
   int64_t error;
   int step;
};

int step_of(int number)
{
   return kSteps[static_cast<size_t>(number)];
}

Choice search(std::span<const int> window, int previous)
{
   if (window.empty())
   {
      return {0, 0};
   }

   Choice best = {std::numeric_limits<int64_t>::max(), 0};

   for (int i = 0; i < static_cast<int>(kSteps.size()); i++)
   {
      int level = previous + step_of(i);
      int64_t off = window[0] - level;

      if (off * off >= best.error)
      {
         // What follows can only add to it.
         continue;
      }

      int64_t error = off * off + search(window.subspan(1), level).error;

      if (error < best.error && level >= kLowest && level <= kHighest)
      {
         best = {error, i};
      }
   }

   return best;
}

/// The best step from every level to every other when only the next level counts.
int single_choice(int previous, int level)
{
   static const Bytes table = []
   {
      Bytes made(static_cast<size_t>(kLevels) * kLevels);

      for (int i = 0; i < kLevels * kLevels; i++)
      {
         int wanted = i % kLevels + kLowest;
         made[static_cast<size_t>(i)] = static_cast<uint8_t>(search({&wanted, 1}, i / kLevels + kLowest).step);
      }

      return made;
   }();
   return table[static_cast<size_t>((previous - kLowest) * kLevels + (level - kLowest))];
}

void encode_block(const std::array<int, kBlockSamples>& block, int limit, int depth, Bytes& made)
{
   int level = block[0];
   int high = 0;
   made.push_back(static_cast<uint8_t>(level));

   // The low half of a byte completes it: the first has no high half, and one left at the end is dropped.
   for (int i = 1; i < limit; i++)
   {
      auto at = static_cast<size_t>(i);
      auto count = static_cast<size_t>(std::min(depth, kBlockSamples - i));
      int step = depth == 1 ? single_choice(level, block[at]) : search(std::span(block).subspan(at, count), level).step;
      level += step_of(step);

      if (i % kStepsPerByte == 0)
      {
         high = step << kStepBits;
      }
      else
      {
         made.push_back(static_cast<uint8_t>(high | step));
      }
   }
}

} // namespace

int quantize(double value)
{
   double level = std::floor(value * kScale);
   return std::isnan(level) ? 0 : static_cast<int>(std::clamp<double>(level, kLowest, kHighest));
}

Bytes encode(const std::vector<int>& levels, int lookahead, bool pad)
{
   int depth = std::clamp(lookahead, kLookaheadMin, kLookaheadMax);
   Bytes made;

   for (size_t start = 0; start < levels.size(); start += kBlockSamples)
   {
      size_t count = std::min<size_t>(kBlockSamples, levels.size() - start);
      std::array<int, kBlockSamples> block = {};
      std::copy_n(levels.begin() + static_cast<std::ptrdiff_t>(start), count, block.begin());
      encode_block(block, pad ? kBlockSamples : static_cast<int>(count), depth, made);
   }

   return made;
}

std::vector<int> decode(const Bytes& data, int count)
{
   std::vector<int> levels;
   int level = 0;

   for (int i = 0; i < count; i++)
   {
      int within = i % kBlockSamples;
      auto at = static_cast<size_t>(i / kBlockSamples * kBlockBytes + (within == 0 ? 0 : 1 + within / kStepsPerByte));

      if (at >= data.size())
      {
         manifests::refuse("DPCM data ends before sample ", i);
      }

      if (within == 0)
      {
         level = static_cast<int8_t>(data[at]);
      }
      else
      {
         int step = within % kStepsPerByte == 0 ? data[at] >> kStepBits : data[at] & kStepMask;
         level = static_cast<int8_t>(level + step_of(step));
      }

      levels.push_back(level);
   }

   return levels;
}

int64_t bytes_read(int64_t length)
{
   return (length / kBlockSamples + 1) * kBlockBytes;
}

} // namespace jasper::audio::dpcm
