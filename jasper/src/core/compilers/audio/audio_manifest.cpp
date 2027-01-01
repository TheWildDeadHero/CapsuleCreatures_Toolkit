/// @file
/// See audio_manifest.h.
#include "compilers/audio/audio_manifest.h"

#include <algorithm>
#include <limits>
#include <optional>
#include <set>

#include "compilers/assets/asset_input.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/dpcm.h"
#include "compilers/audio/midi/midi_song.h"
#include "compilers/audio/song_decoder.h"
#include "compilers/audio/voice_checks.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "ordered_map.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr int kByteMax = std::numeric_limits<uint8_t>::max();
constexpr int kShortMax = std::numeric_limits<uint16_t>::max();
constexpr int64_t kWordMax = std::numeric_limits<uint32_t>::max();

/// Bytes of the largest cartridge.
constexpr int64_t kLargestSample = 32 * 1024 * 1024;

using Entries = OrderedMap<json::Object>;

bool is_byte(const json::Value& value)
{
   std::optional<int64_t> number = rules::whole(value);
   return number && *number >= 0 && *number <= kByteMax;
}

bool is_hex(const std::string& text)
{
   return text.find_first_not_of("0123456789abcdefABCDEF") == std::string::npos;
}

class Checker
{
public:
   Checker(const json::Value& value, const std::filesystem::path& folder, const UnsavedSounds& unsaved)
      : folder_(folder), unsaved_(unsaved)
   {
      made_.data = value.object() != nullptr ? *value.object() : json::Object();
      keys_.compressed.emplace();
   }

   AudioManifest check()
   {
      if (made_.data.text_or("schema", "") != rules::kSchema)
      {
         tell("schema must be '", rules::kSchema, "'");
         return std::move(made_);
      }

      check_mixer();
      check_players();
      index();
      check_sounds();
      check_all_voices();
      check_songs();
      check_clips();
      check_table();
      return std::move(made_);
   }

private:
   void check_mixer()
   {
      json::Value given = made_.data.get("mixer", json::Object());
      const json::Object* mixer = given.object();

      if (mixer == nullptr)
      {
         tell("mixer: an object is expected");
         return;
      }

      if (rules::rate_index(mixer->get("rate", rules::kDefaultRate)) < 0)
      {
         std::vector<std::string> rates;
         std::ranges::transform(rules::kRates, std::back_inserter(rates), [](int rate) { return to_text(rate); });
         tell("mixer: 'rate' must be one of (", join(rates, ", "), ")");
      }

      VoiceChecks checks = checks_of("mixer");
      checks.check_number(*mixer, "channels", 1, rules::kMaxChannels, rules::kDefaultChannels);
      checks.check_number(*mixer, "master_volume", 0, rules::kMaxMasterVolume, rules::kDefaultMasterVolume);
      checks.check_number(*mixer, "dac_bits", rules::kMinDacBits, rules::kMaxDacBits, rules::kDefaultDacBits);
      json::Value output = mixer->get("output", "stereo");

      if (!output.is("stereo") && !output.is("mono"))
      {
         tell("mixer: 'output' must be stereo or mono");
      }
   }

   void check_players()
   {
      json::Value given = made_.data.get("players", json::Array());
      const json::Array* players = given.array();
      int64_t total = rules::kClipTracks;

      if (players == nullptr || players->size() > rules::kMaxPlayers)
      {
         tell("players: at most ", rules::kMaxPlayers);
         return;
      }

      for (size_t i = 0; i < players->size(); i++)
      {
         std::string where = message("players[", i, "]");
         const json::Object* player = (*players)[i].object();
         const std::string* name = player != nullptr ? player->text("name") : nullptr;

         if (name == nullptr)
         {
            tell(where, ": needs a 'name'");
            continue;
         }

         players_.insert(*name);
         total += checks_of(where).check_number(*player, "tracks", 1, kMaxTracks, std::nullopt);

         if (player->get("start_check", false).flag() == nullptr)
         {
            tell(where, ": 'start_check' must be true or false");
         }
      }

      if (total > rules::kMaxAllTracks)
      {
         tell("players: ", total, " tracks with the clip players' ", rules::kClipTracks, " (at most ",
              rules::kMaxAllTracks, ")");
      }
   }

   void index()
   {
      for (const rules::Section& section : rules::kSections)
      {
         Entries& keyed = entries_[section.kind];
         std::string start = message(section.kind, ":");
         json::Array list = listed(section.name);

         for (size_t i = 0; i < list.size(); i++)
         {
            std::string where = message(section.name, "[", i, "]");
            const json::Object* entry = list[i].object();
            const std::string* key = entry != nullptr ? entry->text("key") : nullptr;

            if (key == nullptr)
            {
               tell(where, ": an object with a 'key' is expected");
               continue;
            }

            if (!key->starts_with(start))
            {
               tell(where, ": key ", json::repr(*key), " must start with '", start, "'");
            }

            if (keyed.contains(*key))
            {
               tell(where, ": key ", json::repr(*key), " given twice");
            }

            keyed.set(*key, *entry);
         }

         std::vector<std::string> names = keyed.names();
         keys_.kinds[section.kind].insert(names.begin(), names.end());
      }

      for (const auto& [key, sample] : entries_["sample"])
      {
         if (sample.text_or("format", "") == rules::kCompressed)
         {
            keys_.compressed->insert(key);
         }
      }
   }

   /// The entries of a section. A text or an object is no list, yet it has parts: each is wrong.
   json::Array listed(const std::string& section)
   {
      json::Value value = made_.data.get(section, json::Array());

      if (value.array() != nullptr)
      {
         return *value.array();
      }

      if (value.text() != nullptr)
      {
         return json::Array::repeat(nullptr, character_count(*value.text()));
      }

      if (value.object() != nullptr)
      {
         return json::Array::repeat(nullptr, value.object()->size());
      }

      tell(section, ": a list is expected");
      return {};
   }

   void check_sounds()
   {
      for (const auto& [key, sample] : entries_["sample"])
      {
         made_.sample_bytes[key] = load_sample(sample, "samples " + key);
      }

      for (const auto& [key, wave] : entries_["wave"])
      {
         const std::string* digits = wave.text("data");

         if (digits == nullptr || digits->size() != rules::kWaveDigits || !is_hex(*digits))
         {
            tell("waves ", key, ": 'data' must be ", rules::kWaveDigits, " hex nibbles");
         }
      }

      for (const auto& [key, map] : entries_["keymap"])
      {
         const json::Array* values = map.array("entries");

         if (values == nullptr || values->size() != rules::kKeys || !std::ranges::all_of(*values, is_byte))
         {
            tell("keymaps ", key, ": 'entries' must be ", rules::kKeys, " integers 0-", kByteMax);
         }
      }
   }

   void check_all_voices()
   {
      for (const auto& [key, bank] : entries_["bank"])
      {
         std::string where = "voice_banks " + key;

         if (const json::Array* voices = bank.array("voices"))
         {
            check_voices(*voices, where);
         }
         else
         {
            tell(where, ": 'voices' must be a list");
         }
      }

      for (const auto& [key, set] : entries_["instruments"])
      {
         check_set(set, "instrument_sets " + key);
      }
   }

   void check_set(const json::Object& set, const std::string& where)
   {
      const std::string* bank = set.text("bank");

      if (set.contains("voices"))
      {
         const json::Array* voices = set.array("voices");

         if (voices != nullptr && voices->size() <= rules::kSetVoices)
         {
            check_voices(*voices, where);
         }
         else
         {
            tell(where, ": 'voices' must be a list of at most ", rules::kSetVoices);
         }
      }
      else if (bank != nullptr && keys_.has("bank", *bank))
      {
         checks_of(where).check_number(set, "offset", 0, kShortMax);
      }
      else
      {
         tell(where, ": needs 'voices', or a 'bank' and an 'offset'");
      }
   }

   void check_voices(const json::Array& voices, const std::string& where)
   {
      for (size_t i = 0; i < voices.size(); i++)
      {
         checks_of(message(where, " voices[", i, "]")).check(voices[i]);
      }
   }

   void check_songs()
   {
      for (const auto& [key, entry] : entries_["song"])
      {
         std::string where = "songs " + key;
         VoiceChecks checks = checks_of(where);
         const std::string* set = entry.text("instruments");

         if (set == nullptr || !keys_.has("instruments", *set))
         {
            tell(where, ": 'instruments' must name an instruments: key");
         }

         checks.check_number(entry, "priority", 0, rules::kMaxPriority);

         if (!entry.get("reverb").is_null())
         {
            checks.check_number(entry, "reverb", 0, rules::kMaxReverb, std::nullopt);
         }

         if (std::optional<AssembledSong> song = load_song(entry, where))
         {
            for (std::string& problem : check_song(*song, where))
            {
               made_.problems.push_back(std::move(problem));
            }

            made_.songs[key] = std::move(*song);
         }
      }
   }

   void check_clips()
   {
      const Entries& clips = entries_["clip"];

      for (const auto& [key, clip] : clips)
      {
         if (clip.contains("reverse_of"))
         {
            const std::string* name = clip.text("reverse_of");
            const json::Object* target = name != nullptr ? clips.find(*name) : nullptr;

            if (target == nullptr || !target->contains("voice"))
            {
               tell("clips ", key, ": 'reverse_of' must name a clip with a 'voice'");
            }

            continue;
         }

         const json::Value& voice = clip.get("voice");
         checks_of(message("clips ", key, " voice")).check(voice);

         if (voice.object() != nullptr && !voice.object()->get("kind").is("sample"))
         {
            tell("clips ", key, ": a clip's voice is a sample voice");
         }
      }
   }

   void check_table()
   {
      json::Value given = made_.data.get("song_table", json::Array());
      const json::Array* table = given.array();

      if (table == nullptr || table->size() > kShortMax)
      {
         tell("song_table: a list of at most ", kShortMax, " entries");
         return;
      }

      for (size_t i = 0; i < table->size(); i++)
      {
         std::string where = message("song_table[", i, "]");

         if (const json::Object* entry = (*table)[i].object())
         {
            check_table_entry(*entry, where);
         }
         else
         {
            tell(where, ": an object is expected");
         }
      }
   }

   void check_table_entry(const json::Object& entry, const std::string& where)
   {
      const std::string* song = entry.text("song");
      const std::string* player = entry.text("player");
      const std::string* name = entry.text("name");

      if (!entry.get("song").is_null() && (song == nullptr || !keys_.has("song", *song)))
      {
         tell(where, ": 'song' must name a song: key or be null");
      }

      if (player == nullptr || !players_.contains(*player))
      {
         tell(where, ": 'player' must name a player");
      }

      if (entry.contains("name") && (name == nullptr || name->find(':') == std::string::npos))
      {
         tell(where, ": 'name' is an Asset Key 'kind:NAME'");
      }
   }

   std::optional<AssembledSong> load_song(const json::Object& entry, const std::string& where)
   {
      try
      {
         if (entry.contains("asm"))
         {
            Bytes listing = read(entry, "asm");
            return assemble(std::string(listing.begin(), listing.end()),
                            message(where, " ", entry.text_or("asm", "")));
         }

         if (entry.contains("data"))
         {
            return stored_song(entry, where);
         }
      }
      catch (const FileError& e)
      {
         tell(where, ": ", asset_input::reason_of(last_path_, e));
         return std::nullopt;
      }
      catch (const ManifestError& e)
      {
         tell(e.what());
         return std::nullopt;
      }

      if (entry.contains("midi"))
      {
         return load_midi(entry, where);
      }

      tell(where, ": a song needs 'data' + 'tracks', 'asm' or 'midi'");
      return std::nullopt;
   }

   std::optional<AssembledSong> stored_song(const json::Object& entry, const std::string& where)
   {
      AssembledSong song = {read(entry, "data"), {}};
      const json::Array* tracks = entry.array("tracks");

      if (tracks == nullptr ||
          !std::ranges::all_of(*tracks, [](const json::Value& v) { return rules::whole(v).has_value(); }))
      {
         tell(where, ": 'tracks' must list each track's start offset");
         return std::nullopt;
      }

      for (const json::Value& track : *tracks)
      {
         song.tracks.push_back(static_cast<int>(*rules::whole(track)));
      }

      return song;
   }

   std::optional<AssembledSong> load_midi(const json::Object& entry, const std::string& where)
   {
      try
      {
         return midi::convert(read(entry, "midi"), midi::MidiOptions::of(entry)).song;
      }
      catch (const FileError& e)
      {
         tell(where, ": ", asset_input::reason_of(last_path_, e));
      }
      catch (const ManifestError& e)
      {
         tell(where, " ", entry.text_or("midi", ""), ": ", e.what());
      }

      return std::nullopt;
   }

   Bytes load_sample(const json::Object& entry, const std::string& where)
   {
      json::Value format = entry.get("format", rules::kPlain);

      if (!format.is(rules::kPlain) && !format.is(rules::kCompressed))
      {
         tell(where, ": 'format' must be one of (", json::repr(rules::kPlain), ", ", json::repr(rules::kCompressed),
              ")");
      }

      VoiceChecks checks = checks_of(where);
      checks.check_number(entry, "pitch", 0, kWordMax, std::nullopt);
      int64_t length = checks.check_number(entry, "length", 1, kWordMax, std::nullopt);
      json::Value loop = entry.get("loop", false);

      if (loop.flag() == nullptr)
      {
         tell(where, ": 'loop' must be true or false");
      }

      int64_t start = checks.check_number(entry, "loop_start", 0, kWordMax);

      if (loop.is_truthy() && start >= length)
      {
         tell(where, ": loop_start ", start, " must be below length ", length);
      }

      if (!entry.contains("data"))
      {
         tell(where, ": 'data' names the sample's bytes ('wav' sources go through tools/audio/wav_sample.py)");
         return {};
      }

      return sample_data(entry, where, format.is(rules::kCompressed) ? dpcm::bytes_read(length) : length + 1);
   }

   /// The bytes of a sample, with zeros up to what playing it reads.
   Bytes sample_data(const json::Object& entry, const std::string& where, int64_t needed)
   {
      Bytes data;

      try
      {
         data = read(entry, "data");
      }
      catch (const FileError& e)
      {
         tell(where, ": ", asset_input::reason_of(last_path_, e));
         return {};
      }

      auto size = static_cast<size_t>(needed);

      if (data.size() >= size)
      {
         return data;
      }

      if (needed > kLargestSample)
      {
         // The length is a mistake, and the zeros would fill the memory.
         tell(where, ": 'length' ", entry.integer("length", 0), " is more than a cartridge holds");
         return data;
      }

      made_.notes.push_back(message(where, ": ", data.size(), " bytes, padded with zeros to ", needed,
                                    " (playback reads them)"));
      data.resize(size);
      return data;
   }

   Bytes read(const json::Object& entry, const std::string& field)
   {
      std::string relative = json::words(entry.get(field));
      last_path_ = relative.empty() ? folder_ : folder_ / relative;
      auto unsaved = unsaved_.find(relative);
      return unsaved != unsaved_.end() ? unsaved->second : read_file(last_path_);
   }

   VoiceChecks checks_of(const std::string& where)
   {
      return {where, keys_, made_.problems};
   }

   template <typename... Pieces>
   void tell(const Pieces&... pieces)
   {
      made_.problems.push_back(message(pieces...));
   }

   const std::filesystem::path& folder_;
   const UnsavedSounds& unsaved_;
   AudioManifest made_;
   AudioKeys keys_;
   std::map<std::string, Entries> entries_;   ///< By kind of key.
   std::set<std::string> players_;
   std::filesystem::path last_path_;
};

} // namespace

AudioManifest AudioManifest::check(const json::Value& value, const std::filesystem::path& folder,
                                   const UnsavedSounds& unsaved)
{
   return Checker(value, folder, unsaved).check();
}

AudioManifest AudioManifest::load(const std::filesystem::path& path)
{
   AudioManifest manifest = check(json::parse(read_text_file(path)), full_path(path).parent_path());

   if (!manifest.problems.empty())
   {
      throw ManifestError(message(path.string(), ":\n  ", join(manifest.problems, "\n  ")));
   }

   return manifest;
}

} // namespace jasper::audio
