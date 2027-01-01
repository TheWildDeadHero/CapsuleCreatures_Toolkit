/// @file
/// See voice_fields.h.
#include "audio/voice_fields.h"

#include <algorithm>
#include <limits>
#include <map>

#include "audio/audio_entries.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_format.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio::voice_fields
{

namespace
{

constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

using Fields = std::vector<VoiceField>;
using NewVoices = std::map<std::string, const char*>;

Fields with_envelope(Fields fields, int highest, int highest_sustain, bool has_sweep)
{
   append(fields, Fields{{"attack", highest}, {"decay", highest}, {"sustain", highest_sustain}, {"release", highest}});

   if (has_sweep)
   {
      fields.push_back({"pan_sweep", kByteMax});
   }

   return fields;
}

/// The fields of a tone: its own, those of every tone, then the envelope.
Fields tone(Fields own, bool has_sweep = true)
{
   append(own, Fields{{"length", rules::kMaxToneLength}, {"key", song_format::kMaxKey}, {"even_pitch"}});
   return with_envelope(std::move(own), rules::kToneEnvelopeMax, rules::kToneSustainMax, has_sweep);
}

const std::map<std::string, Fields>& all_fields()
{
   static const std::map<std::string, Fields> all = {
      {"none", {}},
      {"sample", with_envelope({{"sample", 0, "sample"}, {"key", song_format::kMaxKey}, {"fixed_rate"}, {"reverse"}},
                               kByteMax, kByteMax, true)},
      {"square_sweep", tone({{"duty", rules::kMaxDuty}, {"sweep", kByteMax}}, false)},
      {"square", tone({{"duty", rules::kMaxDuty}})},
      {"wave", tone({{"wave", 0, "wave"}})},
      {"noise", tone({{"period", rules::kMaxNoisePeriod}})},
      {"split", {{"instruments", 0, "instruments"}, {"keymap", 0, "keymap"}}},
      {"drums", {{"instruments", 0, "instruments"}}},
   };
   return all;
}

/// How a new voice of each kind starts.
const NewVoices& new_voices()
{
   static const NewVoices kVoices = {
      {"none", R"({"kind": "none"})"},
      {"sample", R"({"kind": "sample", "sample": null, "key": 60, "attack": 255, "decay": 0, "sustain": 255,
                     "release": 0})"},
      {"square_sweep", R"({"kind": "square_sweep", "duty": 2, "sweep": 0, "length": 0, "key": 60, "attack": 0,
                           "decay": 0, "sustain": 15, "release": 0})"},
      {"square", R"({"kind": "square", "duty": 2, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15,
                     "release": 0})"},
      {"wave", R"({"kind": "wave", "wave": null, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15,
                   "release": 0})"},
      {"noise", R"({"kind": "noise", "period": 0, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15,
                    "release": 0})"},
      {"split", R"({"kind": "split", "instruments": null, "keymap": null})"},
      {"drums", R"({"kind": "drums", "instruments": null})"},
   };
   return kVoices;
}

std::string shown(const json::Object& voice, const char* name, const char* missing = "None")
{
   const json::Value* value = voice.find(name);
   return value != nullptr ? json::words(*value) : missing;
}

} // namespace

const std::vector<VoiceField>& of(const std::string& kind)
{
   static const Fields kNone;
   auto found = all_fields().find(kind);
   return found != all_fields().end() ? found->second : kNone;
}

json::Object create(const Document& document, const std::string& kind, const json::Object* like)
{
   auto start = new_voices().find(kind);

   if (start == new_voices().end())
   {
      throw DocumentError(message("voice kind must be one of ", join(rules::voice_kinds(), ", ")));
   }

   json::Value made = json::parse(start->second);
   json::Object voice = *made.object();

   for (const VoiceField& field : of(kind))
   {
      const json::Value* old = like != nullptr ? like->find(field.name) : nullptr;

      if (!field.names.empty())
      {
         std::vector<std::string> known = audio_entries::keys(document, field.names);
         bool keeps = old != nullptr && old->text() != nullptr && contains(known, *old->text());
         json::Value first = known.empty() ? json::Value() : json::Value(std::ranges::min(known));
         voice.set(field.name, keeps ? *old : first);
      }
      else if (const int64_t* number = old != nullptr ? old->integer() : nullptr;
               number != nullptr && *number >= 0 && *number <= field.highest && field.highest > 0)
      {
         voice.set(field.name, *number);
      }
   }

   return voice;
}

std::string summary(const json::Object* voice)
{
   if (voice == nullptr)
   {
      return "(past the bank: none)";
   }

   std::string kind = shown(*voice, "kind", "?");
   std::string base = message("key ", shown(*voice, "key", "60"), " ADSR ", shown(*voice, "attack", "0"), "/",
                              shown(*voice, "decay", "0"), "/", shown(*voice, "sustain", "0"), "/",
                              shown(*voice, "release", "0"));

   if (kind == "sample")
   {
      return message("sample ", shown(*voice, "sample"), " ", base,
                     voice->get("fixed_rate").is_truthy() ? " fixed_rate" : "",
                     voice->get("reverse").is_truthy() ? " reverse" : "");
   }

   if (kind == "square_sweep")
   {
      return message(kind, " duty ", shown(*voice, "duty", "0"), " sweep ", shown(*voice, "sweep", "0"), " ", base);
   }

   if (kind == "square")
   {
      return message(kind, " duty ", shown(*voice, "duty", "0"), " ", base);
   }

   if (kind == "wave")
   {
      return message("wave ", shown(*voice, "wave"), " ", base);
   }

   if (kind == "noise")
   {
      return message("noise period ", shown(*voice, "period", "0"), " ", base);
   }

   if (kind == "split")
   {
      return message("split ", shown(*voice, "instruments"), " by ", shown(*voice, "keymap"));
   }

   return kind == "drums" ? message("drums ", shown(*voice, "instruments")) : kind;
}

} // namespace jasper::audio::voice_fields
