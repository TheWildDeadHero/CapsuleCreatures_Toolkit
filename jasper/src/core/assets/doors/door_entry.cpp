/// @file
/// See door_entry.h.
#include "assets/doors/door_entry.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cstdio>
#include <optional>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::door_entry
{

namespace
{

/// Letters of the longest number written, with room to spare.
constexpr size_t kNumberRoom = 24;

/// @name Keys of an entry
///@{
constexpr const char* kTile = "tile";
constexpr const char* kPalette = "palette";
constexpr const char* kFlip = "flip";
///@}

constexpr std::array<std::string_view, 3> kFlips = {"h", "v", "hv"};

/// The number behind a letter, or nothing when the word is another one.
std::optional<int64_t> number_after(char letter, const std::string& word)
{
   constexpr int kDecimal = 10;
   bool is_number = word.size() > 1 && word.front() == letter &&
                    word.find_first_not_of("0123456789", 1) == std::string::npos;
   return is_number ? whole_number(word.substr(1), kDecimal) : std::nullopt;
}

} // namespace

std::string text_of(const json::Value& value)
{
   const json::Object* entry = value.object();

   if (entry == nullptr)
   {
      if (value.integer() == nullptr)
      {
         return "?";
      }

      std::array<char, kNumberRoom> text{};
      std::snprintf(text.data(), text.size(), "0x%04llx", static_cast<unsigned long long>(*value.integer()));
      return text.data();
   }

   std::string text = "t" + json::words(entry->get(kTile, 0));

   if (entry->get(kPalette).is_truthy())
   {
      text += " p" + json::words(entry->get(kPalette));
   }

   return entry->get(kFlip).is_truthy() ? text + " " + json::words(entry->get(kFlip)) : text;
}

json::Value parse(const std::string& text)
{
   std::string lower = single_spaced(text);
   std::ranges::transform(lower, lower.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

   if (lower.empty())
   {
      throw DocumentError("an entry is tK [pB] [h|v|hv], or a map entry");
   }

   std::vector<std::string> words = split(lower, ' ');
   std::optional<int64_t> tile = number_after('t', words.front());

   if (!tile)
   {
      if (std::optional<int64_t> plain = written_number(words.front()))
      {
         return *plain;
      }

      throw DocumentError(message(json::repr(text), " is not an entry (tK [pB] [h|v|hv], or a map entry)"));
   }

   json::Object entry = {{kTile, *tile}};
   words.erase(words.begin());

   for (const std::string& word : words)
   {
      if (std::optional<int64_t> bank = number_after('p', word))
      {
         entry.set(kPalette, *bank);
      }
      else if (std::ranges::find(kFlips, word) != kFlips.end())
      {
         entry.set(kFlip, word);
      }
      else
      {
         throw DocumentError(message(json::repr(word), ": an entry's words are tK, pB and h, v or hv"));
      }
   }

   return entry;
}

json::Value tidied(const json::Value& value)
{
   if (value.object() == nullptr)
   {
      return value;
   }

   json::Object kept = *value.object();

   if (const int64_t* bank = kept.get(kPalette).integer(); bank != nullptr && *bank == 0)
   {
      kept.remove(kPalette);
   }

   if (!kept.get(kFlip).is_truthy())
   {
      kept.remove(kFlip);
   }

   return kept;
}

} // namespace jasper::door_entry
