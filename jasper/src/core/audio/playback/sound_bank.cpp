/// @file
/// See sound_bank.h.
#include "audio/playback/sound_bank.h"

#include <algorithm>

#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/dpcm.h"
#include "errors.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr int kLevelsMax = 1 << 27;
constexpr const char* kStereo = "stereo";

int whole(const json::Object& entry, const char* field, int missing = 0)
{
   return static_cast<int>(rules::whole(entry.get(field)).value_or(missing));
}

bool is_on(const json::Object& entry, const char* field)
{
   return entry.get(field).is_truthy();
}

std::vector<const json::Object*> entries_of(const json::Object& manifest, const char* section)
{
   return manifest.objects(section);
}

VoiceKind kind_of(const json::Object& voice)
{
   const std::vector<std::string>& kinds = rules::voice_kinds();
   auto found = std::find(kinds.begin(), kinds.end(), voice.text_or("kind", ""));
   return static_cast<VoiceKind>(found - kinds.begin());
}

} // namespace

SoundBank::SoundBank(AudioManifest checked_manifest) : manifest_(std::move(checked_manifest))
{
   if (!manifest_.problems.empty())
   {
      throw DocumentError(join(manifest_.problems, "\n"));
   }

   const json::Object& manifest = manifest_.data;

   for (const rules::Section& section : rules::kSections)
   {
      for (const json::Object* entry : entries_of(manifest, section.name))
      {
         entries_[*entry->text("key")] = entry;
      }
   }

   static const json::Object kNoMixer;
   const json::Object* given = manifest.child("mixer");
   const json::Object& mixer = given != nullptr ? *given : kNoMixer;
   rate_index_ = rules::rate_index(mixer.get("rate", rules::kDefaultRate));
   channels_ = whole(mixer, "channels", rules::kDefaultChannels);
   master_volume_ = whole(mixer, "master_volume", rules::kDefaultMasterVolume);
   is_stereo_ = mixer.text_or("output", kStereo) == kStereo;

   std::vector<std::string> names;

   for (const json::Object* player : entries_of(manifest, "players"))
   {
      players_.push_back({whole(*player, "tracks", 1), player->get("start_check") == json::Value(true)});
      names.push_back(player->text_or("name", ""));
   }

   for (const auto& [key, bytes] : manifest_.songs)
   {
      songs_[key] = song(key, bytes);
   }

   for (const json::Object* row : entries_of(manifest, "song_table"))
   {
      std::string key = row->text_or("song", "");
      sounds_.push_back({key.empty() ? &empty_ : &songs_.at(key), index_of(names, row->text_or("player", ""))});
   }

   for (const json::Object* entry : entries_of(manifest, "clips"))
   {
      clips_.push_back(clip(*entry));
   }
}

int SoundBank::rate_index() const
{
   return rate_index_;
}

int SoundBank::channels() const
{
   return channels_;
}

int SoundBank::master_volume() const
{
   return master_volume_;
}

bool SoundBank::is_stereo() const
{
   return is_stereo_;
}

const std::vector<SoundBank::Player>& SoundBank::players() const
{
   return players_;
}

const std::vector<SoundBank::Sound>& SoundBank::sounds() const
{
   return sounds_;
}

const std::vector<PlayedVoice>& SoundBank::clips() const
{
   return clips_;
}

const PlayedVoice& SoundBank::voice_at(const std::string& set, int index)
{
   auto [place, is_new] = voices_.try_emplace({set, index});

   if (is_new)
   {
      const json::Object& entry = *entries_.at(set);
      const json::Array* list = entry.array("voices");
      list = list != nullptr ? list : entries_.at(*entry.text("bank"))->array("voices");
      size_t at = static_cast<size_t>(whole(entry, "offset") + index);

      if (at < list->size())
      {
         place->second = voice_of(*(*list)[at].object());
      }
   }

   return place->second;
}

PlayedSong SoundBank::song(const std::string& key, const AssembledSong& bytes) const
{
   const json::Object& entry = *entries_.at(key);
   PlayedSong made = {.data = bytes.data, .tracks = bytes.tracks, .priority = whole(entry, "priority")};
   std::optional<int64_t> reverb = rules::whole(entry.get("reverb"));
   made.reverb = reverb ? std::optional(static_cast<int>(*reverb)) : std::nullopt;
   made.set = entry.text("instruments");
   return made;
}

PlayedVoice SoundBank::clip(const json::Object& entry)
{
   const std::string* other = entry.text("reverse_of");
   PlayedVoice voice = voice_of(*(other != nullptr ? *entries_.at(*other) : entry).child("voice"));
   voice.is_reversed = voice.is_reversed || other != nullptr;
   return voice;
}

PlayedVoice SoundBank::voice_of(const json::Object& entry)
{
   PlayedVoice voice = {.kind = kind_of(entry)};

   if (voice.kind == VoiceKind::None)
   {
      return voice;
   }

   voice.pan_sweep = whole(entry, "pan_sweep");

   if (voice.is_choice())
   {
      voice.key = whole(entry, "key");
      voice.set = entry.text("instruments");

      if (voice.kind == VoiceKind::Split)
      {
         const std::string& key = *entry.text("keymap");
         auto [place, is_new] = keymaps_.try_emplace(key);

         if (is_new)
         {
            for (const json::Value& value : *entries_.at(key)->array("entries"))
            {
               place->second.push_back(static_cast<int>(rules::whole(value).value_or(0)));
            }
         }

         voice.keymap = &place->second;
      }

      return voice;
   }

   voice.key = whole(entry, "key", rules::kDefaultKey);
   voice.attack = whole(entry, "attack");
   voice.decay = whole(entry, "decay");
   voice.sustain = whole(entry, "sustain");
   voice.release = whole(entry, "release");

   if (voice.kind == VoiceKind::Sample)
   {
      voice.sample = sample(*entry.text("sample"));
      voice.is_fixed_rate = is_on(entry, "fixed_rate");
      voice.is_reversed = is_on(entry, "reverse");
      return voice;
   }

   voice.length = whole(entry, "length");
   voice.has_even_pitch = is_on(entry, "even_pitch");

   switch (voice.kind)
   {
   case VoiceKind::SquareSweep:
      voice.pan_sweep = whole(entry, "sweep", voice.pan_sweep);
      voice.shape = whole(entry, "duty");
      break;

   case VoiceKind::Square:
      voice.shape = whole(entry, "duty");
      break;

   case VoiceKind::Wave:
      voice.wave = wave(*entry.text("wave"));
      break;

   default:
      voice.shape = whole(entry, "period");
      break;
   }

   return voice;
}

const ToneModel::Wave* SoundBank::wave(const std::string& key)
{
   // Voices with the same wave share it: the core loads a wave only when another one was there.
   auto [place, is_new] = waves_.try_emplace(key);

   if (is_new)
   {
      constexpr int kDigits = 2;
      constexpr int kBase = 16;
      const std::string& digits = *entries_.at(key)->text("data");

      for (size_t i = 0; i < place->second.size(); i++)
      {
         place->second[i] = static_cast<uint8_t>(*whole_number(digits.substr(i * kDigits, kDigits), kBase));
      }
   }

   return &place->second;
}

const PlayedSample* SoundBank::sample(const std::string& key)
{
   auto found = samples_.find(key);

   if (found != samples_.end())
   {
      return &found->second;
   }

   const json::Object& entry = *entries_.at(key);
   int64_t stored = rules::whole(entry.get("length")).value_or(0);

   if (stored > kLevelsMax)
   {
      throw DocumentError(message(key, ": ", stored, " levels are too many to play here"));
   }

   PlayedSample made;
   made.is_compressed = entry.text_or("format", "") == rules::kCompressed;
   made.length = static_cast<int>(stored);
   made.loop_start = std::min(whole(entry, "loop_start"), made.length);
   made.is_looped = is_on(entry, "loop");
   made.pitch = rules::whole(entry.get("pitch")).value_or(0);

   // Playback reads up to one level too many; the build fills those with zeros.
   Bytes data = manifest_.sample_bytes.at(key);
   size_t needed = static_cast<size_t>(made.is_compressed ? dpcm::bytes_read(stored) : stored + 1);
   data.resize(std::max(data.size(), needed));

   if (made.is_compressed)
   {
      std::vector<int> levels = dpcm::decode(data, made.length + 1);
      made.levels.assign(levels.begin(), levels.end());
   }
   else
   {
      made.levels.assign(data.begin(), data.begin() + made.length + 1);
   }

   return &samples_.emplace(key, std::move(made)).first->second;
}

} // namespace jasper::audio
