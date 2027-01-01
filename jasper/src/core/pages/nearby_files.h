/// @file
/// Finds other files of the game a file belongs to.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

namespace jasper::nearby_files
{

/// The files of a kind that belong to a file: the one its project names, or else those of a name in the file's folder,
/// in the folder above, and in the folders of these.
/// @param start  the file
/// @param key    what a project manifest calls the kind
/// @param name   what such files are usually called
std::vector<std::filesystem::path> find(const std::filesystem::path& start, const std::string& key,
                                        const std::string& name);

} // namespace jasper::nearby_files
