/// @file
/// The effect compiler's messages, in the words of the engine's tools.
#pragma once

#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::effects
{

/// What stands in the gaps of a message.
using MessageValues = std::vector<std::pair<std::string_view, json::Value>>;

/// A message with its gaps filled in.
std::string message_of(std::string_view code, const MessageValues& values);

} // namespace jasper::effects
