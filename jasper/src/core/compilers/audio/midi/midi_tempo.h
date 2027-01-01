/// @file
/// Turns a MIDI file's speed into the player's.
#pragma once

#include <cstdint>

namespace jasper::audio::midi
{

/// Beats per minute, a half rounded up. The quotient is rounded to a float's 24 bits first, a half to even, as the
/// format's own tools did.
/// @param microseconds  of a quarter note; 0 throws ManifestError
int64_t beats_per_minute(int64_t microseconds);

} // namespace jasper::audio::midi
