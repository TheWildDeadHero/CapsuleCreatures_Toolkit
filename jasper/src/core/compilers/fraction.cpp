/// @file
/// See fraction.h.
#include "compilers/fraction.h"

#include <algorithm>
#include <charconv>
#include <cmath>
#include <limits>
#include <numeric>
#include <string>

#include "numbers.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Products of two 64-bit numbers.
__extension__ using Wide = __int128;

constexpr int64_t kPercent = 100;
constexpr int64_t kDecimal = 10;
constexpr int64_t kMost = std::numeric_limits<int64_t>::max();

/// Most binary digits a decimal number keeps after its point; more could not change the closest fraction.
constexpr int kMaxBinaryDigits = 62;

/// Bits kept free above a scaled number.
constexpr int64_t kHeadroom = 4;

/// The number digits write, or nothing when there are other characters or too many digits.
std::optional<int64_t> read_digits(std::string_view text)
{
   int64_t found = 0;
   auto [end, problem] = std::from_chars(text.data(), text.data() + text.size(), found);
   bool is_number = !text.empty() && text[0] != '-' && problem == std::errc() && end == text.data() + text.size();
   return is_number ? std::optional(found) : std::nullopt;
}

std::optional<Fraction> read_percent(std::string_view number)
{
   std::string whole = trimmed(number);
   size_t point = whole.find('.');
   int64_t d = kPercent;

   if (point != std::string::npos)
   {
      size_t places = whole.size() - point - 1;

      // Both sides of the point need digits.
      if (point == 0 || places == 0)
      {
         return std::nullopt;
      }

      for (size_t i = 0; i < places; i++)
      {
         if (d > kMost / kDecimal)
         {
            return std::nullopt;
         }

         d *= kDecimal;
      }

      whole.erase(point, 1);
   }

   std::optional<int64_t> n = read_digits(whole);
   return n ? std::optional(Fraction::of(*n, d)) : std::nullopt;
}

} // namespace

Fraction Fraction::of(int64_t n, int64_t d)
{
   int64_t divisor = std::max<int64_t>(1, std::gcd(n, d));
   return {n / divisor, d / divisor};
}

std::optional<Fraction> Fraction::near(double number, int64_t limit)
{
   if (!std::isfinite(number) || std::abs(number) >= static_cast<double>(std::numeric_limits<int32_t>::max()))
   {
      return std::nullopt;
   }

   // The number as it is stored: a whole number over a power of two.
   double scaled = std::abs(number);
   int64_t d = 1;

   for (int i = 0; i < kMaxBinaryDigits && scaled != std::round(scaled) &&
                   scaled < static_cast<double>(kMost / kHeadroom); i++)
   {
      scaled *= kHalves;
      d *= kHalves;
   }

   Fraction found = of(static_cast<int64_t>(std::floor(scaled)), d).limited(limit);
   return Fraction{number < 0 ? -found.n : found.n, found.d};
}

std::optional<Fraction> Fraction::read(std::string_view text)
{
   std::string given = trimmed(text);

   if (given.ends_with('%'))
   {
      return read_percent(std::string_view(given).substr(0, given.size() - 1));
   }

   auto [above, below] = split_once(given, '/');
   std::optional<int64_t> n = read_digits(trimmed(above));
   std::optional<int64_t> d = read_digits(trimmed(below));
   return n && d && *d > 0 ? std::optional(of(*n, *d)) : std::nullopt;
}

Fraction Fraction::limited(int64_t limit) const
{
   if (d <= limit)
   {
      return *this;
   }

   Fraction before = {0, 1};
   Fraction last = {1, 0};
   int64_t a = n;
   int64_t b = d;

   while (true)
   {
      int64_t whole = a / b;
      int64_t next = before.d + whole * last.d;

      if (next > limit)
      {
         break;
      }

      Fraction reached = {before.n + whole * last.n, next};
      before = last;
      last = reached;
      int64_t rest = a - whole * b;
      a = b;
      b = rest;
   }

   // The answer is one of two neighbours; the one reached last wins a tie.
   int64_t steps = (limit - before.d) / last.d;
   Fraction other = of(before.n + steps * last.n, before.d + steps * last.d);
   Fraction reached = of(last.n, last.d);

   auto distance = [&](const Fraction& from)
   {
      Wide apart = static_cast<Wide>(from.n) * d - static_cast<Wide>(n) * from.d;
      return apart < 0 ? -apart : apart;
   };

   return distance(reached) * other.d <= distance(other) * reached.d ? reached : other;
}

bool Fraction::is_above(const Fraction& other) const
{
   return n * other.d > other.n * d;
}

std::string Fraction::percent_text() const
{
   constexpr int64_t kPlaces = 100;   // Hundredths of a percent.
   constexpr int64_t kTenth = 10;
   Fraction hundredths = of(n, d);

   if (kPlaces * kPlaces % hundredths.d != 0)
   {
      return hundredths.d == 1 ? std::to_string(hundredths.n) : message(hundredths.n, "/", hundredths.d);
   }

   int64_t whole = hundredths.n * (kPlaces * kPlaces / hundredths.d);
   int64_t rest = whole % kPlaces;
   std::string text = std::to_string(whole / kPlaces);

   if (rest != 0)
   {
      text += message(".", rest / kTenth, rest % kTenth == 0 ? std::string() : std::to_string(rest % kTenth));
   }

   return text + "%";
}

} // namespace jasper
