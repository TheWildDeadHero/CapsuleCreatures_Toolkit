/// @file
/// Single pieces of effect logic between their source and their tree. Reading throws DocumentError.
#pragma once

#include <string>

#include "json/value.h"

namespace jasper::battle_edits::logic_parts
{

json::Object statement(const std::string& text);

json::Value expression(const std::string& text);

/// A statement as source, without the last line end.
std::string text_of(const json::Object& statement);

/// A handler as source, on its own.
std::string handler_text(const json::Object& handler);

/// An owner's block as source, without the last line end.
std::string owner_text(const json::Object& owner);

} // namespace jasper::battle_edits::logic_parts
