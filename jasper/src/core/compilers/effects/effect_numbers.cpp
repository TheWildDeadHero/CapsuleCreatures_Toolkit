/// @file
/// See effect_numbers.h.
#include "compilers/effects/effect_numbers.h"

#include <algorithm>
#include <charconv>

#include "compilers/effects/effect_limits.h"
#include "errors.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr int kDecimalBase = 10;
constexpr int kHexBase = 16;
constexpr int kHugeBits = 100;

/// Stands for every number that has too many digits; it can still be multiplied by a factor.
constexpr Wide kHuge = Wide{1} << kHugeBits;

int digit_of(char letter)
{
   if (letter >= '0' && letter <= '9')
   {
      return letter - '0';
   }

   return (letter >= 'a' ? letter - 'a' : letter - 'A') + kDecimalBase;
}

/// Digits without needless zeros before them.
std::string plain_digits(std::string_view digits)
{
   size_t first = digits.find_first_not_of('0');
   return first == std::string_view::npos ? "0" : std::string(digits.substr(first));
}

/// A node of plain digits, after a sign if it is negative.
json::Value node_of(const std::string& digits)
{
   int64_t number = 0;
   auto [end, problem] = std::from_chars(digits.data(), digits.data() + digits.size(), number);
   return problem == std::errc() ? json::Value(number) : json::Value(json::BigNumber{digits});
}

/// The decimal digits of a hexadecimal number.
std::string decimal_digits(std::string_view hex)
{
   // The lowest digit first.
   std::vector<int> digits = {0};

   for (char letter : hex)
   {
      int carry = digit_of(letter);

      for (int& digit : digits)
      {
         carry += digit * kHexBase;
         digit = carry % kDecimalBase;
         carry /= kDecimalBase;
      }

      for (; carry > 0; carry /= kDecimalBase)
      {
         digits.push_back(carry % kDecimalBase);
      }
   }

   std::string text;
   std::transform(digits.rbegin(), digits.rend(), std::back_inserter(text),
                  [](int digit) { return static_cast<char>('0' + digit); });
   return plain_digits(text);
}

Wide read_digits(std::string_view digits)
{
   Wide number = 0;

   for (char digit : digits)
   {
      number = std::min(kHuge, number * kDecimalBase + digit_of(digit));
   }

   return number;
}

} // namespace

std::optional<Wide> number_in(const json::Value& node)
{
   if (const int64_t* number = node.integer())
   {
      return *number;
   }

   if (const json::BigNumber* big = node.big())
   {
      bool is_negative = big->digits.starts_with('-');
      Wide number = read_digits(std::string_view(big->digits).substr(is_negative ? 1 : 0));
      return is_negative ? -number : number;
   }

   return std::nullopt;
}

json::Value number_node(Wide number)
{
   if (number >= INT64_MIN && number <= INT64_MAX)
   {
      return static_cast<int64_t>(number);
   }

   std::string digits;

   for (Wide left = number < 0 ? -number : number; left > 0; left /= kDecimalBase)
   {
      digits.insert(digits.begin(), static_cast<char>('0' + static_cast<int>(left % kDecimalBase)));
   }

   return json::BigNumber{number < 0 ? "-" + digits : digits};
}

json::Value number_written(std::string_view text)
{
   constexpr size_t kPrefix = 2;
   bool is_hex = lowered(text.substr(0, kPrefix)) == "0x";
   return node_of(is_hex ? decimal_digits(text.substr(kPrefix)) : plain_digits(text));
}

json::Value negated(const json::Value& node)
{
   if (const json::BigNumber* big = node.big())
   {
      return node_of(big->digits.starts_with('-') ? big->digits.substr(1) : "-" + big->digits);
   }

   return number_node(-number_in(node).value_or(0));
}

int64_t saturated(Wide number)
{
   return static_cast<int64_t>(std::clamp<Wide>(number, INT32_MIN, INT32_MAX));
}

Wide decimal_factor(std::string_view text)
{
   auto [whole, decimals] = split_once(text, '.');

   // The decimals times 512, digit by digit from the last one: what is carried out at the front is the whole part. It
   // counts half steps, so that adding one and halving rounds to the nearest.
   int64_t carry = 0;

   for (auto digit = decimals.rbegin(); digit != decimals.rend(); ++digit)
   {
      carry = (carry + digit_of(*digit) * int64_t{kFactorOne * kHalves}) / kDecimalBase;
   }

   return read_digits(whole) * kFactorOne + (carry + 1) / kHalves;
}

std::string normal_decimal(std::string_view text)
{
   auto [whole, decimals] = split_once(text, '.');
   size_t last = decimals.find_last_not_of('0');
   return plain_digits(whole) + "." + (last == std::string::npos ? "0" : decimals.substr(0, last + 1));
}

int shift_count(Wide count)
{
   return static_cast<int>(std::clamp<Wide>(count, 0, kMaxShift));
}

int64_t computed(std::string_view op, int64_t a, int64_t b)
{
   if (op == "+")
   {
      return saturated(Wide{a} + b);
   }

   if (op == "-")
   {
      return saturated(Wide{a} - b);
   }

   if (op == "*")
   {
      return saturated(Wide{a} * b);
   }

   if (op == "/")
   {
      return b == 0 ? 0 : saturated(Wide{a} / b);
   }

   if (op == "%")
   {
      return b == 0 ? 0 : static_cast<int64_t>(Wide{a} % b);
   }

   if (op == "<<")
   {
      return saturated(Wide{a} * (Wide{1} << shift_count(b)));
   }

   if (op == ">>")
   {
      return a >> shift_count(b);
   }

   if (op == "==" || op == "!=")
   {
      return (a == b) == (op == "==") ? 1 : 0;
   }

   if (op == "<" || op == ">=")
   {
      return (a < b) == (op == "<") ? 1 : 0;
   }

   if (op == ">" || op == "<=")
   {
      return (a > b) == (op == ">") ? 1 : 0;
   }

   throw ManifestError("unknown operator " + json::repr(json::Value(op)));
}

int64_t times_factor(int64_t number, int64_t factor)
{
   return saturated((Wide{number} * factor) >> kFactorShift);
}

} // namespace jasper::effects
