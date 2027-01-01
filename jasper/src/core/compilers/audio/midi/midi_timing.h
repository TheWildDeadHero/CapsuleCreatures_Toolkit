/// @file
/// Brings a track's events to the player's ticks: lengths of its table, measures, held notes and waits.
#pragma once

#include <cstdint>

#include "compilers/audio/midi/midi_event.h"
#include "compilers/audio/midi/midi_options.h"

namespace jasper::audio::midi
{

/// Ticks of a whole note, the longest length.
inline constexpr int kWholeNote = 96;

/// A track ready for writing: the times of its events are what to wait after them.
struct TimedTrack
{
   MidiEvents events;
   int64_t wait;        ///< What to wait before the first.
};

/// The events of a track with the tempo, measures and markers.
/// @param division  ticks of the file per quarter note
/// @param is_first  whether it is the song's first track
TimedTrack prepare(const MidiEvents& track, const MidiEvents& sequence, int division, const MidiOptions& options,
                   bool is_first);

/// The longest length of the table that is not longer.
int round_down(int64_t ticks);

/// A velocity in steps of 4, rounded up.
int round_velocity(int velocity);

} // namespace jasper::audio::midi
