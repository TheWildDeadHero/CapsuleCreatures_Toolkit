/// @file
/// See map_entry.h.
#include "assets/screens/map_entry.h"

#include <algorithm>
#include <array>
#include <cctype>

#include "compilers/images.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

constexpr std::string_view kDigits = "0123456789";
constexpr std::array<std::string_view, 4> kFlips = {"h", "v", "hv", "vh"};

/// The number of digits; one too large for any entry when there are more than a number holds.
int number_of(const std::string& digits)
{
   constexpr int kDecimal = 10;
   return static_cast<int>(std::min<int64_t>(whole_number(digits, kDecimal).value_or(INT_MAX), INT_MAX));
}

} // namespace

MapEntry MapEntry::of(int number)
{
   return {number & kMaxTile, number >> kEntryBankShift, (number & Tile::kFlipH) != 0, (number & Tile::kFlipV) != 0};
}

int MapEntry::number() const
{
   if (tile < 0 || tile > kMaxTile || bank < 0 || bank > kMaxBank)
   {
      throw DocumentError(message("tile 0-", kMaxTile, ", bank 0-", kMaxBank));
   }

   return tile | (is_flipped_h ? Tile::kFlipH : 0) | (is_flipped_v ? Tile::kFlipV : 0) | bank << kEntryBankShift;
}

std::string MapEntry::text_of(int number, bool is_affine)
{
   if (is_affine)
   {
      return message("t", number);
   }

   MapEntry entry = of(number);
   std::string flips = message(entry.is_flipped_h ? "h" : "", entry.is_flipped_v ? "v" : "");
   return message("t", entry.tile, " p", entry.bank, flips.empty() ? "" : " ", flips);
}

int64_t MapEntry::parse(const std::string& text, bool is_affine)
{
   std::string words = single_spaced(text);
   std::ranges::transform(words, words.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

   if (std::optional<int64_t> number = written_number(words))
   {
      return *number;
   }

   MapEntry entry;

   for (const std::string& word : split(words, ' '))
   {
      bool is_numbered = word.size() > 1 && word.find_first_not_of(kDigits, 1) == std::string::npos;

      if (is_numbered && word.front() == 't')
      {
         entry.tile = number_of(word.substr(1));
      }
      else if (is_numbered && word.front() == 'p')
      {
         entry.bank = number_of(word.substr(1));
      }
      else if (std::ranges::find(kFlips, word) != kFlips.end())
      {
         entry.is_flipped_h = word.find('h') != std::string::npos;
         entry.is_flipped_v = word.find('v') != std::string::npos;
      }
      else if (!word.empty())
      {
         throw DocumentError(
            message(json::repr(text), ": an entry is 't12 p3 h' (tile, bank, h / v / hv) or a number"));
      }
   }

   if (!is_affine)
   {
      return entry.number();
   }

   if (entry.bank != 0 || entry.is_flipped_h || entry.is_flipped_v || entry.tile > kMaxAffineTile)
   {
      throw DocumentError(message("an affine map's entry is a tile 0-", kMaxAffineTile));
   }

   return entry.tile;
}

} // namespace jasper
