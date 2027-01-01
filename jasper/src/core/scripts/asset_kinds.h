/// @file
/// The kinds of a game's assets by key, for the checks of what scripts refer to.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <string>

namespace jasper::asset_kinds
{

/// Reads an asset manifest with its text tables and the manifests it includes. The manifest itself is checked
/// elsewhere: only what keeps it from being read throws.
std::map<uint32_t, std::string> read(const std::filesystem::path& path);

} // namespace jasper::asset_kinds
