/// @file
/// See midi_timing.h.
#include "compilers/audio/midi/midi_timing.h"

#include <algorithm>

#include "compilers/audio/song_format.h"
#include "compilers/manifests.h"

namespace jasper::audio::midi
{

namespace
{

constexpr int kVelocityStep = 4;
constexpr int kVelocityMax = 127;

/// Waiting this long alone takes many times the bytes a song may have: the time is a damaged file's.
constexpr int64_t kLongest = int64_t{kWholeNote} << 20;

MidiEvents merge(const MidiEvents& track, const MidiEvents& sequence)
{
   MidiEvents merged;
   size_t i = 0;
   size_t j = 0;

   // Each ends with its only end.
   while (i < track.size() - 1 || j < sequence.size() - 1)
   {
      bool is_track = j == sequence.size() - 1 || (i < track.size() - 1 && track[i].is_before(sequence[j]));
      merged.push_back(is_track ? track[i++] : sequence[j++]);
   }

   merged.push_back(track[i].is_before(sequence[j]) ? sequence[j] : track[i]);
   return merged;
}

MidiEvent convert_time(MidiEvent event, int division, const MidiOptions& options)
{
   int64_t scale = kClocksPerBeat * options.factor;
   event.time = scale * event.time / division;

   if (event.time > kLongest)
   {
      throw ManifestError("the song is too long");
   }

   if (event.kind == MidiKind::Note)
   {
      int64_t length = std::max<int64_t>(1, scale * event.second / division);
      event.first = round_velocity(event.first);
      event.second = options.exact_gate || length >= kWholeNote ? length : round_down(length);
   }

   return event;
}

MidiEvents insert_marks(const MidiEvents& events, int factor, bool is_first)
{
   MidiEvents marked;
   MidiEvent mark = {0, MidiKind::TimeSignature, 0, 0, kWholeNote * factor};

   for (const MidiEvent& event : events)
   {
      while (mark.is_before(event))
      {
         marked.push_back(mark);
         mark.time += mark.second;
      }

      if (event.kind == MidiKind::TimeSignature)
      {
         if (is_first && event.second != mark.second)
         {
            MidiEvent original = event;
            original.kind = MidiKind::OriginalTimeSignature;
            marked.push_back(original);
         }

         mark.time = event.time + event.second;
         mark.second = event.second;
      }

      marked.push_back(event);
   }

   return marked;
}

MidiEvents hold_long_notes(const MidiEvents& events)
{
   MidiEvents held;

   for (MidiEvent event : events)
   {
      int64_t length = event.second;
      bool is_held = event.kind == MidiKind::Note && length > kWholeNote;
      event.second = is_held ? kHeld : length;
      held.push_back(event);

      if (is_held)
      {
         held.push_back({event.time + length, MidiKind::EndOfTie, event.note});
      }
   }

   return held;
}

MidiEvents split_gaps(const MidiEvents& events)
{
   MidiEvents split;
   int64_t time = 0;

   for (const MidiEvent& event : events)
   {
      for (; event.time - time > kWholeNote; time += kWholeNote)
      {
         split.push_back({time + kWholeNote, MidiKind::TimeSplit});
      }

      int64_t gap = event.time - time;
      int length = round_down(gap);

      if (length != gap)
      {
         split.push_back({time + length, MidiKind::TimeSplit});
      }

      time = event.time;
      split.push_back(event);
   }

   return split;
}

int64_t to_waits(MidiEvents& events)
{
   int64_t before = events[0].time;
   int measures = 0;

   for (size_t i = 0; events[i].kind != MidiKind::End; i++)
   {
      events[i].time = events[i + 1].time - events[i].time;

      if (events[i].kind == MidiKind::TimeSignature)
      {
         events[i].kind = MidiKind::WholeNoteMark;
         events[i].second = measures++;
      }
   }

   return before;
}

} // namespace

TimedTrack prepare(const MidiEvents& track, const MidiEvents& sequence, int division, const MidiOptions& options,
                   bool is_first)
{
   MidiEvents events = merge(track, sequence);

   for (MidiEvent& event : events)
   {
      event = convert_time(event, division, options);
   }

   events = hold_long_notes(insert_marks(events, options.factor, is_first));
   std::ranges::stable_sort(events, {}, &MidiEvent::order);
   TimedTrack made = {split_gaps(events), 0};
   made.wait = to_waits(made.events);
   return made;
}

int round_down(int64_t ticks)
{
   const std::vector<int>& lengths = song_format::lengths();
   return *std::prev(std::ranges::upper_bound(lengths, ticks));
}

int round_velocity(int velocity)
{
   return std::min(kVelocityMax, (velocity + kVelocityStep - 1) / kVelocityStep * kVelocityStep);
}

} // namespace jasper::audio::midi
