/// @file
/// See midi_options.h.
#include "compilers/audio/midi/midi_options.h"

#include <cctype>
#include <limits>
#include <string_view>
#include <vector>

#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_assembler.h"
#include "compilers/manifests.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio::midi
{

namespace
{

constexpr size_t kWordHead = 2;      ///< The dash and the letter of an option.
constexpr size_t kVolumeWidth = 3;
constexpr int kDecimal = 10;
constexpr std::string_view kFlags = "EXN";
constexpr std::string_view kValues = "GLPRV";
constexpr const char* kSetPrefix = "instruments:";

/// The number at the start of an option's value.
int64_t number(const std::string& text, char letter)
{
   size_t start = text.starts_with('-') || text.starts_with('+') ? 1 : 0;
   size_t end = text.find_first_not_of("0123456789", start);
   std::string digits = text.substr(0, end);

   if (digits.size() == start)
   {
      manifests::refuse("-", std::string(1, letter), ": not a number: ", json::repr(text));
   }

   // One too large for 64 bits is refused like any other that is too large.
   constexpr int64_t kFar = std::numeric_limits<int64_t>::max();
   return whole_number(digits, kDecimal).value_or(digits.starts_with('-') ? -kFar : kFar);
}

/// A field's whole number.
int64_t whole(const json::Value& value, const std::string& problem)
{
   if (value.decimal() != nullptr)
   {
      throw ManifestError(problem);
   }

   std::optional<int64_t> number = value.flag() != nullptr ? rules::whole(value) : rules::cut(value);

   if (!number)
   {
      throw ManifestError(problem);
   }

   return *number;
}

void set_flag(MidiOptions& options, char letter)
{
   switch (letter)
   {
   case 'E':
      options.exact_gate = true;
      break;

   case 'X':
      options.factor = kFineFactor;
      break;

   default:
      options.compress = false;
      break;
   }
}

void set_value(MidiOptions& options, char letter, const std::string& value)
{
   switch (letter)
   {
   case 'G':
      options.instruments = kSetPrefix + (value.starts_with('_') ? value.substr(1) : value);
      break;

   case 'L':
      options.name = value;
      break;

   case 'P':
      options.priority = number(value, letter);
      break;

   case 'R':
      options.reverb = number(value, letter);
      break;

   default:
      options.volume = number(value, letter);
      break;
   }
}

} // namespace

MidiOptions MidiOptions::parse(const std::string& text)
{
   std::vector<std::string> words = words_in(text);
   MidiOptions options;

   for (size_t i = 0; i < words.size(); i++)
   {
      const std::string word = words[i];

      if (!word.starts_with('-') || word.size() == 1)
      {
         // A file's name.
         continue;
      }

      char letter = static_cast<char>(std::toupper(static_cast<unsigned char>(word[1])));

      if (kFlags.find(letter) != std::string_view::npos)
      {
         set_flag(options, letter);
         continue;
      }

      if (kValues.find(letter) == std::string_view::npos)
      {
         manifests::refuse("unknown option ", json::repr(word));
      }

      if (word.size() == kWordHead && ++i == words.size())
      {
         manifests::refuse(word, ": missing value");
      }

      set_value(options, letter, word.size() > kWordHead ? word.substr(kWordHead) : words[i]);
   }

   return options;
}

MidiOptions MidiOptions::of(const json::Object& entry)
{
   MidiOptions options = parse(json::words(entry.get("options", "")));

   if (const json::Value* volume = entry.find("volume"))
   {
      options.volume = whole(*volume, "'volume' must be an integer");
   }

   if (const json::Value* priority = entry.find("priority"))
   {
      options.priority = whole(*priority, "'priority' must be an integer");
   }

   if (const json::Value* reverb = entry.find("reverb"))
   {
      options.reverb = reverb->is_null() ? std::nullopt
                                         : std::optional(whole(*reverb, "'reverb' must be an integer or null"));
   }

   if (const json::Value* set = entry.find("instruments"))
   {
      options.instruments = json::words(*set);
   }

   if (const json::Value* clocks = entry.find("clocks_per_beat"))
   {
      constexpr int kFineClocks = kClocksPerBeat * kFineFactor;
      std::optional<int64_t> wanted = clocks->whole();

      if (wanted != kClocksPerBeat && wanted != kFineClocks)
      {
         manifests::refuse("'clocks_per_beat' must be ", kClocksPerBeat, " or ", kFineClocks);
      }

      options.factor = wanted == kFineClocks ? kFineFactor : 1;
   }

   options.exact_gate = entry.get("exact_gate", options.exact_gate).is_truthy();
   options.compress = entry.get("compress", options.compress).is_truthy();
   return options;
}

std::string MidiOptions::text() const
{
   std::string digits = to_text(volume);

   if (digits.size() < kVolumeWidth)
   {
      digits.insert(volume < 0 ? 1 : 0, kVolumeWidth - digits.size(), '0');
   }

   size_t name_start = instruments.find(':') + 1;
   std::string words = message("-V", digits, " -G", instruments.substr(name_start), " -P", priority);
   words += reverb ? message(" -R", *reverb) : "";
   words += factor != 1 ? " -X" : "";
   words += exact_gate ? " -E" : "";
   words += compress ? "" : " -N";
   return words;
}

} // namespace jasper::audio::midi
