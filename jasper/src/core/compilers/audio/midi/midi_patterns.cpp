/// @file
/// See midi_patterns.h.
#include "compilers/audio/midi/midi_patterns.h"

#include <algorithm>
#include <limits>

#include "compilers/audio/midi/midi_timing.h"

namespace jasper::audio::midi
{

namespace
{

constexpr int kSmallestScore = 6;
constexpr int kChangedBytes = 2;   ///< Of an event that says another thing than the one before it.

/// @name What a note differs from when nothing was told yet
///@{
constexpr int kNoVelocity = 0x80;
constexpr int kNoKey = 0x40;
constexpr int64_t kNoLength = std::numeric_limits<int32_t>::min();
constexpr int64_t kHeldLength = kNoLength - 1;
///@}

/// About the bytes a measure takes: a call costs some, so a small one stays.
int score(const MidiEvents& events, size_t index)
{
   const MidiEvent* last = &events[index];
   int total = last->time > 0 ? 1 : 0;
   int velocity = kNoVelocity;
   int key = kNoKey;
   int64_t length = kNoLength;

   for (size_t i = index + 1; !events[i].is_boundary(); i++)
   {
      const MidiEvent& event = events[i];

      if (event.kind == MidiKind::Note)
      {
         int64_t looked_up = event.second < 0 ? kHeldLength : round_down(event.second);
         int changes = (event.note != key ? 1 : 0) + (event.first != velocity ? 1 : 0) +
                       (looked_up != length ? 1 : 0) + (event.second != looked_up ? 1 : 0);
         key = event.note;
         velocity = event.first;
         length = looked_up;
         total += std::max(changes, 1);
      }
      else
      {
         bool is_plain = last->kind != MidiKind::Controller && last->kind != MidiKind::EndOfTie;
         length = kNoLength;
         total += event.kind == last->kind && (is_plain || event.first == last->first) ? 1 : kChangedBytes;
      }

      last = &event;
      total += event.time != 0 ? 1 : 0;
   }

   return total;
}

bool is_same(const MidiEvents& events, size_t first, size_t other)
{
   MidiEvent start = events[first];
   start.second = events[other].second;

   if (start != events[other])
   {
      return false;
   }

   do
   {
      first++;
      other++;

      if (events[first].is_boundary())
      {
         return other < events.size() && events[other].is_boundary();
      }
   }
   while (other < events.size() && events[first] == events[other]);

   return false;
}

} // namespace

void find_patterns(MidiEvents& events)
{
   for (size_t i = 0; events[i].kind != MidiKind::End; i++)
   {
      if (events[i].kind != MidiKind::WholeNoteMark || score(events, i) < kSmallestScore)
      {
         continue;
      }

      for (size_t j = i + 1; events[j].kind != MidiKind::End; j++)
      {
         if (events[j].kind == MidiKind::WholeNoteMark && is_same(events, i, j))
         {
            events[j].kind = MidiKind::Pattern;
            events[j].second = events[i].second & (kIsCalled - 1);
            events[i].second |= kIsCalled;
         }
      }
   }
}

} // namespace jasper::audio::midi
