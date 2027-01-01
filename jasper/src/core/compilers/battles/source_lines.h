/// @file
/// Pieces of the C++ source a battle is written as.
#pragma once

#include <string>
#include <string_view>
#include <vector>

#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battles
{

using Lines = std::vector<std::string>;

inline constexpr const char* kEndOfTable = "};";
inline constexpr const char* kNull = "nullptr";
inline constexpr int kByteDigits = 2;    ///< Hexadecimal digits of a byte.
inline constexpr int kWordDigits = 4;    ///< Hexadecimal digits of 16 bits.

/// @return numbers with commas between them, or `missing` when there are none
template <typename Numbers>
std::string numbers_joined(const Numbers& numbers, std::string_view missing = "")
{
   std::string text;

   for (const auto& number : numbers)
   {
      text += (text.empty() ? "" : ", ") + std::to_string(number);
   }

   return text.empty() ? std::string(missing) : text;
}

inline std::string hex_byte(int number)
{
   return hex_text(static_cast<uint32_t>(number), kByteDigits);
}

inline std::string hex_word(int number)
{
   return hex_text(static_cast<uint32_t>(number), kWordDigits);
}

/// @return a number in hexadecimal digits without leading zeros
std::string bare_hex(uint32_t number);

/// @return the codes of a text, in hexadecimal, with commas between them
std::string codes_joined(const Codes& codes);

/// @return the line that declares a text of the game
std::string codes_line(const std::string& symbol, const Codes& codes);

/// @return the rows, or only `missing` when there are none
Lines rows_or(Lines rows, const std::string& missing);

/// Writes identifiers and refuses two that are the same.
class IdentifierLines
{
public:
   /// @param source  the file the names are from, for the message
   /// @param what    what the names are, for the message
   IdentifierLines(std::string source, std::string what);

   /// Adds the line of a constant.
   void add(const std::string& name, const std::string& type, const std::string& value);

   Lines lines;

private:
   std::string source_;
   std::string what_;
   std::vector<std::string> seen_;
};

} // namespace jasper::battles
