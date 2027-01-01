/// @file
/// The pad's keys, frame by frame, and the scripts that press them.
#pragma once

#include <string>
#include <vector>

namespace jasper
{

/// The keys of one frame, as bits.
struct PadFrame
{
   int held;       ///< Those down.
   int pressed;    ///< Those that went down.
   int repeated;   ///< Those that went down or repeat.
};

/// Reads the pad frame by frame, with the repeats of held keys.
class PadReader
{
public:
   /// @param start  frames before the first repeat; 0: none
   /// @param every  frames between repeats
   PadReader(int start, int every);

   PadFrame read(int held);

private:
   int start_;
   int every_;
   int held_ = 0;
   int counter_ = 0;
};

namespace menu_keys
{

/// The bits of keys; names that are no key count for nothing.
int bits(const std::vector<std::string>& keys);

/// A script's keys, frame by frame: KEY presses, KEY*n holds, KEY+KEY presses both, wait n waits. Another word is
/// refused.
/// @param most  most frames that are made of it
std::vector<int> parse(const std::string& script, int most);

} // namespace menu_keys

} // namespace jasper
