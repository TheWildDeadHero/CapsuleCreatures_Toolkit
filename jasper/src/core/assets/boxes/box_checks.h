/// @file
/// Says what is wrong with a text box style.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "json/value.h"

namespace jasper::box_checks
{

/// What a problem that stops a build starts with.
inline constexpr const char* kError = "error:";

/// Checks a style.
/// @param folder  the manifest's folder
/// @param font    its font, or null when it is not known
/// @param fonts   the manifest's fonts, or nothing to leave the names unchecked
/// @return problems that begin with "error:" or "warning:"
std::vector<std::string> check(const json::Object& style, const std::filesystem::path& folder,
                               const CompiledFont* font = nullptr,
                               const std::optional<std::vector<std::string>>& fonts = {});

} // namespace jasper::box_checks
