/// @file
/// The choices and answers of a scenario as text, a line per turn.
#pragma once

#include <string>

#include "json/value.h"

namespace jasper::battle_edits::choice_texts
{

/// @name Reading throws DocumentError with the line's number
///@{
std::string choices(const json::Array& given);
json::Array read_choices(const std::string& text);

std::string answers(const json::Array& given);
json::Array read_answers(const std::string& text);
///@}

} // namespace jasper::battle_edits::choice_texts
