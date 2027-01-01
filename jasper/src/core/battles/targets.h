/// @file
/// The platforms a game is made for, and what the strictest of them allows.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "compilers/battles/platform_limits.h"

namespace jasper::battle_edits::targets
{

/// The platforms of a game whose project names none.
const std::vector<std::string>& usual();

/// The platforms of the game a file belongs to; throws DocumentError when its manifest names unknown ones.
std::vector<std::string> of(const std::filesystem::path& file);

/// The least a limit is on any of some platforms.
int least(const std::vector<std::string>& platforms, int battles::PlatformLimits::* limit);

/// Platforms, or the usual ones for none.
const std::vector<std::string>& or_usual(const std::vector<std::string>& platforms);

} // namespace jasper::battle_edits::targets
