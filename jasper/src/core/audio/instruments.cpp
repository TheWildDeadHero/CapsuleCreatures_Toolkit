/// @file
/// See instruments.h.
#include "audio/instruments.h"

#include <algorithm>
#include <cstdlib>
#include <limits>

#include "audio/audio_entries.h"
#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_format.h"
#include "compilers/audio/voice_checks.h"
#include "errors.h"
#include "text.h"

namespace jasper::audio::instruments
{

namespace
{

constexpr const char* kSet = "instruments";
constexpr const char* kBank = "bank";
constexpr const char* kKeymap = "keymap";
constexpr int kSetVoices = rules::kSetVoices;
constexpr int kByteMax = std::numeric_limits<uint8_t>::max();

/// Where a set's voices are.
struct Place
{
   std::string container;
   const json::Array* voices;
   int offset;
};

Place place_of(const Document& document, const std::string& set)
{
   static const json::Array kNone;
   const json::Object& entry = audio_entries::entry(document, set);

   if (const json::Array* own = entry.array("voices"))
   {
      return {set, own, 0};
   }

   const json::Object& bank = audio_entries::entry(document, entry.text_or(kBank, ""));
   const json::Array* voices = bank.array("voices");
   return {bank.text_or("key", ""), voices != nullptr ? voices : &kNone, static_cast<int>(entry.integer("offset", 0))};
}

void put(Document& document, const std::string& container, int at, const json::Object& voice)
{
   json::Array& voices = audio_entries::live_entry(document, container).array_or_new("voices");

   if (at == count_of(voices))
   {
      voices.add(voice);
   }
   else
   {
      voices.edit(static_cast<size_t>(at)) = voice;
   }
}

void refuse_problems(const Document& document, const json::Object& voice, const std::string& where)
{
   std::vector<std::string> found = problems(document, voice, where);

   if (!found.empty())
   {
      throw DocumentError(join(found, "; "));
   }
}

} // namespace

std::vector<WindowVoice> window(const Document& document, const std::string& set, int count)
{
   Place place = place_of(document, set);
   std::vector<WindowVoice> found;

   for (int i = 0; i < count; i++)
   {
      int at = place.offset + i;
      bool is_there = at >= 0 && at < count_of(*place.voices);
      found.push_back({i, place.container, is_there ? at : -1,
                       is_there ? (*place.voices)[static_cast<size_t>(at)].object() : nullptr});
   }

   return found;
}

std::vector<WindowVoice> window(const Document& document, const std::string& set)
{
   return window(document, set, kSetVoices);
}

const json::Object* voice(const Document& document, const std::string& set, int index)
{
   return window(document, set, index + 1).back().voice;
}

std::vector<std::string> sets_reading(const Document& document, const std::string& container, int position)
{
   std::vector<std::string> readers;

   for (const json::Object* set : document.data().objects("instrument_sets"))
   {
      int64_t offset = set->integer("offset", 0);
      bool is_own = set->get("key").is(container) && set->contains("voices");
      bool is_window = set->get(kBank).is(container) && offset <= position && position < offset + kSetVoices;

      if (is_own || is_window)
      {
         readers.push_back(set->text_or("key", ""));
      }
   }

   return readers;
}

std::vector<std::string> problems(const Document& document, const json::Value& voice, const std::string& where)
{
   std::vector<std::string> found;
   AudioKeys keys = AudioKeys::of(document.data());
   VoiceChecks(where, keys, found).check(voice);
   return found;
}

void set_voice(Document& document, const std::string& set, int index, const json::Object& voice)
{
   if (index < 0 || index >= kSetVoices)
   {
      throw DocumentError(message("voice ", index, ": a set's window has ", kSetVoices, " entries"));
   }

   refuse_problems(document, voice, message(set, " voice ", index));
   Place place = place_of(document, set);
   int at = place.offset + index;

   if (at > count_of(*place.voices))
   {
      throw DocumentError(message(set, " voice ", index, ": past the end of ", place.container, " (",
                                  place.voices->size(), " voices); add voices first"));
   }

   document.edit(message("Voice ", index, " of ", set), [&] { put(document, place.container, at, voice); });
}

void set_voice_field(Document& document, const std::string& set, int index, const std::string& name,
                     const json::Value& value)
{
   const json::Object* old = voice(document, set, index);

   if (old == nullptr)
   {
      throw DocumentError(message(set, " voice ", index, ": no voice there"));
   }

   json::Object changed = *old;

   if (value.is_null())
   {
      changed.remove(name);
   }
   else
   {
      changed.set(name, value);
   }

   set_voice(document, set, index, changed);
}

std::string add_set(Document& document, const std::string& name, const std::optional<std::string>& bank, int offset)
{
   std::string key = audio_entries::new_key(document, name, kSet);
   json::Object set = {{"key", key}};

   if (bank)
   {
      set.set(kBank, *bank);
      set.set("offset", offset);
   }
   else
   {
      set.set("voices", json::Array());
   }

   audio_entries::edit(document, "Add " + key, [&](json::Object& data)
   {
      data.array_or_new("instrument_sets").add(set);
   });
   return key;
}

std::string add_bank(Document& document, const std::string& name)
{
   std::string key = audio_entries::new_key(document, name, kBank);
   audio_entries::edit(document, "Add " + key, [&](json::Object& data)
   {
      data.array_or_new("voice_banks").add(json::Object{{"key", key}, {"voices", json::Array()}});
   });
   return key;
}

int append_voice(Document& document, const std::string& container, const json::Object& voice)
{
   const json::Object& entry = audio_entries::entry(document, container);
   bool is_set = container.starts_with(message(kSet, ":"));

   if (is_set && !entry.contains("voices"))
   {
      throw DocumentError(message(container, " is a window of ", entry.text_or(kBank, ""), ": append to the bank"));
   }

   const json::Array* voices = entry.array("voices");
   int index = voices != nullptr ? count_of(*voices) : 0;

   if (is_set && index >= kSetVoices)
   {
      throw DocumentError(message(container, " has ", kSetVoices, " voices already"));
   }

   refuse_problems(document, voice, message(container, " voice ", index));
   document.edit("Add voice to " + container, [&] { put(document, container, index, voice); });
   return index;
}

void set_window_offset(Document& document, const std::string& set, int offset)
{
   if (!audio_entries::entry(document, set).contains(kBank))
   {
      throw DocumentError(set + " has its own voices, not a window");
   }

   audio_entries::edit(document, "Window of " + set, [&](json::Object&)
   {
      audio_entries::live_entry(document, set).set("offset", offset);
   });
}

std::vector<BankWindows> bank_windows(const Document& document)
{
   std::vector<BankWindows> banks;

   for (const json::Object* bank : document.data().objects("voice_banks"))
   {
      const json::Array* voices = bank->array("voices");
      BankWindows made = {bank->text_or("key", "?"), voices != nullptr ? count_of(*voices) : 0, {}};

      for (const json::Object* set : document.data().objects("instrument_sets"))
      {
         if (set->get(kBank).is(made.key))
         {
            made.windows.push_back({set->text_or("key", ""), static_cast<int>(set->integer("offset", 0))});
         }
      }

      std::ranges::sort(made.windows, {},
                        [](const BankWindows::Window& one) { return std::pair(one.offset, one.set); });
      banks.push_back(std::move(made));
   }

   return banks;
}

std::vector<Overlap> overlaps(const BankWindows& bank)
{
   std::vector<Overlap> found;

   for (size_t i = 0; i < bank.windows.size(); i++)
   {
      for (size_t j = i + 1; j < bank.windows.size(); j++)
      {
         const BankWindows::Window& first = bank.windows[i];
         const BankWindows::Window& second = bank.windows[j];
         int shared = kSetVoices - std::abs(first.offset - second.offset);

         if (shared > 0)
         {
            found.push_back({first.set, second.set, shared});
         }
      }
   }

   return found;
}

std::vector<KeyRange> keymap_ranges(const json::Array& entries)
{
   std::vector<KeyRange> ranges;

   for (int key = 0; key < count_of(entries); key++)
   {
      const int64_t* number = entries[static_cast<size_t>(key)].integer();
      int64_t value = number != nullptr ? *number : 0;

      if (!ranges.empty() && ranges.back().value == value)
      {
         ranges.back().last = key;
      }
      else
      {
         ranges.push_back({key, key, value});
      }
   }

   return ranges;
}

std::string add_keymap(Document& document, const std::string& name, int value)
{
   std::string key = audio_entries::new_key(document, name, kKeymap);
   audio_entries::edit(document, "Add " + key, [&](json::Object& data)
   {
      data.array_or_new("keymaps").add(
         json::Object{{"key", key}, {"entries", json::Array::repeat(value, rules::kKeys)}});
   });
   return key;
}

void set_keymap_range(Document& document, const std::string& key, int first, int last, int value)
{
   if (first < 0 || first > last || last > song_format::kMaxKey)
   {
      throw DocumentError(message("keys ", first, "-", last, ": keys are 0-", song_format::kMaxKey, ", first <= last"));
   }

   if (value < 0 || value > kByteMax)
   {
      throw DocumentError(message("entry ", value, ": 0-", kByteMax));
   }

   audio_entries::entry(document, key);
   std::string label = message("Keys ", song_format::key_name(first), "-", song_format::key_name(last), " of ", key);
   audio_entries::edit(document, label, [&](json::Object&)
   {
      json::Array& entries = audio_entries::live_entry(document, key).array_or_new("entries");

      for (int i = first; i <= last && i < count_of(entries); i++)
      {
         entries.edit(static_cast<size_t>(i)) = value;
      }
   });
}

std::vector<SplitTarget> split_targets(const Document& document, const json::Object& split)
{
   const json::Array* entries = audio_entries::entry(document, split.text_or(kKeymap, "")).array("entries");
   std::vector<WindowVoice> voices = window(document, split.text_or(kSet, ""), kWindowRead);
   std::vector<SplitTarget> targets;

   for (const KeyRange& keys : entries != nullptr ? keymap_ranges(*entries) : std::vector<KeyRange>())
   {
      targets.push_back({keys, voices[static_cast<size_t>(keys.value & kByteMax)].voice});
   }

   return targets;
}

} // namespace jasper::audio::instruments
