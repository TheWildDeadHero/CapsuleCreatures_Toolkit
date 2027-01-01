/// @file
/// The random number generators a bench can be built with: the engine's own, and those the reference rules declare.
#pragma once

#include <filesystem>
#include <optional>
#include <string>

#include "ordered_map.h"

namespace jasper::battle_edits::generators
{

/// A generator's source file by its name; the engine's own has an empty one. Throws DocumentError.
/// @param engine  the engine's folder, beside which the reference rules are looked for
OrderedMap<std::filesystem::path> all(const std::filesystem::path& engine);

/// The source file of a generator (empty: the engine's own); throws DocumentError for an unknown one.
std::filesystem::path source_of(const std::string& name, const std::filesystem::path& engine);

/// The generators a manifest declares; throws DocumentError.
OrderedMap<std::filesystem::path> read(const std::filesystem::path& path);

} // namespace jasper::battle_edits::generators
