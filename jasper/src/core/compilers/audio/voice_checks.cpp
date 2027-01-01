/// @file
/// See voice_checks.h.
#include "compilers/audio/voice_checks.h"

#include <limits>

#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_format.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio
{

namespace
{

constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

} // namespace

bool AudioKeys::has(const std::string& kind, const std::string& key) const
{
   auto names = kinds.find(kind);
   return names != kinds.end() && names->second.contains(key);
}

AudioKeys AudioKeys::of(const json::Object& manifest)
{
   AudioKeys keys;

   for (const rules::Section& section : rules::kSections)
   {
      Names& names = keys.kinds[section.kind];

      for (const json::Object* entry : manifest.objects(section.name))
      {
         if (const std::string* key = entry->text("key"))
         {
            names.insert(*key);
         }
      }
   }

   return keys;
}

VoiceChecks::VoiceChecks(std::string where, const AudioKeys& keys, std::vector<std::string>& problems)
   : where_(std::move(where)), keys_(keys), problems_(problems)
{
}

template <typename... Pieces>
void VoiceChecks::tell(const Pieces&... pieces)
{
   problems_.push_back(message(where_, ": ", pieces...));
}

void VoiceChecks::check(const json::Value& value)
{
   const json::Object* voice = value.object();
   const std::string* given = voice != nullptr ? voice->text("kind") : nullptr;

   if (given == nullptr || !contains(rules::voice_kinds(), *given))
   {
      tell("a voice needs a 'kind' of ", join(rules::voice_kinds(), ", "));
      return;
   }

   const std::string& kind = *given;

   if (kind == "split" || kind == "drums")
   {
      check_reference(*voice, "instruments");

      if (kind == "split")
      {
         check_reference(*voice, "keymap");
      }

      return;
   }

   if (kind == "none")
   {
      return;
   }

   check_number(*voice, "key", 0, song_format::kMaxKey, rules::kDefaultKey);

   if (kind == "sample")
   {
      check_reference(*voice, "sample");
      check_numbers(*voice, {"attack", "decay", "sustain", "release", "pan_sweep"}, kByteMax);
      check_compressed(*voice);
      return;
   }

   check_tone(*voice, kind);
}

int64_t VoiceChecks::check_number(const json::Object& entry, const std::string& name, int64_t lowest, int64_t highest,
                                  std::optional<int64_t> missing)
{
   json::Value value = entry.get(name, missing ? json::Value(*missing) : json::Value());

   if (const int64_t* number = value.integer(); number != nullptr && *number >= lowest && *number <= highest)
   {
      return *number;
   }

   tell("'", name, "' must be an integer ", lowest, "-", highest, ", got ", json::repr(value));
   return lowest;
}

void VoiceChecks::check_tone(const json::Object& voice, const std::string& kind)
{
   check_numbers(voice, {"attack", "decay", "release"}, rules::kToneEnvelopeMax);
   check_number(voice, "sustain", 0, rules::kToneSustainMax);
   check_number(voice, "length", 0, rules::kMaxToneLength);
   check_number(voice, "pan_sweep", 0, kByteMax);

   if (kind == "square_sweep" || kind == "square")
   {
      check_number(voice, "duty", 0, rules::kMaxDuty);
   }

   if (kind == "square_sweep")
   {
      check_number(voice, "sweep", 0, kByteMax);
   }

   if (kind == "wave")
   {
      check_reference(voice, "wave");
   }

   if (kind == "noise")
   {
      check_number(voice, "period", 0, rules::kMaxNoisePeriod);
   }
}

void VoiceChecks::check_numbers(const json::Object& voice, std::initializer_list<const char*> names, int64_t highest)
{
   for (const char* name : names)
   {
      check_number(voice, name, 0, highest);
   }
}

void VoiceChecks::check_reference(const json::Object& voice, const std::string& name)
{
   // A field that names another entry is called as its kind of key.
   const std::string* key = voice.text(name);

   if (key == nullptr || !keys_.has(name, *key))
   {
      tell("'", name, "' must name a ", name, ": key of the manifest, got ", json::repr(voice.get(name)));
   }
}

void VoiceChecks::check_compressed(const json::Object& voice)
{
   const json::Value* value = voice.find("compressed");

   if (value == nullptr)
   {
      return;
   }

   if (value->flag() == nullptr)
   {
      tell("'compressed' must be true or false");
      return;
   }

   if (!keys_.compressed)
   {
      return;
   }

   bool says_so = *value->flag();
   const std::string* sample = voice.text("sample");
   bool is_compressed = sample != nullptr && keys_.compressed->contains(*sample);
   std::string shown = json::repr(voice.get("sample"));

   if (is_compressed && !says_so)
   {
      tell("'compressed' false over the DPCM sample ", shown, ": the reference driver would play its bytes as PCM, ",
           "which the engine does not reproduce");
   }
   else if (says_so && !is_compressed && voice.get("reverse") != json::Value(true))
   {
      tell("'compressed' true over the PCM sample ", shown, ": the reference driver would leave it silent (it mixes ",
           "such a voice only reversed), which the engine does not reproduce");
   }
}

} // namespace jasper::audio
