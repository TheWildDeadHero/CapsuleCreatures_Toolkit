/// @file
/// Small helpers for text. Every text of the core is UTF-8.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace jasper
{

/// The text of a piece of a message: texts as they are, numbers in decimal.
inline std::string to_text(std::string_view text)
{
   return std::string(text);
}

inline std::string to_text(int64_t number)
{
   return std::to_string(number);
}

inline std::string to_text(size_t number)
{
   return std::to_string(number);
}

inline std::string to_text(int number)
{
   return std::to_string(number);
}

/// Pieces written one after the other: message("chunk ", 3, " appears twice").
template <typename... Pieces>
std::string message(const Pieces&... pieces)
{
   std::string text;
   (text.append(to_text(pieces)), ...);
   return text;
}

/// Texts with a separator between them.
std::string join(const std::vector<std::string>& texts, std::string_view separator);

/// The two sides of the first separator (the second one is empty without a separator).
std::pair<std::string, std::string> split_once(std::string_view text, char separator);

/// Every part between separators.
std::vector<std::string> split(std::string_view text, char separator);

/// @return a text with every `what` in it replaced
std::string replaced(std::string_view text, std::string_view what, std::string_view with);

/// The lines of a text, without their ends (\n, \r\n or \r).
std::vector<std::string> lines_of(std::string_view text);

/// Characters, not bytes.
size_t character_count(std::string_view text);

/// The first characters of a text.
std::string first_characters(std::string_view text, size_t count);

/// A text with its plain letters in lower case.
std::string lowered(std::string_view text);

/// A text without the blanks around it.
std::string trimmed(std::string_view text);

/// Whether a text is in a list.
bool contains(const std::vector<std::string>& texts, std::string_view wanted);

/// Where a text is in a list, or -1.
int index_of(const std::vector<std::string>& texts, std::string_view wanted);

/// A list without its repeats, the first of each kept.
std::vector<std::string> distinct(const std::vector<std::string>& texts);

/// The whole number a text holds as Python's int(text, 0) reads it (0x, 0o and 0b choose the base), or nothing.
std::optional<int64_t> written_number(std::string_view text);

/// The whole number a text holds as Python's int(text, base) reads it, or nothing.
std::optional<int64_t> whole_number(std::string_view text, int base);

/// Hexadecimal digits of a 32-bit number.
inline constexpr int kHexWordDigits = 8;

/// A number in hexadecimal, such as 0x0000BEEF.
std::string hex_text(uint32_t number, int digits = kHexWordDigits);

/// The decimal a text is, or nothing.
std::optional<double> written_decimal(std::string_view text);

/// A number with a fixed count of decimals.
std::string fixed(double number, int decimals);

/// Appends a code point as UTF-8.
void append_utf8(std::string& text, uint32_t code_point);

/// Whether bytes are well-formed UTF-8.
bool is_utf8(std::string_view text);

} // namespace jasper
