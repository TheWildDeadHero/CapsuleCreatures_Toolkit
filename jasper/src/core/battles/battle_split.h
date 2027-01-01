/// @file
/// Splits battle data that is still in one file into its content and its structure.
#pragma once

#include <filesystem>
#include <string>

namespace jasper::battle_edits::battle_split
{

/// The file the structure of a battle manifest goes into.
std::string structure_file(const std::filesystem::path& battle);

/// Splits a battle manifest in place.
/// @return the structure file it wrote
std::filesystem::path run(const std::filesystem::path& path);

} // namespace jasper::battle_edits::battle_split
