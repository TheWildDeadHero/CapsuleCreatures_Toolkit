/// @file
/// The kinds of character the editors' own readers of script sources tell apart. Sources are UTF-8.
#pragma once

namespace jasper::script_characters
{

constexpr bool is_digit(char c)
{
   return c >= '0' && c <= '9';
}

/// Whether a character may start a name.
constexpr bool is_word_start(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
}

constexpr bool is_word_part(char c)
{
   return is_word_start(c) || is_digit(c);
}

constexpr bool is_space(char c)
{
   return c == ' ' || (c >= '\t' && c <= '\r');
}

/// Whether a byte belongs to a character outside ASCII.
constexpr bool is_foreign(char c)
{
   return static_cast<signed char>(c) < 0;
}

/// Whether a byte goes on with a character that began before it.
constexpr bool is_continuation(char byte)
{
   constexpr unsigned kMask = 0xC0;
   constexpr unsigned kMark = 0x80;
   return (static_cast<unsigned char>(byte) & kMask) == kMark;
}

} // namespace jasper::script_characters
