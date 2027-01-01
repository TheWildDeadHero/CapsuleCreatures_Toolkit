/// @file
/// See sound_pair.h.
#include "audio/playback/sound_pair.h"

#include <span>
#include <utility>

#include "collections.h"
#include "errors.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

/// @name The sounds' numbers in the render
///@{
constexpr int kFirst = 0;
constexpr int kSecond = 1;
///@}

bool plays(const SoundFrame& frame, int player, int sound)
{
   const PlayerState& state = at(frame.players, player);
   return state.sound == sound && is_playing(state.status);
}

} // namespace

SoundPair::SoundPair(ForBoth<int> numbers, ForBoth<int> players, int delay, SoundRender render)
   : numbers_(numbers), players_(players), delay_(delay), render_(std::move(render))
{
   find_owners();
}

PreviewManifest SoundPair::preview_of(const Document& document, int first, int second)
{
   std::vector<PreviewSound> sounds = {PreviewSound::of_sound(document, first),
                                       PreviewSound::of_sound(document, second)};
   std::vector<SoundRow> rows = sound_table::sounds(document);

   for (int number : {first, second})
   {
      const SoundRow& row = at(rows, number);

      if (row.player_index < 0)
      {
         throw DocumentError(message("sound ", number, ": there is no player '", row.player, "'"));
      }
   }

   return PreviewManifest::of(document, std::move(sounds));
}

std::optional<TrackOwner> SoundPair::holder_of(const SoundFrame& frame, const ChannelState& channel) const
{
   if (channel.track == 0)
   {
      return std::nullopt;
   }

   const TrackPlace& place = at(render_.owners, channel.track - 1);
   int sound = at(frame.players, place.player).sound;

   if ((place.player == players_.second && sound == kSecond) || (place.player == players_.first && sound == kFirst))
   {
      return TrackOwner{sound, place.track};
   }

   return std::nullopt;
}

void SoundPair::find_owners()
{
   std::span<const SoundFrame> frames = render_.frames;
   frames = frames.subspan(std::min<size_t>(kFirstFrame - 1, frames.size()));

   if (!frames.empty())
   {
      channels_ = mapped(frames[0].channels, &ChannelState::index);
   }

   std::vector<std::optional<TrackOwner>> before(channels_.size());
   std::vector<int> priorities(channels_.size());

   for (int f = 0; f < count_of(frames); f++)
   {
      const SoundFrame& frame = frames[f];

      for (size_t i = 0; i < channels_.size(); i++)
      {
         const ChannelState& channel = frame.channels[i];

         // The channel's track, whether it sounds or not: a note can end in the frame in which it took it.
         std::optional<TrackOwner> holder = holder_of(frame, channel);

         if (holder && before[i] && before[i]->sound != holder->sound && !is_one_player())
         {
            thefts_.push_back({f, channel.index, *before[i], priorities[i], *holder, channel.priority});
         }

         before[i] = channel.is_on() ? holder : std::nullopt;
         priorities[i] = before[i] ? channel.priority : 0;
      }

      owned_.push_back(before);
      playing_.push_back({plays(frame, players_.first, kFirst), plays(frame, players_.second, kSecond)});
   }

   size_t started = static_cast<size_t>(delay_) + 1;
   is_refused_ = started < frames.size() && at(frames[started].players, players_.second).sound != kSecond;
}

const ForBoth<int>& SoundPair::numbers() const
{
   return numbers_;
}

int SoundPair::delay() const
{
   return delay_;
}

const SoundRender& SoundPair::render() const
{
   return render_;
}

const std::vector<int>& SoundPair::channels() const
{
   return channels_;
}

const std::vector<ForBoth<bool>>& SoundPair::playing() const
{
   return playing_;
}

const std::vector<ChannelTheft>& SoundPair::thefts() const
{
   return thefts_;
}

bool SoundPair::is_refused() const
{
   return is_refused_;
}

bool SoundPair::is_one_player() const
{
   return players_.first == players_.second;
}

const std::optional<TrackOwner>& SoundPair::owner(int frame, int column) const
{
   return at(at(owned_, frame), column);
}

std::vector<std::string> SoundPair::lines() const
{
   const char* start = is_refused_ ? "refused (its player's start check: a higher-priority song was playing)"
                                   : "started";
   std::vector<std::string> lines = {message("sound ", numbers_.first, " at frame 0, sound ", numbers_.second,
                                             " at frame ", delay_, ": ", start)};

   if (is_one_player() && !is_refused_)
   {
      lines.push_back(message("both play on one player: sound ", numbers_.second, " replaced sound ", numbers_.first,
                              " at frame ", delay_));
   }

   for (const ChannelTheft& theft : thefts_)
   {
      lines.push_back(message("frame ", theft.frame, ": channel ", theft.channel, " taken from ", name_of(theft.lost),
                              " (priority ", theft.lost_priority, ") by ", name_of(theft.taken), " (priority ",
                              theft.taken_priority, ")"));
   }

   if (thefts_.empty() && !is_one_player())
   {
      lines.push_back("no channel was taken from a sounding note");
   }

   return lines;
}

std::string SoundPair::name_of(const TrackOwner& owner) const
{
   return message("sound ", owner.sound == kFirst ? numbers_.first : numbers_.second, " track ", owner.track);
}

} // namespace jasper::audio
