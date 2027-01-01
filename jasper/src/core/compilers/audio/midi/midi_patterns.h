/// @file
/// Finds measures that repeat an earlier one: the song calls it instead.
#pragma once

#include "compilers/audio/midi/midi_event.h"

namespace jasper::audio::midi
{

/// Marks a measure that others call; the rest of its number is the measure's.
inline constexpr int64_t kIsCalled = 0x80000000;

/// Marks the measures that are called and those that call them.
void find_patterns(MidiEvents& events);

} // namespace jasper::audio::midi
