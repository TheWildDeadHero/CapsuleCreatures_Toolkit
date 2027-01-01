/// @file
/// See text.h.
#include "text.h"

#include <algorithm>
#include <charconv>
#include <cmath>
#include <iomanip>
#include <sstream>
#include <unordered_set>
#include <utility>

namespace jasper
{

namespace
{

/// A byte's top bits say whether it starts a character: 10xxxxxx continues one.
constexpr uint8_t kContinuationMask = 0xC0;
constexpr uint8_t kContinuation = 0x80;

/// Payload bits of a continuation byte.
constexpr int kContinuationBits = 6;
constexpr uint32_t kPayloadMask = (1U << kContinuationBits) - 1;

constexpr uint32_t kLastCodePoint = 0x10FFFF;
constexpr uint32_t kFirstSurrogate = 0xD800;
constexpr uint32_t kLastSurrogate = 0xDFFF;

constexpr std::string_view kBlanks = " \t\r\n\f\v";

constexpr int kDecimal = 10;

/// The letters that choose a number's base after its first 0.
constexpr std::pair<char, int> kNumberBases[] = {{'x', 16}, {'o', 8}, {'b', 2}};
constexpr size_t kPrefixLength = 2;

/// The bit that tells a small ASCII letter from its capital.
constexpr char kLowerCase = 0x20;

/// How characters of one length in bytes are written.
struct Utf8Form
{
   uint32_t highest;       ///< Highest code point of this length.
   uint8_t lead;           ///< Fixed bits of the first byte.
   uint8_t lead_mask;      ///< Which bits of the first byte are fixed.
   int continuations;      ///< Bytes after the first.
};

constexpr Utf8Form kForms[] = {
   {0x7F, 0x00, 0x80, 0},
   {0x7FF, 0xC0, 0xE0, 1},
   {0xFFFF, 0xE0, 0xF0, 2},
   {kLastCodePoint, 0xF0, 0xF8, 3},
};

bool is_continuation(char c)
{
   return (static_cast<uint8_t>(c) & kContinuationMask) == kContinuation;
}

} // namespace

std::string join(const std::vector<std::string>& texts, std::string_view separator)
{
   std::string joined;

   for (const std::string& text : texts)
   {
      if (&text != &texts.front())
      {
         joined.append(separator);
      }

      joined.append(text);
   }

   return joined;
}

std::pair<std::string, std::string> split_once(std::string_view text, char separator)
{
   size_t at = text.find(separator);

   if (at == std::string_view::npos)
   {
      return {std::string(text), ""};
   }

   return {std::string(text.substr(0, at)), std::string(text.substr(at + 1))};
}

std::string replaced(std::string_view text, std::string_view what, std::string_view with)
{
   std::string made;
   size_t from = 0;

   for (size_t place = text.find(what); place != std::string_view::npos; place = text.find(what, from))
   {
      made += text.substr(from, place - from);
      made += with;
      from = place + what.size();
   }

   return made.append(text.substr(from));
}

std::vector<std::string> split(std::string_view text, char separator)
{
   std::vector<std::string> parts;
   size_t start = 0;

   for (size_t at = text.find(separator); at != std::string_view::npos; at = text.find(separator, start))
   {
      parts.emplace_back(text.substr(start, at - start));
      start = at + 1;
   }

   parts.emplace_back(text.substr(start));
   return parts;
}

std::vector<std::string> lines_of(std::string_view text)
{
   std::vector<std::string> lines;

   while (!text.empty())
   {
      size_t end = std::min(text.find_first_of("\r\n"), text.size());
      lines.emplace_back(text.substr(0, end));
      end += text.substr(end).starts_with("\r\n") ? 1 : 0;
      text.remove_prefix(std::min(end + 1, text.size()));
   }

   return lines;
}

size_t character_count(std::string_view text)
{
   return text.size() - static_cast<size_t>(std::count_if(text.begin(), text.end(), is_continuation));
}

std::string first_characters(std::string_view text, size_t count)
{
   size_t end = 0;

   for (; end < text.size(); end++)
   {
      if (!is_continuation(text[end]) && count-- == 0)
      {
         break;
      }
   }

   return std::string(text.substr(0, end));
}

std::string lowered(std::string_view text)
{
   std::string made(text);

   for (char& c : made)
   {
      c = c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c;
   }

   return made;
}

std::string trimmed(std::string_view text)
{
   size_t first = text.find_first_not_of(kBlanks);

   if (first == std::string_view::npos)
   {
      return "";
   }

   return std::string(text.substr(first, text.find_last_not_of(kBlanks) - first + 1));
}

bool contains(const std::vector<std::string>& texts, std::string_view wanted)
{
   return index_of(texts, wanted) >= 0;
}

int index_of(const std::vector<std::string>& texts, std::string_view wanted)
{
   auto found = std::find(texts.begin(), texts.end(), wanted);
   return found != texts.end() ? static_cast<int>(found - texts.begin()) : -1;
}

std::vector<std::string> distinct(const std::vector<std::string>& texts)
{
   std::unordered_set<std::string> seen;
   std::vector<std::string> kept;

   for (const std::string& text : texts)
   {
      if (seen.insert(text).second)
      {
         kept.push_back(text);
      }
   }

   return kept;
}

namespace
{

/// The number some digits are, or nothing. Underscores may only stand between digits.
std::optional<int64_t> number_of(std::string digits, int base, bool is_negative)
{
   for (const std::string& group : split(digits, '_'))
   {
      if (group.empty() || group.front() == '-')
      {
         return std::nullopt;
      }
   }

   std::erase(digits, '_');
   int64_t number = 0;
   auto [end, problem] = std::from_chars(digits.data(), digits.data() + digits.size(), number, base);
   bool is_whole = problem == std::errc() && end == digits.data() + digits.size();
   return is_whole ? std::optional(is_negative ? -number : number) : std::nullopt;
}

} // namespace

std::optional<int64_t> written_number(std::string_view given)
{
   std::string text = trimmed(given);
   bool is_negative = text.starts_with('-');
   size_t start = is_negative || text.starts_with('+') ? 1 : 0;
   int base = kDecimal;

   for (auto [mark, value] : kNumberBases)
   {
      std::string_view prefix = std::string_view(text).substr(start, kPrefixLength);

      if (prefix.size() == kPrefixLength && prefix[0] == '0' && (prefix[1] | kLowerCase) == mark)
      {
         base = value;
      }
   }

   if (base != kDecimal)
   {
      // One underscore may follow the prefix.
      start += kPrefixLength;
      start += start < text.size() && text[start] == '_' ? 1 : 0;
   }

   std::string digits = text.substr(std::min(start, text.size()));

   // Python refuses a decimal number that starts with 0.
   if (base == kDecimal && digits.starts_with('0') && digits.find_first_not_of("0_") != std::string::npos)
   {
      return std::nullopt;
   }

   return number_of(digits, base, is_negative);
}

std::optional<int64_t> whole_number(std::string_view given, int base)
{
   std::string text = trimmed(given);
   bool is_negative = text.starts_with('-');
   size_t start = is_negative || text.starts_with('+') ? 1 : 0;

   for (auto [mark, value] : kNumberBases)
   {
      std::string_view prefix = std::string_view(text).substr(start, kPrefixLength);

      if (value == base && prefix.size() == kPrefixLength && prefix[0] == '0' && (prefix[1] | kLowerCase) == mark)
      {
         start += kPrefixLength;
         start += start < text.size() && text[start] == '_' ? 1 : 0;
         break;
      }
   }

   return number_of(text.substr(start), base, is_negative);
}

std::string hex_text(uint32_t number, int digits)
{
   constexpr std::string_view kDigits = "0123456789ABCDEF";
   constexpr int kDigitBits = 4;
   constexpr uint32_t kDigitMask = 0xF;
   std::string text = "0x";

   for (int place = digits - 1; place >= 0; place--)
   {
      text += kDigits[number >> (kDigitBits * place) & kDigitMask];
   }

   return text;
}

std::optional<double> written_decimal(std::string_view text)
{
   double number = 0;
   const char* end = text.data() + text.size();
   auto [rest, problem] = std::from_chars(text.data(), end, number);
   return problem == std::errc() && rest == end && std::isfinite(number) ? std::optional(number) : std::nullopt;
}

std::string fixed(double number, int decimals)
{
   std::ostringstream text;
   text << std::fixed << std::setprecision(decimals) << number;
   return text.str();
}

void append_utf8(std::string& text, uint32_t code_point)
{
   const Utf8Form* form = std::find_if(std::begin(kForms), std::end(kForms) - 1,
                                       [&](const Utf8Form& f) { return code_point <= f.highest; });
   int shift = form->continuations * kContinuationBits;
   text.push_back(static_cast<char>(form->lead | (code_point >> shift)));

   while (shift > 0)
   {
      shift -= kContinuationBits;
      text.push_back(static_cast<char>(kContinuation | ((code_point >> shift) & kPayloadMask)));
   }
}

bool is_utf8(std::string_view text)
{
   for (size_t i = 0; i < text.size();)
   {
      uint8_t lead = static_cast<uint8_t>(text[i++]);
      const Utf8Form* form = std::find_if(std::begin(kForms), std::end(kForms),
                                          [&](const Utf8Form& f) { return (lead & f.lead_mask) == f.lead; });

      if (form == std::end(kForms))
      {
         return false;
      }

      uint32_t code_point = lead & static_cast<uint8_t>(~form->lead_mask);

      for (int k = 0; k < form->continuations; k++, i++)
      {
         if (i >= text.size() || !is_continuation(text[i]))
         {
            return false;
         }

         code_point = code_point << kContinuationBits | (static_cast<uint8_t>(text[i]) & kPayloadMask);
      }

      // Longer than needed, half of a pair, or past the last character: not UTF-8.
      bool is_overlong = form != std::begin(kForms) && code_point <= (form - 1)->highest;

      if (is_overlong || code_point > kLastCodePoint ||
          (code_point >= kFirstSurrogate && code_point <= kLastSurrogate))
      {
         return false;
      }
   }

   return true;
}

} // namespace jasper
