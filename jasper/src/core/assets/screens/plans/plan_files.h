/// @file
/// The files of screen plans beside an asset manifest.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "assets/screens/plans/plan_words.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::plan_files
{

/// How a plan's file name ends.
inline constexpr const char* kEnding = ".screen.json";

/// The manifest of a plan that names none.
inline constexpr const char* kDefaultAssets = "../assets.json";

/// The plans that name a manifest: those beside it, then those of its folder of screens.
std::vector<std::filesystem::path> of(const std::filesystem::path& manifest);

/// The names of these plans.
std::vector<std::string> names(const std::filesystem::path& manifest);

/// Writes a new plan into the manifest's folder of screens; throws DocumentError when the name is none, or the file
/// exists.
/// @return its file
std::filesystem::path create(const std::filesystem::path& manifest, const PlanWords& words, const std::string& name);

/// The file of the manifest a plan names.
std::filesystem::path manifest_of(const Document& plan);

/// A plan without layers.
json::Object empty(const PlanWords& words, const std::string& name, const std::string& assets = kDefaultAssets);

} // namespace jasper::plan_files
