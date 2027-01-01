/// @file
/// A map entry of a door as the table shows it: "t3 p2 h" for a tile of the frame, "0x1234" for a plain one.
#pragma once

#include <string>

#include "json/value.h"

namespace jasper::door_entry
{

/// An entry as text.
std::string text_of(const json::Value& value);

/// The entry a text says, or a refusal.
json::Value parse(const std::string& text);

/// An entry without the parts that say nothing: bank 0 and no flip.
json::Value tidied(const json::Value& value);

} // namespace jasper::door_entry
