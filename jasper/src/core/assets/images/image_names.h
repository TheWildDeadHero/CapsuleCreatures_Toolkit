/// @file
/// The order of image files, for the frames of an animation.
#pragma once

#include <filesystem>
#include <string>

namespace jasper::image_names
{

/// Whether a file's name comes before another one's, numbers in them compared as numbers: "walk_2" before "walk_10".
bool is_before(const std::filesystem::path& a, const std::filesystem::path& b);

/// A name without the number at its end: "walk" of "walk_01".
std::string without_number(const std::string& name);

} // namespace jasper::image_names
