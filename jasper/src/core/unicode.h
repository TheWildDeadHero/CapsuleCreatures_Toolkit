/// @file
/// The parts of Unicode that asset keys and code pages need.
#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace jasper
{

/// A text as its code points.
using CodePoints = std::vector<uint32_t>;

CodePoints code_points(std::string_view text);

/// The text of code points, in UTF-8.
std::string text_of(const CodePoints& points);

/// The code points of a text as people write them: "U+0065 U+0301".
std::string code_point_names(std::string_view text);

/// The composed form (NFC) of a text.
CodePoints composed_form(const CodePoints& points);

/// Whether a code point is a mark that combines with the character before it.
bool is_combining(uint32_t point);

/// Whether a text is a name as Python's isidentifier() has it: letters, digits and '_', not starting with a digit.
bool is_identifier(std::string_view text);

/// Whether a text is an identifier of plain (ASCII) characters.
bool is_plain_identifier(std::string_view text);

/// A text in capitals, composed first (NFC), exactly as Python's normalize("NFC", text).upper() gives it.
std::string capitals(std::string_view text);

/// A text with each run of blanks as one space, and none at the ends.
std::string single_spaced(std::string_view text);

} // namespace jasper
