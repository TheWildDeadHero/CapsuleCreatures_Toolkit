/// @file
/// See sound_core.h: starting and stopping sounds, and what the parts do.
#include "audio/playback/sound_core.h"

#include <algorithm>

#include "audio/playback/sound_bits.h"
#include "collections.h"

namespace jasper::audio
{

namespace
{

constexpr int kReverbMask = 0x7F;

} // namespace

SoundCore::SoundCore(SoundBank& bank, bool is_mono, bool is_fine)
   : bank_(bank), player_count_(count_of(bank.players())), is_mono_(is_mono || !bank.is_stereo()), is_fine_(is_fine)
{
   for (int i = 0; i < kToneChannels; i++)
   {
      channels_[kFirstToneChannel + i].pan_mask = kTonePanBase << i;
   }

   int first = 0;

   for (const SoundBank::Player& player : bank.players())
   {
      players_.push_back({.first = first, .count = player.tracks, .has_start_check = player.has_start_check});
      first += player.tracks;
   }

   for (int i = 0; i < kClipPlayers; i++)
   {
      players_.push_back({.first = first, .count = rules::kClipTracks / kClipPlayers, .has_start_check = false});
      first += rules::kClipTracks / kClipPlayers;
   }

   tracks_.resize(static_cast<size_t>(first));
   set_up_mixer();
   tones_.set_output(!is_mono_);
}

void SoundCore::play(int sound)
{
   const SoundBank::Sound& wanted = at(bank_.sounds(), sound);
   start(players_.at(static_cast<size_t>(wanted.player)), *wanted.song, sound);
}

int SoundCore::player_of(int sound) const
{
   return at(bank_.sounds(), sound).player;
}

int SoundCore::play(int clip, const ClipOptions& options)
{
   int chosen = player_count_;
   uint32_t oldest = 0;

   for (int i = player_count_; i < count_of(players_); i++)
   {
      const Player& player = players_[i];

      if (tracks_[player.first].flags == 0 && !has_channel(i))
      {
         chosen = i;
         break;
      }

      if (oldest < player.clock)
      {
         oldest = player.clock;
         chosen = i;
      }
   }

   start(players_[chosen], options.song_of(at(bank_.clips(), clip)), clip);
   return chosen;
}

bool SoundCore::has_ended(int player) const
{
   return player >= player_count_ ? !has_channel(player) : !is_playing(players_[player].status);
}

bool SoundCore::has_tracks(int player) const
{
   if (player >= player_count_)
   {
      return has_channel(player);
   }

   std::span tracks = std::span(tracks_).subspan(players_[player].first, players_[player].count);
   return std::ranges::any_of(tracks, [](const Track& track) { return (track.flags & kTrackExists) != 0; });
}

void SoundCore::run_frame(std::span<int16_t> output)
{
   // The output starts over at the ring's beginning each time it has played every segment.
   if (has_started_ && --segments_left_ <= 0)
   {
      segments_left_ = segments_;
      read_position_ = 0;
   }

   has_started_ = true;

   for (Player& player : players_)
   {
      run_player(player);
   }

   run_tones();
   mix();
   play_out(output);
}

SoundFrame SoundCore::state(int frame) const
{
   SoundFrame state = {.frame = frame, .players = {}, .tracks = {}, .channels = {}};
   state.players.reserve(players_.size());
   state.tracks.reserve(tracks_.size());

   for (const Player& player : players_)
   {
      state.players.push_back({player.sound, player.status, player.clock, player.priority});
   }

   for (const Track& track : tracks_)
   {
      state.tracks.push_back({track.key, track.velocity, track.volume, track.program, track.offset,
                              (track.flags & kTrackExists) != 0});
   }

   for (int i = 0; i < count_of(channels_); i++)
   {
      if (i < bank_.channels() || i >= kFirstToneChannel)
      {
         const Channel& channel = channels_[i];
         state.channels.push_back({i, channel.status, channel.track, channel.key, channel.velocity, channel.priority,
                                   channel.envelope});
      }
   }

   return state;
}

std::vector<TrackPlace> SoundCore::owners() const
{
   std::vector<TrackPlace> owners;

   for (int i = 0; i < count_of(players_); i++)
   {
      for (int track = 0; track < players_[i].count; track++)
      {
         owners.push_back({i, track});
      }
   }

   return owners;
}

bool SoundCore::has_channel(int player) const
{
   int first = players_[player].first;
   int channel = tracks_[first].channel;
   return channel != kNone && channels_[channel].track == first + 1;
}

void SoundCore::start(Player& player, const PlayedSong& song, int sound)
{
   bool is_waiting = player.has_song && (tracks_[player.first].flags & kTrackStart) != 0;

   if (player.has_start_check && (is_waiting || is_playing(player.status)) && player.priority > song.priority)
   {
      return;
   }

   player.status = 0;
   player.song = song;
   player.has_song = true;
   player.sound = sound;
   player.priority = song.priority;
   player.clock = 0;
   player.tempo = kTempoStart;
   player.tempo_left = 0;

   for (int i = 0; i < player.count; i++)
   {
      Track& track = tracks_[player.first + i];
      silence(track);
      track.flags = 0;

      if (i < count_of(song.tracks))
      {
         track.flags = kTrackExists | kTrackStart;
         track.channel = kNone;
         track.offset = song.tracks[i];
      }
   }

   reverb_ = song.reverb ? *song.reverb & kReverbMask : reverb_;
}

void SoundCore::unlink(Channel& channel)
{
   if (channel.track == 0)
   {
      return;
   }

   if (channel.previous != kNone)
   {
      channels_[channel.previous].next = channel.next;
   }
   else
   {
      tracks_[channel.track - 1].channel = channel.next;
   }

   if (channel.next != kNone)
   {
      channels_[channel.next].previous = channel.previous;
   }

   channel.track = 0;
}

void SoundCore::silence(Track& track)
{
   if ((track.flags & kTrackExists) == 0)
   {
      return;
   }

   for (int i = track.channel; i != kNone; i = channels_[i].next)
   {
      Channel& channel = channels_[i];

      if (channel.status != 0 && channel.voice.is_tone())
      {
         stop_tone(channel.voice.kind);
      }

      channel.status = 0;
      channel.track = 0;
   }

   track.channel = kNone;
}

} // namespace jasper::audio
