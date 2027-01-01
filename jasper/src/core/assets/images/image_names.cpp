/// @file
/// See image_names.h.
#include "assets/images/image_names.h"

#include <algorithm>
#include <string_view>
#include <vector>

#include "text.h"

namespace jasper::image_names
{

namespace
{

bool is_digit(char letter)
{
   return letter >= '0' && letter <= '9';
}

/// A name in runs of digits and of other characters.
std::vector<std::string> runs_of(const std::string& name)
{
   std::vector<std::string> runs;

   for (char letter : name)
   {
      if (runs.empty() || is_digit(runs.back().back()) != is_digit(letter))
      {
         runs.emplace_back();
      }

      runs.back().push_back(letter);
   }

   return runs;
}

/// A run of digits as a number that compares by its length first, so it may have any size.
std::pair<size_t, std::string> number_of(const std::string& digits)
{
   std::string number = digits.substr(std::min(digits.find_first_not_of('0'), digits.size()));
   return {number.size(), number};
}

} // namespace

bool is_before(const std::filesystem::path& a, const std::filesystem::path& b)
{
   std::vector<std::string> left = runs_of(lowered(a.filename().string()));
   std::vector<std::string> right = runs_of(lowered(b.filename().string()));
   return std::ranges::lexicographical_compare(left, right, [](const std::string& x, const std::string& y)
   {
      return is_digit(x.front()) && is_digit(y.front()) ? number_of(x) < number_of(y) : x < y;
   });
}

std::string without_number(const std::string& name)
{
   constexpr std::string_view kDigits = "0123456789";
   constexpr std::string_view kSeparators = "_- \t";
   size_t end = name.find_last_not_of(kDigits) + 1;
   return end == name.size() ? name : name.substr(0, name.find_last_not_of(kSeparators, end - 1) + 1);
}

} // namespace jasper::image_names
