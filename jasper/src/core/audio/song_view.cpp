/// @file
/// See song_view.h.
#include "audio/song_view.h"

#include <algorithm>
#include <span>
#include <utility>

#include "audio/songs.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_decoder.h"
#include "errors.h"
#include "numbers.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

using namespace song_format;

constexpr double kFramesPerSecond = 59.7275;
constexpr int kTickThreshold = 150;
constexpr int kStartTempo = 150;
constexpr int kTempoFactor = 2;
constexpr size_t kLargestSong = 0x10000;
constexpr int kHexDigits = 2;

/// @name Characters of the listing's numbers
///@{
constexpr size_t kTickWidth = 7;
constexpr size_t kPlaceWidth = 5;
///@}

/// A repeat with count 0 jumps every time: when it jumps back, it is the track's loop.
bool is_endless_repeat(const SongStep& step)
{
   return step.command == kRepeat && step.arguments[0] == 0 && step.arguments[1] <= step.at;
}

/// The argument of a step, or what it was before when it is left out.
int argument_of(const SongStep& step, size_t place, int before)
{
   return place < step.arguments.size() ? static_cast<int>(step.arguments[place]) : before;
}

/// Finds the notes of a track's steps.
class NoteReader
{
public:
   explicit NoteReader(TrackView& view) : view_(view)
   {
   }

   void read()
   {
      for (const SongStep& step : view_.steps)
      {
         read_step(step);
      }

      int64_t last = view_.end_tick ? *view_.end_tick : view_.loop_tick.value_or(TrackView::kTickLimit);

      for (size_t held : open_)
      {
         // Held to the end, or the loop.
         SongNote& note = view_.notes[held];
         note.length = std::max<int64_t>(last - note.tick, 1);
      }
   }

private:
   void read_step(const SongStep& step)
   {
      if (is_note(step.command))
      {
         start(step);
      }
      else if (step.command == kNoteOff)
      {
         key_ = argument_of(step, 0, key_);
         end(step.tick);
      }
      else if (step.command == kProgram)
      {
         program_ = argument_of(step, 0, program_);

         if (std::ranges::find(view_.programs, program_) == view_.programs.end())
         {
            view_.programs.push_back(program_);
         }
      }
      else if (step.command == kTranspose)
      {
         shift_ = static_cast<int8_t>(step.arguments[0]);
      }
   }

   void start(const SongStep& step)
   {
      constexpr size_t kExtra = 2;
      int length = at(lengths(), step.command - kNoteFirst);
      key_ = argument_of(step, 0, key_);
      velocity_ = argument_of(step, 1, velocity_);

      if (length == 0)
      {
         open_.push_back(view_.notes.size());
      }

      view_.notes.push_back({view_.index, step.tick, length + argument_of(step, kExtra, 0), key_, key_ + shift_,
                             velocity_, program_, length == 0, step.at});
   }

   void end(int64_t tick)
   {
      auto ended = std::ranges::find_if(open_, [&](size_t held) { return view_.notes[held].key == key_; });

      if (ended != open_.end())
      {
         view_.notes[*ended].length = tick - view_.notes[*ended].tick;
         open_.erase(ended);
      }
   }

   TrackView& view_;
   std::vector<size_t> open_;   ///< The notes that are held.
   int key_ = rules::kDefaultKey;
   int velocity_ = 0;
   int program_ = -1;
   int shift_ = 0;
};

void follow(TrackView& view, const Bytes& data)
{
   SongWalk walk = SongWalk::follow(data, view.start, TrackView::kTickLimit);
   view.steps = std::move(walk.steps);
   view.end_tick = walk.end_tick;
   view.loop_tick = walk.loop_tick;
   view.loop_to = walk.loop_to;

   if (view.end_tick || view.loop_tick)
   {
      return;
   }

   auto repeat = std::ranges::find_if(view.steps, is_endless_repeat);

   if (repeat == view.steps.end())
   {
      view.runs_on = true;
      return;
   }

   view.loop_tick = repeat->tick;
   view.loop_to = static_cast<int>(repeat->arguments[1]);
   view.steps.erase(repeat + 1, view.steps.end());
}

} // namespace

TrackView TrackView::of(const Bytes& data, int index, int start)
{
   TrackView view = {.index = index, .start = start};

   try
   {
      follow(view, data);
      NoteReader(view).read();
   }
   catch (const ManifestError& e)
   {
      view.error = e.what();
   }

   return view;
}

SongView::SongView(AssembledSong song) : song_(std::move(song))
{
   for (int i = 0; i < count_of(song_.tracks); i++)
   {
      tracks_.push_back(TrackView::of(song_.data, i, at(song_.tracks, i)));
   }

   for (const TrackView& track : tracks_)
   {
      length_ = std::max(length_, track.end_tick ? *track.end_tick : track.loop_tick.value_or(0));

      for (const SongNote& note : track.notes)
      {
         length_ = std::max(length_, note.tick + note.length);
      }

      for (const SongStep& step : track.steps)
      {
         if (step.command == kTempo)
         {
            tempo_.push_back({step.tick, track.index, static_cast<int>(step.arguments[0])});
         }
      }
   }

   std::ranges::stable_sort(tempo_, {}, [](const TempoChange& one) { return std::pair(one.tick, one.track); });
   find_frames();
}

SongView SongView::of(const Document& document, const std::string& key)
{
   return SongView(songs::code(document, key));
}

const AssembledSong& SongView::song() const
{
   return song_;
}

const std::vector<TrackView>& SongView::tracks() const
{
   return tracks_;
}

const std::vector<TempoChange>& SongView::tempo() const
{
   return tempo_;
}

const std::vector<int>& SongView::tick_frames() const
{
   return tick_frames_;
}

int64_t SongView::length() const
{
   return length_;
}

bool SongView::loops() const
{
   return std::ranges::any_of(tracks_, [](const TrackView& one) { return one.loop_tick || one.runs_on; });
}

std::optional<int> SongView::end_frame() const
{
   if (tracks_.empty())
   {
      return 1;
   }

   int64_t end = 0;

   for (const TrackView& track : tracks_)
   {
      if (!track.end_tick)
      {
         return std::nullopt;
      }

      end = std::max(end, *track.end_tick);
   }

   return end < count_of(tick_frames_) ? std::optional(tick_frames_[static_cast<size_t>(end)]) : std::nullopt;
}

int SongView::frame_of(int64_t tick) const
{
   return tick_frames_.empty()
      ? 1 : tick_frames_[static_cast<size_t>(std::clamp<int64_t>(tick, 0, count_of(tick_frames_) - 1))];
}

int SongView::tick_at(int frame) const
{
   auto after = std::ranges::upper_bound(tick_frames_, frame);
   return std::max(static_cast<int>(after - tick_frames_.begin()) - 1, 0);
}

std::vector<std::string> SongView::listing(int track) const
{
   const TrackView& view = at(tracks_, track);
   std::vector<std::string> lines = mapped(view.steps, [](const SongStep& step)
   {
      return message(padded(step.tick, kTickWidth), " @", padded(step.at, kPlaceWidth, '0'), " ", step_text(step));
   });

   if (view.error)
   {
      lines.push_back("error: " + *view.error);
   }
   else if (view.end_tick)
   {
      lines.push_back(padded(*view.end_tick, kTickWidth) + " end");
   }
   else if (view.loop_tick)
   {
      lines.push_back(message(padded(*view.loop_tick, kTickWidth), " loops to @",
                              padded(view.loop_to.value_or(0), kPlaceWidth, '0')));
   }
   else if (view.runs_on)
   {
      lines.push_back(message(padded(TrackView::kTickLimit, kTickWidth), " runs on (no END and no jump back within ",
                              TrackView::kTickLimit, " ticks)"));
   }

   return lines;
}

double SongView::seconds(int frames)
{
   return frames / kFramesPerSecond;
}

void SongView::find_frames()
{
   int rate = kStartTempo;
   int counter = 0;
   size_t next = 0;

   for (int frame = 1; count_of(tick_frames_) <= length_; frame++)
   {
      for (counter += rate; counter >= kTickThreshold && count_of(tick_frames_) <= length_; counter -= kTickThreshold)
      {
         for (; next < tempo_.size() && tempo_[next].tick <= count_of(tick_frames_); next++)
         {
            rate = tempo_[next].tempo * kTempoFactor;
         }

         tick_frames_.push_back(frame);
      }

      if (rate == 0 && counter < kTickThreshold)
      {
         break;
      }
   }
}

std::string step_text(const SongStep& step)
{
   std::string name;

   if (is_note(step.command))
   {
      name = message("NOTE ", at(lengths(), step.command - kNoteFirst));
   }
   else if (is_wait(step.command))
   {
      name = message("WAIT ", at(lengths(), step.command - kWaitFirst));
   }
   else if (step.command == kExtended)
   {
      name = "EXT";
   }
   else if (step.command == kNoteOff)
   {
      name = "NOTE_OFF";
   }
   else if (const SongCommand* known = command(step.command))
   {
      name = known->name;
   }
   else
   {
      name = hex_text(static_cast<uint32_t>(step.command), kHexDigits);
   }

   for (int64_t argument : step.arguments)
   {
      name += message(" ", argument);
   }

   return name;
}

std::string padded(int64_t number, size_t width, char with)
{
   std::string text = to_text(number);
   return std::string(width - std::min(width, text.size()), with) + text;
}

AssembledSong mute(const AssembledSong& song, const std::set<int>& muted)
{
   int size = count_of(song.data);
   int running = 0;
   AssembledSong made = song;

   auto is_silent = [&](int track) { return muted.contains(track); };
   int count = count_of(song.tracks);

   if (!std::ranges::any_of(muted, [&](int track) { return track >= 0 && track < count; }))
   {
      return song;
   }

   if (song.data.size() * kPairSize > kLargestSong)
   {
      throw DocumentError(message("the song's ", size, " bytes are too many to mute a track (the copy passes 64 KiB)"));
   }

   Bytes silent = song.data;

   for (const DecodedCommand& one : decode(song.data))
   {
      int code = song.data[static_cast<size_t>(one.at)];
      bool is_run = code < kCommandFirst;
      int argument = is_run ? one.at : one.at + 1;
      running = is_running(code) ? code : running;

      if ((is_run ? running : code) == kVolume && argument < size && !one.error)
      {
         silent[static_cast<size_t>(argument)] = 0;
      }

      if (one.target && !is_run && one.at + one.size <= size)
      {
         // A target is always the last part of its command.
         auto at = static_cast<size_t>(one.at + one.size - kTargetBytes);
         bytes::put(std::span(silent).subspan(at, kTargetBytes), static_cast<uint64_t>(*one.target + size));
      }
   }

   bytes::add_all(made.data, silent);

   for (int i = 0; i < count; i++)
   {
      made.tracks[static_cast<size_t>(i)] += is_silent(i) ? size : 0;
   }

   return made;
}

std::set<int> silent_tracks(int count, const std::set<int>& solo, const std::set<int>& muted)
{
   std::set<int> silent;

   for (int track = 0; track < count; track++)
   {
      if (muted.contains(track) || (!solo.empty() && !solo.contains(track)))
      {
         silent.insert(track);
      }
   }

   return silent;
}

} // namespace jasper::audio
