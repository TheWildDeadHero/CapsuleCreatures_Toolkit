/// @file
/// A release's version: the UTC date and the minutes since midnight, YYYY.MM.DD.MMMM.
#pragma once

#include <chrono>
#include <string>

#include "json/value.h"

namespace jasper::calendar_version
{

/// The release of the Python editor this program does the same as.
inline constexpr const char* kStudio = "2026.12.28.1297";

using Minute = std::chrono::sys_time<std::chrono::minutes>;

/// Reads a version; throws DocumentError when it is none.
Minute parse(const json::Value& text);

/// Whether a version meets a requirement such as ">=2026.01.01.0000,<2027.01.01.0000".
bool satisfies(const std::string& version, const std::string& requirement);

} // namespace jasper::calendar_version
