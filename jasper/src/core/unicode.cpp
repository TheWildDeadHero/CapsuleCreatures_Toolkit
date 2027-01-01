/// @file
/// See unicode.h.
#include "unicode.h"

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <iterator>
#include <utility>
#include <vector>

#include "text.h"

namespace jasper
{

namespace
{

/// The most characters one letter's capital form has.
constexpr int kMaxCapitals = 3;

/// A letter's capital form.
struct Capital
{
   uint32_t letter;
   uint32_t capitals[kMaxCapitals];   ///< The characters of it, 0 past the last.
};

/// A character that stands for two others (or for one, second is 0 then).
struct Composition
{
   uint32_t whole;
   uint32_t first;
   uint32_t second;
   bool is_composed;   ///< Whether NFC puts the two together again.
};

/// The combining class of a mark: marks of different classes are sorted by it.
struct CombiningClass
{
   uint32_t mark;
   uint8_t value;
};

/// Characters a name may hold.
struct NameRange
{
   uint32_t first;
   uint32_t last;
   bool can_start;   ///< Whether a name may start with one.
};

#include "unicode_tables.inc"

/// @name Hangul syllables: composed by arithmetic
///@{
constexpr uint32_t kSyllables = 0xAC00;
constexpr uint32_t kLeads = 0x1100;
constexpr uint32_t kVowels = 0x1161;
constexpr uint32_t kTails = 0x11A7;
constexpr uint32_t kLeadCount = 19;
constexpr uint32_t kVowelCount = 21;
constexpr uint32_t kTailCount = 28;
constexpr uint32_t kSyllableCount = kLeadCount * kVowelCount * kTailCount;
///@}

/// Characters below this are ASCII.
constexpr uint32_t kFirstWide = 0x80;

/// The blanks past ASCII that Python's split() takes as such.
constexpr uint32_t kWideBlanks[] = {
   0x85, 0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005, 0x2006,
   0x2007, 0x2008, 0x2009, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000,
};

using Points = std::vector<uint32_t>;

/// The entry of a table for a code point, or null.
template <typename Table, typename Entry>
auto find_in(const Table& table, uint32_t Entry::*key, uint32_t wanted) -> decltype(&table[0])
{
   auto found = std::lower_bound(std::begin(table), std::end(table), wanted,
                                 [&](const Entry& entry, uint32_t value) { return entry.*key < value; });
   return found != std::end(table) && (*found).*key == wanted ? &*found : nullptr;
}

Points decode(std::string_view text)
{
   constexpr uint8_t kLeadBits[] = {0x7F, 0x1F, 0x0F, 0x07};
   constexpr uint8_t kContinuationBits = 0x3F;
   constexpr int kContinuationShift = 6;
   constexpr uint8_t kTwoBytes = 0xC0;
   constexpr uint8_t kThreeBytes = 0xE0;
   constexpr uint8_t kFourBytes = 0xF0;
   Points points;

   for (size_t i = 0; i < text.size();)
   {
      uint8_t lead = static_cast<uint8_t>(text[i++]);
      size_t more = static_cast<size_t>((lead >= kTwoBytes) + (lead >= kThreeBytes) + (lead >= kFourBytes));
      uint32_t point = lead & kLeadBits[more];

      for (; more > 0 && i < text.size(); more--)
      {
         point = point << kContinuationShift | (static_cast<uint8_t>(text[i++]) & kContinuationBits);
      }

      points.push_back(point);
   }

   return points;
}

uint8_t class_of(uint32_t point)
{
   const CombiningClass* found = find_in(kCombiningClasses, &CombiningClass::mark, point);
   return found != nullptr ? found->value : 0;
}

/// Takes a character apart, down to the parts that have none themselves.
void decompose(uint32_t point, Points& out)
{
   if (point >= kSyllables && point < kSyllables + kSyllableCount)
   {
      uint32_t index = point - kSyllables;
      uint32_t tail = index % kTailCount;
      out.push_back(kLeads + index / (kVowelCount * kTailCount));
      out.push_back(kVowels + index / kTailCount % kVowelCount);

      if (tail != 0)
      {
         out.push_back(kTails + tail);
      }
   }
   else if (const Composition* found = find_in(kCompositions, &Composition::whole, point))
   {
      decompose(found->first, out);

      if (found->second != 0)
      {
         decompose(found->second, out);
      }
   }
   else
   {
      out.push_back(point);
   }
}

/// The character two others make together, or 0.
uint32_t composed(uint32_t first, uint32_t second)
{
   if (first >= kLeads && first < kLeads + kLeadCount && second >= kVowels && second < kVowels + kVowelCount)
   {
      return kSyllables + ((first - kLeads) * kVowelCount + (second - kVowels)) * kTailCount;
   }

   bool is_open_syllable = first >= kSyllables && first < kSyllables + kSyllableCount &&
                           (first - kSyllables) % kTailCount == 0;

   if (is_open_syllable && second > kTails && second < kTails + kTailCount)
   {
      return first + (second - kTails);
   }

   auto found = std::find_if(std::begin(kCompositions), std::end(kCompositions), [&](const Composition& entry)
   {
      return entry.is_composed && entry.first == first && entry.second == second;
   });

   return found != std::end(kCompositions) ? found->whole : 0;
}

/// The composed form (NFC).
Points normalized(const Points& points)
{
   Points parts;

   for (uint32_t point : points)
   {
      decompose(point, parts);
   }

   // Runs of marks are sorted by class; marks of the same class keep their order.
   for (auto start = parts.begin(); start != parts.end();)
   {
      if (class_of(*start) == 0)
      {
         ++start;
         continue;
      }

      auto end = std::find_if(start, parts.end(), [](uint32_t point) { return class_of(point) == 0; });
      std::stable_sort(start, end, [](uint32_t a, uint32_t b) { return class_of(a) < class_of(b); });
      start = end;
   }

   Points whole;
   size_t starter = 0;
   bool has_starter = false;
   int last_class = -1;

   for (uint32_t point : parts)
   {
      int own_class = class_of(point);

      // A mark joins the last base character unless one of the same or a higher class stands between them.
      uint32_t joined = has_starter && last_class < own_class ? composed(whole[starter], point) : 0;

      if (joined != 0)
      {
         whole[starter] = joined;
         continue;
      }

      if (own_class == 0)
      {
         starter = whole.size();
         has_starter = true;
         last_class = -1;
      }
      else
      {
         last_class = own_class;
      }

      whole.push_back(point);
   }

   return whole;
}

bool is_blank(uint32_t point)
{
   // ASCII: tab to carriage return, the four separators, and the space.
   return (point >= '\t' && point <= '\r') || (point >= '\x1C' && point <= ' ') ||
          std::find(std::begin(kWideBlanks), std::end(kWideBlanks), point) != std::end(kWideBlanks);
}

} // namespace

CodePoints code_points(std::string_view text)
{
   return decode(text);
}

std::string text_of(const CodePoints& points)
{
   std::string text;

   for (uint32_t point : points)
   {
      append_utf8(text, point);
   }

   return text;
}

std::string code_point_names(std::string_view text)
{
   constexpr size_t kLongest = 16;
   std::string names;

   for (uint32_t point : code_points(text))
   {
      char name[kLongest];
      std::snprintf(name, sizeof name, "%sU+%04X", names.empty() ? "" : " ", static_cast<unsigned>(point));
      names += name;
   }

   return names;
}

CodePoints composed_form(const CodePoints& points)
{
   return normalized(points);
}

bool is_combining(uint32_t point)
{
   return class_of(point) != 0;
}

bool is_identifier(std::string_view text)
{
   CodePoints points = decode(text);

   auto is_allowed = [](uint32_t point, bool is_first)
   {
      if (point < kFirstWide)
      {
         bool is_letter = (point >= 'a' && point <= 'z') || (point >= 'A' && point <= 'Z') || point == '_';
         return is_letter || (!is_first && point >= '0' && point <= '9');
      }

      auto range = std::lower_bound(std::begin(kNameRanges), std::end(kNameRanges), point,
                                    [](const NameRange& entry, uint32_t value) { return entry.last < value; });
      return range != std::end(kNameRanges) && range->first <= point && (range->can_start || !is_first);
   };

   return !points.empty() && is_allowed(points.front(), true) &&
          std::all_of(points.begin(), points.end(), [&](uint32_t point) { return is_allowed(point, false); });
}

std::string capitals(std::string_view text)
{
   std::string out;

   for (uint32_t point : normalized(decode(text)))
   {
      if (point < kFirstWide)
      {
         bool is_small = point >= 'a' && point <= 'z';
         out.push_back(static_cast<char>(is_small ? point - 'a' + 'A' : point));
      }
      else if (const Capital* found = find_in(kCapitals, &Capital::letter, point))
      {
         for (uint32_t capital : found->capitals)
         {
            if (capital != 0)
            {
               append_utf8(out, capital);
            }
         }
      }
      else
      {
         append_utf8(out, point);
      }
   }

   return out;
}

std::string single_spaced(std::string_view text)
{
   std::string out;
   bool is_after_blank = false;

   for (uint32_t point : decode(text))
   {
      if (is_blank(point))
      {
         is_after_blank = true;
         continue;
      }

      if (is_after_blank && !out.empty())
      {
         out.push_back(' ');
      }

      is_after_blank = false;
      append_utf8(out, point);
   }

   return out;
}

bool is_plain_identifier(std::string_view text)
{
   auto is_plain = [](char c) { return static_cast<signed char>(c) >= 0; };
   return std::all_of(text.begin(), text.end(), is_plain) && is_identifier(text);
}

} // namespace jasper
