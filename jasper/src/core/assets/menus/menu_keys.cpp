/// @file
/// See menu_keys.h.
#include "assets/menus/menu_keys.h"

#include <algorithm>
#include <cctype>
#include <climits>
#include <optional>

#include "compilers/assets/text_box_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

PadReader::PadReader(int start, int every) :
   start_(start), every_(every)
{
}

PadFrame PadReader::read(int held)
{
   int pressed = held & ~held_;
   int repeated = pressed;

   if (held != 0 && held == held_ && start_ != 0)
   {
      counter_ = std::max(0, counter_ - 1);

      if (counter_ == 0)
      {
         repeated = held;
         counter_ = every_;
      }
   }
   else
   {
      counter_ = start_;
   }

   held_ = held;
   return {held, pressed, repeated};
}

namespace menu_keys
{

namespace
{

/// The words of the keys, in the order a refusal lists them.
const std::vector<std::string> kWords = {"a", "b", "select", "start", "right", "left", "up", "down", "r", "l", "x",
                                         "y"};

template <typename Change>
std::string changed(std::string text, const Change& change)
{
   std::ranges::transform(text, text.begin(), [&](char c)
   {
      return static_cast<char>(change(static_cast<unsigned char>(c)));
   });
   return text;
}

/// The number of frames a text says, or nothing. One too large to count is the largest there is.
std::optional<int> frames_of(const std::string& text)
{
   constexpr int kDecimal = 10;

   if (text.empty() || text.find_first_not_of("0123456789") != std::string::npos)
   {
      return std::nullopt;
   }

   return static_cast<int>(std::min<int64_t>(whole_number(text, kDecimal).value_or(INT_MAX), INT_MAX));
}

} // namespace

int bits(const std::vector<std::string>& keys)
{
   int all = 0;

   for (const std::string& key : keys)
   {
      int place = index_of(text_boxes::kPadKeys, key);
      all |= place >= 0 ? 1 << place : 0;
   }

   return all;
}

std::vector<int> parse(const std::string& script, int most)
{
   std::vector<int> frames;
   auto add = [&](int held, int count)
   {
      size_t room = static_cast<size_t>(most) - std::min(frames.size(), static_cast<size_t>(most));
      frames.insert(frames.end(), std::min(room, static_cast<size_t>(count)), held);
   };

   std::string spaced = script;
   std::ranges::replace(spaced, ',', ' ');
   spaced = changed(single_spaced(spaced), [](unsigned char c) { return std::tolower(c); });
   std::vector<std::string> words = spaced.empty() ? std::vector<std::string>() : split(spaced, ' ');

   for (size_t i = 0; i < words.size(); i++)
   {
      const std::string& word = words[i];

      if (word == "wait")
      {
         i++;
         std::optional<int> count = i < words.size() ? frames_of(words[i]) : std::nullopt;

         if (!count)
         {
            throw DocumentError("wait takes a number of frames");
         }

         add(0, *count);
         continue;
      }

      auto [names, held] = split_once(word, '*');
      std::optional<int> hold = held.empty() ? std::optional(1) : frames_of(held);

      if (!hold)
      {
         throw DocumentError(message(json::repr(word), ": KEY*n holds a key n frames"));
      }

      std::vector<std::string> keys = split(names, '+');

      for (std::string& key : keys)
      {
         if (!contains(kWords, key))
         {
            throw DocumentError(message(json::repr(word), ": the keys are ", join(kWords, ", "),
                                        " (KEY*n holds, wait n waits)"));
         }

         key = changed(key, [](unsigned char c) { return std::toupper(c); });
      }

      add(bits(keys), *hold);
      add(0, 1);
   }

   return frames;
}

} // namespace menu_keys

} // namespace jasper
