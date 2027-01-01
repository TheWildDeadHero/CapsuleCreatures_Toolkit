/// @file
/// See song_pictures.h.
#include "audio_panels/song_pictures.h"

#include <algorithm>
#include <utility>

#include "audio_panels/audio_pictures.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_format.h"
#include "drawing/pixel_drawing.h"
#include "text.h"

namespace jasper
{

using namespace audio_pictures;
using pixel_drawing::fill;

namespace
{

constexpr int kMarkWidth = 2;
constexpr int kInset = 2;
constexpr int kBothSides = 2;

/// @name The curve of a sound
///@{
constexpr int kWaveWidth = 800;
constexpr int kWaveHeight = 150;
constexpr int kWaveMiddle = kWaveHeight / 2;
///@}

/// @name The notes of a song
///@{
constexpr double kTickWidth = 2;
constexpr int kKeyHeight = 5;
constexpr int kMargin = 34;
constexpr int kFewestKeys = 24;
constexpr int kBarBeats = 4;
constexpr int kBeat = audio::SongView::kTicksPerBeat;
constexpr int kLabelRise = 8;
///@}

/// @name The channels
///@{
constexpr int kLane = 18;
constexpr int kLabel = 52;
constexpr double kFrameWidth = 2;
constexpr double kPairFrameWidth = 3;
constexpr int kFullEnvelope = 255;
constexpr int kFullTone = 15;
constexpr int kUnchanged = 100;
constexpr int kShade = 18;   ///< How much darker each further track of a sound is.
///@}

} // namespace

// -- a picture with a mark --------------------------------------------------------------------------------------------

std::string MarkedPicture::hint() const
{
   return {};
}

void MarkedPicture::pressed(int)
{
}

bool MarkedPicture::has_zoom() const
{
   return false;
}

void MarkedPicture::forget()
{
   drawn_.reset();
}

void MarkedPicture::show_mark()
{
   if (part_->show)
   {
      part_->show(content());
   }
}

Node MarkedPicture::content()
{
   if (drawn_ == nullptr)
   {
      captions_.clear();
      drawn_ = std::make_shared<const PixelImage>(draw(captions_));
   }

   PictureNode picture = {.image = drawn_};
   picture.captions = captions_;
   picture.hint = hint();

   if (std::optional<int> x = mark_x())
   {
      picture.frames = {{*x, 0, kMarkWidth, drawn_->h}};
   }

   picture.on_event = [this](const PictureEvent& event)
   {
      if (event.kind == PictureEvent::Kind::Press || event.kind == PictureEvent::Kind::Drag)
      {
         pressed(event.x);
      }
   };

   Node shown = nodes::scroll(Node{std::move(picture)}.with({.key = "picture"})).with({.fills = true});

   if (!has_zoom())
   {
      return shown;
   }

   Node slider = zoom_slider(zoom_, [this](int position)
   {
      zoom_ = position;
      forget();
      show_mark();
   });
   return nodes::column({slider, shown}).with({.fills = true});
}

Node MarkedPicture::view()
{
   return nodes::live(part_, content()).with({.fills = true});
}

// -- the curve of a sound ---------------------------------------------------------------------------------------------

WavePicture::WavePicture(std::string empty_text) : empty_text_(std::move(empty_text))
{
}

void WavePicture::say_when_empty(const std::string& text)
{
   empty_text_ = text;
}

void WavePicture::show(std::vector<int> levels, int highest, std::optional<int> loop_start)
{
   levels_ = std::move(levels);
   peak_ = std::max(highest, 1);
   loop_ = loop_start;
   place_.reset();
   forget();
}

int WavePicture::count() const
{
   return count_of(levels_);
}

void WavePicture::mark(std::optional<double> place)
{
   place_ = place;
   show_mark();
}

std::string WavePicture::hint() const
{
   return levels_.empty() ? empty_text_ : "";
}

std::optional<int> WavePicture::mark_x() const
{
   return place_ ? std::optional(static_cast<int>(*place_ * kWaveWidth)) : std::nullopt;
}

PixelImage WavePicture::draw(std::vector<Caption>&)
{
   PixelImage image = empty(kWaveWidth, kWaveHeight);
   fill(image, {0, kWaveMiddle, kWaveWidth, 1}, kGrid);

   if (levels_.empty())
   {
      return image;
   }

   int64_t total = count();

   for (int x = 0; x < kWaveWidth; x++)
   {
      int64_t first = x * total / kWaveWidth;
      int64_t last = std::max((x + 1) * total / kWaveWidth, first + 1);
      auto [low, high] = std::minmax_element(levels_.begin() + first, levels_.begin() + last);
      int top = kWaveMiddle - *high * (kWaveMiddle - 1) / peak_;
      int bottom = kWaveMiddle - *low * (kWaveMiddle - 1) / peak_;
      fill(image, {x, top, 1, bottom - top + 1}, of_track(0));
   }

   if (loop_)
   {
      dashes(image, static_cast<int>(int64_t{*loop_} * kWaveWidth / total), 0, kWaveHeight, kLoop);
   }

   return image;
}

// -- the notes of a song ----------------------------------------------------------------------------------------------

NoteRoll::NoteRoll() :
   lowest_(audio::rules::kDefaultKey - kFewestKeys / kBothSides),
   highest_(audio::rules::kDefaultKey + kFewestKeys / kBothSides)
{
}

void NoteRoll::show(const std::optional<audio::SongView>& song)
{
   notes_.clear();
   loops_.clear();
   length_ = song ? song->length() : 0;
   has_song_ = song.has_value();
   tick_.reset();

   for (const audio::TrackView& track : song ? song->tracks() : std::vector<audio::TrackView>())
   {
      for (const audio::SongNote& note : track.notes)
      {
         notes_.push_back({note.tick, note.length, note.played, note.track});
      }

      if (track.loop_tick)
      {
         loops_.push_back(*track.loop_tick);
      }
   }

   if (!notes_.empty())
   {
      auto [low, high] = std::ranges::minmax(notes_, {}, &Line::key);
      int padding = std::max(0, kFewestKeys - (high.key - low.key)) / kBothSides + 1;
      lowest_ = std::max(0, low.key - padding);
      highest_ = std::min(audio::song_format::kMaxKey, high.key + padding);
   }

   if (has_song_)
   {
      zoom_ = position_of((kFitWidth - kMargin) / (static_cast<double>(length_ + kBeat) * kTickWidth));
   }

   forget();
}

void NoteRoll::mute(const std::set<int>& tracks)
{
   silent_ = tracks;
   forget();
}

void NoteRoll::mark(std::optional<int64_t> tick)
{
   if (tick != tick_)
   {
      tick_ = tick;
      show_mark();
   }
}

const std::optional<int64_t>& NoteRoll::marked() const
{
   return tick_;
}

bool NoteRoll::has_zoom() const
{
   return true;
}

void NoteRoll::pressed(int x)
{
   if (x >= kMargin && on_pick)
   {
      on_pick(static_cast<int64_t>((x - kMargin) / tick_width()));
   }
}

std::optional<int> NoteRoll::mark_x() const
{
   return tick_ ? std::optional(x_of(*tick_)) : std::nullopt;
}

double NoteRoll::tick_width() const
{
   return std::min(kTickWidth * zoom_of(zoom_), (kWidest - kMargin) / static_cast<double>(length_ + kBeat));
}

int NoteRoll::x_of(int64_t tick) const
{
   return static_cast<int>(kMargin + static_cast<double>(tick) * tick_width());
}

int NoteRoll::y_of(int key) const
{
   return (highest_ - key) * kKeyHeight;
}

PixelImage NoteRoll::draw(std::vector<Caption>& captions)
{
   using namespace audio::song_format;
   int h = (highest_ - lowest_ + 1) * kKeyHeight;
   PixelImage image = empty(x_of(length_ + kBeat) + 1, h);

   for (int key = lowest_; key <= highest_; key++)
   {
      if (key % kOctave == 0)
      {
         fill(image, {kMargin, y_of(key) + kKeyHeight - 1, image.w, 1}, kGrid);
         captions.push_back({kInset, std::max(y_of(key) - kLabelRise, 0), key_name(key), audio_pictures::kText});
      }
   }

   for (int64_t tick = 0; has_song_ && tick <= length_; tick += kBeat)
   {
      fill(image, {x_of(tick), 0, 1, h}, tick % (kBeat * kBarBeats) == 0 ? audio_pictures::kText : kGrid);
   }

   for (const Line& note : notes_)
   {
      Rgb color = of_track(note.track);
      int left = x_of(note.tick);
      int right = x_of(note.tick + std::max<int64_t>(note.length, 1));
      fill(image, {left, y_of(note.key) + 1, std::max(right - left - 1, 1), kKeyHeight - 1},
           silent_.contains(note.track) ? faint(color) : color);
   }

   for (int64_t tick : loops_)
   {
      dashes(image, x_of(tick), 0, h, kLoop);
   }

   return image;
}

// -- the channels -----------------------------------------------------------------------------------------------------

ChannelLanes::ChannelLanes(std::string empty_text) : empty_text_(std::move(empty_text))
{
}

void ChannelLanes::show(std::shared_ptr<const audio::SoundRender> render, int player)
{
   render_ = std::move(render);
   player_ = player;
   place_.reset();
   forget();
}

void ChannelLanes::show(std::shared_ptr<const audio::SoundPair> pair)
{
   pair_ = std::move(pair);
   zoom_ = position_of((kFitWidth - kLabel) / (std::max(frames(), 1) * kPairFrameWidth));
   forget();
}

void ChannelLanes::mark(std::optional<int> place)
{
   if (place_ != place)
   {
      place_ = place;
      show_mark();
   }
}

std::vector<int> ChannelLanes::channels() const
{
   return pair_ != nullptr ? pair_->channels()
        : render_ != nullptr ? mapped(render_->frames.front().channels, &audio::ChannelState::index)
        : std::vector<int>();
}

int ChannelLanes::frames() const
{
   return pair_ != nullptr ? count_of(pair_->playing()) : render_ != nullptr ? count_of(render_->frames) : 0;
}

bool ChannelLanes::has_zoom() const
{
   return true;
}

std::string ChannelLanes::hint() const
{
   return frames() == 0 ? empty_text_ : "";
}

void ChannelLanes::pressed(int x)
{
   int place = static_cast<int>((x - kLabel) / frame_width());

   if (x >= kLabel && place < frames() && on_pick)
   {
      on_pick(place);
   }
}

std::optional<int> ChannelLanes::mark_x() const
{
   return place_ ? std::optional(x_of(*place_)) : std::nullopt;
}

double ChannelLanes::frame_width() const
{
   double wanted = (pair_ == nullptr ? kFrameWidth : kPairFrameWidth) * zoom_of(zoom_);
   return std::min(wanted, static_cast<double>(kWidest - kLabel) / std::max(frames(), 1));
}

int ChannelLanes::x_of(int place) const
{
   return kLabel + static_cast<int>(place * frame_width());
}

int ChannelLanes::bar_width(int place) const
{
   return std::max(1, x_of(place + 1) - x_of(place));
}

PixelImage ChannelLanes::draw(std::vector<Caption>& captions)
{
   std::vector<int> shown = channels();
   int w = shown.empty() ? kFitWidth : x_of(frames()) + 1;
   PixelImage image = empty(w, std::max(count_of(shown), 1) * kLane);

   for (int row = 0; row < count_of(shown); row++)
   {
      captions.push_back({kInset, row * kLane + 1, message("ch ", at(shown, row)), audio_pictures::kText});
      fill(image, {kLabel, (row + 1) * kLane - 1, w, 1}, kGrid);
   }

   if (pair_ != nullptr)
   {
      draw_pair(image);
   }
   else if (render_ != nullptr)
   {
      draw_render(image);
   }

   return image;
}

void ChannelLanes::draw_render(PixelImage& image) const
{
   for (int place = 0; place < frames(); place++)
   {
      const audio::SoundFrame& frame = at(render_->frames, place);

      for (int row = 0; row < count_of(frame.channels); row++)
      {
         const audio::ChannelState& channel = at(frame.channels, row);

         if (!channel.is_on() || channel.track == 0)
         {
            continue;
         }

         const audio::TrackPlace& owner = at(render_->owners, channel.track - 1);
         int full = channel.index >= audio::kFirstToneChannel ? kFullTone : kFullEnvelope;
         int height = std::max(1, (kLane - kInset) * std::min(channel.level, full) / full);
         fill(image, {x_of(place), (row + 1) * kLane - 1 - height, bar_width(place), height},
              owner.player == player_ ? of_track(owner.track) : kOther);
      }
   }
}

void ChannelLanes::draw_pair(PixelImage& image) const
{
   const std::vector<int>& shown = pair_->channels();

   for (int place = 0; place < frames(); place++)
   {
      for (int row = 0; row < count_of(shown); row++)
      {
         if (const std::optional<audio::TrackOwner>& owner = pair_->owner(place, row))
         {
            fill(image, {x_of(place), row * kLane + 1, bar_width(place), kLane - kInset},
                 darker(of_track(owner->sound), kUnchanged + kShade * owner->track));
         }
      }
   }

   dashes(image, x_of(pair_->delay()), 0, image.h, audio_pictures::kText);

   for (const audio::ChannelTheft& theft : pair_->thefts())
   {
      int row = std::max(0, place_of_first(shown, [&](int channel) { return channel == theft.channel; }));
      pixel_drawing::frame(image, {x_of(theft.frame) - kInset, row * kLane, kInset * kBothSides + 1, kLane - 1},
                           kSteal);
   }
}

} // namespace jasper
