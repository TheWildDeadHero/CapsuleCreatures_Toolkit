/// @file
/// An audio manifest without problems, made ready to play.
#pragma once

#include <map>
#include <string>
#include <utility>
#include <vector>

#include "audio/playback/played_sounds.h"
#include "compilers/audio/audio_manifest.h"
#include "json/value.h"

namespace jasper::audio
{

class SoundBank
{
public:
   /// How many tracks a player has, and whether it refuses lower priorities.
   struct Player
   {
      int tracks;
      bool has_start_check;
   };

   /// A sound of the song table.
   struct Sound
   {
      const PlayedSong* song;
      int player;
   };

   /// Makes a manifest ready; throws DocumentError when the build would not take it.
   explicit SoundBank(AudioManifest checked_manifest);
   SoundBank(const SoundBank&) = delete;
   SoundBank& operator=(const SoundBank&) = delete;

   /// Which of the rates the mixer runs at.
   int rate_index() const;

   /// The channels for samples.
   int channels() const;
   int master_volume() const;
   bool is_stereo() const;
   const std::vector<Player>& players() const;
   const std::vector<Sound>& sounds() const;
   const std::vector<PlayedVoice>& clips() const;

   /// A voice of a set; places after its last voice are silent.
   const PlayedVoice& voice_at(const std::string& set, int index);

private:
   PlayedSong song(const std::string& key, const AssembledSong& bytes) const;
   PlayedVoice clip(const json::Object& entry);
   PlayedVoice voice_of(const json::Object& entry);
   const ToneModel::Wave* wave(const std::string& key);
   const PlayedSample* sample(const std::string& key);

   AudioManifest manifest_;
   std::map<std::string, const json::Object*> entries_;
   std::map<std::string, PlayedSample> samples_;
   std::map<std::string, ToneModel::Wave> waves_;
   std::map<std::string, std::vector<int>> keymaps_;
   std::map<std::pair<std::string, int>, PlayedVoice> voices_;
   std::map<std::string, PlayedSong> songs_;
   PlayedSong empty_;
   int rate_index_ = 0;
   int channels_ = 0;
   int master_volume_ = 0;
   bool is_stereo_ = true;
   std::vector<Player> players_;
   std::vector<Sound> sounds_;
   std::vector<PlayedVoice> clips_;
};

} // namespace jasper::audio
