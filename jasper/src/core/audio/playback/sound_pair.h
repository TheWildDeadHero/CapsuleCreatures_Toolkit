/// @file
/// Two sounds started a few frames apart: who has each channel, and which ones the second took.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "audio/playback/preview_manifest.h"
#include "audio/playback/sound_render.h"
#include "audio/song_view.h"

namespace jasper::audio
{

/// One of two sounds and a track of it.
struct TrackOwner
{
   int sound;   ///< 0 for the first sound, 1 for the second.
   int track;
};

/// A channel that one sound took from the other.
struct ChannelTheft
{
   int frame;             ///< Counted from the first sound's start.
   int channel;
   TrackOwner lost;       ///< Who had it.
   int lost_priority;
   TrackOwner taken;      ///< Who took it.
   int taken_priority;
};

/// A value for each of two sounds.
template <typename T>
struct ForBoth
{
   T first;
   T second;
};

class SoundPair
{
public:
   /// Frames that are played.
   static constexpr int kDefaultFrames = 300;

   /// The frame of a render in which its sound starts.
   static constexpr int kFirstFrame = SongView::kFirstRenderFrame;

   /// @param numbers  the sounds' numbers in the table
   /// @param players  the players they play on
   /// @param delay    frames between them
   /// @param render   what was heard, the first sound as number 0 and the second as 1
   SoundPair(ForBoth<int> numbers, ForBoth<int> players, int delay, SoundRender render);

   /// Takes two sounds of a manifest to play them; throws DocumentError when there is none or it has no player.
   static PreviewManifest preview_of(const Document& document, int first, int second);

   const ForBoth<int>& numbers() const;
   int delay() const;
   const SoundRender& render() const;

   /// The channels in use, by the columns of owner().
   const std::vector<int>& channels() const;

   /// Whether each sound plays, for each frame from the first sound's start.
   const std::vector<ForBoth<bool>>& playing() const;
   const std::vector<ChannelTheft>& thefts() const;

   /// Whether the second sound was refused: its player checks priorities and played a higher one.
   bool is_refused() const;

   /// Whether both play on one player, so that the second replaces the first.
   bool is_one_player() const;

   /// Who has a channel.
   /// @param frame   counted from the first sound's start
   /// @param column  the place of the channel in channels()
   const std::optional<TrackOwner>& owner(int frame, int column) const;

   /// What happened, in words.
   std::vector<std::string> lines() const;

private:
   /// The sound and track that have a channel, whether it sounds or not.
   std::optional<TrackOwner> holder_of(const SoundFrame& frame, const ChannelState& channel) const;
   void find_owners();
   std::string name_of(const TrackOwner& owner) const;

   ForBoth<int> numbers_;
   ForBoth<int> players_;
   int delay_;
   SoundRender render_;
   std::vector<int> channels_;
   std::vector<std::vector<std::optional<TrackOwner>>> owned_;
   std::vector<ForBoth<bool>> playing_;
   std::vector<ChannelTheft> thefts_;
   bool is_refused_ = false;
};

} // namespace jasper::audio
